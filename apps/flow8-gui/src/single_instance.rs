//! One GUI per user session. The first process holds a named lock for its
//! whole life and listens for activation requests; a later launch finds the
//! lock, asks that process to show its window and exits with status 0.
//! `--allow-multiple` or `FLOW8_ALLOW_MULTIPLE=1` skips the check.

use std::ffi::OsString;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

#[cfg(not(target_os = "linux"))]
use std::path::PathBuf;

/// How long a second launch keeps trying to reach the first one, which may
/// still be starting its listener.
const ACTIVATE_TIMEOUT: Duration = Duration::from_secs(3);

/// Set by the listener thread when another launch asks for the window; the
/// GUI takes it once per request and brings its window forward.
#[derive(Default)]
pub(crate) struct ActivationSignal {
    requested: AtomicBool,
    wake: Mutex<Option<Box<dyn Fn() + Send>>>,
}

impl ActivationSignal {
    /// Wakes the event loop from the listener thread.
    pub(crate) fn set_waker(&self, wake: impl Fn() + Send + 'static) {
        if let Ok(mut slot) = self.wake.lock() {
            *slot = Some(Box::new(wake));
        }
    }

    fn fire(&self) {
        self.requested.store(true, Ordering::SeqCst);
        if let Ok(slot) = self.wake.lock()
            && let Some(wake) = slot.as_ref()
        {
            wake();
        }
    }

    /// True once per activation request.
    pub(crate) fn take(&self) -> bool {
        self.requested.swap(false, Ordering::SeqCst)
    }
}

pub(crate) enum SingleInstance {
    /// This process owns the instance; keep the guard until exit.
    Primary {
        guard: platform::Lock,
        signal: Arc<ActivationSignal>,
    },
    /// Another process owns the instance and has been asked to show its
    /// window.
    AlreadyRunning,
}

/// The escape hatches: `--allow-multiple` on the command line, or
/// `FLOW8_ALLOW_MULTIPLE=1` in the environment.
pub(crate) fn allow_multiple(
    args: impl IntoIterator<Item = OsString>,
    variable: Option<OsString>,
) -> bool {
    args.into_iter()
        .any(|argument| argument == "--allow-multiple")
        || variable.is_some_and(|value| value == "1")
}

/// Decides before the window exists. `directory` is where the Linux socket
/// lives; Windows ignores it. When the OS cannot host the lock the GUI still
/// starts, without the single-instance protection.
pub(crate) fn acquire(name: &str, directory: &Path, allow_multiple: bool) -> SingleInstance {
    let signal = Arc::new(ActivationSignal::default());
    let guard = if allow_multiple {
        platform::Lock::none()
    } else {
        match platform::bind(name, directory, Arc::clone(&signal)) {
            Ok(lock) => lock,
            Err(BindError::Taken) => {
                if !platform::activate(name, directory) {
                    tracing::warn!(
                        target: "flow8_gui",
                        "another instance holds the session lock but did not answer the activation request"
                    );
                }
                return SingleInstance::AlreadyRunning;
            }
            Err(BindError::Unavailable(reason)) => {
                tracing::warn!(
                    target: "flow8_gui",
                    error = %reason,
                    "single-instance lock unavailable; starting without it"
                );
                platform::Lock::none()
            }
        }
    };
    SingleInstance::Primary { guard, signal }
}

/// The Linux socket's directory: the per-user runtime directory, or `/tmp`
/// scoped by uid. Empty elsewhere.
#[cfg(target_os = "linux")]
pub(crate) use platform::runtime_directory;

#[cfg(not(target_os = "linux"))]
pub(crate) fn runtime_directory() -> PathBuf {
    PathBuf::new()
}

enum BindError {
    /// A live instance owns the lock.
    Taken,
    /// The OS could not host the lock at all.
    Unavailable(String),
}

#[cfg(target_os = "windows")]
mod platform {
    use super::{ACTIVATE_TIMEOUT, ActivationSignal, BindError};
    use std::ffi::c_void;
    use std::io;
    use std::path::Path;
    use std::ptr;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::thread::{self, JoinHandle};
    use std::time::{Duration, Instant};

    type Handle = *mut c_void;

    const INVALID_HANDLE_VALUE: Handle = ptr::without_provenance_mut(usize::MAX);
    const ERROR_ALREADY_EXISTS: i32 = 183;
    const ERROR_PIPE_CONNECTED: i32 = 535;
    const PIPE_ACCESS_DUPLEX: u32 = 0x0000_0003;
    const PIPE_TYPE_BYTE: u32 = 0x0000_0000;
    const PIPE_READMODE_BYTE: u32 = 0x0000_0000;
    const PIPE_WAIT: u32 = 0x0000_0000;
    const GENERIC_WRITE: u32 = 0x4000_0000;
    const OPEN_EXISTING: u32 = 3;
    /// The listener waits this long before retrying a failed pipe; a stopping
    /// instance never joins longer than that.
    const PIPE_RETRY: Duration = Duration::from_millis(250);

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn CreateMutexW(attributes: *const c_void, initial_owner: i32, name: *const u16) -> Handle;
        fn CloseHandle(handle: Handle) -> i32;
        fn GetCurrentProcessId() -> u32;
        fn ProcessIdToSessionId(process_id: u32, session_id: *mut u32) -> i32;
        fn CreateNamedPipeW(
            name: *const u16,
            open_mode: u32,
            pipe_mode: u32,
            max_instances: u32,
            out_buffer_size: u32,
            in_buffer_size: u32,
            default_timeout: u32,
            attributes: *const c_void,
        ) -> Handle;
        fn ConnectNamedPipe(pipe: Handle, overlapped: *mut c_void) -> i32;
        fn DisconnectNamedPipe(pipe: Handle) -> i32;
        fn CreateFileW(
            name: *const u16,
            access: u32,
            share_mode: u32,
            attributes: *const c_void,
            disposition: u32,
            flags_and_attributes: u32,
            template_file: Handle,
        ) -> Handle;
        fn WriteFile(
            file: Handle,
            buffer: *const u8,
            length: u32,
            written: *mut u32,
            overlapped: *mut c_void,
        ) -> i32;
        fn GetNamedPipeServerProcessId(pipe: Handle, process_id: *mut u32) -> i32;
    }

    #[link(name = "user32")]
    unsafe extern "system" {
        fn AllowSetForegroundWindow(process_id: u32) -> i32;
    }

    fn wide(text: &str) -> Vec<u16> {
        text.encode_utf16().chain(Some(0)).collect()
    }

    /// A session-local mutex: another login session may run its own GUI.
    pub(crate) struct Lock {
        mutex: Handle,
        pipe: Arc<Vec<u16>>,
        stop: Arc<AtomicBool>,
        listener: Option<JoinHandle<()>>,
    }

    impl Lock {
        pub(crate) fn none() -> Self {
            Self {
                mutex: ptr::null_mut(),
                pipe: Arc::default(),
                stop: Arc::new(AtomicBool::new(false)),
                listener: None,
            }
        }
    }

    impl Drop for Lock {
        fn drop(&mut self) {
            self.stop.store(true, Ordering::SeqCst);
            if let Some(listener) = self.listener.take() {
                // One connection of our own unblocks the listener, which then
                // closes its pipe instance before the mutex is released.
                let _ = open_pipe(&self.pipe, PIPE_RETRY + PIPE_RETRY);
                let _ = listener.join();
            }
            if !self.mutex.is_null() {
                // SAFETY: the handle came from CreateMutexW and is closed once.
                unsafe {
                    CloseHandle(self.mutex);
                }
            }
        }
    }

    /// The pipe is scoped to the login session like the mutex.
    fn pipe_name(name: &str) -> Vec<u16> {
        let mut session = 0u32;
        // SAFETY: writes through a valid out pointer; a failure keeps session 0.
        unsafe {
            ProcessIdToSessionId(GetCurrentProcessId(), &mut session);
        }
        wide(&format!(r"\\.\pipe\{name}_Activate_s{session}"))
    }

    pub(super) fn bind(
        name: &str,
        _directory: &Path,
        signal: Arc<ActivationSignal>,
    ) -> Result<Lock, BindError> {
        let mutex_name = wide(&format!(r"Local\{name}_SingleInstance"));
        // SAFETY: no attributes and a valid NUL-terminated name.
        let mutex = unsafe { CreateMutexW(ptr::null(), 0, mutex_name.as_ptr()) };
        if mutex.is_null() {
            return Err(BindError::Unavailable(
                io::Error::last_os_error().to_string(),
            ));
        }
        if io::Error::last_os_error().raw_os_error() == Some(ERROR_ALREADY_EXISTS) {
            // SAFETY: the handle is valid and not used afterwards.
            unsafe {
                CloseHandle(mutex);
            }
            return Err(BindError::Taken);
        }
        let pipe = Arc::new(pipe_name(name));
        let stop = Arc::new(AtomicBool::new(false));
        let listener = thread::spawn({
            let pipe = Arc::clone(&pipe);
            let stop = Arc::clone(&stop);
            move || listen(pipe, stop, signal)
        });
        Ok(Lock {
            mutex,
            pipe,
            stop,
            listener: Some(listener),
        })
    }

    /// Serves one request per connection. A new pipe instance is created for
    /// every request, so a stopping instance leaves no instance behind.
    fn listen(pipe: Arc<Vec<u16>>, stop: Arc<AtomicBool>, signal: Arc<ActivationSignal>) {
        loop {
            if stop.load(Ordering::SeqCst) {
                return;
            }
            // SAFETY: byte-mode pipe with default security and a valid name.
            let server = unsafe {
                CreateNamedPipeW(
                    pipe.as_ptr(),
                    PIPE_ACCESS_DUPLEX,
                    PIPE_TYPE_BYTE | PIPE_READMODE_BYTE | PIPE_WAIT,
                    1,
                    64,
                    64,
                    0,
                    ptr::null(),
                )
            };
            if server == INVALID_HANDLE_VALUE {
                tracing::debug!(
                    target: "flow8_gui",
                    error = %io::Error::last_os_error(),
                    "activation pipe not created yet"
                );
                thread::sleep(PIPE_RETRY);
                continue;
            }
            // SAFETY: blocking wait on a synchronous pipe handle.
            let connected = unsafe { ConnectNamedPipe(server, ptr::null_mut()) } != 0
                || io::Error::last_os_error().raw_os_error() == Some(ERROR_PIPE_CONNECTED);
            if connected {
                // SAFETY: the client end is gone after it wrote its request.
                unsafe {
                    DisconnectNamedPipe(server);
                }
                let stopping = stop.load(Ordering::SeqCst);
                // SAFETY: closing the handle created above.
                unsafe {
                    CloseHandle(server);
                }
                if stopping {
                    return;
                }
                signal.fire();
            } else {
                // SAFETY: closing the handle created above.
                unsafe {
                    CloseHandle(server);
                }
            }
        }
    }

    /// Asks the first instance to show its window, handing it the right to
    /// take the foreground so Windows does not only flash the taskbar button.
    pub(super) fn activate(name: &str, _directory: &Path) -> bool {
        open_pipe(&pipe_name(name), ACTIVATE_TIMEOUT).is_some_and(|pipe| {
            let mut process_id = 0u32;
            // SAFETY: the client handle is valid and the out pointer is writable.
            if unsafe { GetNamedPipeServerProcessId(pipe, &mut process_id) } != 0 && process_id != 0
            {
                // SAFETY: any process id is accepted; a failure is harmless.
                unsafe {
                    AllowSetForegroundWindow(process_id);
                }
            }
            let request = [1u8];
            let mut written = 0u32;
            // SAFETY: synchronous write of one byte from a valid buffer.
            unsafe {
                WriteFile(
                    pipe,
                    request.as_ptr(),
                    request.len() as u32,
                    &mut written,
                    ptr::null_mut(),
                );
                CloseHandle(pipe);
            }
            true
        })
    }

    /// Opens the first instance's pipe end, retrying while it is busy or
    /// still being created.
    fn open_pipe(pipe: &[u16], timeout: Duration) -> Option<Handle> {
        let deadline = Instant::now() + timeout;
        loop {
            // SAFETY: opening an existing pipe for writing with no flags.
            let client = unsafe {
                CreateFileW(
                    pipe.as_ptr(),
                    GENERIC_WRITE,
                    0,
                    ptr::null(),
                    OPEN_EXISTING,
                    0,
                    ptr::null_mut(),
                )
            };
            if client != INVALID_HANDLE_VALUE {
                return Some(client);
            }
            if Instant::now() >= deadline {
                return None;
            }
            thread::sleep(Duration::from_millis(50));
        }
    }
}

#[cfg(target_os = "linux")]
mod platform {
    use super::{ACTIVATE_TIMEOUT, ActivationSignal, BindError};
    use std::fs;
    use std::io::{self, Read, Write};
    use std::os::unix::net::{UnixListener, UnixStream};
    use std::path::{Path, PathBuf};
    use std::sync::Arc;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::thread::{self, JoinHandle};
    use std::time::{Duration, Instant};

    /// How long the listener waits for the request byte of a connection.
    const REQUEST_READ_TIMEOUT: Duration = Duration::from_millis(250);

    #[link(name = "c")]
    unsafe extern "C" {
        fn getuid() -> u32;
    }

    /// The per-user runtime directory, or `/tmp` scoped by uid without one.
    pub(crate) fn runtime_directory() -> PathBuf {
        if let Some(directory) = std::env::var_os("XDG_RUNTIME_DIR")
            && !directory.is_empty()
        {
            return PathBuf::from(directory).join("flow8-pc-controller");
        }
        // SAFETY: getuid has no preconditions.
        let uid = unsafe { getuid() };
        std::env::temp_dir().join(format!("flow8-pc-controller-{uid}"))
    }

    fn socket_path(directory: &Path, name: &str) -> PathBuf {
        directory.join(format!("{name}.sock"))
    }

    /// The bound socket, owned for the process life and removed on a normal
    /// exit. A crash leaves the file behind; the next start removes it.
    pub(crate) struct Lock {
        path: Option<PathBuf>,
        stop: Arc<AtomicBool>,
        thread: Option<JoinHandle<()>>,
    }

    impl Lock {
        pub(crate) fn none() -> Self {
            Self {
                path: None,
                stop: Arc::new(AtomicBool::new(false)),
                thread: None,
            }
        }
    }

    impl Drop for Lock {
        fn drop(&mut self) {
            self.stop.store(true, Ordering::SeqCst);
            if let Some(thread) = self.thread.take() {
                // One connection of our own ends the accept loop before the
                // socket file goes away.
                if let Some(path) = &self.path {
                    let _ = UnixStream::connect(path);
                }
                let _ = thread.join();
            }
            if let Some(path) = &self.path {
                let _ = fs::remove_file(path);
            }
        }
    }

    pub(super) fn bind(
        name: &str,
        directory: &Path,
        signal: Arc<ActivationSignal>,
    ) -> Result<Lock, BindError> {
        let path = socket_path(directory, name);
        if let Err(error) = fs::create_dir_all(directory)
            && error.kind() != io::ErrorKind::AlreadyExists
        {
            return Err(BindError::Unavailable(error.to_string()));
        }
        let listener = match UnixListener::bind(&path) {
            Ok(listener) => listener,
            Err(error) if error.kind() == io::ErrorKind::AddrInUse => {
                // A live instance answers; the socket of a crashed one refuses.
                // The probe sends no request; `activate` does that afterwards.
                match UnixStream::connect(&path) {
                    Ok(_) => return Err(BindError::Taken),
                    Err(refused) if refused.kind() == io::ErrorKind::ConnectionRefused => {
                        let _ = fs::remove_file(&path);
                        UnixListener::bind(&path)
                            .map_err(|error| BindError::Unavailable(error.to_string()))?
                    }
                    Err(other) => return Err(BindError::Unavailable(other.to_string())),
                }
            }
            Err(error) => return Err(BindError::Unavailable(error.to_string())),
        };
        let listener = Arc::new(listener);
        let stop = Arc::new(AtomicBool::new(false));
        let thread = thread::spawn({
            let listener = Arc::clone(&listener);
            let stop = Arc::clone(&stop);
            move || listen(listener, stop, signal)
        });
        Ok(Lock {
            path: Some(path),
            stop,
            thread: Some(thread),
        })
    }

    /// One request per connection until `stop` is set. A request is one
    /// byte; a connection without one, such as a probe, changes nothing.
    fn listen(listener: Arc<UnixListener>, stop: Arc<AtomicBool>, signal: Arc<ActivationSignal>) {
        loop {
            if stop.load(Ordering::SeqCst) {
                return;
            }
            match listener.accept() {
                Ok((mut stream, _)) => {
                    let _ = stream.set_read_timeout(Some(REQUEST_READ_TIMEOUT));
                    let mut request = [0u8];
                    if !matches!(stream.read(&mut request), Ok(1)) {
                        continue;
                    }
                }
                Err(error) => {
                    tracing::debug!(target: "flow8_gui", %error, "activation accept failed");
                    thread::sleep(Duration::from_millis(100));
                    continue;
                }
            }
            if stop.load(Ordering::SeqCst) {
                return;
            }
            signal.fire();
        }
    }

    /// Asks the first instance to show its window with a one-byte request.
    pub(super) fn activate(name: &str, directory: &Path) -> bool {
        let path = socket_path(directory, name);
        let deadline = Instant::now() + ACTIVATE_TIMEOUT;
        loop {
            match UnixStream::connect(&path) {
                Ok(mut stream) => {
                    let _ = stream.write_all(&[1]);
                    return true;
                }
                Err(error)
                    if matches!(
                        error.kind(),
                        io::ErrorKind::NotFound | io::ErrorKind::ConnectionRefused
                    ) && Instant::now() < deadline =>
                {
                    thread::sleep(Duration::from_millis(50));
                }
                Err(_) => return false,
            }
        }
    }
}

#[cfg(not(any(target_os = "windows", target_os = "linux")))]
mod platform {
    use super::{ActivationSignal, BindError};
    use std::path::Path;
    use std::sync::Arc;

    /// Other platforms run without the check rather than fail to start.
    pub(crate) struct Lock;

    impl Lock {
        pub(crate) fn none() -> Self {
            Self
        }
    }

    pub(super) fn bind(
        _name: &str,
        _directory: &Path,
        _signal: Arc<ActivationSignal>,
    ) -> Result<Lock, BindError> {
        Err(BindError::Unavailable("unsupported platform".into()))
    }

    pub(super) fn activate(_name: &str, _directory: &Path) -> bool {
        false
    }
}

#[cfg(test)]
mod tests {
    use super::{SingleInstance, acquire, allow_multiple};
    use std::path::PathBuf;
    use std::time::{Duration, Instant};

    fn directory(test: &str) -> PathBuf {
        std::env::temp_dir().join(format!(
            "flow8-single-instance-{}-{test}",
            std::process::id()
        ))
    }

    fn key(test: &str) -> String {
        format!("FLOW8Test-{}-{test}", std::process::id())
    }

    /// The listener runs on its own thread, so the signal arrives a little
    /// after the second launch returned.
    fn arrives(signal: &super::ActivationSignal) -> bool {
        let deadline = Instant::now() + Duration::from_secs(5);
        while Instant::now() < deadline {
            if signal.take() {
                return true;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        false
    }

    #[test]
    fn second_launch_signals_the_first_and_release_lets_a_new_one_start() {
        let key = key("primary");
        let directory = directory("primary");
        let first = acquire(&key, &directory, false);
        assert!(
            matches!(first, SingleInstance::Primary { .. }),
            "the first launch must own the lock"
        );
        let SingleInstance::Primary { guard, signal } = first else {
            return;
        };
        assert!(
            matches!(
                acquire(&key, &directory, false),
                SingleInstance::AlreadyRunning
            ),
            "a second launch must yield to the running instance"
        );
        assert!(
            arrives(&signal),
            "the first instance must be asked to show its window"
        );

        drop(guard);
        assert!(
            matches!(
                acquire(&key, &directory, false),
                SingleInstance::Primary { .. }
            ),
            "a released lock can be taken again"
        );
    }

    #[test]
    fn allow_multiple_bypasses_the_check_without_signalling() {
        let key = key("bypass");
        let directory = directory("bypass");
        let first = acquire(&key, &directory, false);
        assert!(
            matches!(first, SingleInstance::Primary { .. }),
            "the first launch must own the lock"
        );
        let SingleInstance::Primary { guard, signal } = first else {
            return;
        };
        assert!(
            matches!(
                acquire(&key, &directory, true),
                SingleInstance::Primary { .. }
            ),
            "the escape hatch starts a second instance"
        );
        std::thread::sleep(Duration::from_millis(150));
        assert!(
            !signal.take(),
            "a bypassed launch must not wake the first instance"
        );
        assert!(
            matches!(
                acquire(&key, &directory, false),
                SingleInstance::AlreadyRunning
            ),
            "the first instance still owns the lock"
        );
        drop(guard);
    }

    #[test]
    fn escape_hatches_come_from_the_command_line_or_the_environment() {
        assert!(!allow_multiple(["app".into()], Some("0".into())));
        assert!(!allow_multiple(["app".into(), "--other".into()], None));
        assert!(allow_multiple(
            ["app".into(), "--allow-multiple".into()],
            None
        ));
        assert!(allow_multiple(["app".into()], Some("1".into())));
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn socket_left_by_a_crashed_instance_is_replaced() {
        use std::os::unix::net::{UnixListener, UnixStream};

        let key = key("stale");
        let directory = directory("stale");
        let path = directory.join(format!("{key}.sock"));
        assert!(std::fs::create_dir_all(&directory).is_ok());
        // Dropping a listener leaves its socket file behind, as a crash does.
        let stale = UnixListener::bind(&path);
        assert!(stale.is_ok(), "the stale socket must exist first");
        drop(stale);
        assert!(path.exists());

        let second = acquire(&key, &directory, false);
        assert!(
            matches!(second, SingleInstance::Primary { .. }),
            "a stale socket is not a running instance"
        );
        let SingleInstance::Primary { guard, signal } = second else {
            return;
        };
        assert!(
            UnixStream::connect(&path).is_ok(),
            "the new instance listens on the socket"
        );
        drop(guard);
        assert!(!path.exists(), "a normal exit removes the socket file");
        drop(signal);
    }
}

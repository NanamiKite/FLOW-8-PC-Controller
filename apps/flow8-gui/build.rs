use std::{env, fs, io, path::PathBuf, process::Command};

fn main() -> io::Result<()> {
    println!("cargo:rerun-if-changed=assets/flow8.ico");
    println!("cargo:rerun-if-env-changed=WINDRES");
    println!("cargo:rerun-if-env-changed=AR");
    println!("cargo:rerun-if-env-changed=WINDRES_PREPROCESSOR");

    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return Ok(());
    }

    if env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("gnu") {
        compile_gnu_resource()?;
    } else {
        winresource::WindowsResource::new()
            .set_icon("assets/flow8.ico")
            .compile()?;
    }
    Ok(())
}

fn compile_gnu_resource() -> io::Result<()> {
    // winresource passes the manifest directory as -I<path> to windres. Its
    // preprocessor splits paths containing spaces, including the shared-folder
    // path used by this project. Keep every compiler input relative to OUT_DIR.
    let out_dir = PathBuf::from(env::var_os("OUT_DIR").expect("Cargo sets OUT_DIR"));
    fs::copy("assets/flow8.ico", out_dir.join("flow8.ico"))?;
    fs::write(out_dir.join("flow8.rc"), resource_script())?;

    let target = env::var("TARGET").expect("Cargo sets TARGET");
    let cross_prefix = if env::var("HOST").expect("Cargo sets HOST") != target {
        match target.as_str() {
            "x86_64-pc-windows-gnu" => "x86_64-w64-mingw32-",
            "i686-pc-windows-gnu" => "i686-w64-mingw32-",
            _ => "",
        }
    } else {
        ""
    };
    let windres = env::var_os("WINDRES").unwrap_or_else(|| format!("{cross_prefix}windres").into());
    let ar = env::var_os("AR").unwrap_or_else(|| format!("{cross_prefix}ar").into());

    let mut resource = Command::new(windres);
    resource
        .current_dir(&out_dir)
        .args(["--input-format=rc", "--output-format=coff"]);
    // Useful for Linux cross-checks with standalone binutils: the icon .rc
    // needs preprocessing, but does not require a target C/C++ compiler.
    if let Some(preprocessor) = env::var_os("WINDRES_PREPROCESSOR") {
        resource.arg("--preprocessor").arg(preprocessor);
    }
    match env::var("CARGO_CFG_TARGET_ARCH").as_deref() {
        Ok("x86_64") => {
            resource.arg("--target=pe-x86-64");
        }
        Ok("x86") => {
            resource.arg("--target=pe-i386");
        }
        _ => {}
    }
    run(resource.args(["flow8.rc", "flow8.o"]), "windres")?;

    run(
        Command::new(ar)
            .current_dir(&out_dir)
            .args(["rcs", "libflow8_icon.a", "flow8.o"]),
        "ar",
    )?;

    println!("cargo:rustc-link-search=native={}", out_dir.display());
    println!("cargo:rustc-link-lib=static:+whole-archive=flow8_icon");
    Ok(())
}

/// The icon plus a VERSIONINFO block, so the executable's property page shows
/// the Cargo version. The MSVC path gets this from winresource. The block is
/// written as `1 VERSIONINFO`: windres would otherwise file it under the name
/// "VS_VERSION_INFO", which the Windows version API ignores.
fn resource_script() -> String {
    let version = env::var("CARGO_PKG_VERSION").unwrap_or_default();
    let numbers: Vec<u32> = version
        .split(['-', '+'])
        .next()
        .unwrap_or_default()
        .split('.')
        .map(|part| part.parse().unwrap_or(0))
        .collect();
    let part = |index: usize| numbers.get(index).copied().unwrap_or(0);
    let flags = if env::var("DEBUG").as_deref() == Ok("true") {
        "0x1L"
    } else {
        "0x0L"
    };
    format!(
        "1 ICON \"flow8.ico\"\n\
         1 VERSIONINFO\n\
         FILEVERSION {0},{1},{2},{3}\n\
         PRODUCTVERSION {0},{1},{2},{3}\n\
         FILEFLAGSMASK 0x3fL\n\
         FILEFLAGS {flags}\n\
         FILEOS 0x40004L\n\
         FILETYPE 0x1L\n\
         FILESUBTYPE 0x0L\n\
         BEGIN\n\
             BLOCK \"StringFileInfo\"\n\
             BEGIN\n\
                 BLOCK \"040904b0\"\n\
                 BEGIN\n\
                     VALUE \"FileDescription\", \"FLOW 8 PC Controller\"\n\
                     VALUE \"FileVersion\", \"{version}\"\n\
                     VALUE \"OriginalFilename\", \"flow8-gui.exe\"\n\
                     VALUE \"ProductName\", \"FLOW 8 PC Controller\"\n\
                     VALUE \"ProductVersion\", \"{version}\"\n\
                 END\n\
             END\n\
             BLOCK \"VarFileInfo\"\n\
             BEGIN\n\
                 VALUE \"Translation\", 0x409, 1200\n\
             END\n\
         END\n",
        part(0),
        part(1),
        part(2),
        part(3)
    )
}

fn run(command: &mut Command, tool: &str) -> io::Result<()> {
    let status = command.status().map_err(|error| {
        io::Error::new(
            error.kind(),
            format!(
                "cannot run {tool} ({command:?}): {error}; install the Windows resource toolchain or set WINDRES/AR to the appropriate tools"
            ),
        )
    })?;
    if status.success() {
        Ok(())
    } else {
        Err(io::Error::other(format!("{tool} exited with {status}")))
    }
}

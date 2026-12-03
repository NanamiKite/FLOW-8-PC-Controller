#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod app;
mod fonts;
mod i18n;
mod logging;
mod metrics;
mod single_instance;
mod theme;
mod widgets;

use app::Flow8App;
use eframe::egui;
use logging::init_tracing;
use single_instance::SingleInstance;

fn main() -> eframe::Result {
    let (logging_error, _log_maintenance) = init_tracing();
    let allow_multiple = single_instance::allow_multiple(
        std::env::args_os(),
        std::env::var_os("FLOW8_ALLOW_MULTIPLE"),
    );
    let SingleInstance::Primary {
        guard: _instance,
        signal,
    } = single_instance::acquire(
        "FLOW8PCController",
        &single_instance::runtime_directory(),
        allow_multiple,
    )
    else {
        // Another instance owns the session and has been asked to show its
        // window; this one leaves without a message.
        return Ok(());
    };
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("FLOW 8 PC Controller")
            .with_icon(
                eframe::icon_data::from_png_bytes(include_bytes!("../assets/flow8.png"))
                    .expect("bundled FLOW 8 window icon must be a valid PNG"),
            )
            .with_inner_size([1440.0, 920.0])
            .with_min_inner_size([1040.0, 700.0]),
        renderer: eframe::Renderer::Glow,
        centered: true,
        ..Default::default()
    };
    // The guard lives until the window closes; dropping it releases the lock.
    eframe::run_native(
        "FLOW 8 PC Controller",
        options,
        Box::new(move |context| {
            Ok(Box::new(Flow8App::new(
                context,
                logging_error.as_deref(),
                signal,
            )))
        }),
    )
}

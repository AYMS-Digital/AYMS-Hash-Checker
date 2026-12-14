// Hide the console window that Windows would otherwise open next to the GUI.
#![cfg_attr(windows, windows_subsystem = "windows")]

#[cfg(windows)]
mod app;
#[cfg(windows)]
mod context_menu;
#[cfg(windows)]
mod job;

/// Name used for the window title and the settings folder in AppData.
#[cfg(windows)]
const APP_NAME: &str = "AYMS Hash Checker";

#[cfg(windows)]
fn main() -> eframe::Result {
    use std::path::PathBuf;
    use std::sync::Arc;

    // A file passed on the command line, by "Open with", by dropping it on
    // the .exe or by the Explorer context menu is hashed right away.
    let startup_file = std::env::args_os()
        .nth(1)
        .map(PathBuf::from)
        .filter(|path| path.is_file());

    let mut viewport = eframe::egui::ViewportBuilder::default()
        .with_title(APP_NAME)
        .with_inner_size([820.0, 680.0])
        .with_min_inner_size([600.0, 480.0])
        .with_drag_and_drop(true);
    if let Ok(icon) = eframe::icon_data::from_png_bytes(include_bytes!("../assets/icon-256.png")) {
        viewport = viewport.with_icon(Arc::new(icon));
    }

    let native_options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };

    eframe::run_native(
        APP_NAME,
        native_options,
        Box::new(move |creation_context| {
            Ok(Box::new(app::HashCheckerApp::new(
                creation_context,
                startup_file,
            )))
        }),
    )
}

#[cfg(not(windows))]
fn main() {
    eprintln!("AYMS Hash Checker is a Windows application.");
    std::process::exit(1);
}

// Hide the console window that Windows would otherwise open next to the GUI.
#![cfg_attr(windows, windows_subsystem = "windows")]

#[cfg(windows)]
mod app;

#[cfg(windows)]
fn main() -> eframe::Result {
    let native_options = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default()
            .with_title("AYMS Hash Checker")
            .with_inner_size([780.0, 600.0])
            .with_min_inner_size([560.0, 440.0])
            .with_drag_and_drop(true),
        ..Default::default()
    };

    eframe::run_native(
        "AYMS Hash Checker",
        native_options,
        Box::new(|creation_context| Ok(Box::new(app::HashCheckerApp::new(creation_context)))),
    )
}

#[cfg(not(windows))]
fn main() {
    eprintln!("AYMS Hash Checker is a Windows application.");
    std::process::exit(1);
}

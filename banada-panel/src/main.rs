//! Banada Panel: a small Windows app for anyone who runs a Minecraft
//! server on their own PC. It is the Server panel from the Banada admin tool
//! (`mccp-panel`) in a window of its own, with its own settings, log and
//! updates, and nothing of Banada's site, keys or accounts.

// In release builds, don't open a console window behind the app.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod config;
mod log;
mod updates;

/// The app's name, as people see it.
pub const APP_NAME: &str = "Banada Panel";

fn main() -> eframe::Result {
    // `--version`: say which build this is and quit.
    if std::env::args().nth(1).as_deref() == Some("--version") {
        println!("banada-panel {}", env!("CARGO_PKG_VERSION"));
        return Ok(());
    }
    let options = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default()
            .with_title(APP_NAME)
            .with_inner_size([1100.0, 780.0])
            .with_min_inner_size([820.0, 560.0])
            // No Windows title bar: the app draws its own.
            .with_decorations(false)
            .with_icon(app::window_icon()),
        ..Default::default()
    };
    eframe::run_native(APP_NAME, options, Box::new(|cc| Ok(Box::new(app::App::new(cc)))))
}

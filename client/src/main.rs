// In release builds, don't open a console window behind the app.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod features;
mod services;
mod shell;

fn main() -> eframe::Result {
    let dirs = services::dirs::init();
    if let Some(dirs) = dirs {
        services::log::init(&dirs.logs());
    }
    services::log::info(format!(
        "banada {} starting ({})",
        env!("CARGO_PKG_VERSION"),
        match dirs.map(|d| d.mode()) {
            Some(banada_core::appdirs::Mode::Portable) => "portable",
            Some(banada_core::appdirs::Mode::Installed) => "installed",
            Some(banada_core::appdirs::Mode::Loose) => "not installed",
            None => "no data folder",
        }
    ));
    let options = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default()
            .with_inner_size([1280.0, 800.0])
            .with_min_inner_size([960.0, 600.0])
            // No Windows title bar: the app draws its own (`banada_ui::window`).
            .with_decorations(false)
            .with_icon(banada_ui::window_icon()),
        ..Default::default()
    };
    // Downloads from an earlier update are no longer needed. Done before any
    // task can start, so it can't race a new download.
    if let Some(dirs) = dirs {
        let _ = std::fs::remove_dir_all(dirs.updates());
    }
    let result = eframe::run_native(
        concat!("banada v", env!("CARGO_PKG_VERSION")),
        options,
        Box::new(|cc| Ok(Box::new(shell::App::new(cc)))),
    );
    match &result {
        Ok(()) => services::log::info("banada closed"),
        Err(e) => services::log::error(format!("window error: {e}")),
    }
    result
}

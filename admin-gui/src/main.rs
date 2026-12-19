//! Visual editor for the mod server. Build packs by dropping files into
//! folders that mirror the game install, then publish them.

// In release builds, don't open a console window behind the app.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod builder;
mod config;
mod downloads_page;
mod log;
mod minecraft_page;
mod mods_page;
mod server_page;
mod theme;
mod worker;

fn main() -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default()
            .with_inner_size([1280.0, 800.0])
            .with_min_inner_size([960.0, 600.0])
            .with_drag_and_drop(true),
        ..Default::default()
    };
    eframe::run_native(
        concat!("banada admin v", env!("CARGO_PKG_VERSION")),
        options,
        Box::new(|cc| Ok(Box::new(app::App::new(cc)))),
    )
}

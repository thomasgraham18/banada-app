//! Visual editor for the mod server. Build packs by dropping files into
//! folders that mirror the game install, then publish them.

// In release builds, don't open a console window behind the app.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod builder;
mod config;
mod downloads_page;
mod health_page;
mod log;
mod mcserver_page;
mod minecraft_page;
mod mods_page;
mod self_update;
mod server_page;
mod theme;
mod usage_page;
mod worker;

fn main() -> eframe::Result {
    // `--version`: say which build this is and quit (the update notice asks
    // a newer build this before offering to restart into it).
    if std::env::args().nth(1).as_deref() == Some("--version") {
        println!("banada-admin-gui {}", env!("CARGO_PKG_VERSION"));
        return Ok(());
    }
    let options = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default()
            .with_inner_size([1280.0, 800.0])
            .with_min_inner_size([960.0, 600.0])
            // No Windows title bar: the tool draws its own, like the app.
            .with_decorations(false)
            .with_drag_and_drop(true)
            .with_icon(banada_ui::window_icon()),
        ..Default::default()
    };
    eframe::run_native(
        concat!("banada admin v", env!("CARGO_PKG_VERSION")),
        options,
        Box::new(|cc| Ok(Box::new(app::App::new(cc)))),
    )
}

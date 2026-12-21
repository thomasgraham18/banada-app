// In release builds, don't open a console window behind the app.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod features;
mod games;
mod services;
mod shell;
#[cfg(any(feature = "ui-testing", test))]
#[cfg_attr(not(feature = "ui-testing"), allow(dead_code))] // only its tests run then
mod ui_testing;

#[cfg(all(feature = "ui-testing", not(debug_assertions)))]
compile_error!("ui-testing is for debug builds only: it lets other programs drive the app");

fn main() -> eframe::Result {
    // Before anything is read or written.
    #[cfg(feature = "ui-testing")]
    if let Err(why) = ui_testing::check() {
        eprintln!("Banada UI-testing build won't start: {why}");
        std::process::exit(2);
    }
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
    // Only one Banada: a second start shows the first one's window.
    let Some(instance) = services::background::claim_instance() else {
        services::log::info("banada is already running; showed its window");
        return Ok(());
    };
    services::background::set_app_id();
    let options = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default()
            .with_inner_size([1280.0, 800.0])
            .with_min_inner_size([960.0, 660.0])
            // No Windows title bar: the app draws its own (`banada_ui::window`).
            .with_title("Banada")
            .with_decorations(false)
            .with_icon(banada_ui::window_icon())
            // Started at sign-in: stay in the tray until the player opens it.
            .with_visible(!services::background::started_in_tray()),
        ..Default::default()
    };
    // Downloads from an earlier update are no longer needed. Done before any
    // task can start, so it can't race a new download.
    if let Some(dirs) = dirs {
        let _ = std::fs::remove_dir_all(dirs.updates());
    }
    let result = eframe::run_native(
        "Banada",
        options,
        Box::new(|cc| {
            let show = services::background::ShowRequest::default();
            instance.watch(show.clone(), cc.egui_ctx.clone());
            Ok(Box::new(shell::App::new(cc, show)))
        }),
    );
    match &result {
        Ok(()) => services::log::info("banada closed"),
        Err(e) => services::log::error(format!("window error: {e}")),
    }
    result
}

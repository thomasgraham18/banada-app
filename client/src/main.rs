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

/// The graphics drivers look for these two in a program (`build.rs` makes them
/// seen): on a PC with two graphics cards, run on the fast one.
#[cfg(all(windows, target_env = "msvc"))]
#[allow(non_upper_case_globals)]
mod fast_card {
    #[no_mangle]
    #[used]
    pub static NvOptimusEnablement: u32 = 1;
    #[no_mangle]
    #[used]
    pub static AmdPowerXpressRequestHighPerformance: u32 = 1;
}

fn main() -> eframe::Result {
    let started = std::time::Instant::now();
    // Before anything is read or written.
    if let Err(why) = services::pretend::start() {
        eprintln!("Banada won't open a pretend friend: {why}");
        std::process::exit(2);
    }
    #[cfg(feature = "ui-testing")]
    if let Err(why) = ui_testing::check() {
        eprintln!("Banada UI-testing build won't start: {why}");
        std::process::exit(2);
    }
    // A playtest may have a data folder of its own: before any is used.
    let playtest = services::playtest::start();
    if let Some(start) = &playtest {
        services::dirs::use_folders(start.dirs.clone());
    }
    let playtest = playtest.is_some();
    // A guest's Banada has no tray to wait in: a start at sign-in does nothing.
    if playtest && services::background::started_in_tray() {
        return Ok(());
    }
    let dirs = services::dirs::init();
    if let Some(dirs) = dirs {
        services::log::init(&dirs.logs());
        services::telemetry::init(&dirs.logs());
    }
    banada_core::trace::set_sink(|line| services::log::info(line));
    // A crash goes into the log, so it is sent the next time Banada runs.
    let usual = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |panic| {
        // What it says may quote what it was working on: only where it
        // happened and Banada's own fixed words are sent.
        services::log::error_local(format!("crash: {panic}"));
        let at = panic.location().map(ToString::to_string).unwrap_or_default();
        let words = panic.payload().downcast_ref::<&'static str>().copied().unwrap_or("");
        services::log::info(format!("crash at {at} {words}"));
        usual(panic);
    }));
    services::log::info(format!(
        "banada {} starting on {} ({})",
        env!("CARGO_PKG_VERSION"),
        services::diagnostics::windows_version(),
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
    services::telemetry::start();
    let options = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default()
            .with_inner_size([1280.0, 800.0])
            .with_min_inner_size([960.0, 660.0])
            // No Windows title bar: the app draws its own (`banada_ui::window`).
            .with_title(if services::pretend::on() { "Banada: pretend friend" } else { "Banada" })
            .with_decorations(false)
            .with_icon(banada_ui::window_icon())
            // Started at sign-in: stay in the tray until the player opens it.
            .with_visible(playtest || !services::background::started_in_tray())
            // eframe shows every window at its first frame. Then at least
            // without taking the keyboard; `App::ui` hides it again at once.
            .with_active(playtest || !services::background::started_in_tray()),
        ..Default::default()
    };
    // Downloads from an earlier update are no longer needed. Done before any
    // task can start, so it can't race a new download.
    if let Some(dirs) = dirs {
        let _ = std::fs::remove_dir_all(dirs.updates());
    }
    services::quit::enable();
    // Mr. Walrus's pictures take a moment to unpack: before he is first seen.
    banada_ui::real::warm();
    let result = eframe::run_native(
        "Banada",
        options,
        Box::new(|cc| {
            let show = services::background::ShowRequest::default();
            instance.watch(show.clone(), cc.egui_ctx.clone());
            let app: Box<dyn eframe::App> = if playtest {
                Box::new(shell::playtest::PlaytestApp::new(cc, show))
            } else {
                Box::new(shell::App::new(cc, show))
            };
            services::log::info(format!("ready after {}", banada_core::trace::secs(started.elapsed())));
            Ok(app)
        }),
    );
    match &result {
        Ok(()) => services::log::info("banada closed"),
        Err(e) => services::log::error(format!("window error: {e}")),
    }
    // The app is dropped, so every save is written. Nothing else is worth
    // waiting for, and Windows' own clean-up can hang (`services::quit`).
    services::quit::end(u32::from(result.is_err()))
}

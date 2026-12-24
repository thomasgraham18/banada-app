//! Visual editor for the mod server. Build packs by dropping files into
//! folders that mirror the game install, then publish them.

// In release builds, don't open a console window behind the app.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod bot_page;
mod buddies_page;
mod buddy_editor;
mod community_card;
mod builder;
mod config;
mod accounts_card;
mod discord_card;
mod signin_card;
mod downloads_page;
mod health_page;
mod help;
mod files_card;
mod games_card;
mod logs_card;
mod inbox_page;
mod layout;
mod log;
mod mcserver_page;
mod minecraft_page;
mod prism_page;
mod release_card;
mod release_run;
mod mods_page;
mod music_card;
mod stall_card;
mod owner_card;
mod pictures_view;
mod pretend_buddy;
mod pretend_friend;
mod self_update;
mod server_page;
mod theme;
mod today_page;
mod setup_page;
mod testing_page;
mod testing_run;
#[cfg(any(feature = "ui-testing", test))]
#[cfg_attr(not(feature = "ui-testing"), allow(dead_code))] // only its tests run then
mod ui_testing;
mod usage_page;
mod village_card;
mod worker;

#[cfg(all(feature = "ui-testing", not(debug_assertions)))]
compile_error!("ui-testing is for debug builds only: it lets other programs drive the tool");

/// The Banada Admin icon (256 x 256 RGBA) for the window and taskbar.
fn window_icon() -> eframe::egui::IconData {
    eframe::egui::IconData {
        rgba: include_bytes!("../../assets/icon/banada-admin-256.rgba").to_vec(),
        width: 256,
        height: 256,
    }
}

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
    // `--version`: say which build this is and quit (the update notice asks
    // a newer build this before offering to restart into it).
    if std::env::args().nth(1).as_deref() == Some("--version") {
        println!("banada-admin-gui {}", env!("CARGO_PKG_VERSION"));
        return Ok(());
    }
    // Before anything is read or written.
    #[cfg(feature = "ui-testing")]
    if let Err(why) = ui_testing::check() {
        eprintln!("Banada Admin UI-testing build won't start: {why}");
        std::process::exit(2);
    }
    let options = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default()
            .with_inner_size([1280.0, 800.0])
            .with_min_inner_size([960.0, 600.0])
            // No Windows title bar: the tool draws its own, like the app.
            .with_title("Banada Admin")
            .with_decorations(false)
            .with_drag_and_drop(true)
            .with_icon(window_icon()),
        ..Default::default()
    };
    eframe::run_native(
        "Banada Admin",
        options,
        Box::new(|cc| Ok(Box::new(app::App::new(cc)))),
    )
}

//! A test build (side branch only, never released): a window with Polar Pulse
//! and nothing else. The igloo and the settings are in memory, so nothing is
//! saved, no score reaches the board and the site is never asked. Music comes
//! from `pulse-music` beside the exe.

use super::*;

struct Test {
    pulse: pulse::Pulse,
    igloo: Igloo,
    settings: SettingsStore,
    notes: Notifications,
    village: crate::services::village::Village,
}

impl eframe::App for Test {
    fn ui(&mut self, ui: &mut egui::Ui, _: &mut eframe::Frame) {
        egui::CentralPanel::default().show(ui, |ui| {
            let mut desk = Desk { igloo: &mut self.igloo, settings: &mut self.settings, notes: &mut self.notes, moves: true, village: &mut self.village };
            self.pulse.show(ui, &mut desk, &[], &[]);
        });
    }
}

pub fn run() -> eframe::Result {
    let beside = std::env::current_exe().ok().and_then(|exe| exe.parent().map(std::path::Path::to_path_buf));
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1280.0, 800.0])
            .with_min_inner_size([960.0, 660.0])
            .with_title("Polar Pulse test")
            .with_icon(banada_ui::window_icon()),
        ..Default::default()
    };
    eframe::run_native(
        "Polar Pulse test",
        options,
        Box::new(move |cc| {
            let (mut settings, _) = SettingsStore::open(None);
            settings.update(|s| s.install_id = "0".repeat(32));
            kit::set_theme(settings.get().theme);
            kit::setup(&cc.egui_ctx);
            let mut pulse = pulse::Pulse::with_data(beside.as_deref());
            pulse.choose(3);
            Ok(Box::new(Test { pulse, igloo: Igloo::open(None, "test"), settings, notes: Default::default(), village: Default::default() }))
        }),
    )
}

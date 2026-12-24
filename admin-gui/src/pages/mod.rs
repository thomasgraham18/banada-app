//! The pages the menu leads to: a folder each, with one file per tab, so that
//! work on one tab never touches another's file. Each folder's `mod.rs` holds
//! the tab names and `bar`, the line of tabs at the top.

pub mod bot;
pub mod first_start;
pub mod friends;
pub mod packs;
pub mod release;
pub mod setup;
pub mod today;

use banada_ui::panes::BACK;
use eframe::egui::{self, Margin};


/// Which tab to open, for `App::go_to`. `None` keeps the page's last one (or
/// the page has no tabs).
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Tab {
    None,
    Release(release::ReleaseTab),
    Friends(friends::FriendsTab),
    Packs(packs::PacksTab),
    Bot(bot::BotTab),
    Setup(setup::SetupTab),
}

/// A strip over the page (the banners), with `panes::warn` in it.
pub fn strip<R>(ui: &mut egui::Ui, id: &str, body: impl FnOnce(&mut egui::Ui) -> R) -> R {
    egui::Panel::top(egui::Id::unique(id))
        .show_separator_line(false)
        .frame(egui::Frame::new().fill(BACK).inner_margin(Margin { left: 20, right: 20, top: 10, bottom: 0 }))
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing = egui::vec2(0.0, 8.0);
            body(ui)
        })
        .inner
}

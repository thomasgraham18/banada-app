//! The pages the menu leads to: a folder each, with one file per tab, so that
//! work on one tab never touches another's file. Each folder's `mod.rs` holds
//! the tab names and `bar`, the line of tabs at the top.
//!
//! A tab that is still drawn by its old page calls `old`. To rebuild it, draw
//! it in its own file instead:
//!
//! ```ignore
//! panes::page(ui, "release", |ui, p| {
//!     super::bar(app, ui, p, |ui, app| { /* the actions at the right */ });
//!     // panes::grid(..)
//! });
//! ```

pub mod bot;
pub mod first_start;
pub mod friends;
pub mod packs;
pub mod release;
pub mod setup;
pub mod today;

use banada_ui::{
    fit, neon,
    panes::{Page, BACK},
};
use eframe::egui::{self, Margin};

use crate::app::App;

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

/// An old page under its page's new line of tabs.
pub fn old(app: &mut App, ui: &mut egui::Ui, bar: impl FnOnce(&mut App, &mut egui::Ui, Page), draw: impl FnOnce(&mut App, &mut egui::Ui)) {
    let ctx = ui.ctx().clone();
    // The scale of the whole page, not of the strip the tabs stand in.
    let area = ui.available_rect_before_wrap();
    let boost = neon::boost(ctx.content_rect().width() * ctx.zoom_factor());
    let p = Page::new(area, fit::unzoomed(&ctx, area.size()), boost);
    let (side, top) = p.margins();
    let margin = Margin { left: side as i8, right: side as i8, top: top as i8, bottom: 0 };
    egui::Panel::top("page-tabs")
        .show_separator_line(false)
        .frame(egui::Frame::new().fill(BACK).inner_margin(margin))
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing = egui::Vec2::ZERO;
            bar(app, ui, p);
        });
    draw(app, ui);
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

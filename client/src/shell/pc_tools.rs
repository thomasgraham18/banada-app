//! The bar at the top of the four PC tools: back to Settings, and the other
//! three.

use banada_ui::{
    pieces::{self, Glyph, Size},
    sticker::Sticker,
};
use eframe::egui;

use super::{Nav, Page};

/// Draw it, with `here` lit; for the left of `pieces::top`. `winutil`: its
/// page, where there is one. What was pressed, if anything.
pub fn bar(ui: &mut egui::Ui, size: Size, here: Page, winutil: Option<Page>) -> Option<Nav> {
    let mut tools = vec![("Check my PC", Sticker::Spyglass, Page::CheckPc)];
    // Disk space clears folders of this PC: not for a pretend friend.
    if !crate::services::pretend::on() {
        tools.push(("Disk space", Sticker::IceBlock0, Page::Space));
    }
    if let Some(page) = winutil {
        tools.push(("WinUtil", Sticker::HatGoggles, page));
    }
    tools.push(("Game hours", Sticker::TrophyCupGold, Page::Hours));
    let names: Vec<(&str, Sticker)> = tools.iter().map(|t| (t.0, t.1)).collect();
    let chosen = tools.iter().position(|t| t.2 == here).unwrap_or(usize::MAX);

    let back = pieces::link("Settings").icon(Glyph::Back).strong();
    let gap = size.px(24.0);
    ui.spacing_mut().item_spacing.x = gap;
    // Beside the bar where both fit, else on a low line of its own.
    let one = back.width(ui, size) + gap + pieces::places_width(ui, size, &names)
        <= ui.max_rect().width();
    if !one {
        ui.set_row_height(size.px(34.0));
    }
    let mut nav = back.show(ui, size).then_some(Nav::ThisPc);
    if !one {
        ui.end_row();
    }
    if let Some(i) = pieces::places(ui, size, &names, chosen) {
        nav = Some(Nav::Go(tools[i].2));
    }
    nav
}

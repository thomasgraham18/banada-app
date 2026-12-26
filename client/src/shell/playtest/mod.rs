//! Playtest mode's window: the game room for a guest, and nothing else of
//! Banada. `services::playtest` says when it opens.
//!
//! **What may run** is the list here (`PAGES`): pages ask to go anywhere they
//! like, and only those are gone to. `shell::App`, with every feature, the
//! tray, Discord and the friends' things, is never made in this mode, so what
//! is added to it later is off by itself.

mod app;
mod gate;
mod get_help;
mod key;
mod screens;
mod tell;
#[cfg(test)]
mod tests;

pub use app::PlaytestApp;

use eframe::egui::{self, Id, Pos2, Rect};

use super::Page;

/// Every page a guest can be on. The first is where they start.
pub(in crate::shell) const PAGES: [Page; 4] = [Page::GameNight, Page::Igloo21, Page::Holdem, Page::Plinko];

pub(in crate::shell) fn may(page: Page) -> bool {
    PAGES.contains(&page)
}

fn guest_id() -> Id {
    Id::unique("playtest-guest")
}

/// Is a guest looking? Pages that are also the app's own ask, to leave out
/// what a guest can't reach.
pub(in crate::shell) fn guest(ctx: &egui::Context) -> bool {
    ctx.data(|d| d.get_temp(guest_id())).unwrap_or(false)
}

fn set_guest(ctx: &egui::Context) {
    ctx.data_mut(|d| d.insert_temp(guest_id(), true));
}

fn title_id() -> Id {
    Id::unique("playtest-title")
}

/// A page drew its title at `rect`: "Tell Thomas" stands right of it.
pub(in crate::shell) fn titled(ctx: &egui::Context, rect: Rect) {
    if guest(ctx) {
        let frame = ctx.cumulative_frame_nr();
        ctx.data_mut(|d| d.insert_temp(title_id(), (frame, rect)));
    }
}

/// The title drawn this frame.
fn title(ctx: &egui::Context) -> Option<Rect> {
    let (frame, rect): (u64, Rect) = ctx.data(|d| d.get_temp(title_id()))?;
    (frame == ctx.cumulative_frame_nr()).then_some(rect)
}

fn covered_id() -> Id {
    Id::unique("playtest-covered")
}

/// A box of "Tell Thomas" is open: what would stick out from under it at a
/// table (the tip key) is left out.
pub(in crate::shell) fn covered(ctx: &egui::Context) -> bool {
    ctx.data(|d| d.get_temp(covered_id())).unwrap_or(false)
}

fn set_covered(ctx: &egui::Context, open: bool) {
    ctx.data_mut(|d| d.insert_temp(covered_id(), open));
}

fn spot_id() -> Id {
    Id::unique("playtest-spot")
}

/// A page has clear room this frame for a word that comes and goes ("Sent"),
/// standing with the middle of its foot at `at`.
pub(in crate::shell) fn clear_spot(ctx: &egui::Context, at: Pos2) {
    if guest(ctx) {
        let frame = ctx.cumulative_frame_nr();
        ctx.data_mut(|d| d.insert_temp(spot_id(), (frame, at)));
    }
}

/// The clear spot of the page drawn this frame.
fn spot(ctx: &egui::Context) -> Option<Pos2> {
    let (frame, at): (u64, Pos2) = ctx.data(|d| d.get_temp(spot_id()))?;
    (frame == ctx.cumulative_frame_nr()).then_some(at)
}

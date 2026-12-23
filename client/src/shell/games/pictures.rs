//! The pictures on the tiles: the menu's, and the game room's games. Each
//! fits itself into the rect it is given.

use banada_ui::{
    self as kit,
    buddy::Dressed,
    sprite::Pose,
    sticker::{self, Sticker},
};
use eframe::egui::{Color32, Painter, Rect};

use crate::shell::buddy;

/// A game's sticker as large as fits in the middle of `rect`, as faint as
/// `color` is (a game not open yet).
fn sticker_tile(painter: &Painter, rect: Rect, what: Sticker, color: Color32) {
    let pose = Pose { alpha: f32::from(color.a()) / 255.0, ..Pose::default() };
    sticker::paint_in(painter, sticker::fitted(rect, what, 0.5), what, pose);
}

/// The player's buddy as dressed. Kept on its own: portraits will replace it.
pub fn buddy_tile(painter: &Painter, rect: Rect, dressed: &Dressed, alpha: f32) {
    // The animals leave room around themselves in their drawing.
    let size = (rect.height() * 1.1).min(rect.width());
    let foot = buddy::standing(dressed, rect.center_bottom(), size);
    kit::buddy::paint_buddy(painter, dressed, foot, size, Pose { alpha, ..Pose::default() });
}

/// A beat over the ice.
pub fn polar_pulse(painter: &Painter, rect: Rect, color: Color32) {
    sticker_tile(painter, rect, Sticker::PolarPulse, color);
}

/// A slope with spikes of ice on it.
pub fn snow_run(painter: &Painter, rect: Rect, color: Color32) {
    sticker_tile(painter, rect, Sticker::SnowRun, color);
}

/// The treat jar.
pub fn pantry(painter: &Painter, rect: Rect, color: Color32) {
    sticker_tile(painter, rect, Sticker::TreatJarFull, color);
}

/// The Snow Market's stall.
pub fn market(painter: &Painter, rect: Rect, color: Color32) {
    sticker_tile(painter, rect, Sticker::MarketStall, color);
}

/// Two cards.
pub fn igloo21(painter: &Painter, rect: Rect, color: Color32) {
    sticker_tile(painter, rect, Sticker::Igloo21, color);
}

/// Two cards over the pot's chips.
pub fn igloo21_pot(painter: &Painter, rect: Rect, color: Color32) {
    sticker_tile(painter, rect, Sticker::Igloo21Pot, color);
}

/// Chips.
pub fn holdem(painter: &Painter, rect: Rect, color: Color32) {
    sticker_tile(painter, rect, Sticker::Holdem, color);
}

/// A pair of scales.
pub fn fair(painter: &Painter, rect: Rect, color: Color32) {
    sticker_tile(painter, rect, Sticker::FairGames, color);
}

/// The board, with its ice blocks stacked.
pub fn four_in_a_row(painter: &Painter, rect: Rect, color: Color32) {
    sticker_tile(painter, rect, Sticker::Icefall, color);
}

/// A fish under the ice.
pub fn fleet(painter: &Painter, rect: Rect, color: Color32) {
    sticker_tile(painter, rect, Sticker::UnderTheIce, color);
}

/// A hand of cards, fanned.
pub fn whiteout(painter: &Painter, rect: Rect, color: Color32) {
    sticker_tile(painter, rect, Sticker::Whiteout, color);
}

/// Two dice.
pub fn cold_bluff(painter: &Painter, rect: Rect, color: Color32) {
    sticker_tile(painter, rect, Sticker::ColdBluff, color);
}

/// A pencil, and the line it has drawn.
pub fn doodle(painter: &Painter, rect: Rect, color: Color32) {
    sticker_tile(painter, rect, Sticker::SnowDoodle, color);
}

/// A king and a pawn beside it.
pub fn chess(painter: &Painter, rect: Rect, color: Color32) {
    sticker_tile(painter, rect, Sticker::Kings, color);
}

/// The Walrus's Cut.
pub fn walrus_cut(painter: &Painter, rect: Rect, color: Color32) {
    sticker_tile(painter, rect, Sticker::WalrusCut, color);
}

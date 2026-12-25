//! The pictures on the tiles: the menu's, and the game room's games. Each
//! fits itself into the rect it is given.

use banada_ui::{
    sprite::Pose,
    sticker::{self, Sticker},
};
use eframe::egui::{Color32, Painter, Rect};

/// A game's sticker as large as fits in the middle of `rect`, as faint as
/// `color` is (a game not open yet).
fn sticker_tile(painter: &Painter, rect: Rect, what: Sticker, color: Color32) {
    let pose = Pose { alpha: f32::from(color.a()) / 255.0, ..Pose::default() };
    sticker::paint_in(painter, sticker::fitted(rect, what, 0.5), what, pose);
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
    sticker_tile(painter, rect, Sticker::IconPantry, color);
}

/// The Snow Market's stall.
pub fn market(painter: &Painter, rect: Rect, color: Color32) {
    sticker_tile(painter, rect, Sticker::IconMarket, color);
}

/// An ace and a king on a block.
pub fn igloo21(painter: &Painter, rect: Rect, color: Color32) {
    sticker_tile(painter, rect, Sticker::Igloo21, color);
}

/// The same, with everyone's chips.
pub fn igloo21_pot(painter: &Painter, rect: Rect, color: Color32) {
    sticker_tile(painter, rect, Sticker::Igloo21Pot, color);
}

/// Two cards face down and stacks of chips.
pub fn holdem(painter: &Painter, rect: Rect, color: Color32) {
    sticker_tile(painter, rect, Sticker::Holdem, color);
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

/// A chip over blocks of ice.
pub fn plinko(painter: &Painter, rect: Rect, color: Color32) {
    sticker_tile(painter, rect, Sticker::Plinko, color);
}

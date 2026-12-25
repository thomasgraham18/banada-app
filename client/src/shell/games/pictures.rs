//! The pictures on the tiles: the menu's, and the game room's games. Each
//! fits itself into the rect it is given.

use banada_ui::{
    sprite::Pose,
    sticker::{self, Sticker},
};
use banada_ui::{self as kit, pal};
use eframe::egui::{pos2, vec2, Color32, Painter, Rect, Stroke, StrokeKind};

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

/// Plinko: a chip over a small triangle of igloo blocks, and three slots.
pub fn plinko(painter: &Painter, rect: Rect, color: Color32) {
    let side = rect.width().min(rect.height());
    let at = |x: f32, y: f32| rect.center() + vec2(x - 0.5, y - 0.5) * side;
    let pink = pal::pink().gamma_multiply(f32::from(color.a()) / 255.0);
    let block = |middle: f32, top: f32, wide: f32, tall: f32| {
        let block = Rect::from_min_size(at(middle - wide / 2.0, top), vec2(wide, tall) * side);
        let round = side * 0.035;
        kit::fit::soft(painter, block, round, pink.gamma_multiply(0.5 * kit::look().glow), side * 0.06, false);
        painter.rect_filled(block, round, pink.gamma_multiply(0.16));
        painter.rect_stroke(block, round, Stroke::new((side * 0.022).max(1.0), pink), StrokeKind::Inside);
    };
    // Rows of one, two and three.
    for row in 0..3 {
        for i in 0..=row {
            block(0.5 + (i as f32 - row as f32 / 2.0) * 0.29, 0.22 + row as f32 * 0.17, 0.22, 0.11);
        }
    }
    for i in 0..3 {
        block(0.5 + (i as f32 - 1.0) * 0.31, 0.74, 0.27, 0.16);
    }
    // The chip, on its way down past the first block.
    let chip = pos2(at(0.67, 0.0).x, at(0.0, 0.16).y);
    painter.circle_filled(chip, side * 0.1, pink);
    painter.circle_stroke(chip, side * 0.058, Stroke::new((side * 0.022).max(1.0), pal::warm_white().gamma_multiply(f32::from(color.a()) / 255.0)));
    for (dx, dy) in [(-0.045, -0.13), (-0.085, -0.17)] {
        painter.circle_filled(chip + vec2(dx, dy) * side, side * 0.018, pink.gamma_multiply(0.6));
    }
}

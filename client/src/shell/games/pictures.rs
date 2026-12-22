//! The pictures on the tiles: the menu's, and the game room's games. Each
//! fits itself into the rect it is given.

use banada_ui::{
    self as kit,
    buddy::Dressed,
    igloo_art,
    sprite::Pose,
    sticker::{self, Sticker},
};
use eframe::egui::{pos2, Color32, ColorImage, Id, Painter, Rect, TextureFilter, TextureHandle, TextureOptions};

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

/// Mr. Walrus's face: in its own violet, whatever the tile's colour.
pub fn walrus(painter: &Painter, rect: Rect, alpha: f32) {
    igloo_art::paint_walrus_face(painter, rect, Pose { alpha, ..Pose::default() });
}

/// A beat over the ice.
pub fn polar_pulse(painter: &Painter, rect: Rect, color: Color32) {
    sticker_tile(painter, rect, Sticker::PolarPulse, color);
}

/// A slope with spikes of ice on it.
pub fn snow_run(painter: &Painter, rect: Rect, color: Color32) {
    sticker_tile(painter, rect, Sticker::SnowRun, color);
}

/// Hunter, Brick by Brick's foreman, watching from his half-built wall. The
/// picture is one file, so another can be dropped in its place.
const FOREMAN: &[u8] = include_bytes!("../../../../assets/buddies/hunter-foreman.png");

pub fn foreman(painter: &Painter, rect: Rect, alpha: f32) {
    let id = Id::unique("hunter-foreman");
    let texture = painter.ctx().data(|d| d.get_temp::<TextureHandle>(id)).unwrap_or_else(|| {
        let picture = eframe::icon_data::from_png_bytes(FOREMAN).expect("the foreman's picture is a PNG");
        let size = [picture.width as usize, picture.height as usize];
        let image = ColorImage::from_rgba_unmultiplied(size, &picture.rgba);
        let options = TextureOptions { mipmap_mode: Some(TextureFilter::Linear), ..TextureOptions::LINEAR };
        let texture = painter.ctx().load_texture("hunter-foreman", image, options);
        painter.ctx().data_mut(|d| d.insert_temp(id, texture.clone()));
        texture
    });
    let size = texture.size_vec2();
    let size = size * (rect.width() / size.x).min(rect.height() / size.y);
    let whole = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
    painter.image(texture.id(), Rect::from_center_size(rect.center(), size), whole, Color32::WHITE.gamma_multiply(alpha));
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

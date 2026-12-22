//! The line drawings on the picture tiles: the menu's, and the game room's
//! games. Each fits itself into the rect it is given.

use banada_ui::{self as kit, buddy::Dressed, igloo_art, sprite::Pose};
use eframe::egui::{pos2, Color32, ColorImage, Id, Painter, Pos2, Rect, TextureFilter, TextureHandle, TextureOptions};

use crate::shell::buddy;

/// A place on a drawing `w` by `h`, as large as fits in the middle of `rect`.
fn fit(rect: Rect, w: f32, h: f32) -> (impl Fn(f32, f32) -> Pos2, f32) {
    let k = (rect.width() / w).min(rect.height() / h);
    let from = rect.center() - eframe::egui::vec2(w, h) * k / 2.0;
    (move |x, y| pos2(from.x + x * k, from.y + y * k), k)
}

/// Lines in a `w` by `h` drawing, each glowing.
fn lines(painter: &Painter, rect: Rect, (w, h): (f32, f32), color: Color32, lines: &[&[(f32, f32)]]) {
    let (at, k) = fit(rect, w, h);
    let width = (k * w / 48.0).clamp(1.2, 2.0);
    for line in lines {
        let points: Vec<Pos2> = line.iter().map(|&(x, y)| at(x, y)).collect();
        kit::paint::neon_line(painter, points, width, color);
    }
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
pub fn polar_pulse(painter: &Painter, rect: Rect, _: Color32) {
    kit::sticker::paint(painter, rect, kit::sticker::Sticker::PolarPulse, 0.5);
}

#[allow(dead_code)]
fn polar_pulse_lines(painter: &Painter, rect: Rect, color: Color32) {
    lines(painter, rect, (64.0, 48.0), color, &[&[(2.0, 30.0), (20.0, 30.0), (28.0, 4.0), (36.0, 44.0), (43.0, 22.0), (62.0, 22.0)]]);
}

/// A slope with a spike of ice on it.
pub fn snow_run(painter: &Painter, rect: Rect, _: Color32) {
    kit::sticker::paint(painter, rect, kit::sticker::Sticker::SnowRun, 0.5);
}

#[allow(dead_code)]
fn snow_run_lines(painter: &Painter, rect: Rect, color: Color32) {
    lines(painter, rect, (64.0, 48.0), color, &[&[(2.0, 6.0), (62.0, 42.0)], &[(34.0, 25.0), (42.0, 4.0), (47.0, 33.0)]]);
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

/// A jar with its lid.
pub fn pantry(painter: &Painter, rect: Rect, color: Color32) {
    lines(
        painter,
        rect,
        (40.0, 52.0),
        color,
        &[
            &[(11.0, 3.0), (29.0, 3.0), (29.0, 10.0), (11.0, 10.0), (11.0, 3.0)],
            &[(12.0, 10.0), (6.0, 16.0), (6.0, 46.0), (10.0, 50.0), (30.0, 50.0), (34.0, 46.0), (34.0, 16.0), (28.0, 10.0)],
            &[(6.0, 30.0), (34.0, 30.0)],
        ],
    );
}

/// A stall under its roof.
pub fn market(painter: &Painter, rect: Rect, color: Color32) {
    lines(
        painter,
        rect,
        (64.0, 48.0),
        color,
        &[&[(2.0, 18.0), (12.0, 3.0), (52.0, 3.0), (62.0, 18.0), (2.0, 18.0)], &[(8.0, 18.0), (8.0, 46.0), (56.0, 46.0), (56.0, 18.0)], &[(8.0, 30.0), (56.0, 30.0)]],
    );
}

/// A small ring, as a line.
fn ring(x: f32, y: f32, r: f32) -> [(f32, f32); 13] {
    std::array::from_fn(|i| {
        let a = std::f32::consts::TAU * i as f32 / 12.0;
        (x + r * a.cos(), y + r * a.sin())
    })
}

/// A card turned by `turn` about its middle.
fn card(x: f32, y: f32, turn: f32) -> [(f32, f32); 5] {
    let (sin, cos) = turn.sin_cos();
    [(-10.0, -15.0), (10.0, -15.0), (10.0, 15.0), (-10.0, 15.0), (-10.0, -15.0)].map(|(dx, dy): (f32, f32)| (x + dx * cos - dy * sin, y + dx * sin + dy * cos))
}

/// Two cards, a diamond on the front one.
pub fn igloo21(painter: &Painter, rect: Rect, _: Color32) {
    kit::sticker::paint(painter, rect, kit::sticker::Sticker::Igloo21, 0.5);
}

#[allow(dead_code)]
fn igloo21_lines(painter: &Painter, rect: Rect, color: Color32) {
    lines(painter, rect, (64.0, 48.0), color, &[&card(23.0, 25.0, -0.22), &card(41.0, 24.0, 0.18), &[(40.0, 17.0), (45.0, 24.0), (40.0, 31.0), (35.0, 24.0), (40.0, 17.0)]]);
}

/// Two cards over the pot's chips.
pub fn igloo21_pot(painter: &Painter, rect: Rect, color: Color32) {
    let chip = |y: f32| [(44.0, y), (47.0, y + 3.0), (53.0, y + 4.5), (59.0, y + 3.0), (62.0, y)];
    lines(
        painter,
        rect,
        (64.0, 48.0),
        color,
        &[&card(13.0, 24.0, -0.22), &card(31.0, 23.0, 0.18), &ring(53.0, 24.0, 8.0), &[(44.0, 33.0), (44.0, 39.0)], &[(62.0, 33.0), (62.0, 39.0)], &chip(33.0), &chip(39.0)],
    );
}

/// A stack of chips beside one standing.
pub fn holdem(painter: &Painter, rect: Rect, _: Color32) {
    kit::sticker::paint(painter, rect, kit::sticker::Sticker::Holdem, 0.5);
}

#[allow(dead_code)]
fn holdem_lines(painter: &Painter, rect: Rect, color: Color32) {
    let chip = |y: f32| [(6.0, y), (10.0, y + 4.0), (18.0, y + 6.0), (26.0, y + 4.0), (30.0, y)];
    lines(
        painter,
        rect,
        (64.0, 48.0),
        color,
        &[&ring(18.0, 14.0, 6.0), &[(6.0, 14.0), (6.0, 38.0)], &[(30.0, 14.0), (30.0, 38.0)], &chip(14.0), &chip(22.0), &chip(30.0), &chip(38.0), &ring(47.0, 28.0, 14.0), &ring(47.0, 28.0, 7.0)],
    );
}

/// A pair of scales, level.
pub fn fair(painter: &Painter, rect: Rect, color: Color32) {
    lines(
        painter,
        rect,
        (64.0, 48.0),
        color,
        &[&[(32.0, 6.0), (32.0, 42.0)], &[(20.0, 42.0), (44.0, 42.0)], &[(10.0, 10.0), (54.0, 10.0)], &[(10.0, 10.0), (3.0, 27.0), (17.0, 27.0), (10.0, 10.0)], &[(54.0, 10.0), (47.0, 27.0), (61.0, 27.0), (54.0, 10.0)]],
    );
}

/// The board, with its discs stacked.
pub fn four_in_a_row(painter: &Painter, rect: Rect, color: Color32) {
    lines(
        painter,
        rect,
        (64.0, 48.0),
        color,
        &[&[(8.0, 2.0), (8.0, 46.0), (56.0, 46.0), (56.0, 2.0)], &ring(19.0, 37.0, 5.0), &ring(32.0, 37.0, 5.0), &ring(45.0, 37.0, 5.0), &ring(32.0, 24.0, 5.0), &ring(45.0, 24.0, 5.0), &ring(45.0, 11.0, 5.0)],
    );
}

/// The ice, a hole in it, and a fish under it.
pub fn fleet(painter: &Painter, rect: Rect, color: Color32) {
    lines(
        painter,
        rect,
        (64.0, 48.0),
        color,
        &[
            &[(2.0, 12.0), (24.0, 12.0), (28.0, 18.0), (36.0, 18.0), (40.0, 12.0), (62.0, 12.0)],
            &[(32.0, 2.0), (32.0, 18.0)],
            &[(10.0, 34.0), (20.0, 27.0), (32.0, 27.0), (43.0, 34.0), (52.0, 27.0), (52.0, 41.0), (43.0, 34.0), (32.0, 41.0), (20.0, 41.0), (10.0, 34.0)],
            &[(18.0, 33.0), (20.0, 33.0)],
        ],
    );
}

/// A hand of cards, fanned.
pub fn whiteout(painter: &Painter, rect: Rect, color: Color32) {
    lines(painter, rect, (64.0, 48.0), color, &[&card(16.0, 27.0, -0.4), &card(32.0, 22.0, 0.0), &card(48.0, 27.0, 0.4)]);
}

/// Two dice.
pub fn cold_bluff(painter: &Painter, rect: Rect, color: Color32) {
    lines(
        painter,
        rect,
        (64.0, 48.0),
        color,
        &[
            &[(5.0, 14.0), (29.0, 14.0), (29.0, 38.0), (5.0, 38.0), (5.0, 14.0)],
            &[(37.0, 8.0), (58.0, 13.0), (53.0, 34.0), (32.0, 29.0), (37.0, 8.0)],
            &ring(11.0, 20.0, 1.6),
            &ring(23.0, 32.0, 1.6),
            &ring(17.0, 26.0, 1.6),
            &ring(45.0, 21.0, 1.6),
        ],
    );
}

/// A pencil, and the line it has drawn.
pub fn doodle(painter: &Painter, rect: Rect, color: Color32) {
    lines(
        painter,
        rect,
        (64.0, 48.0),
        color,
        &[
            &[(27.0, 31.0), (31.0, 21.0), (50.0, 2.0), (59.0, 11.0), (40.0, 30.0), (27.0, 31.0)],
            &[(31.0, 21.0), (40.0, 30.0)],
            &[(27.0, 31.0), (22.0, 38.0), (16.0, 34.0), (12.0, 38.0), (14.0, 43.0), (24.0, 45.0), (40.0, 42.0), (56.0, 45.0)],
        ],
    );
}

/// A king and a pawn beside it.
pub fn chess(painter: &Painter, rect: Rect, _: Color32) {
    kit::sticker::paint(painter, rect, kit::sticker::Sticker::Kings, 0.5);
}

#[allow(dead_code)]
fn chess_lines(painter: &Painter, rect: Rect, color: Color32) {
    lines(painter, rect, (56.0, 40.0), color, &[
        // The king: cross, crown, body and foot.
        &[(20.0, 1.0), (20.0, 9.0)],
        &[(16.5, 4.5), (23.5, 4.5)],
        &[(14.0, 21.0), (10.5, 12.0), (20.0, 9.0), (29.5, 12.0), (26.0, 21.0), (14.0, 21.0)],
        &[(15.0, 21.0), (13.0, 33.0), (27.0, 33.0), (25.0, 21.0)],
        &[(9.0, 39.0), (9.0, 33.0), (31.0, 33.0), (31.0, 39.0), (9.0, 39.0)],
        // The pawn.
        &[(43.0, 16.0), (39.0, 18.0), (38.0, 21.5), (40.5, 25.0), (45.5, 25.0), (48.0, 21.5), (47.0, 18.0), (43.0, 16.0)],
        &[(41.0, 25.0), (38.5, 33.0)],
        &[(45.0, 25.0), (47.5, 33.0)],
        &[(35.5, 39.0), (35.5, 33.0), (50.5, 33.0), (50.5, 39.0), (35.5, 39.0)],
    ]);
}

/// The Walrus's Cut: a lodge, and two pebbles beside it.
pub fn walrus_cut(painter: &Painter, rect: Rect, color: Color32) {
    lines(painter, rect, (56.0, 40.0), color, &[
        // The dome and its chimney.
        &[(4.0, 37.0), (5.0, 29.0), (9.0, 22.0), (15.0, 17.5), (21.0, 16.0), (27.0, 17.5), (33.0, 22.0), (37.0, 29.0), (38.0, 37.0), (4.0, 37.0)],
        &[(29.0, 19.0), (29.0, 11.0), (34.0, 11.0), (34.0, 23.0)],
        // The door.
        &[(16.0, 37.0), (16.0, 31.0), (18.5, 28.0), (23.5, 28.0), (26.0, 31.0), (26.0, 37.0)],
        &ring(47.0, 33.0, 4.0),
        &ring(50.0, 23.0, 4.0),
    ]);
}

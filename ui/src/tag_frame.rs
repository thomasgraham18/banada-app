//! The name tag frames: a buddy's name on a plate of square blocks, 15 of them
//! high. The name stands in rows 4 to 10. They are pictures: the same colours
//! in every theme. All our own drawings; none is a real unit's badge.

use std::sync::Arc;

use eframe::egui::{
    emath::GuiRounding,
    epaint::{Mesh, TextShape},
    vec2, Color32, FontId, Galley, Painter, Pos2, Rect, Shape, Vec2,
};

use crate::{fit::LEAST_TEXT, text_strong, Item};

/// Those for sale, in the order they stand on the shelf.
pub const ALL: [Item; 12] = [
    Item::FrameTactical,
    Item::FrameNightOps,
    Item::FrameCampfire,
    Item::FrameEightBit,
    Item::FrameNightDrive,
    Item::FrameDragon,
    Item::FrameHighRoller,
    Item::FrameBuddyCourt,
    Item::FrameKraken,
    Item::FrameAurora,
    Item::FrameIce,
    Item::FrameSnow,
];

/// How many blocks high every frame is.
pub const HIGH: i32 = 15;
/// The name's size, in blocks.
const TEXT: f32 = 6.0;
/// The moment shown where nothing moves.
const STILL: f64 = 1.6;
/// A name shorter than this many letters is cut no further.
const LEAST_LETTERS: usize = 2;

const CYAN: u32 = 0x7ff0ff;
const CORAL: u32 = 0xff8a7a;
const MINT: u32 = 0x5ef2c2;
const AMBER: u32 = 0xffb36b;
const VIOLET: u32 = 0xb49cff;
const PINK: u32 = 0xff6fb5;
const WARM: u32 = 0xfff3e0;
const GOLD: u32 = 0xffd166;
const FIRE: u32 = 0xff7a4d;
const WOOD: u32 = 0xe0925a;
const ICE: u32 = 0xa9e4ff;
const SNOW: u32 = 0xf2f7ff;
const RED: u32 = 0xff4b46;
const GREEN: u32 = 0x7dff6a;

/// Blocks beside the name: left and right; and the row its middle is in.
fn shape(item: Item) -> (i32, i32, f32) {
    match item {
        Item::FrameTactical => (8, 8, 7.5),
        Item::FrameNightOps => (7, 7, 7.5),
        Item::FrameCampfire => (5, 5, 8.4),
        Item::FrameEightBit => (9, 5, 7.6),
        Item::FrameNightDrive => (5, 12, 6.6),
        Item::FrameDragon => (11, 5, 8.1),
        Item::FrameHighRoller => (6, 6, 7.6),
        Item::FrameBuddyCourt => (5, 5, 8.9),
        Item::FrameKraken => (8, 8, 7.6),
        Item::FrameAurora => (5, 5, 8.8),
        Item::FrameIce => (5, 5, 6.1),
        Item::FrameSnow => (5, 5, 8.4),
        _ => (5, 5, 7.6),
    }
}

/// A frame around a name, measured and ready to be drawn.
pub struct Tag {
    item: Item,
    galley: Arc<Galley>,
    /// Points to a block.
    block: f32,
    /// Blocks across.
    wide: i32,
}

impl Tag {
    /// As large as fits in `room`, the name never under the least size there
    /// is for words: a name too long for that ends in "…".
    pub fn fitted(painter: &Painter, item: Item, name: &str, room: Vec2) -> Tag {
        Tag::laid(painter, item, name, room, false)
    }

    /// For a small picture of it: a name too long is its first letters.
    pub fn small(painter: &Painter, item: Item, name: &str, room: Vec2) -> Tag {
        Tag::laid(painter, item, name, room, true)
    }

    fn laid(painter: &Painter, item: Item, name: &str, room: Vec2, initials: bool) -> Tag {
        let (left, right, _) = shape(item);
        let font = |block: f32| -> FontId { text_strong((block * TEXT).max(LEAST_TEXT)) };
        let lay = |words: &str, block: f32| painter.layout_no_wrap(words.to_owned(), font(block), Color32::from_rgb(0xff, 0xf8, 0xee));
        let blocks = |galley: &Galley, block: f32| (galley.size().x / block).ceil() as i32 + 2 + left + right;
        // A small picture may put the frame closer around the least letters.
        let least = LEAST_TEXT / TEXT * if initials { 0.8 } else { 1.0 };
        let fits = |galley: &Galley, block: f32| blocks(galley, block) as f32 * block <= room.x;
        let mut block = (room.y / HIGH as f32).max(least);
        let mut galley = lay(name, block);
        while !fits(&galley, block) && block > least {
            block = (block * 0.96).max(least);
            galley = lay(name, block);
        }
        if !fits(&galley, block) {
            let letters: Vec<char> = name.chars().collect();
            let end = if initials { "" } else { "…" };
            for n in (LEAST_LETTERS.min(letters.len())..letters.len()).rev() {
                let n = if initials { LEAST_LETTERS.min(letters.len()) } else { n };
                galley = lay(&(letters[..n].iter().collect::<String>().trim_end().to_owned() + end), block);
                if initials || fits(&galley, block) {
                    break;
                }
            }
            // The letters may leave room to grow again.
            if initials {
                let short = galley.text().to_owned();
                loop {
                    let next = (block * 1.04).min(room.y / HIGH as f32);
                    let larger = lay(&short, next);
                    if next <= block || !fits(&larger, next) {
                        break;
                    }
                    (block, galley) = (next, larger);
                }
            }
        }
        Tag { item, wide: blocks(&galley, block), galley, block }
    }

    pub fn size(&self) -> Vec2 {
        vec2(self.wide as f32, HIGH as f32) * self.block
    }

    /// With its top left corner at `min`. `time`: for what moves on it.
    pub fn paint(&self, painter: &Painter, min: Pos2, time: Option<f64>) {
        let min = min.round_to_pixels(painter.pixels_per_point());
        let mut blocks = Blocks { mesh: Mesh::default(), min, block: self.block };
        draw(self.item, &mut blocks, self.wide, HIGH, (time.unwrap_or(STILL) % 600.0) as f32);
        painter.add(Shape::mesh(blocks.mesh));
        let (left, right, row) = shape(self.item);
        let text = self.galley.size();
        let room = (self.wide - left - right) as f32 * self.block;
        let at = min + vec2(left as f32 * self.block + (room - text.x) / 2.0, row * self.block - text.y / 2.0);
        for by in [vec2(0.0, 1.0), vec2(1.0, 0.0), vec2(-1.0, 0.0), vec2(0.0, -1.0)] {
            painter.add(TextShape::new(at + by * (self.block * 0.3), self.galley.clone(), Color32::BLACK).with_override_text_color(Color32::from_black_alpha(130)));
        }
        painter.galley(at, self.galley.clone(), Color32::WHITE);
    }

    pub fn paint_in_middle(&self, painter: &Painter, middle: Pos2, time: Option<f64>) {
        self.paint(painter, middle - self.size() / 2.0, time);
    }
}

/// The plate being laid, block by block.
struct Blocks {
    mesh: Mesh,
    min: Pos2,
    block: f32,
}

impl Blocks {
    fn put(&mut self, x: i32, y: i32, w: i32, h: i32, color: u32) {
        self.faint(x, y, w, h, color, 1.0);
    }

    fn faint(&mut self, x: i32, y: i32, w: i32, h: i32, color: u32, alpha: f32) {
        if w > 0 && h > 0 {
            let at = |x: i32, y: i32| self.min + vec2(x as f32, y as f32) * self.block;
            let color = Color32::from_rgb((color >> 16) as u8, (color >> 8) as u8, color as u8).gamma_multiply(alpha);
            self.mesh.add_colored_rect(Rect::from_min_max(at(x, y), at(x + w, y + h)), color);
        }
    }

    /// The outline of a box.
    fn ring(&mut self, x: i32, y: i32, w: i32, h: i32, color: u32) {
        self.put(x, y, w, 1, color);
        self.put(x, y + h - 1, w, 1, color);
        self.put(x, y + 1, 1, h - 2, color);
        self.put(x + w - 1, y + 1, 1, h - 2, color);
    }

    /// An angle `n` blocks long in each corner.
    fn corners(&mut self, w: i32, h: i32, n: i32, color: u32) {
        for x in [0, w - n] {
            self.put(x, 0, n, 1, color);
            self.put(x, h - 1, n, 1, color);
        }
        for x in [0, w - 1] {
            self.put(x, 0, 1, n, color);
            self.put(x, h - n, 1, n, color);
        }
    }

    /// A small picture: a letter to a block, `.` for none.
    fn picture<'a>(&mut self, x: i32, y: i32, rows: impl IntoIterator<Item = &'a str>, flip: bool, ink: impl Fn(char) -> u32) {
        for (j, row) in rows.into_iter().enumerate() {
            let wide = row.len() as i32;
            for (i, letter) in row.chars().enumerate().filter(|(_, l)| *l != '.') {
                let i = if flip { wide - 1 - i as i32 } else { i as i32 };
                self.put(x + i, y + j as i32, 1, 1, ink(letter));
            }
        }
    }
}

fn draw(item: Item, b: &mut Blocks, w: i32, h: i32, t: f32) {
    match item {
        Item::FrameTactical => {
            b.put(1, 1, w - 2, h - 2, 0x0b0c10);
            b.put(2, 2, w - 4, h - 4, 0x15171d);
            b.ring(1, 1, w - 2, h - 2, 0x3b3f49);
            b.corners(w, h, 4, RED);
            b.picture(3, 5, ["r.r..", ".r.r.", "..r.r", ".r.r.", "r.r.."], false, |_| RED);
            for i in 0..3 {
                b.put(w - 5, 5 + i * 2, 2, 1, 0x6d7382);
            }
        }
        Item::FrameNightOps => {
            b.put(1, 1, w - 2, h - 2, 0x04140a);
            for y in (2..h - 2).step_by(2) {
                b.faint(1, y, w - 2, 1, GREEN, 0.07);
            }
            b.corners(w, h, 5, GREEN);
            b.put(w / 2, 0, 1, 2, GREEN);
            b.put(w / 2, h - 2, 1, 2, GREEN);
            b.put(0, 7, 2, 1, GREEN);
            b.put(w - 2, 7, 2, 1, GREEN);
            if t % 2.0 < 1.3 {
                b.put(w - 5, 3, 2, 2, RED);
            }
            b.faint(3, 11, 3, 1, GREEN, 0.6);
        }
        Item::FrameCampfire => campfire(b, w, h, t),
        Item::FrameEightBit => {
            b.put(0, 0, w, h, 0x000000);
            b.ring(0, 0, w, h, 0x39ff88);
            for x in (2..w - 2).step_by(2) {
                let color = if ((x / 2) as f32 + t * 4.0) as i32 % 3 != 0 { 0xe07bff } else { 0x7a3a94 };
                b.put(x, 2, 1, 1, color);
                b.put(x, h - 3, 1, 1, color);
            }
            b.picture(3, 5, [".gg.", "gwgg", "gwgg", "gwgg", ".gg."], false, |l| if l == 'g' { GOLD } else { WARM });
        }
        Item::FrameNightDrive => {
            for (i, color) in [0x1b0a3a, 0x240c44, 0x2e0e4d, 0x3a1056, 0x46125c, 0x521460].into_iter().enumerate() {
                b.put(1, 1 + i as i32 * 2, w - 2, 2, color);
            }
            b.put(1, 12, w - 2, 2, 0x160726);
            let sun = ["..aaaa..", ".aaaaaa.", "aaaaaaaa", "aaaaaaaa", "cccccccc", "........", "pppppppp", "........", "pppppppp"];
            b.picture(w - 11, 2, sun, false, |l| match l {
                'a' => GOLD,
                'c' => CORAL,
                _ => PINK,
            });
            b.put(1, 11, w - 2, 1, CYAN);
            for x in (3..w - 1).step_by(4) {
                b.faint(x, 12, 1, 2, CYAN, 0.55);
            }
            b.ring(0, 0, w, h, PINK);
        }
        Item::FrameDragon => dragon(b, w, h, t),
        Item::FrameHighRoller => {
            b.put(1, 1, w - 2, h - 2, 0x12100a);
            b.ring(0, 0, w, h, GOLD);
            b.ring(2, 2, w - 4, h - 4, 0xa87f2c);
            for (x, y) in [(0, 0), (0, h - 5), (w - 5, 0), (w - 5, h - 5)] {
                b.picture(x, y, ["..d..", ".dwd.", "dwddd", ".ddd.", "..d.."], false, |l| if l == 'd' { ICE } else { 0xffffff });
            }
            let shine = (t * 14.0) as i32 % (w * 2);
            if shine < w - 1 {
                b.put(shine, 0, 2, 1, 0xffffff);
            }
        }
        Item::FrameBuddyCourt => {
            b.put(1, 3, w - 2, h - 4, 0x1f1748);
            b.ring(0, 2, w, h - 2, VIOLET);
            for x in 1..w - 1 {
                let odd = x % 2;
                b.put(x, 4 - odd, 1, 1, GOLD);
                b.put(x, h - 3 + odd, 1, 1, GOLD);
            }
            b.picture(w / 2 - 4, 0, ["g...g...g", "gg.ggg.gg", "ggggggggg", "gpgcgpgcg"], false, |l| match l {
                'g' => GOLD,
                'p' => PINK,
                _ => CYAN,
            });
        }
        Item::FrameKraken => kraken(b, w, h, t),
        Item::FrameAurora => aurora(b, w, h, t),
        Item::FrameIce => {
            b.put(0, 0, w, 12, 0x5aa9dc);
            b.put(3, 3, w - 6, 6, 0x0b1a44);
            for (i, x) in (0..w).step_by(5).enumerate() {
                b.put(x, 0, 4.min(w - x), 2, if i % 3 != 0 { ICE } else { SNOW });
                b.put(x + 2, 10, 4.min(w - x - 2), 2, if i % 3 == 1 { SNOW } else { ICE });
            }
            b.put(0, 0, w, 1, SNOW);
            for x in [0, w - 2] {
                b.put(x, 3, 2, 2, ICE);
                b.put(x, 6, 2, 2, SNOW);
            }
            for (i, long) in [3, 2, 1, 3, 1, 2, 3, 1].into_iter().enumerate() {
                let x = 2 + (i as f32 * (w - 5) as f32 / 7.0).round() as i32;
                b.put(x, 12, 1, long, CYAN);
                b.put(x + 1, 12, 1, long - 1, ICE);
            }
        }
        Item::FrameSnow => {
            b.put(0, 0, w, h, 0x7a4a2e);
            for i in 0..w * 3 / 2 {
                b.put(i * 17 % w, 4 + i * 7 % 11, 1, 1, if i % 3 != 0 { 0x93603c } else { 0x5b341f });
            }
            b.put(2, 4, w - 4, 8, 0x130d14);
            b.put(0, 0, w, 2, SNOW);
            for x in 0..w {
                let deep = [1, 2, 2, 1, 3, 1, 1, 2, 1, 3, 2, 1][x as usize % 12];
                b.put(x, 2, 1, deep, if deep > 2 { 0xcfe2ff } else { SNOW });
            }
            b.faint(2, 4, w - 4, 1, 0x130d14, 0.35);
        }
        // The first frame there was.
        _ => {
            b.ring(0, 1, w, h - 2, VIOLET);
            b.ring(2, 3, w - 4, h - 6, MINT);
        }
    }
}

fn campfire(b: &mut Blocks, w: i32, h: i32, t: f32) {
    const LOG: u32 = 0x8a4f2c;
    const BARK: u32 = 0x5e331c;
    b.put(1, 3, w - 2, h - 4, 0x1c0f0c);
    for x in 1..w - 1 {
        let n = (x as f32 * 1.7 + t * 5.0).sin() + (x as f32 * 0.9 - t * 3.1).sin();
        for i in 0..(1.3 + n * 0.9).round() as i32 {
            b.put(x, 2 - i, 1, 1, [GOLD, AMBER, FIRE][i.min(2) as usize]);
        }
    }
    b.put(0, 3, w, 1, WOOD);
    b.put(0, h - 2, w, 2, LOG);
    b.put(0, h - 2, w, 1, WOOD);
    for (x, lit) in [(0, 0), (w - 2, w - 1)] {
        b.put(x, 3, 2, h - 3, LOG);
        b.put(lit, 3, 1, h - 3, WOOD);
        b.put(x, 6, 2, 1, BARK);
        b.put(x, 10, 2, 1, BARK);
    }
    for x in (4..w - 3).step_by(6) {
        b.put(x, h - 1, 2, 1, BARK);
    }
}

fn dragon(b: &mut Blocks, w: i32, h: i32, t: f32) {
    const EDGE: u32 = 0x8e93a8;
    const JOINT: u32 = 0x2a2b39;
    b.put(0, 2, w, h - 2, 0x3b3d4d);
    for x in (0..w).step_by(4) {
        b.put(x, 0, 2.min(w - x), 2, EDGE);
    }
    b.put(0, 2, w, 1, EDGE);
    for (i, y) in (3..h).step_by(3).enumerate() {
        b.put(0, y + 2, w, if y + 2 < h { 1 } else { 0 }, JOINT);
        for x in (if i % 2 == 1 { 3 } else { 6 }..w).step_by(7) {
            b.put(x, y, 1, 2, JOINT);
        }
    }
    b.put(9, 4, w - 12, 8, 0x0d0e18);
    b.ring(9, 4, w - 12, 8, GOLD);
    let eye = if t % 5.0 > 0.25 { [".mmmmm.", "mmgmgmm", "mgglggm", "mmglgmm", ".mmmmm."] } else { [".......", "mmmmmmm", "mmmmmmm", ".......", "......."] };
    b.picture(1, 5, eye, false, |l| match l {
        'm' => 0x2bb39a,
        'g' => GOLD,
        _ => 0x0a1030,
    });
}

fn kraken(b: &mut Blocks, w: i32, h: i32, t: f32) {
    const ARM: [&str; 12] = ["..ppp..", ".pp.pp.", ".p...p.", ".p..pp.", ".pp....", "..pp...", "...pp..", "...ppp.", "..pppp.", ".ppppp.", "pppppp.", "pppppp."];
    b.put(1, 1, w - 2, h - 2, 0x06303a);
    b.put(1, 9, w - 2, 5, 0x04222c);
    b.ring(0, 0, w, h, 0x2fd6c0);
    let up = (t * 2.0) as i32 % 2;
    let root = Some(ARM[11]);
    b.picture(0, 3 - up, ARM.into_iter().chain(root.filter(|_| up == 1)), false, |_| PINK);
    b.picture(w - 7, 2 + up, ARM.into_iter().chain(root.filter(|_| up == 0)), true, |_| PINK);
    for (x, y) in [(2, 11), (3, 13), (w - 4, 11), (w - 5, 13)] {
        b.put(x, y, 1, 1, 0xffd0ea);
    }
    b.faint((w as f32 * 0.4) as i32, 12 - (t * 2.0) as i32 % 4, 1, 1, CYAN, 0.7);
}

fn aurora(b: &mut Blocks, w: i32, h: i32, t: f32) {
    b.put(1, 2, w - 2, h - 3, 0x0a1238);
    let light = |x: i32| match ((x as f32 / w as f32 * 5.0 + t * 0.9).sin() + 1.0) / 2.0 {
        k if k < 0.25 => MINT,
        k if k < 0.75 => CYAN,
        _ => VIOLET,
    };
    for x in 0..w {
        let along = x as f32;
        let long = 1 + (1.0 + (along * 0.45 + t * 1.6).sin() + 0.6 * (along * 0.21 - t).sin()).round() as i32;
        let color = light(x);
        b.put(x, 2, 1, 1, color);
        for i in 1..=long {
            b.faint(x, 2 + i, 1, 1, color, 0.5 / i as f32);
        }
        if long > 2 {
            b.faint(x, 1, 1, 1, color, 0.8);
        }
        if long > 3 || long > 2 && x % 3 == 0 {
            b.faint(x, 0, 1, 1, color, 0.5);
        }
        b.put(x, h - 1, 1, 1, light(w - x));
    }
    b.put(0, 2, 1, h - 2, light(0));
    b.put(w - 1, 2, 1, h - 2, light(w));
}

/// Where a frame's picture is while no name goes with it (Admin's list).
pub fn paint_sample(painter: &Painter, rect: Rect, item: Item) {
    Tag::small(painter, item, "Ab", rect.size()).paint_in_middle(painter, rect.center(), None);
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::{self, pos2};

    /// Runs `check` where words can be measured.
    fn with_painter(check: impl Fn(&Painter)) {
        let ctx = egui::Context::default();
        crate::setup(&ctx);
        for _ in 0..2 {
            ctx.run_ui(Default::default(), |ui| check(ui.painter())).textures_delta.clear();
        }
    }

    #[test]
    fn every_frame_stays_in_its_plate_whatever_the_moment() {
        for item in ALL.into_iter().chain([Item::TagFrame]) {
            assert!(item.is_frame());
            for wide in [22, 31, 48, 77] {
                for tenth in 0..70 {
                    let mut b = Blocks { mesh: Mesh::default(), min: pos2(0.0, 0.0), block: 1.0 };
                    draw(item, &mut b, wide, HIGH, tenth as f32 / 10.0);
                    let plate = Rect::from_min_size(pos2(0.0, 0.0), vec2(wide as f32, HIGH as f32));
                    assert!(b.mesh.vertices.iter().all(|v| plate.contains(v.pos)), "{item:?}, {wide} wide, at {tenth}");
                }
            }
        }
    }

    #[test]
    fn a_name_of_any_length_fits_and_can_be_read() {
        with_painter(|painter| {
            for item in ALL.into_iter().chain([Item::TagFrame]) {
                for name in ["Bo", "Biscuit", "Bartholomew Snowdrop"] {
                    for room in [vec2(120.0, 44.0), vec2(95.0, 34.0), vec2(300.0, 90.0)] {
                        let tag = Tag::fitted(painter, item, name, room);
                        assert!(tag.size().x <= room.x + 0.5 && tag.size().y <= room.y + 0.5, "{item:?} {name} {room:?}: {:?}", tag.size());
                        assert!(tag.block * TEXT >= LEAST_TEXT - 0.01);
                    }
                }
            }
        });
    }
}

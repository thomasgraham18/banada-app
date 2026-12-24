//! Whiteout's cards: doorways, each looking out at its own weather. The owner's
//! approved drawing (`art()`) number for number, on its 100 by 150 units.
//!
//! A card is put together once for each size and kept as a texture (the sky and
//! land, then an action's 3D sticker, then the foot and its words), so a frame
//! only places it. The cards are night scenes in every theme, like the table.

use banada_core::{
    buddy::{Buddy, Glow, Species},
    games_cards::{Card, Face, COLOURS},
};
use eframe::egui::{Color32, Painter, Rect};
use resvg::tiny_skia::{FilterQuality, Pixmap, PixmapPaint, Transform};

use crate::{
    buddy::Dressed,
    buddy3d,
    sprite::{self, hex, Play, Pose},
    sticker::Sticker,
};

/// The colour families, and what each is called.
pub const NAMES: [&str; COLOURS as usize] = ["Glacier", "Aurora", "Lantern", "Dusk"];
pub const INKS: [Color32; COLOURS as usize] =
    [Color32::from_rgb(0x7f, 0xf0, 0xff), Color32::from_rgb(0x5e, 0xf2, 0xc2), Color32::from_rgb(0xff, 0xb3, 0x6b), Color32::from_rgb(0xb4, 0x9c, 0xff)];
/// Each family's sky, from the top down.
const SKY: [[&str; 2]; 4] = [["#0d2c55", "#2f86b4"], ["#0b2b3c", "#1f7a68"], ["#3a1d3c", "#b0603f"], ["#1b1450", "#6a4bb8"]];
/// Each family's mark, on 24 units: a snowflake, a wave, a flame, a crescent,
/// so that colours differ by shape too.
const SIGN: [&str; 4] = [
    "M12 2V22M3.3 7L20.7 17M3.3 17L20.7 7M9 3.5L12 6.5L15 3.5M9 20.5L12 17.5L15 20.5",
    "M2 8C7 2 11 13 22 6M2 14C7 8 11 19 22 12M2 20C7 14 11 25 22 18",
    "M12 2C13 7 18 9 18 15A6 6 0 0 1 6 15C6 12 8 11 9 8C10 10 11 10 12 2Z",
    "M15 3Q5 5 5 13Q6 21 14 21.5Q19 21 20.5 17Q12 18 11.5 11Q11.5 6 15 3Z",
];
const LAND: [&str; 4] = ["M0 98L18 72L30 86L52 56L70 84L84 70L100 92V150H0Z", "M0 90Q28 74 52 88T100 82V150H0Z", "M0 92Q24 82 50 90T100 86V150H0Z", "M0 94Q34 76 62 90T100 84V150H0Z"];
/// Where the marks hang in the sky: as many as the number says.
const HANG: [&[[f32; 2]]; 8] = [
    &[[50.0, 52.0]],
    &[[34.0, 50.0], [66.0, 50.0]],
    &[[50.0, 28.0], [32.0, 62.0], [68.0, 62.0]],
    &[[34.0, 34.0], [66.0, 34.0], [34.0, 66.0], [66.0, 66.0]],
    &[[33.0, 33.0], [67.0, 33.0], [50.0, 50.0], [33.0, 68.0], [67.0, 68.0]],
    &[[34.0, 30.0], [66.0, 30.0], [34.0, 50.0], [66.0, 50.0], [34.0, 70.0], [66.0, 70.0]],
    &[[50.0, 20.0], [30.0, 38.0], [70.0, 38.0], [50.0, 48.0], [30.0, 64.0], [70.0, 64.0], [50.0, 74.0]],
    &[[37.0, 22.0], [63.0, 22.0], [25.0, 43.0], [50.0, 43.0], [75.0, 43.0], [25.0, 66.0], [50.0, 66.0], [75.0, 66.0]],
];
/// The doorway every card is.
const ARCH: &str = "M3 48C3 -14 97 -14 97 48V139Q97 147 89 147H11Q3 147 3 139Z";
const WARM: &str = "#fff3e0";

/// What an action card says: its name, and what it does in plain words.
pub fn words(face: Face) -> (&'static str, &'static str) {
    match face {
        Face::Number(_) => ("", ""),
        Face::Slip => ("Slip", "next one skips"),
        Face::Windshift => ("Windshift", "other way round"),
        Face::Snowball => ("Snowball", "next draws 2"),
        Face::Sky => ("Aurora Sky", "pick a colour"),
        Face::Blizzard => ("Blizzard", "next draws 4"),
        Face::SledSwap => ("Sled Swap", "swap hands"),
        Face::WalrusSays => ("Walrus Says", "others draw 1"),
    }
}

/// The narrowest an action card can be and still say what it does in words
/// large enough to read; narrower, it shows its name alone, large.
pub const SAYS_FROM: f32 = 100.0;

fn sign(colour: usize, x: f32, y: f32, size: f32, ink: &str, width: f32) -> String {
    format!(
        r#"<g transform="translate({} {}) scale({})" fill="none" stroke="{ink}" stroke-width="{width}" stroke-linecap="round" stroke-linejoin="round"><path d="{}"/></g>"#,
        x - size / 2.0,
        y - size / 2.0,
        size / 24.0,
        SIGN[colour]
    )
}

/// The gradients a face asks for: a family's sky, the night of a card with
/// every colour, and the four colours round its edge.
fn defs() -> String {
    let mut out = String::from("<defs>");
    for (i, [top, low]) in SKY.iter().enumerate() {
        out += &format!(r#"<linearGradient id="k{i}" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="{top}"/><stop offset=".72" stop-color="{low}"/></linearGradient>"#);
    }
    out += r#"<linearGradient id="k9" x1="0" y1="0" x2="1" y2="1">"#;
    for (i, ink) in INKS.iter().enumerate() {
        out += &format!(r#"<stop offset="{}" stop-color="{}"/>"#, i as f32 / 3.0, hex(*ink));
    }
    out + &format!(r##"</linearGradient><linearGradient id="k8" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#0a1233"/><stop offset=".7" stop-color="#274a86"/></linearGradient><clipPath id="arch"><path d="{ARCH}"/></clipPath></defs>"##)
}

/// Behind the 3D picture: the sky, the land, and a number's marks.
fn sky(card: Card) -> String {
    let colour = card.colour.map(|c| usize::from(c % COLOURS));
    let mut s = format!(r#"{}<g clip-path="url(#arch)"><rect width="100" height="150" fill="url(#k{})"/>"#, defs(), colour.unwrap_or(8));
    match (card.face, colour) {
        (Face::Sky, _) => {
            for (i, ink) in INKS.iter().enumerate() {
                let k = i as f32;
                s += &format!(
                    r#"<path d="M-5 {}C25 {} 45 {} 105 {}V{}C45 {} 25 {} -5 {}Z" fill="{}" fill-opacity=".62"/>"#,
                    30.0 + k * 16.0,
                    8.0 + k * 16.0,
                    58.0 + k * 14.0,
                    20.0 + k * 17.0,
                    40.0 + k * 17.0,
                    78.0 + k * 14.0,
                    28.0 + k * 16.0,
                    52.0 + k * 16.0,
                    hex(*ink)
                );
            }
        }
        (Face::Slip | Face::Windshift | Face::Snowball, Some(1)) => {
            s += r##"<path d="M0 44C30 22 50 66 100 34V54C50 86 30 42 0 64Z" fill="#5ef2c2" fill-opacity=".4"/>"##;
        }
        _ => {}
    }
    let (land, ink, alpha) = colour.map_or((1, "#dfeaff".to_owned(), 0.3), |c| (c, hex(INKS[c]), 0.28));
    s += &format!(r#"<path d="{}" fill="{ink}" fill-opacity="{alpha}"/>"#, LAND[land]);
    if let (Face::Number(n), Some(c)) = (card.face, colour) {
        let marks = HANG[usize::from(n.clamp(1, 8)) - 1];
        let size = match n {
            0 | 1 => 40.0,
            2 | 3 => 25.0,
            4..=6 => 20.0,
            _ => 17.0,
        };
        for [x, y] in marks {
            s += &sign(c, *x, *y, size, "#fff8ea", 2.3);
        }
    }
    s + "</g>"
}

/// In front of the picture: the doorstep with the number (or the name) and the
/// edge. The number stands at the left, to be read when cards overlap.
fn step(card: Card, says: bool) -> String {
    let colour = card.colour.map(|c| usize::from(c % COLOURS));
    let ink = colour.map_or_else(|| "url(#k9)".to_owned(), |c| hex(INKS[c]));
    let mut s = format!(r#"{}<g clip-path="url(#arch)">"#, defs());
    if card.face == Face::Blizzard {
        s += r##"<g stroke="#ffffff" stroke-width="2.4" stroke-linecap="round" stroke-opacity=".85">"##;
        for i in 0..26 {
            s += &format!(r#"<path d="M{} {}l-9 6"/>"#, (i * 37) % 104, 6 + (i * 53) % 92);
        }
        s += "</g>";
    }
    if card.face == Face::Slip {
        s += r##"<path d="M8 92H54M20 98H70" stroke="#ffffff" stroke-opacity=".7" stroke-width="2.4" stroke-linecap="round"/>"##;
    }
    s += &format!(r##"<path d="M0 102H100V150H0Z" fill="#090f2b"/><path d="M0 102H100" stroke="{ink}" stroke-width="2.2"/></g><path d="{ARCH}" fill="none" stroke="{ink}" stroke-width="3.4"/>"##);
    let word = |words: &str, x: f32, y: f32, size: f32, weight: u16, fill: &str| format!(r#"<text x="{x}" y="{y}" font-family="DM Sans" font-weight="{weight}" font-size="{size}" fill="{fill}">{}</text>"#, sprite::escape(words));
    if let Face::Number(n) = card.face {
        s += &word(&n.to_string(), 11.0, 139.0, 43.0, 700, WARM);
        if let Some(c) = colour {
            s += &sign(c, 76.0, 124.0, 27.0, &hex(INKS[c]), 2.2);
        }
        return s;
    }
    let (name, does) = words(card.face);
    if says {
        let size = match name.len() {
            11.. => 14.4,
            9 | 10 => 15.4,
            _ => 17.0,
        };
        s += &word(name, 9.0, 121.0, size, 700, WARM);
        s += &word(does, 9.0, 138.0, if does.len() > 14 { 11.0 } else { 12.0 }, 500, "#cdd7fb");
    } else if let Some((first, second)) = name.split_once(' ') {
        s += &word(first, 9.0, 119.0, 17.5, 700, WARM);
        s += &word(second, 9.0, 137.0, 17.5, 700, WARM);
    } else {
        s += &word(name, 9.0, 133.0, 18.5, 700, WARM);
    }
    s
}

/// A square picture to stand on a card, premultiplied.
fn pixmap(rgba: Vec<u8>, w: u32, h: u32) -> Option<Pixmap> {
    Pixmap::from_vec(rgba, resvg::tiny_skia::IntSize::from_wh(w, h)?)
}

/// Half the size, each pixel the mean of four: so that a large picture comes
/// down smoothly.
fn halve(from: &Pixmap) -> Option<Pixmap> {
    let (w, h) = (from.width() / 2, from.height() / 2);
    let mut to = Pixmap::new(w.max(1), h.max(1))?;
    let (wide, data) = (from.width() as usize, from.data());
    for y in 0..h as usize {
        for x in 0..w as usize {
            for c in 0..4 {
                let at = |dx: usize, dy: usize| u16::from(data[((2 * y + dy) * wide + 2 * x + dx) * 4 + c]);
                to.data_mut()[(y * w as usize + x) * 4 + c] = ((at(0, 0) + at(1, 0) + at(0, 1) + at(1, 1)) / 4) as u8;
            }
        }
    }
    Some(to)
}

/// `picture` fitted into a box of the card's units (its shape kept, in the
/// middle), then turned clockwise by `turn` degrees about (50, 58).
fn lay(card: &mut Pixmap, mut picture: Pixmap, [x, y, side]: [f32; 3], turn: f32) {
    let unit = card.width() as f32 / 100.0;
    let wide = side * unit;
    while picture.width().max(picture.height()) as f32 > 2.0 * wide {
        let Some(half) = halve(&picture) else { break };
        picture = half;
    }
    let (w, h) = (picture.width() as f32, picture.height() as f32);
    let k = wide / w.max(h);
    let at = Transform::from_row(k, 0.0, 0.0, k, x * unit + (wide - w * k) / 2.0, y * unit + (wide - h * k) / 2.0);
    let at = at.post_rotate_at(turn, 50.0 * unit, 58.0 * unit);
    let paint = PixmapPaint { quality: FilterQuality::Bilinear, ..PixmapPaint::default() };
    card.draw_pixmap(0, 0, picture.as_ref(), &paint, at, None);
}

fn sticker(what: Sticker) -> Option<Pixmap> {
    let picture = eframe::icon_data::from_png_bytes(what.png()).ok()?;
    let mut rgba = picture.rgba;
    for p in rgba.as_chunks_mut::<4>().0 {
        let a = u16::from(p[3]);
        *p = [p[0], p[1], p[2], 255].map(|c| (u16::from(c) * a / 255) as u8);
    }
    pixmap(rgba, picture.width, picture.height)
}

/// The penguin of "Slip": the penguin buddy, from its own model, cut to what
/// shows of it.
fn penguin(side: u32) -> Option<Pixmap> {
    let d = Dressed::plain(Buddy { species: Species::Penguin, glow: Glow::Cyan, accent: Glow::Amber, ..Buddy::of("whiteout") });
    let (rgba, _) = buddy3d::picture(&d, side, false, Some((Play::Idle, 0.0)))?;
    let side = side as usize;
    let shows = |x: usize, y: usize| rgba[(y * side + x) * 4 + 3] > 8;
    let left = (0..side).find(|&x| (0..side).any(|y| shows(x, y)))?;
    let right = (0..side).rfind(|&x| (0..side).any(|y| shows(x, y)))?;
    let top = (0..side).find(|&y| (0..side).any(|x| shows(x, y)))?;
    let bottom = (0..side).rfind(|&y| (0..side).any(|x| shows(x, y)))?;
    let (w, h) = (right - left + 1, bottom - top + 1);
    let cut = (top..=bottom).flat_map(|y| rgba[(y * side + left) * 4..(y * side + left + w) * 4].iter().copied()).collect();
    pixmap(cut, w as u32, h as u32)
}

/// The 3D picture of an action card on its sky.
fn stand(card: &mut Pixmap, face: Face) {
    let (what, spot) = match face {
        Face::Windshift => (Sticker::VaneFish, [9.0, 22.0, 82.0]),
        Face::Snowball => (Sticker::Snowballs, [10.0, 26.0, 80.0]),
        Face::Blizzard => (Sticker::Hut, [12.0, 36.0, 76.0]),
        Face::SledSwap => (Sticker::Sled, [7.0, 34.0, 86.0]),
        Face::WalrusSays => (Sticker::SnowWalrus, [12.0, 14.0, 76.0]),
        Face::Slip => {
            // Drawn larger than shown: the model has air round it.
            if let Some(p) = penguin(card.width() * 2) {
                lay(card, p, [14.0, 18.0, 72.0], 62.0);
            }
            return;
        }
        Face::Number(_) | Face::Sky => return,
    };
    if let Some(picture) = sticker(what) {
        lay(card, picture, spot, 0.0);
    }
}

fn over(base: &mut [u8], top: &[u8]) {
    for (to, from) in base.as_chunks_mut::<4>().0.iter_mut().zip(top.as_chunks::<4>().0) {
        for (t, f) in to.iter_mut().zip(from) {
            *t = f.saturating_add((u16::from(*t) * u16::from(255 - from[3]) / 255) as u8);
        }
    }
}

const VIEW: [f32; 4] = [0.0, 0.0, 100.0, 150.0];

/// The whole face as pixels.
fn pixels(card: Card, says: bool, size: [u32; 2]) -> Option<Vec<u8>> {
    let mut out = pixmap(sprite::render(VIEW, &sky(card), size)?, size[0], size[1])?;
    stand(&mut out, card.face);
    let mut out = out.take();
    over(&mut out, &sprite::render(VIEW, &step(card, says), size)?);
    Some(out)
}

/// As CSS `brightness(.42) saturate(.75)`: a card that can't be played now.
fn darken(rgba: &mut [u8]) {
    for p in rgba.as_chunks_mut::<4>().0 {
        let grey = 0.21 * f32::from(p[0]) + 0.72 * f32::from(p[1]) + 0.07 * f32::from(p[2]);
        for c in &mut p[..3] {
            *c = ((grey + (f32::from(*c) - grey) * 0.75) * 0.42) as u8;
        }
    }
}

/// A card face up in `rect` (two to three). `dim`: it can't be played now.
pub fn paint_card(painter: &Painter, rect: Rect, card: Card, dim: bool, pose: Pose) {
    // The panel's and the hand's cards of one size share a picture.
    let says = rect.width() >= SAYS_FROM;
    let key = format!("whiteout/{:?}/{:?}/{says}{dim}", card.colour, card.face);
    sprite::paint_pixels(painter, &key, 0.0, rect, pose, |size| {
        let mut rgba = pixels(card, says, size)?;
        if dim {
            darken(&mut rgba);
        }
        Some(rgba)
    });
}

/// A card face down: a little igloo in a doorway.
pub fn paint_back(painter: &Painter, rect: Rect, pose: Pose) {
    sprite::paint_fixed(painter, "whiteout/back", VIEW, 0.0, rect, pose, |_| {
        format!(
            r##"<path d="{ARCH}" fill="#0d1034" stroke="#8d7bd6" stroke-width="2.5"/><path d="M12 50C12 -2 88 -2 88 50V138H12Z" fill="none" stroke="#8d7bd6" stroke-opacity=".4" stroke-width="1.5"/><path d="M24 96A26 26 0 0 1 76 96M20 96H80M52 96V90A7 7 0 0 1 66 90V96M31 80H69M50 70V80" fill="none" stroke="#b49cff" stroke-width="2.4" stroke-linecap="round"/>"##
        )
    });
}

/// One of the four colours to choose from: its sky, its mark and its name.
pub fn paint_choice(painter: &Painter, rect: Rect, colour: u8, pose: Pose) {
    let c = usize::from(colour % COLOURS);
    sprite::paint_fixed(painter, &format!("whiteout/choice/{c}"), VIEW, 0.0, rect, pose, |_| {
        let ink = hex(INKS[c]);
        format!(
            r##"{}<g clip-path="url(#arch)"><rect width="100" height="150" fill="url(#k{c})"/><path d="{}" fill="{ink}" fill-opacity=".3"/></g>{}<path d="{ARCH}" fill="none" stroke="{ink}" stroke-width="3.4"/><text x="50" y="136" text-anchor="middle" font-family="DM Sans" font-weight="700" font-size="18" fill="{WARM}">{}</text>"##,
            defs(),
            LAND[c],
            sign(c, 50.0, 60.0, 48.0, "#fff8ea", 2.0),
            NAMES[c]
        )
    });
}

/// The soft shadow under a card, or with `lit` the warm glow round a picked one.
pub fn paint_halo(painter: &Painter, rect: Rect, lit: bool, pose: Pose) {
    let (key, ink, alpha, down, blur) = if lit { ("whiteout/glow", WARM, 0.65, 0.0, 8.0) } else { ("whiteout/shadow", "#020615", 0.6, 6.0, 5.0) };
    sprite::paint_fixed(painter, key, VIEW, rect.width() * 0.3, rect, pose, |_| {
        format!(
            r##"<filter id="soft" filterUnits="userSpaceOnUse" x="-30" y="-30" width="160" height="210"><feGaussianBlur stdDeviation="{blur}"/></filter><path d="{ARCH}" transform="translate(0 {down})" fill="{ink}" fill-opacity="{alpha}" filter="url(#soft)"/>"##
        )
    });
}

/// A family's mark alone, filling `rect`.
pub fn paint_sign(painter: &Painter, rect: Rect, colour: u8) {
    let c = usize::from(colour % COLOURS);
    sprite::paint_fixed(painter, &format!("whiteout/sign/{c}"), [0.0, 0.0, 24.0, 24.0], 1.0, rect, Pose::default(), |_| sign(c, 12.0, 12.0, 24.0, &hex(INKS[c]), 2.2));
}

#[cfg(test)]
mod tests {
    use super::*;
    use banada_core::games_cards::deck;

    /// Every card of the deck comes out as a picture, its 3D picture on it.
    /// `BANADA_WHITEOUT_SHEET=<file.png> cargo test -p banada-ui whiteout` also
    /// writes them all side by side, to look at.
    #[test]
    fn every_card_is_drawn() {
        let size = [200, 300];
        let mut cards = deck();
        cards.dedup();
        cards.sort_by_key(|c| (c.colour, format!("{:?}", c.face)));
        cards.dedup();
        let wide = 11;
        let rows = cards.len().div_ceil(wide) as u32;
        let mut sheet = Pixmap::new(wide as u32 * size[0], rows * size[1]).unwrap();
        for (i, card) in cards.iter().enumerate() {
            let rgba = pixels(*card, true, size).unwrap();
            assert!(rgba.iter().any(|&b| b > 0), "{card:?}");
            if !matches!(card.face, Face::Number(_) | Face::Sky) {
                let mut with = pixmap(sprite::render(VIEW, &sky(*card), size).unwrap(), size[0], size[1]).unwrap();
                let bare = with.data().to_vec();
                stand(&mut with, card.face);
                assert_ne!(bare, with.data(), "no picture on {card:?}");
            }
            let picture = pixmap(rgba, size[0], size[1]).unwrap();
            let (x, y) = ((i % wide) as u32 * size[0], (i / wide) as u32 * size[1]);
            sheet.draw_pixmap(x as i32, y as i32, picture.as_ref(), &PixmapPaint::default(), Transform::identity(), None);
        }
        if let Ok(path) = std::env::var("BANADA_WHITEOUT_SHEET") {
            sheet.save_png(path).unwrap();
        }
    }
}

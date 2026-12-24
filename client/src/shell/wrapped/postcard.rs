//! The postcard: one fixed-size picture, written as SVG and drawn by
//! `kit::sprite` in the app's own fonts. Every name on it is shortened to fit
//! and escaped. There is deliberately no field for shells, or for help,
//! repairs and PC checks.

use banada_core::buddy::Stage;
use banada_ui::{
    buddy::{self as art, Dressed},
    buddy3d, sprite,
};

use super::{count, metres, time_played};
use crate::services::year::FirstWinter;

/// The size the picture is designed at, and how many pixels it comes out.
const VIEW: [f32; 2] = [640.0, 400.0];
pub const SIZE: [u32; 2] = [1280, 800];
/// Longest names on it, in characters (they are also fitted by width).
const NAME: usize = 16;
const PACK: usize = 24;

const GROUND: &str = "#070b1f";
const CYAN: &str = "#7ff0ff";
const CORAL: &str = "#ff6a5c";
const MINT: &str = "#5ef2c2";
const AMBER: &str = "#ffb36b";
const VIOLET: &str = "#b49cff";
const WARM: &str = "#fff3e0";
const TEXT: &str = "#dfe8ff";
const MUTED: &str = "#8a96c8";

const MONO: &str = "DM Mono";
const SANS: &str = "DM Sans";
const SCRIPT: &str = "Yellowtail";

/// Which lines go on it, by the player's choice. Friends' names are off until
/// asked for.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Lines {
    pub name: bool,
    pub days: bool,
    pub played: bool,
    pub games: bool,
    pub pets: bool,
    pub friends: bool,
}

impl Default for Lines {
    fn default() -> Self {
        Lines {
            name: true,
            days: true,
            played: true,
            games: true,
            pets: true,
            friends: false,
        }
    }
}

/// All that can ever be on it.
#[derive(Clone, PartialEq, Debug)]
pub struct Data {
    pub buddy_name: String,
    /// The player's first name, when signed in.
    pub player: Option<String>,
    pub dressed: Dressed,
    pub days: u32,
    /// Minutes.
    pub played: u32,
    pub top_pack: Option<String>,
    pub best: u32,
    pub nights: u32,
    pub pets: u32,
    pub hats: u32,
    /// In the alphabet's order.
    pub friends: Vec<String>,
}

/// A name as it can go on the picture: only characters the fonts have (the
/// PC's own fonts are never used), no control characters, and not too long.
pub fn tidy(name: &str, longest: usize) -> String {
    let kept: String = name
        .chars()
        .map(|c| if c.is_whitespace() { ' ' } else { c })
        .filter(|c| matches!(u32::from(*c), 0x20..=0x7e | 0xa1..=0x17f | 0x2018..=0x201d | 0x2026))
        .collect();
    let words = kept.split_whitespace().collect::<Vec<_>>().join(" ");
    if words.chars().count() <= longest {
        words
    } else {
        format!(
            "{}\u{2026}",
            words
                .chars()
                .take(longest - 1)
                .collect::<String>()
                .trim_end()
        )
    }
}

/// `words` cut down until they are no wider than `room`.
fn fit(words: &str, family: &str, weight: u16, size: f32, room: f32) -> String {
    let mut out = words.to_owned();
    let mut keep = words.chars().count();
    while keep > 1 && sprite::text_width(&out, family, weight, size) > room {
        keep -= 1;
        out = format!(
            "{}\u{2026}",
            words.chars().take(keep).collect::<String>().trim_end()
        );
    }
    out
}

impl Data {
    pub fn new(
        winter: &FirstWinter,
        buddy_name: &str,
        player: Option<String>,
        dressed: Dressed,
        friends: Vec<String>,
    ) -> Data {
        Data {
            buddy_name: tidy(buddy_name, NAME),
            player: player.map(|p| tidy(&p, NAME)).filter(|p| !p.is_empty()),
            dressed,
            days: winter.days,
            played: winter.played,
            top_pack: winter
                .packs
                .iter()
                .max_by_key(|(_, m)| **m)
                .map(|(p, _)| tidy(p, PACK))
                .filter(|p| !p.is_empty()),
            best: winter.best,
            nights: winter.nights_cleared,
            pets: winter.pets,
            hats: u32::try_from(winter.hats.len()).unwrap_or(0),
            friends: friends
                .iter()
                .map(|f| tidy(f, NAME))
                .filter(|f| !f.is_empty())
                .collect(),
        }
    }
}

struct Text<'a> {
    at: (f32, f32),
    family: &'a str,
    weight: u16,
    size: f32,
    color: &'a str,
    spacing: f32,
    anchor: &'a str,
    glow: &'a str,
}

impl Default for Text<'_> {
    fn default() -> Self {
        Text {
            at: (0.0, 0.0),
            family: SANS,
            weight: 400,
            size: 14.0,
            color: TEXT,
            spacing: 0.0,
            anchor: "start",
            glow: "",
        }
    }
}

impl Text<'_> {
    fn draw(self, svg: &mut String, words: &str) {
        let Text {
            at: (x, y),
            family,
            weight,
            size,
            color,
            spacing,
            anchor,
            glow,
        } = self;
        let filter = if glow.is_empty() {
            String::new()
        } else {
            format!(r#" filter="url(#{glow})""#)
        };
        svg.push_str(&format!(
            r#"<text x="{x}" y="{y}" font-family="{family}" font-weight="{weight}" font-size="{size}" fill="{color}" letter-spacing="{spacing}" text-anchor="{anchor}"{filter}>{}</text>"#,
            sprite::escape(words)
        ));
    }
}

/// The friends' line, on at most two lines. Nobody is counted: what doesn't
/// fit is "and others".
fn friend_lines(friends: &[String], room: f32) -> Vec<String> {
    let wide = |words: &str| sprite::text_width(words, SANS, 400, 13.0);
    let mut lines = vec!["With".to_owned()];
    for (i, friend) in friends.iter().enumerate() {
        let last = i + 1 == friends.len();
        let lead = match (i, last) {
            (0, _) => " ",
            (_, true) => " and ",
            _ => ", ",
        };
        let line = lines.last_mut().expect("there is a line");
        let longer = format!("{line}{lead}{friend}");
        if wide(&longer) <= room - 90.0 || (last && wide(&longer) <= room) {
            *line = longer;
        } else if lines.len() < 2 {
            lines
                .last_mut()
                .expect("there is a line")
                .push_str(if lead == ", " { "," } else { "" });
            lines.push(format!(
                "{}{friend}",
                if lead == " and " { "and " } else { "" }
            ));
        } else {
            lines
                .last_mut()
                .expect("there is a line")
                .push_str(" and others");
            break;
        }
    }
    lines
}

/// The whole picture as SVG. The same input gives the same text.
pub fn svg(data: &Data, lines: Lines) -> String {
    let [w, h] = VIEW;
    let mut out = String::from("<defs>");
    for (id, color) in [
        ("cyan", CYAN),
        ("coral", CORAL),
        ("mint", MINT),
        ("amber", AMBER),
        ("violet", VIOLET),
    ] {
        out.push_str(&format!(
            r#"<filter id="{id}" filterUnits="userSpaceOnUse" x="0" y="0" width="{w}" height="{h}" color-interpolation-filters="sRGB"><feDropShadow dx="0" dy="0" stdDeviation="3.5" flood-color="{color}" flood-opacity="0.8"/></filter>"#
        ));
    }
    out.push_str(&format!(
        r#"</defs><rect width="{w}" height="{h}" fill="{GROUND}"/><rect x="10" y="10" width="620" height="380" fill="none" stroke="{CYAN}" stroke-opacity="0.6" filter="url(#cyan)"/>"#
    ));
    let t = Text::default;
    Text {
        at: (32.0, 58.0),
        family: SCRIPT,
        size: 38.0,
        color: WARM,
        glow: "coral",
        ..t()
    }
    .draw(&mut out, "Banada");
    Text {
        at: (608.0, 46.0),
        family: MONO,
        size: 12.0,
        color: AMBER,
        spacing: 3.0,
        anchor: "end",
        ..t()
    }
    .draw(&mut out, "WRAPPED \u{b7} 2026");

    let d = data.dressed;
    let left = 200.0;
    let room = 608.0 - left;
    let who = match data.player.as_deref().filter(|_| lines.name) {
        Some(player) => format!("{player} & {}", data.buddy_name),
        None => data.buddy_name.clone(),
    }
    .to_uppercase();
    let who = fit(&who, MONO, 400, 14.0, room / 1.25);
    Text {
        at: (left, 112.0),
        family: MONO,
        size: 14.0,
        color: MINT,
        spacing: 2.0,
        ..t()
    }
    .draw(&mut out, &who);
    Text {
        at: (left, 164.0),
        family: SCRIPT,
        size: 50.0,
        color: WARM,
        glow: "coral",
        ..t()
    }
    .draw(&mut out, "The First Winter");
    if lines.days && data.days > 0 {
        let words = format!("{} at the igloo.", count(data.days, "day", "days"));
        Text {
            at: (left, 196.0),
            size: 16.0,
            ..t()
        }
        .draw(&mut out, &words);
    }

    let mut stats: Vec<(String, &str, &str, &str)> = Vec::new();
    if lines.played && data.played > 0 {
        stats.push((time_played(data.played), "PLAYED", CYAN, "cyan"));
    }
    if let Some(pack) = data.top_pack.as_ref().filter(|_| lines.played) {
        stats.push((pack.clone(), "TOP PACK", MINT, "mint"));
    }
    if lines.games && data.best > 0 {
        stats.push((metres(data.best), "BEST SLIDE", AMBER, "amber"));
    }
    if lines.games && data.nights > 0 {
        stats.push((data.nights.to_string(), "NIGHTS CLEARED", VIOLET, "violet"));
    }
    if lines.pets && data.pets > 0 {
        stats.push((data.pets.to_string(), "PETS", CYAN, "cyan"));
    }
    if !stats.is_empty() {
        out.push_str(&format!(
            r#"<path d="M32 236 H608" stroke="{MUTED}" stroke-opacity="0.25"/>"#
        ));
        // Each column as wide as its words need, more or less.
        let weight = |label: &str| match label {
            "TOP PACK" => 1.5,
            "NIGHTS CLEARED" => 1.25,
            "PETS" => 0.7,
            _ => 1.05,
        };
        let parts: f32 = stats.iter().map(|s| weight(s.1)).sum();
        let part = 576.0 / parts.max(3.5);
        let mut x = 32.0;
        for (value, label, color, glow) in &stats {
            let width = part * weight(label);
            let value = fit(value, MONO, 500, 22.0, width - 14.0);
            Text {
                at: (x, 272.0),
                family: MONO,
                weight: 500,
                size: 22.0,
                color,
                glow,
                ..t()
            }
            .draw(&mut out, &value);
            Text {
                at: (x, 292.0),
                family: MONO,
                size: 10.0,
                color: MUTED,
                spacing: 1.2,
                ..t()
            }
            .draw(&mut out, label);
            x += width;
        }
    }
    if lines.friends && !data.friends.is_empty() {
        for (i, line) in friend_lines(&data.friends, 576.0).iter().enumerate() {
            Text {
                at: (32.0, 326.0 + 19.0 * i as f32),
                size: 13.0,
                ..t()
            }
            .draw(&mut out, line);
        }
    }

    let animal = d.animal();
    // "Grown snowy owl", but "Snowy owl \u{b7} Owlet" while the age has a word of its own.
    let mut foot = match d.stage {
        _ if d.night => format!("Starborn {animal}"),
        Stage::Grown => format!("Grown {animal}"),
        Stage::Elder => format!("Elder {animal}"),
        // "Little alien" says both.
        young if d.alien => d.stage_name(young).to_owned(),
        young => format!("{animal} \u{b7} {}", d.stage_name(young)),
    };
    if data.hats > 0 {
        foot.push_str(&format!(" \u{b7} {}", count(data.hats, "hat", "hats")));
    }
    Text {
        at: (32.0, 372.0),
        family: MONO,
        size: 11.0,
        color: MUTED,
        spacing: 1.2,
        ..t()
    }
    .draw(&mut out, &foot.to_uppercase());
    Text {
        at: (608.0, 372.0),
        family: MONO,
        size: 10.0,
        color: MUTED,
        anchor: "end",
        ..t()
    }
    .draw(&mut out, "banadaapp.thomasg.ca");
    out
}

/// The picture's pixels (RGBA, all opaque), `SIZE` of them.
pub fn render(data: &Data, lines: Lines) -> Option<Vec<u8>> {
    let mut picture = sprite::render([0.0, 0.0, VIEW[0], VIEW[1]], &svg(data, lines), SIZE)?;
    // The buddy goes on top: it stands on 76 + 121, in the middle of the 140 left of the words.
    let k = SIZE[0] as f32 / VIEW[0];
    let size = 140.0 * (0.4 + 0.6 * data.dressed.relative_size().min(1.0)) * k;
    let side = buddy3d::side(&data.dressed, size);
    let (buddy, size) = buddy3d::picture(&data.dressed, side, false, None)?;
    let under = (side as f32 - size) / 2.0 + art::feet(size);
    let (x0, y0) = (
        (106.0 * k - side as f32 / 2.0).round() as i32,
        (197.0 * k + under).round() as i32 - side as i32,
    );
    for (i, over) in buddy.as_chunks::<4>().0.iter().enumerate() {
        let (x, y) = (x0 + (i as u32 % side) as i32, y0 + (i as u32 / side) as i32);
        if over[3] == 0 || x < 0 || y < 0 || x >= SIZE[0] as i32 || y >= SIZE[1] as i32 {
            continue;
        }
        let at = (y as usize * SIZE[0] as usize + x as usize) * 4;
        for (to, from) in picture[at..at + 4].iter_mut().zip(over) {
            *to = from.saturating_add((u16::from(*to) * u16::from(255 - over[3]) / 255) as u8);
        }
    }
    Some(picture)
}

/// Those pixels as a PNG.
pub fn png(rgba: &[u8]) -> Option<Vec<u8>> {
    let mut out = Vec::new();
    let mut encoder = png::Encoder::new(&mut out, SIZE[0], SIZE[1]);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder.write_header().ok()?;
    writer.write_image_data(rgba).ok()?;
    writer.finish().ok()?;
    Some(out)
}

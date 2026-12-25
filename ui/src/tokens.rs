//! Design tokens for the "Line Igloo" look: thin neon lines on a near-black
//! arctic night. See `reference/DESIGN.md` for when to use each one.
//!
//! The older names (`SURFACE`, `ACCENT`, ...) are kept so every screen picks
//! up the new look without changes; the Line Igloo names (`CYAN`, `CORAL`,
//! ...) say what they are and are the ones to use in new code.

use std::sync::atomic::{AtomicU8, Ordering};

use eframe::egui::Color32;
use serde::{Deserialize, Serialize};

// ---- The Line Igloo palette
/// The ground: near-black navy. Never pure black, never a gradient.
pub const GROUND: Color32 = Color32::from_rgb(0x07, 0x0b, 0x1f);
/// The main line colour: outlines, active navigation, progress, focus, links.
pub const CYAN: Color32 = Color32::from_rgb(0x7f, 0xf0, 0xff);
/// The one call-to-action colour (at most one coral thing per screen).
pub const CORAL: Color32 = Color32::from_rgb(0xff, 0x8a, 0x7a);
/// The glow around coral things and the script titles.
pub const CORAL_GLOW: Color32 = Color32::from_rgb(0xff, 0x6a, 0x5c);
/// Success, OK, kept, selected.
pub const MINT: Color32 = Color32::from_rgb(0x5e, 0xf2, 0xc2);
/// In progress, update available, warnings, replaced.
pub const AMBER: Color32 = Color32::from_rgb(0xff, 0xb3, 0x6b);
/// The igloo's ground line; a secondary accent.
pub const VIOLET: Color32 = Color32::from_rgb(0xb4, 0x9c, 0xff);
/// Warm white: the logo and page titles.
pub const WARM_WHITE: Color32 = Color32::from_rgb(0xff, 0xf3, 0xe0);

// ---- Surfaces. Line Igloo has no filled cards: these are barely off the
// ground, for the few places egui needs a fill (menus, text fields, a row
// under the mouse).
/// Window background.
pub const BG: Color32 = GROUND;
/// Text fields and other inset areas.
pub const FIELD_BG: Color32 = Color32::from_rgb(0x0a, 0x10, 0x29);
/// Sidebar and title bar: the same ground, split off by a line.
pub const NAV_BG: Color32 = GROUND;
/// Menus and pop-ups (cards are outline only and have no fill).
pub const SURFACE: Color32 = Color32::from_rgb(0x0b, 0x11, 0x2b);
/// A row or card under the mouse: a faint cyan tint.
pub const SURFACE_HOVER: Color32 = Color32::from_rgb(0x0d, 0x1a, 0x33);
/// A selected row: a stronger cyan tint.
pub const SELECTED_BG: Color32 = Color32::from_rgb(0x11, 0x24, 0x3e);

// ---- Lines
/// Card outlines and dividers: at least 3:1 on the ground.
pub const LINE: Color32 = Color32::from_rgb(0x5d, 0x67, 0x92);
/// Dividers between rows: a little fainter.
pub const LINE_SOFT: Color32 = Color32::from_rgb(0x1f, 0x25, 0x40);
/// The unfilled part of a progress line; the scroll bar's handle.
pub const TRACK: Color32 = Color32::from_rgb(0x56, 0x73, 0x8a);

// ---- Text
/// Primary text.
pub const TEXT: Color32 = Color32::from_rgb(0xdf, 0xe8, 0xff);
/// Paragraphs and descriptions.
pub const TEXT_BODY: Color32 = Color32::from_rgb(0xb6, 0xc0, 0xea);
/// Labels, metadata, hints (about 6:1 on the ground; the lowest allowed).
pub const MUTED: Color32 = Color32::from_rgb(0x8a, 0x96, 0xc8);

// ---- Accent and status (older names)
/// Lines, selection, links, focus: cyan.
pub const ACCENT: Color32 = CYAN;
pub const ACCENT_HOVER: Color32 = Color32::from_rgb(0xc4, 0xf8, 0xff);
/// The secondary accent: violet.
pub const ACCENT_2: Color32 = VIOLET;
/// Text on a filled status colour (a selected toggle side).
pub const ON_ACCENT: Color32 = GROUND;
/// Success: installed, done, online.
pub const OK: Color32 = MINT;
/// Needs attention but nothing is broken: not found, unfinished, update.
pub const WARN: Color32 = AMBER;
/// Something failed. A pink-red, so it can't be taken for coral (the call
/// to action) or amber.
pub const ERROR: Color32 = Color32::from_rgb(0xff, 0x5c, 0x86);
/// The window's close button under the mouse (the Windows convention).
pub const CLOSE_HOVER: Color32 = Color32::from_rgb(0xc4, 0x2b, 0x1c);

// ---- The looks
/// Every colour a theme decides. Screens and widgets read them through
/// `look()`, `accent()` and `pal`, so they follow the theme. The values are
/// the approved media kit's (`themes.json`): text is at least 4.5:1 on every
/// surface, lines and tracks 3:1.
#[derive(Debug, PartialEq)]
pub struct Look {
    pub ground: Color32,
    pub field: Color32,
    pub surface: Color32,
    pub hover: Color32,
    pub selected: Color32,
    pub line: Color32,
    pub line_soft: Color32,
    pub track: Color32,
    pub accent: Color32,
    pub accent_hover: Color32,
    pub text: Color32,
    pub text_body: Color32,
    pub muted: Color32,
    pub warm_white: Color32,
    pub coral: Color32,
    pub coral_glow: Color32,
    pub mint: Color32,
    pub amber: Color32,
    pub error: Color32,
    pub cyan: Color32,
    pub violet: Color32,
    pub on_fill: Color32,
    /// The games' own colours in the buddy's menu: Igloo 21, Snow Run, Brick
    /// by Brick and Hold'em. Polar Pulse has the accent.
    pub cards: Color32,
    pub run: Color32,
    pub bricks: Color32,
    pub holdem: Color32,
    pub pink: Color32,
    /// How strong the neon glow is: 0 draws none (ink on snow).
    pub glow: f32,
    /// A light ground: drawings are inked instead of lit.
    pub light: bool,
}

/// Banada and Banada Panel, unless the player picks another: cyan lines on
/// arctic navy.
pub const ARCTIC: Look = Look {
    ground: Color32::from_rgb(0x07, 0x0b, 0x1f),
    field: Color32::from_rgb(0x0a, 0x10, 0x29),
    surface: Color32::from_rgb(0x0b, 0x11, 0x2b),
    hover: Color32::from_rgb(0x0d, 0x1a, 0x33),
    selected: Color32::from_rgb(0x11, 0x24, 0x3e),
    line: Color32::from_rgb(0x5d, 0x67, 0x92),
    line_soft: Color32::from_rgb(0x1f, 0x25, 0x40),
    track: Color32::from_rgb(0x56, 0x73, 0x8a),
    accent: Color32::from_rgb(0x7f, 0xf0, 0xff),
    accent_hover: Color32::from_rgb(0xc4, 0xf8, 0xff),
    text: Color32::from_rgb(0xdf, 0xe8, 0xff),
    text_body: Color32::from_rgb(0xb6, 0xc0, 0xea),
    muted: Color32::from_rgb(0x8a, 0x96, 0xc8),
    warm_white: Color32::from_rgb(0xff, 0xf3, 0xe0),
    coral: Color32::from_rgb(0xff, 0x8a, 0x7a),
    coral_glow: Color32::from_rgb(0xff, 0x6a, 0x5c),
    mint: Color32::from_rgb(0x5e, 0xf2, 0xc2),
    amber: Color32::from_rgb(0xff, 0xb3, 0x6b),
    error: Color32::from_rgb(0xff, 0x5c, 0x86),
    cyan: Color32::from_rgb(0x7f, 0xf0, 0xff),
    violet: Color32::from_rgb(0xb4, 0x9c, 0xff),
    on_fill: Color32::from_rgb(0x07, 0x0b, 0x1f),
    cards: Color32::from_rgb(0xff, 0x7e, 0xc4),
    run: Color32::from_rgb(0x6f, 0xa4, 0xff),
    bricks: Color32::from_rgb(0xf2, 0xe6, 0x5a),
    holdem: Color32::from_rgb(0x9b, 0xe1, 0x5d),
    pink: Color32::from_rgb(0xff, 0x6f, 0xb5),
    glow: 1.0,
    light: false,
};

/// Banada Admin (so the owner can tell its window from Banada's at a glance)
/// and the Dark theme of the other two: violet lines on black.
pub const BLACK: Look = Look {
    ground: Color32::from_rgb(0x00, 0x00, 0x00),
    field: Color32::from_rgb(0x0c, 0x0a, 0x12),
    surface: Color32::from_rgb(0x0e, 0x0c, 0x15),
    hover: Color32::from_rgb(0x15, 0x11, 0x20),
    selected: Color32::from_rgb(0x21, 0x1a, 0x33),
    line: Color32::from_rgb(0x66, 0x60, 0x77),
    line_soft: Color32::from_rgb(0x22, 0x1f, 0x2b),
    track: Color32::from_rgb(0x62, 0x58, 0x84),
    accent: Color32::from_rgb(0xb4, 0x9c, 0xff),
    accent_hover: Color32::from_rgb(0xdc, 0xd1, 0xff),
    text: Color32::from_rgb(0xdf, 0xe8, 0xff),
    text_body: Color32::from_rgb(0xb6, 0xc0, 0xea),
    muted: Color32::from_rgb(0x8a, 0x96, 0xc8),
    warm_white: Color32::from_rgb(0xff, 0xf3, 0xe0),
    coral: Color32::from_rgb(0xff, 0x8a, 0x7a),
    coral_glow: Color32::from_rgb(0xff, 0x6a, 0x5c),
    mint: Color32::from_rgb(0x5e, 0xf2, 0xc2),
    amber: Color32::from_rgb(0xff, 0xb3, 0x6b),
    error: Color32::from_rgb(0xff, 0x5c, 0x86),
    cyan: Color32::from_rgb(0x7f, 0xf0, 0xff),
    violet: Color32::from_rgb(0xb4, 0x9c, 0xff),
    on_fill: Color32::from_rgb(0x07, 0x0b, 0x1f),
    cards: Color32::from_rgb(0xff, 0x7e, 0xc4),
    run: Color32::from_rgb(0x6f, 0xa4, 0xff),
    bricks: Color32::from_rgb(0xf2, 0xe6, 0x5a),
    holdem: Color32::from_rgb(0x9b, 0xe1, 0x5d),
    pink: Color32::from_rgb(0xff, 0x6f, 0xb5),
    glow: 1.0,
    light: false,
};

/// Espresso dark with one lamp-lit line.
pub const HEARTH: Look = Look {
    ground: Color32::from_rgb(0x14, 0x0d, 0x0a),
    field: Color32::from_rgb(0x1a, 0x11, 0x0d),
    surface: Color32::from_rgb(0x1d, 0x14, 0x0f),
    hover: Color32::from_rgb(0x26, 0x1a, 0x13),
    selected: Color32::from_rgb(0x37, 0x24, 0x1a),
    line: Color32::from_rgb(0x7f, 0x6b, 0x5d),
    line_soft: Color32::from_rgb(0x2e, 0x20, 0x19),
    track: Color32::from_rgb(0x77, 0x61, 0x4e),
    accent: Color32::from_rgb(0xff, 0xe6, 0xbd),
    accent_hover: Color32::from_rgb(0xff, 0xff, 0xff),
    text: Color32::from_rgb(0xf1, 0xe7, 0xda),
    text_body: Color32::from_rgb(0xcf, 0xc0, 0xae),
    muted: Color32::from_rgb(0xa8, 0x95, 0x82),
    warm_white: Color32::from_rgb(0xff, 0xf3, 0xe0),
    coral: Color32::from_rgb(0xff, 0x8a, 0x7a),
    coral_glow: Color32::from_rgb(0xff, 0x6a, 0x5c),
    mint: Color32::from_rgb(0x7b, 0xe8, 0xa0),
    amber: Color32::from_rgb(0xff, 0xb3, 0x6b),
    error: Color32::from_rgb(0xff, 0x5c, 0x86),
    cyan: Color32::from_rgb(0x7f, 0xf0, 0xff),
    violet: Color32::from_rgb(0xb4, 0x9c, 0xff),
    on_fill: Color32::from_rgb(0x14, 0x0d, 0x0a),
    cards: Color32::from_rgb(0xff, 0x7e, 0xc4),
    run: Color32::from_rgb(0x6f, 0xa4, 0xff),
    bricks: Color32::from_rgb(0xf2, 0xe6, 0x5a),
    holdem: Color32::from_rgb(0x9b, 0xe1, 0x5d),
    pink: Color32::from_rgb(0xff, 0x6f, 0xb5),
    glow: 0.9,
    light: false,
};

/// A spruce-green night with an orchid line.
pub const AURORA: Look = Look {
    ground: Color32::from_rgb(0x04, 0x16, 0x1a),
    field: Color32::from_rgb(0x07, 0x1d, 0x22),
    surface: Color32::from_rgb(0x08, 0x20, 0x26),
    hover: Color32::from_rgb(0x0c, 0x2a, 0x31),
    selected: Color32::from_rgb(0x12, 0x3a, 0x42),
    line: Color32::from_rgb(0x52, 0x81, 0x8a),
    line_soft: Color32::from_rgb(0x17, 0x30, 0x36),
    track: Color32::from_rgb(0x44, 0x70, 0x7a),
    accent: Color32::from_rgb(0xf0, 0xa6, 0xff),
    accent_hover: Color32::from_rgb(0xf9, 0xd6, 0xff),
    text: Color32::from_rgb(0xe2, 0xf1, 0xf1),
    text_body: Color32::from_rgb(0xb5, 0xcf, 0xd0),
    muted: Color32::from_rgb(0x84, 0xa9, 0xab),
    warm_white: Color32::from_rgb(0xff, 0xf3, 0xe0),
    coral: Color32::from_rgb(0xff, 0x8a, 0x7a),
    coral_glow: Color32::from_rgb(0xff, 0x6a, 0x5c),
    mint: Color32::from_rgb(0x5e, 0xf2, 0xc2),
    amber: Color32::from_rgb(0xff, 0xc9, 0x5e),
    error: Color32::from_rgb(0xff, 0x6f, 0x91),
    cyan: Color32::from_rgb(0x7f, 0xf0, 0xff),
    violet: Color32::from_rgb(0xb4, 0x9c, 0xff),
    on_fill: Color32::from_rgb(0x04, 0x16, 0x1a),
    cards: Color32::from_rgb(0xff, 0x7a, 0xa8),
    run: Color32::from_rgb(0x6f, 0xa4, 0xff),
    bricks: Color32::from_rgb(0xf2, 0xe6, 0x5a),
    holdem: Color32::from_rgb(0x9b, 0xe1, 0x5d),
    pink: Color32::from_rgb(0xff, 0x6f, 0xb5),
    glow: 1.0,
    light: false,
};

/// Ink on snow: the light theme.
pub const DAYLIGHT: Look = Look {
    ground: Color32::from_rgb(0xf2, 0xf6, 0xfb),
    field: Color32::from_rgb(0xff, 0xff, 0xff),
    surface: Color32::from_rgb(0xff, 0xff, 0xff),
    hover: Color32::from_rgb(0xe6, 0xee, 0xf7),
    selected: Color32::from_rgb(0xd5, 0xe4, 0xf3),
    line: Color32::from_rgb(0x7f, 0x8a, 0xa3),
    line_soft: Color32::from_rgb(0xd5, 0xdd, 0xe9),
    track: Color32::from_rgb(0x80, 0x8b, 0xa3),
    accent: Color32::from_rgb(0x00, 0x68, 0x7f),
    accent_hover: Color32::from_rgb(0x00, 0x47, 0x57),
    text: Color32::from_rgb(0x0b, 0x14, 0x37),
    text_body: Color32::from_rgb(0x33, 0x40, 0x5f),
    muted: Color32::from_rgb(0x55, 0x60, 0x7d),
    warm_white: Color32::from_rgb(0x0b, 0x14, 0x37),
    coral: Color32::from_rgb(0xb3, 0x24, 0x1f),
    coral_glow: Color32::from_rgb(0xff, 0xb3, 0xa6),
    mint: Color32::from_rgb(0x2e, 0x66, 0x3c),
    amber: Color32::from_rgb(0x6a, 0x56, 0x0a),
    error: Color32::from_rgb(0x8c, 0x04, 0x52),
    cyan: Color32::from_rgb(0x00, 0x7a, 0x94),
    violet: Color32::from_rgb(0x6a, 0x4f, 0xd0),
    on_fill: Color32::from_rgb(0xff, 0xff, 0xff),
    cards: Color32::from_rgb(0xa3, 0x19, 0x5b),
    run: Color32::from_rgb(0x2b, 0x4f, 0xc0),
    bricks: Color32::from_rgb(0x9a, 0x42, 0x00),
    holdem: Color32::from_rgb(0x7a, 0x2a, 0x94),
    pink: Color32::from_rgb(0x9d, 0x17, 0x5c),
    glow: 0.0,
    light: true,
};

/// Which look the app has: a setting in Banada and Banada Panel. Banada
/// Admin is always `Dark`.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Theme {
    #[default]
    Igloo,
    Dark,
    Hearth,
    Aurora,
    Daylight,
}

impl Theme {
    pub const ALL: [Theme; 5] = [Theme::Igloo, Theme::Dark, Theme::Hearth, Theme::Aurora, Theme::Daylight];

    pub fn label(self) -> &'static str {
        match self {
            Theme::Igloo => "Igloo",
            Theme::Dark => "Dark",
            Theme::Hearth => "Hearth",
            Theme::Aurora => "Aurora",
            Theme::Daylight => "Daylight",
        }
    }

    pub fn look(self) -> &'static Look {
        match self {
            Theme::Igloo => &ARCTIC,
            Theme::Dark => &BLACK,
            Theme::Hearth => &HEARTH,
            Theme::Aurora => &AURORA,
            Theme::Daylight => &DAYLIGHT,
        }
    }

    /// The one after this, round and round (a single button that changes it).
    pub fn next(self) -> Theme {
        Theme::ALL[(self as usize + 1) % Theme::ALL.len()]
    }
}

static THEME: AtomicU8 = AtomicU8::new(Theme::Igloo as u8);

/// Choose the theme before `setup`. To change it in a running app, use
/// `switch_theme`, which restyles egui's own widgets too.
pub fn set_theme(theme: Theme) {
    THEME.store(theme as u8, Ordering::Relaxed);
}

/// The running app's theme: `Igloo` until something else is chosen.
pub fn theme() -> Theme {
    Theme::ALL.get(THEME.load(Ordering::Relaxed) as usize).copied().unwrap_or_default()
}

/// The running app's look.
pub fn look() -> &'static Look {
    theme().look()
}

/// The running app's main line colour: outlines, active navigation,
/// progress, focus, links. Use this, not `CYAN`, unless the thing is cyan
/// in every theme (a buddy's glow, the igloo drawing).
pub fn accent() -> Color32 {
    look().accent
}

/// The running theme's text and meaning colours. Screens use these; the
/// constants above are Igloo's own values, which drawings are written in.
pub mod pal {
    use super::{look, Color32};

    /// Primary text.
    pub fn text() -> Color32 {
        look().text
    }
    /// Paragraphs and descriptions.
    pub fn text_body() -> Color32 {
        look().text_body
    }
    /// Labels, metadata, hints: the lowest allowed.
    pub fn muted() -> Color32 {
        look().muted
    }
    /// The logo and page titles (ink on a light ground).
    pub fn warm_white() -> Color32 {
        look().warm_white
    }
    /// The one call to action.
    pub fn coral() -> Color32 {
        look().coral
    }
    /// The glow around coral things and script titles.
    pub fn coral_glow() -> Color32 {
        look().coral_glow
    }
    /// Success, OK, kept, selected.
    pub fn mint() -> Color32 {
        look().mint
    }
    /// In progress, update available, warnings.
    pub fn amber() -> Color32 {
        look().amber
    }
    /// Something failed.
    pub fn error() -> Color32 {
        look().error
    }
    /// The secondary accent.
    pub fn violet() -> Color32 {
        look().violet
    }
    /// Cyan where it has a meaning of its own, next to the accent.
    pub fn cyan() -> Color32 {
        look().cyan
    }
    /// Igloo 21 in the buddy's menu.
    pub fn cards() -> Color32 {
        look().cards
    }
    /// Snow Run there.
    pub fn run() -> Color32 {
        look().run
    }
    /// Brick by Brick there.
    pub fn bricks() -> Color32 {
        look().bricks
    }
    /// Hold'em there.
    pub fn holdem() -> Color32 {
        look().holdem
    }
    /// Plinko there.
    pub fn pink() -> Color32 {
        look().pink
    }
    /// Text on a filled status colour.
    pub fn on_fill() -> Color32 {
        look().on_fill
    }
}

/// Corner radii, in points: softly rounded, so a page isn't all hard corners.
pub mod radius {
    pub const CARD: u8 = 14;
    pub const BUTTON: u8 = 10;
    pub const PILL: u8 = 8;
}

/// The spacing scale (8-point grid, plus 4 for tight gaps). Use these for
/// margins and gaps instead of other numbers.
pub mod space {
    pub const XS: f32 = 4.0;
    pub const S: f32 = 8.0;
    pub const M: f32 = 16.0;
    pub const L: f32 = 24.0;
    pub const XL: f32 = 32.0;
    pub const XXL: f32 = 48.0;
}

/// Height of the window's own title bar (the window has no Windows frame).
pub const TITLE_BAR_HEIGHT: f32 = 36.0;
/// Width of the scroll bar, which sits at the right edge of each page.
pub const SCROLL_BAR_WIDTH: f32 = 10.0;
/// A page's left and right margin, and its top margin.
pub const PAGE_MARGIN_X: f32 = 40.0;
pub const PAGE_MARGIN_TOP: f32 = 20.0;

#[cfg(test)]
mod tests {
    use super::*;

    /// The games' names in the buddy's menu are small text: 4.5:1 on the
    /// ground, chosen or not.
    #[test]
    fn game_colours_read() {
        fn light(c: Color32) -> f32 {
            let part = |v: u8| {
                let v = f32::from(v) / 255.0;
                if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
            };
            0.2126 * part(c.r()) + 0.7152 * part(c.g()) + 0.0722 * part(c.b())
        }
        for theme in Theme::ALL {
            let look = theme.look();
            for colour in [look.cards, look.run, look.bricks, look.holdem, look.pink] {
                let (a, b) = (light(colour), light(look.ground));
                let ratio = (a.max(b) + 0.05) / (a.min(b) + 0.05);
                assert!(ratio >= 4.5, "{theme:?} {colour:?}: {ratio}");
            }
        }
    }

    /// A screen that names one of the Igloo colours keeps it in the dark
    /// theme, where it looks out of place: it should ask `look()` or
    /// `accent()`. (Admin's screens have a test of their own.)
    #[test]
    fn screens_follow_the_theme() {
        const IGLOO_ONLY: [&str; 27] = [
            "TEXT", "TEXT_BODY", "MUTED", "WARM_WHITE", "CORAL", "CORAL_GLOW", "MINT", "AMBER", "VIOLET", "OK", "WARN",
            "ERROR", "ON_ACCENT", "ACCENT_2", "GROUND", "BG", "NAV_BG", "FIELD_BG", "SURFACE", "SURFACE_HOVER", "SELECTED_BG", "LINE", "LINE_SOFT",
            "TRACK", "CYAN", "ACCENT", "ACCENT_HOVER",
        ];
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
        let mut folders: Vec<_> = ["client/src", "mccp-panel/src", "banada-panel/src"].iter().map(|f| root.join(f)).collect();
        while let Some(folder) = folders.pop() {
            for entry in std::fs::read_dir(folder).unwrap() {
                let path = entry.unwrap().path();
                if path.is_dir() {
                    folders.push(path);
                    continue;
                }
                let source = std::fs::read_to_string(&path).unwrap();
                for (n, line) in source.lines().enumerate().filter(|(_, l)| !l.trim_start().starts_with("//")) {
                    for after in line.split("kit::").skip(1) {
                        let name = after.split(|c: char| !c.is_ascii_alphanumeric() && c != '_').next().unwrap_or("");
                        let fine = !IGLOO_ONLY.contains(&name);
                        assert!(fine, "{}:{}: kit::{name}", path.display(), n + 1);
                    }
                }
            }
        }
    }

    #[test]
    fn the_theme_is_igloo_until_another_is_chosen() {
        // One test, because the theme is the whole process's.
        assert_eq!((theme(), look(), accent()), (Theme::default(), &ARCTIC, CYAN));
        let ctx = eframe::egui::Context::default();
        crate::setup(&ctx);
        let ground = |ctx: &eframe::egui::Context| ctx.global_style().visuals.panel_fill;
        assert_eq!(ground(&ctx), GROUND);
        for other in Theme::ALL {
            crate::switch_theme(&ctx, other);
            assert_eq!((theme(), ground(&ctx)), (other, other.look().ground));
        }
        crate::switch_theme(&ctx, Theme::Dark);
        assert_eq!((theme(), look(), accent()), (Theme::Dark, &BLACK, VIOLET));
        assert_eq!(Theme::Daylight.next(), Theme::Igloo);
        assert_eq!(ground(&ctx), BLACK.ground);
        crate::switch_theme(&ctx, Theme::Igloo);
        assert_eq!((look(), ground(&ctx)), (&ARCTIC, GROUND));
    }
}

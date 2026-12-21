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
/// Card outlines and dividers: rgba(138,150,200,.25) on the ground.
pub const LINE: Color32 = Color32::from_rgb(0x28, 0x2e, 0x49);
/// Dividers between rows: a little fainter.
pub const LINE_SOFT: Color32 = Color32::from_rgb(0x1f, 0x25, 0x40);
/// The unfilled part of a progress line; the scroll bar's handle
/// (cyan at 20 %).
pub const TRACK: Color32 = Color32::from_rgb(0x1f, 0x39, 0x4c);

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

// ---- The two looks
/// The colours that differ between the looks: the ground, what lies barely
/// off it, and the main line colour. Text and status colours are the same
/// in both. Screens and widgets read them through `look()`, so they follow
/// the theme.
#[derive(Debug, PartialEq, Eq)]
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
}

/// Banada and Banada Panel, unless the player picks `Theme::Dark`: cyan
/// lines on arctic navy.
pub const ARCTIC: Look = Look {
    ground: GROUND,
    field: FIELD_BG,
    surface: SURFACE,
    hover: SURFACE_HOVER,
    selected: SELECTED_BG,
    line: LINE,
    line_soft: LINE_SOFT,
    track: TRACK,
    accent: CYAN,
    accent_hover: ACCENT_HOVER,
};

/// Banada Admin (so the owner can tell its window from Banada's at a glance)
/// and the optional dark theme of the other two: violet lines on black.
pub const BLACK: Look = Look {
    ground: Color32::from_rgb(0x00, 0x00, 0x00),
    field: Color32::from_rgb(0x0c, 0x0a, 0x12),
    surface: Color32::from_rgb(0x0e, 0x0c, 0x15),
    hover: Color32::from_rgb(0x15, 0x11, 0x20),
    selected: Color32::from_rgb(0x21, 0x1a, 0x33),
    line: Color32::from_rgb(0x30, 0x2c, 0x3c),
    line_soft: Color32::from_rgb(0x22, 0x1f, 0x2b),
    track: Color32::from_rgb(0x2b, 0x25, 0x3d),
    accent: VIOLET,
    accent_hover: Color32::from_rgb(0xdc, 0xd1, 0xff),
};

/// Which look the app has: a setting in Banada and Banada Panel. Banada
/// Admin is always `Dark`.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Theme {
    #[default]
    Igloo,
    Dark,
}

impl Theme {
    pub fn label(self) -> &'static str {
        match self {
            Theme::Igloo => "Igloo",
            Theme::Dark => "Dark",
        }
    }

    pub fn look(self) -> &'static Look {
        match self {
            Theme::Igloo => &ARCTIC,
            Theme::Dark => &BLACK,
        }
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
    if THEME.load(Ordering::Relaxed) == Theme::Dark as u8 { Theme::Dark } else { Theme::Igloo }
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

/// Corner radii, in points. Line Igloo is square: everything is 0. The
/// names stay so code can say what a corner belongs to.
pub mod radius {
    pub const CARD: u8 = 0;
    pub const BUTTON: u8 = 0;
    pub const PILL: u8 = 0;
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

/// Width of the app's left sidebar.
pub const NAV_WIDTH: f32 = 260.0;
/// The same, folded down to its icons.
pub const NAV_FOLDED_WIDTH: f32 = 68.0;
/// Height of the window's own title bar (the window has no Windows frame).
pub const TITLE_BAR_HEIGHT: f32 = 36.0;
/// Width of the scroll bar, which sits at the right edge of each page.
pub const SCROLL_BAR_WIDTH: f32 = 10.0;
/// A page's left and right margin, and its top margin.
pub const PAGE_MARGIN_X: f32 = 40.0;
pub const PAGE_MARGIN_TOP: f32 = 28.0;

#[cfg(test)]
mod tests {
    use super::*;

    /// A screen that names one of the Igloo colours keeps it in the dark
    /// theme, where it looks out of place: it should ask `look()` or
    /// `accent()`. (Admin's screens have a test of their own.)
    #[test]
    fn screens_follow_the_theme() {
        const IGLOO_ONLY: [&str; 13] = [
            "GROUND", "BG", "NAV_BG", "FIELD_BG", "SURFACE", "SURFACE_HOVER", "SELECTED_BG", "LINE", "LINE_SOFT",
            "TRACK", "CYAN", "ACCENT", "ACCENT_HOVER",
        ];
        // Cyan with a meaning of its own, next to violet: the buddy's
        // species and "Installing", the console's own lines, the CPU line.
        const CYAN_IN_BOTH: [&str; 5] = ["hatch.rs", "mod.rs", "page.rs", "console.rs", "live.rs"];
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
        let mut folders: Vec<_> = ["client/src", "mccp-panel/src", "banada-panel/src"].iter().map(|f| root.join(f)).collect();
        while let Some(folder) = folders.pop() {
            for entry in std::fs::read_dir(folder).unwrap() {
                let path = entry.unwrap().path();
                if path.is_dir() {
                    folders.push(path);
                    continue;
                }
                let file = path.file_name().unwrap().to_string_lossy().into_owned();
                let source = std::fs::read_to_string(&path).unwrap();
                for (n, line) in source.lines().enumerate().filter(|(_, l)| !l.trim_start().starts_with("//")) {
                    for after in line.split("kit::").skip(1) {
                        let name = after.split(|c: char| !c.is_ascii_alphanumeric() && c != '_').next().unwrap_or("");
                        let fine = !IGLOO_ONLY.contains(&name) || (name == "CYAN" && CYAN_IN_BOTH.contains(&file.as_str()));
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
        crate::switch_theme(&ctx, Theme::Dark);
        assert_eq!((theme(), look(), accent()), (Theme::Dark, &BLACK, VIOLET));
        assert_eq!(ground(&ctx), BLACK.ground);
        crate::switch_theme(&ctx, Theme::Igloo);
        assert_eq!((look(), ground(&ctx)), (&ARCTIC, GROUND));
    }
}

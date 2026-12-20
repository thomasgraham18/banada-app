//! Design tokens for the "Line Igloo" look: thin neon lines on a near-black
//! arctic night. See `reference/DESIGN.md` for when to use each one.
//!
//! The older names (`SURFACE`, `ACCENT`, ...) are kept so every screen picks
//! up the new look without changes; the Line Igloo names (`CYAN`, `CORAL`,
//! ...) say what they are and are the ones to use in new code.

use eframe::egui::Color32;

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
/// Height of the window's own title bar (the window has no Windows frame).
pub const TITLE_BAR_HEIGHT: f32 = 36.0;
/// Width of the scroll bar, which sits at the right edge of each page.
pub const SCROLL_BAR_WIDTH: f32 = 10.0;
/// A page's left and right margin, and its top margin.
pub const PAGE_MARGIN_X: f32 = 40.0;
pub const PAGE_MARGIN_TOP: f32 = 28.0;

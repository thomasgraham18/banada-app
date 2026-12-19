//! Design tokens. See `reference/DESIGN.md` for when to use each one.

use eframe::egui::Color32;

// ---- Surfaces (darkest to lightest)
/// Window background.
pub const BG: Color32 = Color32::from_rgb(0x0a, 0x0a, 0x0e);
/// Text fields and other inset areas.
pub const FIELD_BG: Color32 = Color32::from_rgb(0x0e, 0x0d, 0x13);
/// Sidebar, navigation and title bar background.
pub const NAV_BG: Color32 = Color32::from_rgb(0x0d, 0x0c, 0x12);
/// Cards and panels.
pub const SURFACE: Color32 = Color32::from_rgb(0x15, 0x13, 0x1c);
/// A card or row under the mouse.
pub const SURFACE_HOVER: Color32 = Color32::from_rgb(0x1c, 0x19, 0x26);
/// A selected row or navigation item.
pub const SELECTED_BG: Color32 = Color32::from_rgb(0x22, 0x1b, 0x36);

// ---- Lines
/// Card borders and dividers.
pub const LINE: Color32 = Color32::from_rgb(0x28, 0x24, 0x33);
/// Dividers between rows inside a card.
pub const LINE_SOFT: Color32 = Color32::from_rgb(0x1f, 0x1c, 0x28);
/// The unfilled part of a progress bar; the scroll bar's handle.
pub const TRACK: Color32 = Color32::from_rgb(0x2b, 0x27, 0x37);

// ---- Text
/// Headings and primary text.
pub const TEXT: Color32 = Color32::from_rgb(0xec, 0xe9, 0xf4);
/// Paragraphs and descriptions.
pub const TEXT_BODY: Color32 = Color32::from_rgb(0xb6, 0xb0, 0xc4);
/// Labels, metadata, hints (lowest contrast allowed for text).
pub const MUTED: Color32 = Color32::from_rgb(0x8f, 0x89, 0x9e);

// ---- Accent and status
/// The brand colour: primary buttons, selection, links, focus.
pub const ACCENT: Color32 = Color32::from_rgb(0xa7, 0x8b, 0xfa);
pub const ACCENT_HOVER: Color32 = Color32::from_rgb(0xc4, 0xb5, 0xfd);
/// The far end of the brand gradient (`ACCENT` to `ACCENT_2`): primary
/// buttons, progress, the selected navigation bar, the logo. Never alone.
pub const ACCENT_2: Color32 = Color32::from_rgb(0xe8, 0x79, 0xf9);
/// Text and icons on an accent fill.
pub const ON_ACCENT: Color32 = Color32::from_rgb(0x0c, 0x0a, 0x12);
/// Success: installed, done, online.
pub const OK: Color32 = Color32::from_rgb(0x4a, 0xde, 0x80);
/// Needs attention but nothing is broken: not found, unfinished.
pub const WARN: Color32 = Color32::from_rgb(0xfb, 0xbf, 0x24);
/// Something failed.
pub const ERROR: Color32 = Color32::from_rgb(0xf8, 0x71, 0x71);
/// The window's close button under the mouse (the Windows convention).
pub const CLOSE_HOVER: Color32 = Color32::from_rgb(0xc4, 0x2b, 0x1c);

/// Corner radii, in points.
pub mod radius {
    /// Cards, panels, the install page's log box.
    pub const CARD: u8 = 12;
    /// Buttons, text fields, navigation items, table rows.
    pub const BUTTON: u8 = 8;
    /// Badges and progress bars (fully round at their height).
    pub const PILL: u8 = 255;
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

/// Width of the app's left navigation.
pub const NAV_WIDTH: f32 = 216.0;
/// Height of the window's own title bar (the window has no Windows frame).
pub const TITLE_BAR_HEIGHT: f32 = 40.0;
/// Width of the scroll bar, which sits at the right edge of each page.
pub const SCROLL_BAR_WIDTH: f32 = 10.0;

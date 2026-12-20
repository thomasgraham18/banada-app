//! The panel's look: the shared "Line Igloo" design from `banada-ui`, under
//! the same names the Banada admin tool uses, so code moves between them easily.

use banada_ui as kit;
use eframe::egui::{Color32, FontId};

pub use kit::form::{dropdown, field_label, text_field, text_field_hint};
pub use kit::{human_size, link, plural, primary_button, ACCENT, BG, LINE, MUTED, TEXT};

/// Body text in rows and descriptions.
pub const DESC: Color32 = kit::TEXT_BODY;
/// Lines between table rows.
pub const ROW_LINE: Color32 = kit::LINE_SOFT;
pub const SEL_BG: Color32 = kit::SELECTED_BG;
pub const HOVER_BG: Color32 = kit::SURFACE_HOVER;
pub const GREEN: Color32 = kit::OK;
pub const AMBER: Color32 = kit::WARN;
pub const RED: Color32 = kit::ERROR;

/// UI text.
pub fn regular(size: f32) -> FontId {
    kit::text(size)
}

/// Semibold UI text: titles, selected rows.
pub fn bold(size: f32) -> FontId {
    kit::text_strong(size)
}

/// Paths, file names and console lines.
pub fn mono(size: f32) -> FontId {
    kit::mono(size)
}

pub fn mono_bold(size: f32) -> FontId {
    kit::mono_bold(size)
}

/// A quiet outlined button.
pub fn outline_button(ui: &mut eframe::egui::Ui, text: &str, enabled: bool) -> bool {
    kit::secondary_button(ui, text, enabled)
}

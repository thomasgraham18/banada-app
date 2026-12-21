//! The Mods screens' names for the shared design tokens (`banada_ui`), plus
//! a few sizes of their own.

use banada_ui as kit;
use eframe::egui::{Color32, FontId};

pub(super) use kit::accent;

pub(super) fn line() -> Color32 {
    kit::look().line
}
pub(super) fn row_line() -> Color32 {
    kit::look().line_soft
}
pub(super) fn sel_bg() -> Color32 {
    kit::look().selected
}
pub(super) fn hover_bg() -> Color32 {
    kit::look().hover
}
pub(super) const TEXT: Color32 = kit::TEXT;
pub(super) const DESC: Color32 = kit::TEXT_BODY;
pub(super) const MUTED: Color32 = kit::MUTED;
pub(super) const GREEN: Color32 = kit::OK;
pub(super) const AMBER: Color32 = kit::WARN;
pub(super) const RED: Color32 = kit::ERROR;

/// The games list on the left of the Mods page.
pub(super) const SIDEBAR_WIDTH: f32 = 220.0;
/// The same in a narrow window.
pub(super) const SIDEBAR_NARROW: f32 = 160.0;
pub(super) const ROW_HEIGHT: f32 = 48.0;
pub(super) const FILTER_ID: &str = "filter-box";

/// Monospace, for technical values (versions, paths, sizes, logs).
pub(super) fn regular(size: f32) -> FontId {
    kit::mono(size)
}

//! The Mods screens' names for the shared design tokens (`banada_ui`), plus
//! a few sizes of their own.

use banada_ui as kit;
use eframe::egui::{Color32, FontId};

pub(super) const SURFACE: Color32 = kit::SURFACE;
pub(super) const LINE: Color32 = kit::LINE;
pub(super) const ROW_LINE: Color32 = kit::LINE_SOFT;
pub(super) const SEL_BG: Color32 = kit::SELECTED_BG;
pub(super) const HOVER_BG: Color32 = kit::SURFACE_HOVER;
pub(super) const TEXT: Color32 = kit::TEXT;
pub(super) const DESC: Color32 = kit::TEXT_BODY;
pub(super) const MUTED: Color32 = kit::MUTED;
pub(super) const ACCENT: Color32 = kit::ACCENT;
pub(super) const GREEN: Color32 = kit::OK;
pub(super) const AMBER: Color32 = kit::WARN;
pub(super) const RED: Color32 = kit::ERROR;

/// The games list on the left of the Mods page.
pub(super) const SIDEBAR_WIDTH: f32 = 220.0;
pub(super) const ROW_HEIGHT: f32 = 48.0;
pub(super) const FILTER_ID: &str = "filter-box";

/// Monospace, for technical values (versions, paths, sizes, logs).
pub(super) fn regular(size: f32) -> FontId {
    kit::mono(size)
}

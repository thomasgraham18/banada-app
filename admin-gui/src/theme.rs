//! The admin tool's look: Banada's shared design from `banada-ui` (colours,
//! fonts, buttons, links; see `reference/DESIGN.md`), so the editor and
//! the app look like one product. Only the widgets this editor alone needs
//! live here, built from the same tokens.

use banada_ui as kit;
use eframe::egui::{self, Align2, Color32, FontId, Painter, Rect, RichText, Sense, Shape, Stroke, Vec2};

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

/// Paths and file names in trees (also has the ▸ ▾ arrows).
pub fn mono(size: f32) -> FontId {
    kit::mono(size)
}

pub fn mono_bold(size: f32) -> FontId {
    kit::mono_bold(size)
}

/// Banada's fonts and dark style, plus the editor's taller controls.
pub fn setup(ctx: &egui::Context) {
    kit::setup(ctx);
    ctx.all_styles_mut(|style| {
        style.spacing.interact_size.y = 36.0;
        style.text_styles.insert(egui::TextStyle::Body, kit::text(13.0));
        style.text_styles.insert(egui::TextStyle::Button, kit::text(13.0));
    });
}

// ---------------------------------------------------------------- Widgets ---

/// A quiet outlined button.
pub fn outline_button(ui: &mut egui::Ui, text: &str, enabled: bool) -> bool {
    kit::secondary_button(ui, text, enabled)
}

/// Muted label above a form field.
pub fn field_label(ui: &mut egui::Ui, text: &str) {
    ui.label(RichText::new(text).color(MUTED));
}

/// A single-line text field that fills the available width.
pub fn text_field(ui: &mut egui::Ui, text: &mut String, enabled: bool) -> egui::Response {
    let width = ui.available_width();
    ui.add_enabled(
        enabled,
        egui::TextEdit::singleline(text)
            .desired_width(width)
            .margin(egui::Margin::symmetric(14, 11)),
    )
}

/// Like `text_field`, with greyed placeholder text shown while it is empty.
pub fn text_field_hint(ui: &mut egui::Ui, text: &mut String, enabled: bool, hint: &str) -> egui::Response {
    let width = ui.available_width();
    ui.add_enabled(
        enabled,
        egui::TextEdit::singleline(text)
            .desired_width(width)
            .hint_text(RichText::new(hint).color(MUTED))
            .margin(egui::Margin::symmetric(14, 11)),
    )
}

/// A dropdown that fills the available width. `choices` are (value, label).
pub fn dropdown(
    ui: &mut egui::Ui,
    id: &str,
    selected_label: &str,
    choices: &[(String, String)],
    current: &mut String,
) -> bool {
    let mut changed = false;
    let width = ui.available_width();
    egui::ComboBox::from_id_salt(id)
        .width(width - 2.0)
        .selected_text(selected_label.to_owned())
        .show_ui(ui, |ui| {
            for (value, label) in choices {
                if ui.selectable_label(current == value, label).clicked() && current != value {
                    *current = value.clone();
                    changed = true;
                }
            }
        });
    changed
}

/// A dashed rectangle outline (used for "new game" and the drop zone).
pub fn dashed_rect(painter: &Painter, rect: Rect, color: Color32) {
    let points = [
        rect.left_top(),
        rect.right_top(),
        rect.right_bottom(),
        rect.left_bottom(),
        rect.left_top(),
    ];
    painter.extend(Shape::dashed_line(&points, Stroke::new(1.0, color), 4.0, 4.0));
}

/// The app's wordmark (accent bar, "banada") with an "Admin" badge, at the
/// left of the top bar.
pub fn brand(ui: &mut egui::Ui) {
    let (bar, _) = ui.allocate_exact_size(Vec2::new(4.0, 18.0), Sense::hover());
    ui.painter().rect_filled(bar, 2.0, ACCENT);
    ui.label(RichText::new("banada").font(kit::text_strong(18.0)).color(TEXT));
    kit::badge(ui, "Admin", kit::Tone::Accent);
}

/// Draw text at a point with the painter (used by hand-drawn tables and trees).
pub fn paint_text(
    painter: &Painter,
    pos: egui::Pos2,
    align: Align2,
    text: impl ToString,
    font: FontId,
    color: Color32,
) {
    painter.text(pos, align, text.to_string(), font, color);
}

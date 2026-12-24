//! Small things this page draws that the shared pieces don't.

use banada_ui::{
    self as kit,
    pieces::{self, Size},
    text,
};
use eframe::egui::{self, pos2, vec2, Sense, Stroke, StrokeKind};

/// Words that wrap, as a label of their own.
pub(super) fn para(ui: &mut egui::Ui, size: Size, words: &str, of: fn(f32) -> egui::FontId, units: f32, color: egui::Color32) -> egui::Response {
    ui.add(egui::Label::new(egui::RichText::new(words).font(size.font(of, units)).color(color)).wrap())
}

/// The same, centred.
pub(super) fn centred(ui: &mut egui::Ui, size: Size, words: &str, of: fn(f32) -> egui::FontId, units: f32, color: egui::Color32) -> egui::Response {
    ui.vertical_centered(|ui| para(ui, size, words, of, units, color)).inner
}

/// An outlined place to type: `rows` lines high, lit while typed in. `name`
/// is its accessible name.
#[allow(clippy::too_many_arguments)]
pub(super) fn field(ui: &mut egui::Ui, size: Size, value: &mut String, name: &str, hint: &str, rows: usize, limit: usize, width: f32, enabled: bool) -> egui::Response {
    let id = ui.make_persistent_id(("settings-field", name));
    let focused = ui.memory(|m| m.has_focus(id));
    let font = size.font(text, 17.0);
    let row = ui.fonts_mut(|f| f.row_height(&font));
    let pad = vec2(size.px(14.0), size.px(10.0));
    let high = (rows as f32 * row + 2.0 * pad.y).max(size.px(48.0));
    let (rect, _) = ui.allocate_exact_size(vec2(width, high), Sense::hover());
    if focused {
        pieces::shine(ui.painter(), size, rect, 13.0, kit::accent(), (0.35, 16.0), (0.0, 0.0));
    }
    let edge = if focused { kit::accent() } else { kit::look().line };
    ui.painter().rect_stroke(rect, size.px(13.0), Stroke::new(size.px(1.5).max(1.0), edge), StrokeKind::Inside);
    let inside = if rows == 1 {
        egui::Rect::from_min_max(pos2(rect.left() + pad.x, rect.center().y - row / 2.0), pos2(rect.right() - pad.x, rect.center().y + row / 2.0))
    } else {
        rect.shrink2(pad)
    };
    let mut child = ui.new_child(egui::UiBuilder::new().id_salt(id).max_rect(inside).layout(egui::Layout::top_down(egui::Align::Min)));
    child.set_clip_rect(rect.intersect(ui.clip_rect()));
    let edit = if rows == 1 { egui::TextEdit::singleline(value) } else { egui::TextEdit::multiline(value).desired_rows(rows) };
    let response = child.add_enabled(
        enabled,
        edit.id(id)
            .font(font)
            .frame(egui::Frame::NONE)
            .margin(egui::Margin::ZERO)
            .char_limit(limit)
            .hint_text(egui::RichText::new(hint).color(kit::pal::muted()))
            .desired_width(inside.width()),
    );
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::TextInput, enabled, name));
    response
}

//! The raised keys of a guest's boxes: a cap on a thick edge it sinks onto,
//! like the tables' own.

use banada_ui::{self as kit, blocks::on_ground, fit, pieces};
use eframe::egui::{self, vec2, Color32, Rect, Sense, Stroke, StrokeKind};

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Cap {
    /// The one main key: filled coral.
    Call,
    /// Dark, its outline and edge in its own colour.
    Key(Color32),
}

/// A key filling `rect`, its edge (`deep`) included. `units`: how large its
/// words are; everything is times `k`. True when pressed.
#[allow(clippy::too_many_arguments)]
pub(super) fn raised(ui: &mut egui::Ui, rect: Rect, k: f32, words: &str, units: f32, cap: Cap, deep: f32, enabled: bool) -> bool {
    let enabled = enabled && ui.is_enabled();
    let (deep, round) = (deep * k, (14.0 * k).min(rect.height() * 0.3));
    let response = ui.interact(rect, ui.scope_id().with(("raised", words)), if enabled { Sense::click() } else { Sense::hover() });
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, enabled, words));
    let hot = enabled && response.hovered();
    let sunk = if enabled { deep * kit::feel::press(ui, &response).clamp(0.0, 1.0) } else { 0.0 };
    let face = Rect::from_min_size(rect.min + vec2(0.0, sunk), rect.size() - vec2(0.0, deep));
    let (fill, line, edge, ink) = match cap {
        Cap::Call => {
            let coral = kit::pal::coral();
            let (fill, edge) = if enabled { (coral, on_ground(coral, 0.64)) } else { (on_ground(coral, 0.62), on_ground(coral, 0.4)) };
            (fill, Color32::TRANSPARENT, edge, kit::pal::on_fill())
        }
        Cap::Key(color) => {
            let shown = if enabled { color } else { on_ground(color, 0.45) };
            (on_ground(color, if hot { 0.16 } else { 0.05 }), shown, shown, shown)
        }
    };
    let painter = ui.painter();
    let glow = kit::look().glow;
    if cap == Cap::Call && enabled && glow > 0.0 {
        fit::soft(painter, rect, round, kit::pal::coral().gamma_multiply(0.5 * glow), (if hot { 30.0 } else { 20.0 }) * k, false);
    }
    painter.rect_filled(Rect::from_min_max(face.min, rect.max), round, edge);
    painter.rect_filled(face, round, if cap == Cap::Call && hot { fill.lerp_to_gamma(Color32::WHITE, 0.08) } else { fill });
    painter.rect_stroke(face, round, Stroke::new((2.0 * k).max(1.5), line), StrokeKind::Inside);
    let galley = fit::line(painter, face.width() - 16.0 * k, fit::LEAST_TEXT, kit::mono_bold((units * k).max(fit::LEAST_TEXT)), 0.08, ink, &words.to_uppercase());
    painter.galley(face.center() - galley.size() / 2.0, galley, ink);
    pieces::focus_ring(painter, pieces::Size { u: k, shape: pieces::Shape::Usual }, rect, &response);
    kit::cursor::over_key(response, enabled).clicked()
}

/// The kit's tick with its words, in `rect`.
pub(super) fn tick(ui: &mut egui::Ui, rect: Rect, k: f32, on: &mut bool, words: &str) {
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(rect));
    let state = if *on { pieces::Tick::On } else { pieces::Tick::Off };
    if pieces::tick(&mut child, pieces::Size { u: k, shape: pieces::Shape::Usual }, state, words, false, true) {
        *on = !*on;
    }
}

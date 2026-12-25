//! The box round a pop-up, a menu or a window over the page: a dark card with a
//! glowing edge in its own colour and a thicker lip under it, as a tip and a
//! game key have. Use it in place of egui's own square pop-up frame.

use eframe::egui::{
    self, epaint::Shadow, pos2, vec2, Color32, CornerRadius, Frame, Painter, Rect, Response, Sense, Shape, Stroke, StrokeKind, Ui, WidgetInfo,
};

use crate::{look, mono_bold, pal, text};

/// Corners of a small box.
pub const ROUND: u8 = 18;
/// Of one that fills a good part of the window.
pub const ROUND_BIG: u8 = 30;

/// The card itself. Paint [`lip`] over it once its size is known.
pub fn frame(color: Color32, round: u8) -> Frame {
    let glow = Shadow { offset: [0, 4], blur: 22, spread: 1, color: color.gamma_multiply(0.38 * look().glow) };
    Frame::new().fill(look().surface.to_opaque()).stroke(Stroke::new(if round == ROUND_BIG { 3.0 } else { 2.0 }, color)).corner_radius(round).shadow(glow)
}

/// The thicker edge under the card at `rect`: thick along the foot, and
/// running out to the card's own outline halfway up each corner.
pub fn lip(painter: &Painter, rect: Rect, color: Color32, round: u8) {
    let (deep, edge) = if round == ROUND_BIG { (7.0, 3.0) } else { (6.0, 2.0) };
    let r = f32::from(round);
    // The lower left corner, from its side to the foot: outer and inner.
    let corner = |step: u8| {
        let turn = f32::from(step) / 8.0 * std::f32::consts::FRAC_PI_2;
        let (away, down) = (turn.cos(), turn.sin());
        (vec2(r - r * away, -r + r * down), vec2(r - (r - edge) * away, -r + (r - deep) * down))
    };
    let mut along: Vec<(egui::Pos2, egui::Pos2)> = Vec::with_capacity(18);
    along.extend((0..=8).map(|i| {
        let (out, inner) = corner(i);
        (rect.left_bottom() + out, rect.left_bottom() + inner)
    }));
    along.extend((0..=8).rev().map(|i| {
        let (out, inner) = corner(i);
        (rect.right_bottom() + vec2(-out.x, out.y), rect.right_bottom() + vec2(-inner.x, inner.y))
    }));
    for pair in along.windows(2) {
        let (a, b) = (pair[0], pair[1]);
        painter.add(Shape::convex_polygon(vec![a.0, b.0, b.1, a.1], color, Stroke::NONE));
    }
}

/// The tail under (or over) a card, pointing at the middle of `owner`.
pub fn tail(painter: &Painter, rect: Rect, owner: Rect, color: Color32) {
    let x = owner.center().x.clamp(rect.left() + 26.0, (rect.right() - 26.0).max(rect.left() + 26.0));
    let (base, tip) = if rect.center().y < owner.center().y { (rect.bottom() - 1.0, rect.bottom() + 11.0) } else { (rect.top() + 1.0, rect.top() - 11.0) };
    painter.add(Shape::convex_polygon(vec![pos2(x - 11.0, base), pos2(x + 11.0, base), pos2(x, tip)], color, Stroke::NONE));
}

/// Help's lifebuoy, rounded and glowing, to go with these boxes.
pub fn lifebuoy(painter: &Painter, rect: Rect, color: Color32) {
    let unit = rect.width() / 20.0;
    let at = |x: f32, y: f32| rect.min + vec2(x, y) * unit;
    for (width, fade) in [(4.6, 0.14 * look().glow), (3.0, 0.22 * look().glow), (1.7, 1.0)] {
        let stroke = Stroke::new(width * unit, color.gamma_multiply(fade));
        painter.rect_stroke(Rect::from_min_max(at(2.5, 2.5), at(17.5, 17.5)), 4.0 * unit, stroke, StrokeKind::Middle);
        painter.rect_stroke(Rect::from_min_max(at(7.0, 7.0), at(13.0, 13.0)), 1.5 * unit, stroke, StrokeKind::Middle);
        for (near, far) in [((7.3, 7.3), (3.6, 3.6)), ((12.7, 7.3), (16.4, 3.6)), ((7.3, 12.7), (3.6, 16.4)), ((12.7, 12.7), (16.4, 16.4))] {
            painter.line_segment([at(near.0, near.1), at(far.0, far.1)], stroke);
        }
    }
}

/// A small pointer on the top of a list, at the middle of the field it hangs
/// from, where there is no room for a [`tail`].
pub fn point(painter: &Painter, rect: Rect, owner: Rect, color: Color32) {
    let x = owner.center().x;
    let top = rect.top() + 1.0;
    let sides = vec![pos2(x - 8.0, top), pos2(x, top - 8.0), pos2(x + 8.0, top)];
    // Open into the box: its own fill over its edge, then the two sides.
    let inside = vec![pos2(x - 7.0, top + 1.5), pos2(x, top - 6.0), pos2(x + 7.0, top + 1.5)];
    painter.add(Shape::convex_polygon(inside, look().surface.to_opaque(), Stroke::NONE));
    painter.add(Shape::line(sides, Stroke::new(2.0, color)));
}

/// A card round whatever `add` draws, where a `Frame` would go.
pub fn show<R>(ui: &mut Ui, color: Color32, round: u8, margin: egui::Margin, add: impl FnOnce(&mut Ui) -> R) -> egui::InnerResponse<R> {
    let shown = frame(color, round).inner_margin(margin).show(ui, add);
    lip(ui.painter(), shown.response.rect, color, round);
    shown
}

/// A key: something done to what the box says. Cap, outline and edge in `color`.
pub fn key(ui: &mut Ui, words: &str, color: Color32, enabled: bool) -> bool {
    pressed_key(ui, words, color, enabled, &Cap { high: 46.0, least: 112.0, deep: 5.0, round: 13.0, letters: 15.0 })
}

/// `key` for a bar no higher than a line or two.
pub fn small_key(ui: &mut Ui, words: &str, color: Color32, enabled: bool) -> bool {
    pressed_key(ui, words, color, enabled, &Cap { high: 27.0, least: 72.0, deep: 3.0, round: 9.0, letters: 13.0 })
}

struct Cap {
    high: f32,
    least: f32,
    deep: f32,
    round: f32,
    letters: f32,
}

fn pressed_key(ui: &mut Ui, words: &str, color: Color32, enabled: bool, of: &Cap) -> bool {
    let galley = ui.painter().layout_job(spaced(words, color, of.letters));
    let wide = (galley.size().x + 40.0).max(of.least);
    let (whole, response) = ui.allocate_exact_size(vec2(wide, of.high + of.deep), if enabled { Sense::click() } else { Sense::hover() });
    response.widget_info(|| WidgetInfo::labeled(egui::Role::Button, enabled, words));
    let sunk = if enabled { of.deep * crate::feel::press(ui, &response).clamp(0.0, 1.0) } else { 0.0 };
    let cap = Rect::from_min_size(whole.min + vec2(0.0, sunk), vec2(wide, of.high));
    let fade = if enabled { 1.0 } else { 0.42 };
    let painter = ui.painter();
    painter.rect_filled(Rect::from_min_max(cap.min + vec2(0.0, of.deep + 1.0), whole.max), of.round, color.gamma_multiply(fade));
    let fill = if enabled && response.hovered() { look().surface.lerp_to_gamma(color, 0.14) } else { look().surface };
    painter.rect_filled(cap, of.round, fill.to_opaque());
    painter.rect_stroke(cap, of.round, Stroke::new(2.0, color.gamma_multiply(fade)), StrokeKind::Inside);
    painter.galley(cap.center() - galley.size() / 2.0, galley, color);
    pointer(&response, enabled).clicked()
}

/// The thin box for what matters least: Cancel, OK, Close.
pub fn quiet(ui: &mut Ui, words: &str, enabled: bool) -> bool {
    let galley = ui.painter().layout_job(spaced(words, pal::text(), 15.0));
    let wide = (galley.size().x + 36.0).max(104.0);
    let (rect, response) = ui.allocate_exact_size(vec2(wide, 44.0), if enabled { Sense::click() } else { Sense::hover() });
    thin(ui, rect, response, galley, words, enabled)
}

/// [`quiet`] at the end of a row, `name` being what it is called.
pub fn quiet_in(ui: &mut Ui, rect: Rect, id: egui::Id, words: &str, name: &str, enabled: bool) -> bool {
    let galley = ui.painter().layout_job(spaced(words, if enabled { pal::text() } else { pal::muted() }, 13.0));
    let response = ui.interact(rect, id, if enabled { Sense::click() } else { Sense::hover() });
    thin(ui, rect, response, galley, name, enabled)
}

fn thin(ui: &Ui, rect: Rect, response: Response, galley: std::sync::Arc<egui::Galley>, name: &str, enabled: bool) -> bool {
    response.widget_info(|| WidgetInfo::labeled(egui::Role::Button, enabled, name));
    let edge = if enabled && response.hovered() { crate::accent() } else { look().line };
    let painter = ui.painter();
    painter.rect_filled(rect, 12.0, look().ground);
    painter.rect_stroke(rect, 12.0, Stroke::new(1.0, edge), StrokeKind::Inside);
    painter.galley(rect.center() - galley.size() / 2.0, galley, pal::text());
    pointer(&response, enabled).clicked()
}

/// A row of a list in a box, `wide` points: the chosen one is ringed.
pub fn row(ui: &mut Ui, words: &str, wide: f32, chosen: bool) -> Response {
    // A name longer than the list is wide takes a second line.
    let galley = ui.painter().layout(words.to_owned(), text(15.5), Color32::PLACEHOLDER, wide - 18.0);
    let (rect, response) = ui.allocate_exact_size(vec2(wide, (galley.size().y + 14.0).max(36.0).round()), Sense::click());
    response.widget_info(|| WidgetInfo::selected(egui::Role::Button, true, chosen, words));
    let color = if chosen || response.hovered() || response.has_focus() { crate::accent() } else { pal::text() };
    let painter = ui.painter();
    if chosen {
        painter.rect_stroke(rect, 11.0, Stroke::new(2.0, crate::accent()), StrokeKind::Inside);
    }
    painter.galley(pos2(rect.left() + 12.0, rect.center().y - galley.size().y / 2.0), galley, color);
    pointer(&response, true)
}

fn pointer(response: &Response, enabled: bool) -> Response {
    crate::cursor::over_key(response.clone(), enabled)
}

fn spaced(words: &str, color: Color32, size: f32) -> egui::text::LayoutJob {
    let mut job = egui::text::LayoutJob::default();
    job.append(&words.to_uppercase(), 0.0, egui::TextFormat { font_id: mono_bold(size), color, extra_letter_spacing: 1.1, ..Default::default() });
    job
}

/// The frame of a box, squared off at the top, hanging from the screen's edge.
pub fn hanging(painter: &Painter, rect: Rect, color: Color32) {
    let round = CornerRadius { nw: 0, ne: 0, sw: 14, se: 14 };
    painter.rect_filled(rect, round, color);
    let inner = Rect::from_min_max(rect.min + vec2(2.0, 0.0), rect.max - vec2(2.0, 4.0));
    painter.rect_filled(inner, CornerRadius { nw: 0, ne: 0, sw: 12, se: 12 }, look().surface.to_opaque());
}

#[cfg(test)]
mod tests {
    use std::{fs, path::Path};

    /// Every window, menu and pop-up in the app says what its box looks like:
    /// left alone, egui's is the old square one.
    #[test]
    fn no_screen_has_a_bare_box() {
        const OPENS: [&str; 4] = ["egui::Modal::new(", "egui::Popup::menu(", "egui::Popup::from_", "egui::ComboBox::from"];
        fn look_in(dir: &Path, bare: &mut Vec<String>) {
            for entry in fs::read_dir(dir).expect("the app's sources").flatten() {
                let path = entry.path();
                if path.is_dir() {
                    look_in(&path, bare);
                } else if path.extension().is_some_and(|e| e == "rs") {
                    let code = fs::read_to_string(&path).expect("a source file");
                    let lines: Vec<&str> = code.lines().collect();
                    for (n, line) in lines.iter().enumerate() {
                        let near = lines[n..lines.len().min(n + 8)].join("\n");
                        if OPENS.iter().any(|o| line.contains(o)) && !near.contains(".frame(") && !near.contains(".popup_style(") {
                            bare.push(format!("{}:{}", path.display(), n + 1));
                        }
                    }
                }
            }
        }
        let mut bare = Vec::new();
        look_in(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../client/src"), &mut bare);
        assert!(bare.is_empty(), "give these a box (ui/src/boxed.rs): {bare:?}");
    }
}

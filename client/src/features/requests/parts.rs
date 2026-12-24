//! The small things the Movies & shows page is made of: a poster, a request's
//! line, a season's box, the cross that closes the card.

use banada_core::seerr::{Kind, Status, Title};
use banada_ui::{self as kit, fit, text, pieces::{self, Glyph, RowWords, Size}};
use eframe::egui::{self, pos2, vec2, Color32, Painter, Rect, RichText, Sense, Stroke, StrokeKind, Vec2};

use super::worker::{Named, Posters};

pub(super) fn words(ui: &mut egui::Ui, size: Size, say: &str, units: f32, color: Color32) -> egui::Response {
    ui.add(egui::Label::new(RichText::new(say).font(size.font(text, units)).color(color)).wrap())
}

/// A status tag's words and colour.
pub(super) fn status_words(status: Status) -> Option<(&'static str, Color32)> {
    Some(match status {
        Status::NotAsked => return None,
        Status::Waiting => ("Requested", kit::pal::amber()),
        Status::Coming => ("On the way", kit::accent()),
        Status::Partly => ("Some seasons", kit::pal::mint()),
        Status::Available => ("On Plex", kit::pal::mint()),
        Status::Blocked => ("Not offered", kit::pal::amber()),
    })
}

pub(super) fn kind_line(title: &Title) -> String {
    let kind = match title.kind {
        Kind::Movie => "Movie",
        Kind::Show => "Show",
    };
    match title.year {
        Some(year) => format!("{kind} · {year}"),
        None => kind.to_owned(),
    }
}

/// "season 2", "seasons 1, 3".
pub(super) fn seasons(numbers: &[u32]) -> String {
    let list: Vec<String> = numbers.iter().map(u32::to_string).collect();
    let word = if numbers.len() == 1 { "season" } else { "seasons" };
    format!("{word} {}", list.join(", "))
}

/// "Season 1", "Seasons 1, 3".
pub(super) fn capital(words: &str) -> String {
    words.replacen('s', "S", 1)
}

/// The poster in `rect` with round corners; its name while there is none.
pub(super) fn poster(painter: &Painter, size: Size, posters: Option<&mut Posters>, path: Option<&str>, name: &str, rect: Rect, radius: f32) {
    let texture = posters.zip(path).and_then(|(p, path)| p.get(painter.ctx(), path));
    if let Some(texture) = texture {
        // Cut to the frame's shape, not squeezed into it.
        let (have, want) = (texture.size_vec2().x / texture.size_vec2().y.max(1.0), rect.width() / rect.height().max(1.0));
        let keep = if have > want { vec2(want / have, 1.0) } else { vec2(1.0, have / want.max(0.001)) };
        let uv = Rect::from_center_size(pos2(0.5, 0.5), keep);
        painter.add(egui::epaint::RectShape::filled(rect, radius, Color32::WHITE).with_texture(texture.id(), uv));
    } else if rect.width() > size.px(70.0) {
        let font = size.font(text, 15.5);
        let galley = painter.layout(name.to_owned(), font, kit::pal::muted(), rect.width() - size.px(16.0));
        let at = rect.center() - galley.size() / 2.0;
        painter.with_clip_rect(rect.intersect(painter.clip_rect())).galley(at, galley, kit::pal::muted());
    }
}

/// A request's line, its small poster first.
pub(super) fn mini_row(ui: &mut egui::Ui, size: Size, posters: Option<&mut Posters>, named: &Named, said: &str, right: impl FnOnce(&mut egui::Ui)) {
    let art = size.fit(egui::Pos2::ZERO).vec(44.0, 64.0);
    let posters = std::cell::RefCell::new(posters);
    let name = named.name.as_deref().unwrap_or("…");
    let paint = |painter: &Painter, rect: Rect| {
        let radius = size.px(7.0);
        if painter.clip_rect().intersects(rect) {
            poster(painter, size, posters.borrow_mut().as_deref_mut(), named.poster.as_deref(), name, rect, radius);
        }
        painter.rect_stroke(rect, radius, Stroke::new(size.px(1.5).max(1.0), kit::look().line), StrokeKind::Inside);
    };
    let words = RowWords { title: name, tag: "", words: said, color: kit::pal::muted() };
    pieces::row_with(ui, size, Some((art, &paint)), words, right);
}

/// The cross that closes the card.
pub(super) fn close(ui: &mut egui::Ui, size: Size) -> bool {
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(size.px(34.0)), Sense::click());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, "Close"));
    let color = if response.hovered() { kit::pal::text() } else { kit::pal::muted() };
    pieces::glyph(ui.painter(), rect.shrink(size.px(7.0)), Glyph::Cross, color);
    if response.has_focus() {
        ui.painter().rect_stroke(rect, size.px(8.0), Stroke::new(size.px(3.0).max(1.5), kit::pal::text()), StrokeKind::Inside);
    }
    response.on_hover_cursor(egui::CursorIcon::PointingHand).clicked()
}

/// A season: a box to tick (`on`), or dashed with where it stands (`None`).
/// True when pressed.
pub(super) fn chip(ui: &mut egui::Ui, size: Size, name: &str, (under, color): (&str, Option<Color32>), on: Option<bool>) -> bool {
    let pad = size.fit(egui::Pos2::ZERO).vec(13.0, 6.0);
    let lit = on == Some(true);
    let main = if lit { kit::accent() } else { kit::pal::muted() };
    let top = ui.painter().layout_no_wrap(name.to_owned(), size.font(text, 17.0), main);
    let low = ui.painter().layout_no_wrap(under.to_owned(), size.font(text, 15.5), color.unwrap_or(main));
    let inside = vec2(top.size().x.max(low.size().x), top.size().y + low.size().y);
    let sense = if on.is_some() { Sense::click() } else { Sense::hover() };
    let (rect, response) = ui.allocate_exact_size(inside + 2.0 * pad, sense);
    let said = format!("{name}, {under}");
    response.widget_info(|| match on {
        Some(on) => egui::WidgetInfo::selected(egui::Role::CheckBox, true, on, &said),
        None => egui::WidgetInfo::labeled(egui::Role::Label, true, &said),
    });
    let painter = ui.painter();
    let radius = size.px(12.0);
    match on {
        None => pieces::dashed(painter, size, rect.shrink(1.0), radius, Stroke::new(size.px(2.0).max(1.0), kit::look().line)),
        Some(on) => {
            let glow = kit::look().glow;
            if on && glow > 0.0 {
                fit::soft(painter, rect, radius, kit::accent().gamma_multiply(0.45 * glow), size.px(12.0), false);
            }
            let line = if on || response.hovered() { kit::accent() } else { kit::look().line };
            painter.rect_stroke(rect, radius, Stroke::new(size.px(2.0).max(1.0), line), StrokeKind::Inside);
        }
    }
    let high = top.size().y;
    painter.galley(rect.min + pad, top, main);
    painter.galley(rect.min + pad + vec2(0.0, high), low, color.unwrap_or(main));
    if response.has_focus() {
        painter.rect_stroke(rect.expand(size.px(3.0)), radius, Stroke::new(size.px(3.0).max(1.5), kit::pal::text()), StrokeKind::Outside);
    }
    on.is_some() && response.on_hover_cursor(egui::CursorIcon::PointingHand).clicked()
}

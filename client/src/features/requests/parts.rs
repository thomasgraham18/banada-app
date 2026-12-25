//! The small things the Movies & shows page is made of: words, a status and
//! posters.

use banada_core::seerr::{Kind, Status, Title};
use banada_ui::{self as kit, text, pieces::Size};
use eframe::egui::{self, pos2, vec2, Color32, Painter, Rect, RichText, Sense, Stroke, StrokeKind};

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

/// A request's small poster.
pub(super) fn mini_art(ui: &mut egui::Ui, size: Size, posters: Option<&mut Posters>, named: &Named) {
    let (rect, _) = ui.allocate_exact_size(size.fit(egui::Pos2::ZERO).vec(44.0, 64.0), Sense::hover());
    let painter = ui.painter();
    let radius = size.px(4.0);
    if painter.clip_rect().intersects(rect) {
        poster(painter, size, posters, named.poster.as_deref(), named.name.as_deref().unwrap_or("…"), rect, radius);
    }
    painter.rect_stroke(rect, radius, Stroke::new(size.px(1.5).max(1.0), kit::look().line), StrokeKind::Inside);
}

//! The wall of posters.

use banada_core::seerr::{Kind, Title};
use banada_ui::{self as kit, fit, mono_bold, text, text_strong, pieces::{Shape, Size}};
use eframe::egui::{self, pos2, vec2, Rect, Sense, Stroke, StrokeKind, Vec2};

use super::worker::Posters;
use super::parts::{kind_line, poster, status_words};

/// The posters, as many across as fit. Only the rows in view (and one more
/// each way, for the keyboard) are drawn, and only their posters fetched.
pub(super) fn grid(
    ui: &mut egui::Ui,
    size: Size,
    titles: &[Title],
    picked: Option<(Kind, u64)>,
    mut posters: Option<&mut Posters>,
    mut press: impl FnMut(&Title),
) {
    let (least, gap_x, gap_y) = match size.shape {
        Shape::Vast => (206.0, 22.0, 24.0),
        Shape::Usual => (168.0, 22.0, 24.0),
        Shape::Narrow | Shape::Tiny => (138.0, 14.0, 16.0),
    };
    let (gap_x, gap_y) = (size.px(gap_x), size.px(gap_y));
    let room = ui.available_width();
    let across = (((room + gap_x) / (size.px(least) + gap_x)).floor() as usize).max(1);
    let wide = (room - gap_x * (across - 1) as f32) / across as f32;
    let name_font = size.font(text_strong, 17.0);
    let small = size.font(text, 15.5);
    let (name_high, small_high) = ui.fonts_mut(|f| (f.row_height(&name_font), f.row_height(&small)));
    let high = wide * 1.5 + size.px(9.0) + name_high + small_high;
    let rows = titles.len().div_ceil(across);
    let (all, whole) = ui.allocate_exact_size(vec2(room, rows as f32 * (high + gap_y) - gap_y), Sense::hover());
    let clip = ui.clip_rect();
    let row_at = |y: f32| ((y - all.top()) / (high + gap_y)).floor().max(0.0) as usize;
    let (first, last) = (row_at(clip.top()).saturating_sub(1), row_at(clip.bottom()) + 2);
    for (i, title) in titles.iter().enumerate().take(last.saturating_mul(across)).skip(first * across) {
        let at = pos2(all.left() + (i % across) as f32 * (wide + gap_x), all.top() + (i / across) as f32 * (high + gap_y));
        let cell = Rect::from_min_size(at, vec2(wide, high));
        let response = ui.interact(cell, whole.id.with((title.kind == Kind::Show, title.id)), Sense::click());
        let status = status_words(title.status);
        let said = match status {
            Some((say, _)) => format!("{}, {}, {say}", title.name, kind_line(title)),
            None => format!("{}, {}", title.name, kind_line(title)),
        };
        response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &said));
        if response.gained_focus() {
            response.scroll_to_me(None);
        }
        let on = picked == Some((title.kind, title.id));
        let hot = response.hovered();
        let painter = ui.painter();
        let radius = size.px(13.0);
        let lift = if hot { -size.px(6.0) } else { 0.0 };
        let art = Rect::from_min_size(at + vec2(0.0, lift), vec2(wide, wide * 1.5));
        let line = if on {
            kit::pal::coral()
        } else if hot {
            kit::accent()
        } else {
            kit::look().line
        };
        let glow = kit::look().glow;
        if (on || hot) && glow > 0.0 {
            fit::soft(painter, art, radius, line.gamma_multiply(0.58 * glow), size.px(22.0), false);
        }
        if painter.clip_rect().intersects(art) {
            poster(painter, size, posters.as_deref_mut(), title.poster.as_deref(), &title.name, art, radius);
        }
        painter.rect_stroke(art, radius, Stroke::new(size.px(2.0).max(1.0), line), StrokeKind::Inside);
        if let Some((say, color)) = status {
            let pad = size.fit(egui::Pos2::ZERO).vec(9.0, 2.0);
            let room = wide - size.px(16.0) - 2.0 * pad.x;
            let galley = fit::line(painter, room.max(1.0), fit::LEAST_TEXT, size.font(mono_bold, 14.5), 0.0, color, say);
            let tag = Rect::from_min_size(art.min + Vec2::splat(size.px(8.0)), galley.size() + 2.0 * pad);
            painter.rect_filled(tag, size.px(8.0), kit::look().ground.gamma_multiply(0.92));
            painter.rect_stroke(tag, size.px(8.0), Stroke::new(size.px(1.5).max(1.0), color), StrokeKind::Inside);
            painter.galley(tag.min + pad, galley, color);
        }
        let y = at.y + wide * 1.5 + size.px(9.0);
        let line_of = |say: &str, font: egui::FontId, color| {
            let mut job = egui::text::LayoutJob::simple_singleline(say.to_owned(), font, color);
            job.wrap = egui::text::TextWrapping::truncate_at_width(wide);
            painter.layout_job(job)
        };
        painter.galley(pos2(at.x, y), line_of(&title.name, name_font.clone(), kit::pal::text()), kit::pal::text());
        painter.galley(pos2(at.x, y + name_high), line_of(&kind_line(title), small.clone(), kit::pal::muted()), kit::pal::muted());
        if response.has_focus() {
            painter.rect_stroke(cell.expand(size.px(4.0)), radius, Stroke::new(size.px(3.0).max(1.5), kit::pal::text()), StrokeKind::Outside);
        }
        if response.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
            press(title);
        }
    }
}

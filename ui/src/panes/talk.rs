//! What is read or dropped on: logs, chat, the server's greeting, the disc, the timeline.

use crate::tip::Tip as _;
use eframe::egui::{
    self, pos2, vec2, Align, Color32, CursorIcon, Rect, Response, Sense, Stroke, StrokeKind, UiBuilder,
};

use super::{
    art,
    big::next_id,
    list::{focus_ring, read_out, wrapped},
    style::{faint, K}, CY, EDGE, MI, MUT, TX, VI,
};
use crate::{
    fit::{dashed, soft},
    mono_bold,
    sticker::Sticker,
    text_medium, text_strong,
};

/// The console's colours.
pub const LOG_TEXT: Color32 = Color32::from_rgb(0xcf, 0xd6, 0xf5);
pub const LOG_TIME: Color32 = Color32::from_rgb(0x7e, 0x88, 0xb8);

/// A scrolling box of log lines that stays at its foot, `high` points high.
/// `boxed`: with the outline (else bare, as a few latest lines).
pub fn log(ui: &mut egui::Ui, k: K, id: &str, high: f32, boxed: bool, body: impl FnOnce(&mut egui::Ui)) {
    let room = ui.available_width();
    let id = next_id(ui).with(id);
    if !boxed {
        ui.scope(|ui| {
            ui.spacing_mut().item_spacing = egui::Vec2::ZERO;
            body(ui);
        });
        return;
    }
    let (rect, _) = ui.allocate_exact_size(vec2(room, high.max(k.l(140.0))), Sense::hover());
    ui.painter().rect_stroke(rect, k.l(14.0), Stroke::new(k.l(1.5).max(1.0), EDGE), StrokeKind::Inside);
    let inner = rect.shrink2(k.v(16.0, 12.0));
    let mut child = ui.new_child(UiBuilder::new().scope_id(id).max_rect(inner));
    child.set_clip_rect(inner.intersect(ui.clip_rect()));
    super::page::thin_bars(&mut child, k);
    egui::ScrollArea::vertical().id_salt(id).auto_shrink([false, false]).stick_to_bottom(true).show(&mut child, |ui| {
        ui.spacing_mut().item_spacing = egui::Vec2::ZERO;
        body(ui);
    });
}

/// One line of a log: an optional time, then words in `color` (`LOG_TEXT`,
/// `AM` a warning, `ER` an error, `MI` joins, `CY` chat). They can be selected.
pub fn log_line(ui: &mut egui::Ui, k: K, time: &str, words: &str, color: Color32) {
    let font = k.font(mono_bold, 13.0);
    let mut job = egui::text::LayoutJob::default();
    job.wrap.max_width = ui.available_width();
    job.wrap.break_anywhere = true;
    let format = |color| egui::TextFormat { font_id: font.clone(), color, line_height: Some(font.size * 1.7), ..Default::default() };
    if !time.is_empty() {
        job.append(&format!("{time} "), 0.0, format(LOG_TIME));
    }
    job.append(words, 0.0, format(color));
    ui.add(egui::Label::new(job).wrap());
}

/// A message as Discord will show it: a violet bar, a face and a name, then
/// `body`.
pub fn chat(ui: &mut egui::Ui, k: K, face: Sticker, name: &str, tag: &str, time: &str, body: impl FnOnce(&mut egui::Ui)) {
    let room = ui.available_width();
    let origin = ui.cursor().min;
    let inner = Rect::from_min_size(origin + k.v(20.0, 3.0), vec2(room - k.l(20.0), ui.available_height()));
    let id = next_id(ui);
    let mut child = ui.new_child(UiBuilder::new().scope_id(id).max_rect(inner));
    {
        let ui = &mut child;
        ui.spacing_mut().item_spacing = egui::Vec2::ZERO;
        ui.set_width(inner.width());
        let (head, response) = ui.allocate_exact_size(vec2(inner.width(), k.l(36.0)), Sense::hover());
        read_out(&response, name);
        let painter = ui.painter();
        art::thing(painter, face, Rect::from_min_size(head.min, k.v(36.0, 36.0)), 1.0);
        let y = head.center().y;
        let mut x = k.line(painter, pos2(head.left() + k.l(44.0), y), Align::Min, text_strong, 16.0, 0.0, TX, 0.0, name).right() + k.l(8.0);
        if !tag.is_empty() {
            let at = k.line(painter, pos2(x + k.l(6.0), y), Align::Min, mono_bold, 10.5, 0.08, VI, 0.0, &tag.to_uppercase());
            painter.rect_stroke(at.expand2(k.v(6.0, 3.0)), k.l(6.0), Stroke::new(1.0, VI), StrokeKind::Inside);
            x = at.right() + k.l(14.0);
        }
        if !time.is_empty() {
            k.line(painter, pos2(x, y), Align::Min, text_medium, 13.0, 0.0, MUT, head.right() - x, time);
        }
        ui.add_space(k.l(6.0));
        body(ui);
    }
    let low = child.min_rect().bottom() + k.l(3.0);
    ui.painter().vline(origin.x + k.l(1.0), origin.y..=low, Stroke::new(k.l(2.0).max(1.0), VI));
    ui.allocate_rect(Rect::from_min_max(origin, pos2(origin.x + room, low)), Sense::hover());
}

/// Small outlined chips (reactions under a message).
pub fn reactions(ui: &mut egui::Ui, k: K, all: &[&str]) {
    ui.add_space(k.l(8.0));
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = k.v(7.0, 7.0);
        for words in all {
            let galley = ui.painter().layout_no_wrap((*words).to_owned(), k.font(text_medium, 13.5), TX);
            let (rect, response) = ui.allocate_exact_size(galley.size() + k.v(18.0, 8.0), Sense::hover());
            read_out(&response, words);
            ui.painter().rect_stroke(rect, k.l(8.0), Stroke::new(1.0, EDGE), StrokeKind::Inside);
            ui.painter().galley(rect.center() - galley.size() / 2.0, galley, TX);
        }
    });
}

/// The server as Minecraft's own list shows it: its picture, two lines and a
/// count. The lines are (words, colour) runs.
pub fn motd(ui: &mut egui::Ui, k: K, picture: Sticker, lines: &[&[(&str, Color32)]], count: &str) {
    let room = ui.available_width();
    let (rect, response) = ui.allocate_exact_size(vec2(room, k.l(76.0)), Sense::hover());
    let said: Vec<&str> = lines.iter().flat_map(|l| l.iter().map(|r| r.0)).collect();
    read_out(&response, &said.join(" "));
    let painter = ui.painter();
    painter.rect_stroke(rect, k.l(10.0), Stroke::new(k.l(1.5).max(1.0), EDGE), StrokeKind::Inside);
    art::thing(painter, picture, Rect::from_min_size(pos2(rect.left() + k.l(14.0), rect.center().y - k.l(27.0)), k.v(54.0, 54.0)), 1.0);
    let counted = k.line(painter, pos2(rect.right() - k.l(14.0), rect.center().y), Align::Max, mono_bold, 14.0, 0.0, MI, 0.0, count);
    let x = rect.left() + k.l(82.0);
    let font = k.font(mono_bold, 14.0);
    let mut y = rect.center().y - k.l(11.0 * lines.len() as f32);
    for line in lines {
        let mut job = egui::text::LayoutJob {
            wrap: egui::text::TextWrapping::truncate_at_width(counted.left() - k.l(8.0) - x),
            ..Default::default()
        };
        for (words, color) in *line {
            job.append(words, 0.0, egui::TextFormat { font_id: font.clone(), color: *color, ..Default::default() });
        }
        let galley = painter.layout_job(job);
        painter.galley(pos2(x, y), galley, TX);
        y += k.l(22.0);
    }
}

/// A record with a picture at its middle (what is playing).
pub fn disc(ui: &mut egui::Ui, k: K, rect: Rect, color: Color32, picture: Sticker, name: &str) {
    let r = (rect.width().min(rect.height()) / 2.0).min(k.l(170.0));
    let at = rect.center();
    let painter = ui.painter();
    let around = Rect::from_center_size(at, vec2(2.0 * r, 2.0 * r));
    soft(painter, around, r, faint(color, 0.4), k.l(30.0), false);
    painter.circle_stroke(at, r, Stroke::new(k.l(2.0).max(1.0), color));
    for inner in [0.82, 0.64] {
        painter.circle_stroke(at, r * inner, Stroke::new(1.0, super::EMPTY));
    }
    art::thing(painter, picture, Rect::from_center_size(at, vec2(r, r)), 1.0);
    super::input::picture_says(ui, around, name);
}

/// A dashed box files can be dropped on; clicking it picks them.
pub fn drop_zone(ui: &mut egui::Ui, k: K, picture: Sticker, title: &str, line: &str) -> Response {
    ui.add_space(k.l(14.0));
    let room = ui.available_width();
    let text = room - k.l(20.0 + 74.0 + 16.0 + 20.0);
    let a = wrapped(ui, k, text_strong, 15.0, TX, text, title);
    let b = wrapped(ui, k, text_medium, 14.0, MUT, text, line);
    let high = (a.size().y + b.size().y + k.l(40.0)).max(k.l(104.0));
    let (rect, response) = ui.allocate_exact_size(vec2(room, high), Sense::click());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, title));
    let over = ui.input(|i| !i.raw.hovered_files.is_empty());
    let hot = over || response.hovered() || response.has_focus();
    let painter = ui.painter();
    dashed(painter, rect.shrink(1.0), k.l(16.0), k.l(2.0).max(1.0), if hot { CY } else { EDGE });
    art::thing(painter, picture, Rect::from_min_size(pos2(rect.left() + k.l(20.0), rect.center().y - k.l(32.0)), k.v(74.0, 64.0)), 1.0);
    let x = rect.left() + k.l(110.0);
    let y = rect.center().y - (a.size().y + b.size().y) / 2.0;
    let below = y + a.size().y;
    painter.galley(pos2(x, y), a, TX);
    painter.galley(pos2(x, below), b, MUT);
    focus_ring(ui, k, &response, rect, 16.0);
    response.on_hover_cursor(CursorIcon::PointingHand)
}

/// One backup on the timeline.
pub struct Tick<'a> {
    /// Its height, 0 to 1 of the tallest (by size).
    pub part: f32,
    /// Made by hand: a mint edge.
    pub mine: bool,
    /// What a screen reader calls it.
    pub name: &'a str,
}

/// The backups as bars on a lit line, oldest first, with the two ends named.
/// Returns the one clicked.
pub fn tl(ui: &mut egui::Ui, k: K, all: &[Tick<'_>], chosen: usize, ends: (&str, &str)) -> Option<usize> {
    let room = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(vec2(room, k.l(130.0)), Sense::hover());
    let id = next_id(ui);
    let gap = k.l(7.0).min(room / (all.len().max(1) as f32 * 3.0));
    let wide = ((room - gap * all.len().saturating_sub(1) as f32) / all.len().max(1) as f32).max(1.0);
    let mut clicked = None;
    for (i, tick) in all.iter().enumerate() {
        let x = rect.left() + i as f32 * (wide + gap);
        let bar = Rect::from_min_max(pos2(x, rect.bottom() - rect.height() * tick.part.clamp(0.05, 1.0)), pos2(x + wide, rect.bottom()));
        let response = ui.interact(Rect::from_min_max(pos2(bar.left(), rect.top()), bar.max), id.with(i), Sense::click());
        response.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, i == chosen, tick.name));
        let lit = i == chosen || response.hovered() || response.has_focus();
        let radius = egui::CornerRadius { nw: k.l(7.0) as u8, ne: k.l(7.0) as u8, sw: 0, se: 0 };
        let painter = ui.painter();
        if lit {
            soft(painter, bar, k.l(7.0), faint(CY, 0.4), k.l(12.0), false);
        }
        let color = if lit { CY } else if tick.mine { MI } else { EDGE };
        painter.rect_stroke(bar, radius, Stroke::new(k.l(1.5).max(1.0), color), StrokeKind::Inside);
        if response.on_hover_cursor(CursorIcon::PointingHand).tip(tick.name).clicked() {
            clicked = Some(i);
        }
    }
    let line = Rect::from_x_y_ranges(rect.x_range(), rect.bottom() - k.l(1.0)..=rect.bottom() + k.l(1.0));
    soft(ui.painter(), line, k.l(1.0), faint(CY, 0.6), k.l(10.0), false);
    ui.painter().rect_filled(line, 0.0, CY);
    ui.add_space(k.l(10.0));
    let (under, response) = ui.allocate_exact_size(vec2(room, k.l(18.0)), Sense::hover());
    read_out(&response, &format!("{} to {}", ends.0, ends.1));
    k.line(ui.painter(), pos2(under.left(), under.center().y), Align::Min, text_medium, 13.0, 0.0, MUT, room / 2.0, ends.0);
    k.line(ui.painter(), pos2(under.right(), under.center().y), Align::Max, text_medium, 13.0, 0.0, MUT, room / 2.0, ends.1);
    ui.add_space(k.l(16.0));
    clicked
}

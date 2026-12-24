//! Sections, rows with hairlines, and the small things that stand in them.

use std::sync::Arc;

use eframe::egui::{
    self, pos2, text::LayoutJob, vec2, Align, Color32, CursorIcon, FontId, Galley, Painter, Pos2, Rect, Response, Sense,
    Stroke, StrokeKind, UiBuilder,
};

use super::{
    art,
    style::{faint, K},
    CY, EMPTY, ER, MI, MUT, SEP, TX,
};
use crate::{buddy::Dressed, fit::soft, mono_bold, sticker::Sticker, text_medium, text_strong};

/// Words wrapped at `width` points.
pub(super) fn wrapped(ui: &egui::Ui, k: K, of: fn(f32) -> FontId, units: f32, color: Color32, width: f32, words: &str) -> Arc<Galley> {
    ui.painter().layout(words.to_owned(), k.font(of, units), color, width.max(k.l(40.0)))
}

/// Say what a painted piece reads, for screen readers.
pub(super) fn read_out(response: &Response, words: &str) {
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, words));
}

/// The outline round what has the keyboard.
pub(super) fn focus_ring(ui: &egui::Ui, k: K, response: &Response, rect: Rect, radius: f32) {
    if response.has_focus() {
        ui.painter().rect_stroke(rect.expand(k.l(3.0)), k.l(radius + 3.0), Stroke::new(k.l(2.0).max(1.0), TX), StrokeKind::Outside);
    }
}

/// Room, in units.
pub fn gap(ui: &mut egui::Ui, k: K, units: f32) {
    ui.add_space(k.l(units));
}

/// Wrapped words in one colour.
pub fn say(ui: &mut egui::Ui, k: K, units: f32, color: Color32, words: &str) -> Response {
    paragraph(ui, k, text_medium, units, color, false, words)
}

fn paragraph(ui: &mut egui::Ui, k: K, of: fn(f32) -> FontId, units: f32, color: Color32, centred: bool, words: &str) -> Response {
    let room = ui.available_width();
    let mut job = LayoutJob::simple(words.to_owned(), k.font(of, units), color, room.max(k.l(40.0)));
    if centred {
        job.halign = Align::Center;
    }
    let galley = ui.painter().layout_job(job);
    let (rect, response) = ui.allocate_exact_size(vec2(room, galley.size().y), Sense::hover());
    read_out(&response, words);
    let at = pos2(if centred { rect.center().x } else { rect.left() }, rect.top());
    ui.painter().galley(at, galley, color);
    response
}

/// A quiet remark under a list.
pub fn fade(ui: &mut egui::Ui, k: K, words: &str) {
    ui.add_space(k.l(10.0));
    say(ui, k, 14.0, MUT, words);
}

/// A plain muted paragraph.
pub fn note(ui: &mut egui::Ui, k: K, words: &str) {
    say(ui, k, 15.0, MUT, words);
}

/// A small muted label in capitals over a group inside a card.
pub fn lab(ui: &mut egui::Ui, k: K, words: &str) {
    ui.add_space(k.l(14.0));
    spaced(ui, k, 12.5, 0.1, MUT, words);
    ui.add_space(k.l(2.0));
}

fn spaced(ui: &mut egui::Ui, k: K, units: f32, spacing: f32, color: Color32, words: &str) {
    let galley = ui.painter().layout_job(crate::spaced_job(&words.to_uppercase(), k.font(mono_bold, units), color, spacing));
    let (rect, response) = ui.allocate_exact_size(galley.size(), Sense::hover());
    read_out(&response, words);
    ui.painter().galley(rect.min, galley, color);
}

/// A big line with room round it.
pub fn quote(ui: &mut egui::Ui, k: K, words: &str) {
    ui.add_space(k.l(16.0));
    say(ui, k, 24.0, TX, words);
    ui.add_space(k.l(16.0));
}

/// The centred words of a card: what it says, and a muted line under it.
pub fn says(ui: &mut egui::Ui, k: K, words: &str, muted: &str) {
    if !words.is_empty() {
        paragraph(ui, k, text_medium, 16.5, TX, true, words);
    }
    if !muted.is_empty() {
        paragraph(ui, k, text_medium, 15.0, MUT, true, muted);
    }
}

/// A hairline across.
pub fn hair(ui: &mut egui::Ui, k: K) {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), k.l(1.0).max(1.0)), Sense::hover());
    ui.painter().hline(rect.x_range(), rect.center().y, Stroke::new(1.0, SEP));
}

/// A glowing dot with its middle at `at`.
pub fn dot(painter: &Painter, k: K, at: Pos2, color: Color32) {
    let r = k.l(4.5);
    soft(painter, Rect::from_center_size(at, vec2(2.0 * r, 2.0 * r)), r, faint(color, 0.9), k.l(9.0), false);
    painter.circle_filled(at, r, color);
}

/// A status: a dot and a few words.
pub fn st(ui: &mut egui::Ui, k: K, color: Color32, words: &str) -> Response {
    let galley = ui.painter().layout_no_wrap(words.to_owned(), k.font(text_medium, 15.0), TX);
    let size = vec2(galley.size().x + k.l(17.0), galley.size().y);
    let (rect, response) = ui.allocate_exact_size(size, Sense::hover());
    read_out(&response, words);
    dot(ui.painter(), k, pos2(rect.left() + k.l(4.5), rect.center().y), color);
    ui.painter().galley(pos2(rect.left() + k.l(17.0), rect.top()), galley, TX);
    response
}

/// A short value in the fixed-width face.
pub fn value(ui: &mut egui::Ui, k: K, words: &str, color: Color32) -> Response {
    let galley = ui.painter().layout_no_wrap(words.to_owned(), k.font(mono_bold, 13.5), color);
    let (rect, response) = ui.allocate_exact_size(galley.size(), Sense::hover());
    read_out(&response, words);
    ui.painter().galley(rect.min, galley, color);
    response
}

/// A small outlined label.
pub fn tag(ui: &mut egui::Ui, k: K, words: &str, color: Color32) -> Response {
    let galley = ui.painter().layout_job(crate::spaced_job(&words.to_uppercase(), k.font(mono_bold, 10.5), color, 0.08));
    let (rect, response) = ui.allocate_exact_size(galley.size() + k.v(12.0, 7.0), Sense::hover());
    read_out(&response, words);
    ui.painter().rect_stroke(rect, k.l(6.0), Stroke::new(1.0, color), StrokeKind::Inside);
    ui.painter().galley(rect.center() - galley.size() / 2.0, galley, color);
    response
}

/// A section under its cyan head, `side` at the head's right.
pub fn sec<R>(ui: &mut egui::Ui, k: K, title: &str, side: &str, body: impl FnOnce(&mut egui::Ui) -> R) -> R {
    // Wrapped by what the title leaves: the right-hand box is only as wide as
    // what stood in it last, which would hold longer words to that.
    let room = ui.available_width();
    let head = ui.painter().layout_job(crate::spaced_job(&title.to_uppercase(), k.font(mono_bold, 12.5), CY, 0.15));
    let most = (room - head.size().x - k.l(12.0)).max(room * 0.3);
    sec_with(
        ui,
        k,
        title,
        |ui| {
            if !side.is_empty() {
                let galley = wrapped(ui, k, text_medium, 13.5, MUT, most, side);
                let (rect, response) = ui.allocate_exact_size(galley.size(), Sense::hover());
                read_out(&response, side);
                ui.painter().galley(rect.min, galley, MUT);
            }
        },
        body,
    )
}

/// `sec` with something to press at the head's right.
pub fn sec_with<R>(ui: &mut egui::Ui, k: K, title: &str, side: impl FnOnce(&mut egui::Ui), body: impl FnOnce(&mut egui::Ui) -> R) -> R {
    let room = ui.available_width();
    let galley = ui.painter().layout_job(crate::spaced_job(&title.to_uppercase(), k.font(mono_bold, 12.5), CY, 0.15));
    let origin = ui.cursor().min;
    let id = ui.next_auto_id();
    ui.skip_ahead_auto_ids(1);
    let wide = (room - galley.size().x - k.l(12.0)).max(room * 0.3);
    let (side_rect, _) = at_right(ui, id, Rect::from_min_size(origin, vec2(room, k.l(18.0))), wide, side);
    let high = k.l(18.0).max(side_rect.height());
    let (rect, response) = ui.allocate_exact_size(vec2(room, high), Sense::hover());
    read_out(&response, title);
    ui.painter().galley(pos2(rect.left(), rect.top() + (k.l(18.0) - galley.size().y) / 2.0), galley, CY);
    ui.add_space(k.l(5.0));
    let out = body(ui);
    ui.add_space(k.l(26.0));
    out
}

/// Draw `body` with its right end at `rect`'s right, from `rect`'s top. Its
/// width is what it took last frame (kept under `id`), `most` at most.
pub(super) fn at_right<R>(ui: &mut egui::Ui, id: egui::Id, rect: Rect, most: f32, body: impl FnOnce(&mut egui::Ui) -> R) -> (Rect, R) {
    at_right_in(ui, id, rect, most, Align::Min, body)
}

/// `at_right` with the pieces' heights lined up by `align`. Centred only where
/// `rect`'s height is the line's own (the bar): elsewhere the line takes its
/// height from what stands here, and centring would feed on itself.
pub(super) fn at_right_in<R>(ui: &mut egui::Ui, id: egui::Id, rect: Rect, most: f32, align: Align, body: impl FnOnce(&mut egui::Ui) -> R) -> (Rect, R) {
    let was: Option<egui::Vec2> = ui.data(|d| d.get_temp(id));
    let wide = was.map_or(most, |s| s.x.min(most));
    let tall = was.map_or(rect.height(), |s| s.y);
    let top = rect.top() + ((rect.height() - tall) / 2.0).max(0.0);
    // Laid out with all the room, only placed by what it took: held to that
    // width, a longer button that has since taken the spot would stay cut.
    let room = Rect::from_min_size(pos2(rect.right() - wide, top), vec2(most, tall.max(1.0)));
    let layout = egui::Layout::left_to_right(align);
    let mut child = ui.new_child(UiBuilder::new().scope_id(id.with("right")).max_rect(room).layout(layout));
    child.set_clip_rect(ui.clip_rect());
    // What is wider than last time gets the room it needs, not the old width.
    child.set_max_width(most);
    // Hidden until its width is known, so that it never jumps.
    if was.is_none() {
        child.set_invisible();
    }
    let out = body(&mut child);
    let used = child.min_rect();
    let now = if used.width() > 0.5 { used.size() } else { vec2(0.0, 0.0) };
    if was.is_none_or(|s| (s - now).length() > 0.5) {
        ui.data_mut(|d| d.insert_temp(id, now));
        ui.ctx().request_discard("a right-hand side found its width");
    }
    (Rect::from_min_size(room.min, now), out)
}

/// What stands at the left of a row.
enum Pic<'a> {
    None,
    Sticker(Sticker),
    Dot(Color32),
    Buddy(Box<Dressed>),
    /// A word in the fixed-width face, in so many units.
    Number(&'a str, Color32, f32),
}

/// One line of a list: a picture, a bold name, a muted line, and buttons at
/// the right; a hairline under.
pub struct Row<'a> {
    name: &'a str,
    sub: &'a str,
    tail: Option<(&'a str, Color32)>,
    value: Option<(&'a str, Color32)>,
    pic: Pic<'a>,
    tint: Color32,
    click: bool,
    on: bool,
    thin: bool,
    plain: bool,
    indent: usize,
    label: Option<&'a str>,
}

impl<'a> Row<'a> {
    pub fn new(name: &'a str) -> Self {
        Row {
            name,
            sub: "",
            tail: None,
            value: None,
            pic: Pic::None,
            tint: TX,
            click: false,
            on: false,
            thin: false,
            plain: false,
            indent: 0,
            label: None,
        }
    }

    /// The muted line under the name.
    #[allow(clippy::should_implement_trait)] // the drawing calls it sub
    pub fn sub(mut self, words: &'a str) -> Self {
        self.sub = words;
        self
    }

    /// Words in their own colour at the end of the muted line.
    pub fn tail(mut self, words: &'a str, color: Color32) -> Self {
        self.tail = Some((words, color));
        self
    }

    /// A short value at the right, before any buttons.
    pub fn value(mut self, words: &'a str, color: Color32) -> Self {
        self.value = Some((words, color));
        self
    }

    pub fn sticker(mut self, what: Sticker) -> Self {
        self.pic = Pic::Sticker(what);
        self
    }

    pub fn dot(mut self, color: Color32) -> Self {
        self.pic = Pic::Dot(color);
        self
    }

    pub fn buddy(mut self, d: Dressed) -> Self {
        self.pic = Pic::Buddy(Box::new(d));
        self
    }

    /// A number or a version at the left, in a column `wide` units.
    pub fn number(mut self, words: &'a str, color: Color32, wide: f32) -> Self {
        self.pic = Pic::Number(words, color, wide);
        self
    }

    /// The name's colour.
    pub fn tint(mut self, color: Color32) -> Self {
        self.tint = color;
        self
    }

    /// The whole row is a button.
    pub fn clickable(mut self) -> Self {
        self.click = true;
        self
    }

    /// Chosen: a cyan line and name. Implies `clickable`.
    pub fn on(mut self, on: bool) -> Self {
        self.click = true;
        self.on = on;
        self
    }

    /// As low as its words.
    pub fn thin(mut self) -> Self {
        self.thin = true;
        self
    }

    /// The name is not bold (a line of a file tree, a sentence).
    pub fn plain(mut self) -> Self {
        self.plain = true;
        self
    }

    /// So many steps in from the left, as in a tree.
    pub fn indent(mut self, steps: usize) -> Self {
        self.indent = steps;
        self
    }

    /// What a screen reader calls it, when not its name and line.
    pub fn label(mut self, words: &'a str) -> Self {
        self.label = Some(words);
        self
    }

    pub fn show(self, ui: &mut egui::Ui, k: K) -> Response {
        self.show_with(ui, k, |_| ())
    }

    /// With `right` at the right end (buttons, a status).
    pub fn show_with(self, ui: &mut egui::Ui, k: K, right: impl FnOnce(&mut egui::Ui)) -> Response {
        let room = ui.available_width();
        let origin = ui.cursor().min;
        let id = ui.next_auto_id();
        ui.skip_ahead_auto_ids(2);
        let indent = k.l(26.0 * self.indent as f32);
        let pic_wide = match &self.pic {
            Pic::None => 0.0,
            Pic::Sticker(_) | Pic::Buddy(_) => k.l(46.0 + 13.0),
            Pic::Dot(_) => k.l(9.0 + 13.0),
            Pic::Number(_, _, wide) => k.l(*wide + 13.0),
        };
        let pic_high = match self.pic {
            Pic::Sticker(_) | Pic::Buddy(_) => k.l(44.0),
            _ => 0.0,
        };
        let value = self.value.map(|(v, c)| ui.painter().layout_no_wrap(v.to_owned(), k.font(mono_bold, 13.5), c));
        let value_wide = value.as_ref().map_or(0.0, |v| v.size().x + k.l(13.0));
        let right_was: egui::Vec2 = ui.data(|d| d.get_temp(id)).unwrap_or_default();
        let beside = right_was.x > 0.0;
        // Too little room beside the buttons: they go under the words.
        let under = beside && room - indent - pic_wide - value_wide - right_was.x - k.l(13.0) < k.l(150.0);
        let right_wide = if beside && !under { right_was.x + k.l(13.0) } else { 0.0 };
        let wide = room - indent - pic_wide - value_wide - right_wide;

        let hot_id = id.with("row");
        let hot = self.click && ui.ctx().read_response(hot_id).is_some_and(|r| r.hovered() || r.has_focus());
        let ink = if self.on || hot { CY } else { self.tint };
        let of = if self.plain { text_medium } else { text_strong };
        let name = (!self.name.is_empty()).then(|| wrapped(ui, k, of, 15.5, ink, wide, self.name));
        let small = (!self.sub.is_empty() || self.tail.is_some()).then(|| {
            let mut job = LayoutJob::default();
            job.wrap.max_width = wide.max(k.l(40.0));
            let font = k.font(text_medium, 13.5);
            let format = |color| egui::TextFormat { font_id: font.clone(), color, ..Default::default() };
            job.append(self.sub, 0.0, format(MUT));
            if let Some((words, color)) = self.tail {
                if !self.sub.is_empty() {
                    job.append(" \u{b7} ", 0.0, format(MUT));
                }
                job.append(words, 0.0, format(color));
            }
            ui.painter().layout_job(job)
        });
        let text_high = name.as_ref().map_or(0.0, |g| g.size().y) + small.as_ref().map_or(0.0, |g| g.size().y);
        let pad = k.l(if self.thin { 9.0 } else { 10.5 });
        let mut high = text_high.max(pic_high).max(if under { 0.0 } else { right_was.y }) + 2.0 * pad;
        if !self.thin {
            high = high.max(k.l(54.0));
        }
        let top_part = high;
        if under {
            high += right_was.y + k.l(8.0);
        }
        let rect = Rect::from_min_size(origin, vec2(room, high));

        let words = match self.label {
            Some(label) => label.to_owned(),
            None => {
                let mut words = self.name.to_owned();
                if let Pic::Number(n, ..) = self.pic {
                    words = format!("{n} {words}");
                }
                for more in [Some(self.sub), self.tail.map(|t| t.0), self.value.map(|v| v.0)].into_iter().flatten() {
                    if !more.is_empty() {
                        words = format!("{words}, {more}");
                    }
                }
                words
            }
        };
        // Before the buttons, so that theirs are their own clicks.
        let response = ui.interact(rect, hot_id, if self.click { Sense::click() } else { Sense::hover() });
        if self.click {
            response.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, self.on, &words));
        } else {
            read_out(&response, &words);
        }

        let painter = ui.painter();
        let mid = rect.top() + top_part / 2.0;
        let mut x = rect.left() + indent;
        match &self.pic {
            Pic::None => {}
            Pic::Sticker(what) => art::thing(painter, *what, Rect::from_min_size(pos2(x, mid - k.l(22.0)), k.v(46.0, 44.0)), 1.0),
            Pic::Buddy(d) => art::buddy(painter, d, Rect::from_min_size(pos2(x, mid - k.l(22.0)), k.v(46.0, 44.0)), 1.0, 1.0),
            Pic::Dot(color) => dot(painter, k, pos2(x + k.l(4.5), mid), *color),
            Pic::Number(n, color, wide) => {
                k.line(painter, pos2(x, mid), Align::Min, mono_bold, 13.5, 0.0, *color, k.l(*wide), n);
            }
        }
        x += pic_wide;
        let mut y = mid - text_high / 2.0;
        for galley in [name, small].into_iter().flatten() {
            let tall = galley.size().y;
            painter.galley(pos2(x, y), galley, MUT);
            y += tall;
        }
        if let Some(value) = value {
            let at = pos2(rect.right() - right_wide - value.size().x, mid - value.size().y / 2.0);
            painter.galley(at, value, MUT);
        }
        let line = if self.on { CY } else { SEP };
        painter.hline(rect.x_range(), rect.bottom() - 0.5, Stroke::new(1.0, line));
        focus_ring(ui, k, &response, rect, 4.0);

        let right_rect = if under {
            Rect::from_min_size(pos2(x, rect.top() + top_part), vec2(rect.right() - x, right_was.y))
        } else {
            Rect::from_min_size(rect.min, vec2(room, top_part))
        };
        let most = if under { rect.right() - x } else { room * 0.7 };
        at_right(ui, id, right_rect, most, |ui| {
            ui.spacing_mut().item_spacing = vec2(k.l(8.0), 0.0);
            right(ui);
        });
        ui.allocate_rect(rect, Sense::hover());
        if self.click {
            response.on_hover_cursor(CursorIcon::PointingHand)
        } else {
            response
        }
    }
}

/// Figures side by side: (value, what it is, the value's colour).
pub fn stats(ui: &mut egui::Ui, k: K, all: &[(&str, &str, Color32)]) {
    ui.add_space(k.l(14.0));
    let room = ui.available_width();
    let gap = k.l(10.0);
    let wide = (room - gap * all.len().saturating_sub(1) as f32) / all.len().max(1) as f32;
    let lay: Vec<_> = all
        .iter()
        .map(|(v, what, color)| {
            let centred = |of, units, color, words: &str| {
                let mut job = LayoutJob::simple(words.to_owned(), k.font(of, units), color, wide);
                job.halign = Align::Center;
                ui.painter().layout_job(job)
            };
            (centred(text_strong, 23.0, *color, v), centred(text_medium, 13.0, MUT, what))
        })
        .collect();
    let high = lay.iter().map(|(v, w)| v.size().y + w.size().y).fold(0.0, f32::max);
    let (rect, _) = ui.allocate_exact_size(vec2(room, high), Sense::hover());
    for (i, ((v, under), said)) in lay.into_iter().zip(all).enumerate() {
        let cell = Rect::from_min_size(pos2(rect.left() + i as f32 * (wide + gap), rect.top()), vec2(wide, high));
        let response = ui.interact(cell, ui.scope_id().with(("stat", i)), Sense::hover());
        read_out(&response, &format!("{} {}", said.0, said.1));
        let x = cell.center().x;
        let below = cell.top() + v.size().y;
        ui.painter().galley(pos2(x, cell.top()), v, said.2);
        ui.painter().galley(pos2(x, below), under, MUT);
    }
}

/// Steps of something running: those before `at` are done (with their time),
/// `at` is under way or, with `bad`, where it failed.
pub fn steps(ui: &mut egui::Ui, k: K, all: &[(&str, &str)], at: usize, bad: bool) {
    for (i, (words, time)) in all.iter().enumerate() {
        let done = i < at;
        let now = i == at;
        let color = match () {
            _ if done => TX,
            _ if now && bad => ER,
            _ if now => super::AM,
            _ => MUT,
        };
        let galley = wrapped(ui, k, text_medium, 15.0, color, ui.available_width() - k.l(90.0), words);
        let high = galley.size().y + k.l(13.0);
        let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), high), Sense::hover());
        let state = match () {
            _ if done => "done",
            _ if now && bad => "failed",
            _ if now => "now",
            _ => "to do",
        };
        read_out(&response, &format!("{words}: {state}"));
        let centre = pos2(rect.left() + k.l(6.5), rect.center().y);
        let painter = ui.painter();
        let r = k.l(6.5);
        if done || (now && bad) {
            let fill = if done { MI } else { ER };
            if done {
                soft(painter, Rect::from_center_size(centre, vec2(2.0 * r, 2.0 * r)), r, faint(MI, 0.8), k.l(8.0), false);
            }
            painter.circle_filled(centre, r, fill);
        } else if now {
            // A turning ring with a quarter open.
            let turn = if super::style::moving(ui.ctx()) { ui.input(|i| i.time) as f32 * std::f32::consts::TAU } else { 0.0 };
            let points: Vec<Pos2> = (0..=18)
                .map(|n| centre + egui::Vec2::angled(turn + n as f32 / 24.0 * std::f32::consts::TAU) * r)
                .collect();
            painter.add(egui::Shape::line(points, Stroke::new(k.l(1.5).max(1.0), super::AM)));
        } else {
            painter.circle_stroke(centre, r, Stroke::new(k.l(1.5).max(1.0), super::EDGE));
        }
        ui.painter().galley(pos2(rect.left() + k.l(24.0), rect.center().y - galley.size().y / 2.0), galley, color);
        if done && !time.is_empty() {
            k.line(ui.painter(), pos2(rect.right(), rect.center().y), Align::Max, mono_bold, 12.5, 0.0, MUT, 0.0, time);
        }
        ui.painter().hline(rect.x_range(), rect.bottom() - 0.5, Stroke::new(1.0, Color32::from_rgb(0x1d, 0x24, 0x46)));
    }
}

/// A progress track, `part` of it full.
pub fn trk(ui: &mut egui::Ui, k: K, part: f32, color: Color32) {
    ui.add_space(k.l(14.0));
    let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), k.l(6.0)), Sense::hover());
    read_out(&response, &format!("{}%", (part.clamp(0.0, 1.0) * 100.0).round()));
    let r = rect.height() / 2.0;
    ui.painter().rect_filled(rect, r, EMPTY);
    let full = Rect::from_min_size(rect.min, vec2(rect.width() * part.clamp(0.0, 1.0), rect.height()));
    if full.width() > 0.5 {
        soft(ui.painter(), full, r, faint(color, 0.8), k.l(10.0), false);
        ui.painter().rect_filled(full, r, color);
    }
    ui.add_space(k.l(6.0));
}

/// A small line graph of `points`, `most` at its top.
pub fn spark(ui: &mut egui::Ui, k: K, points: &[f32], most: f32, color: Color32) {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), k.l(52.0)), Sense::hover());
    if points.len() < 2 {
        return;
    }
    let line = points
        .iter()
        .enumerate()
        .map(|(i, v)| {
            let x = rect.left() + rect.width() * i as f32 / (points.len() - 1) as f32;
            pos2(x, rect.bottom() - k.l(2.0) - (v / most.max(f32::EPSILON)).clamp(0.0, 1.0) * (rect.height() - k.l(6.0)))
        })
        .collect();
    ui.painter().add(egui::Shape::line(line, Stroke::new(k.l(2.0).max(1.0), color)));
}

/// A measure: its name, how much now, and its graph.
#[allow(clippy::too_many_arguments)]
pub fn gauge(ui: &mut egui::Ui, k: K, name: &str, now: &str, of: &str, points: &[f32], most: f32, color: Color32) {
    ui.add_space(k.l(10.0));
    let room = ui.available_width();
    let (rect, response) = ui.allocate_exact_size(vec2(room, k.l(30.0)), Sense::hover());
    read_out(&response, &format!("{name}: {now} {of}"));
    let painter = ui.painter();
    let y = rect.center().y;
    let mut x = rect.right();
    if !of.is_empty() {
        x = k.line(painter, pos2(x, y + k.l(3.0)), Align::Max, text_medium, 13.0, 0.0, MUT, 0.0, of).left() - k.l(5.0);
    }
    k.line(painter, pos2(x, y), Align::Max, text_strong, 22.0, 0.0, TX, 0.0, now);
    k.line(painter, pos2(rect.left(), y), Align::Min, text_medium, 15.0, 0.0, MUT, room * 0.5, name);
    if points.len() >= 2 {
        spark(ui, k, points, most, color);
    }
    ui.add_space(k.l(12.0));
    hair(ui, k);
}

/// Nothing here yet: a picture, what that means and what to do.
pub fn empty(ui: &mut egui::Ui, k: K, what: Sticker, title: &str, line: &str) {
    ui.add_space(k.l(24.0));
    let room = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(vec2(room, k.l(110.0)), Sense::hover());
    art::standing(ui.painter(), what, Rect::from_center_size(rect.center(), vec2(room.min(k.l(160.0)), rect.height())));
    ui.add_space(k.l(12.0));
    paragraph(ui, k, text_strong, 17.0, TX, true, title);
    if !line.is_empty() {
        ui.add_space(k.l(4.0));
        paragraph(ui, k, text_medium, 14.0, MUT, true, line);
    }
    ui.add_space(k.l(20.0));
}

/// Still reading: a turning ring and a few words.
pub fn loading(ui: &mut egui::Ui, k: K, words: &str) {
    ui.add_space(k.l(10.0));
    steps(ui, k, &[(words, "")], 0, false);
}

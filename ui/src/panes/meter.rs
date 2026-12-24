//! Numbers and waiting: stats, steps, bars, gauges, the empty and the loading page.

use super::list::{hair, paragraph, read_out, wrapped};

use eframe::egui::{
    self, pos2, text::LayoutJob, vec2, Align, Color32, Pos2, Rect, Sense,
    Stroke,
};

use super::{
    art,
    style::{faint, K}, EMPTY, ER, MI, MUT, TX,
};
use crate::{fit::soft, mono_bold, sticker::Sticker, text_medium, text_strong};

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

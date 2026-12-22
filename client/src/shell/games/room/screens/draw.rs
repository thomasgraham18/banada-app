//! Snow Doodle: the night-snow canvas, the drawer's tools, the guess box and
//! the scores. The drawer's strokes are shown at once and posted at most once
//! a second.

use banada_core::games_draw::{points, push_point, Line, Move, Phase, View, COLOURS, DRAW_MS, ERASER, GUESS_CHARS, HEIGHT, IDLE_MS, MAX_LINES, MAX_POINTS, NUDGE_MS, PICK_MS, POST_LINES, POST_POINTS, SHOW_MS, WIDTH};
use banada_ui::{self as kit, buddy as art, sprite::Pose, text, text_strong};
use eframe::egui::{self, pos2, vec2, Color32, Pos2, RichText, Sense, Shape, Stroke, StrokeKind};
use serde_json::Value;

use super::{Screen, SeatFace, Seated};
use crate::shell::buddy;

const TOOLS: f32 = 96.0;
const SIDE: f32 = 210.0;
/// Seconds between two posts of strokes.
const SEND_EVERY: f64 = 1.0;
/// Points closer than this to the last are left out.
const STEP: f32 = 4.0;
const WIDTHS: [f32; 3] = [3.0, 8.0, 18.0];
const SNOW_NIGHT: Color32 = Color32::from_rgb(0x0b, 0x11, 0x2b);
/// Snow white, cyan, green, amber, violet, pink, orange, slate.
const INKS: [(&str, Color32); COLOURS as usize] = [
    ("Snow white", Color32::from_rgb(0xf4, 0xf7, 0xff)),
    ("Glacier cyan", Color32::from_rgb(0x7f, 0xf0, 0xff)),
    ("Aurora green", Color32::from_rgb(0x5e, 0xf2, 0x8a)),
    ("Lantern amber", Color32::from_rgb(0xff, 0xc8, 0x4d)),
    ("Dusk violet", Color32::from_rgb(0xb4, 0x9c, 0xff)),
    ("Pink", Color32::from_rgb(0xff, 0x8a, 0xd0)),
    ("Orange", Color32::from_rgb(0xff, 0x86, 0x3d)),
    ("Slate grey", Color32::from_rgb(0x7a, 0x86, 0x99)),
];

#[derive(Default)]
pub struct Doodle {
    turn: Option<u32>,
    seq: Option<u32>,
    /// When the current phase ends, on the window's clock.
    ends: f64,
    /// The drawer's own copy of the drawing.
    mine: Vec<Line>,
    /// Pieces not yet posted.
    pending: Vec<Line>,
    next: u16,
    /// The pen is down at this point.
    down: Option<(f32, f32)>,
    sent_at: f64,
    colour: u8,
    size: u8,
    eraser: bool,
    sure: bool,
    guess: String,
}

impl Doodle {
    fn follow(&mut self, view: &View, now: f64) {
        if self.turn != Some(view.turn) {
            self.turn = Some(view.turn);
            self.mine = view.lines.clone();
            self.next = self.mine.iter().map(|l| l.i + 1).max().unwrap_or(0);
            self.pending.clear();
            self.down = None;
            self.sure = false;
            self.guess.clear();
            self.seq = None;
        }
        if self.seq != Some(view.seq) {
            self.seq = Some(view.seq);
            self.ends = now + view.left_ms as f64 / 1000.0;
        }
    }

    /// The pen is down at `at`, in canvas units.
    fn draw_to(&mut self, at: (f32, f32)) {
        let used: usize = self.mine.iter().map(|l| l.p.len() / 4).sum();
        if used >= MAX_POINTS {
            return;
        }
        match self.down {
            Some(last) if (last.0 - at.0).hypot(last.1 - at.1) < STEP => return,
            Some(_) => {}
            None => {
                if self.mine.len() >= MAX_LINES {
                    return;
                }
                let c = if self.eraser { ERASER } else { self.colour };
                self.mine.push(Line { i: self.next, c, w: self.size, p: String::new() });
                self.next = self.next.saturating_add(1);
            }
        }
        self.down = Some(at);
        let Some(line) = self.mine.last_mut() else { return };
        push_point(&mut line.p, at.0 as u16, at.1 as u16);
        if self.pending.last().is_none_or(|l| l.i != line.i) {
            self.pending.push(Line { p: String::new(), ..line.clone() });
        }
        if let Some(piece) = self.pending.last_mut() {
            push_point(&mut piece.p, at.0 as u16, at.1 as u16);
        }
    }

    /// As much of what waits as one post holds.
    fn post(&mut self) -> Vec<Line> {
        let mut out = Vec::new();
        let mut room = POST_POINTS * 4;
        while !self.pending.is_empty() && out.len() < POST_LINES && room > 0 {
            if self.pending[0].p.len() <= room {
                room -= self.pending[0].p.len();
                out.push(self.pending.remove(0));
            } else {
                let rest = self.pending[0].p.split_off(room);
                out.push(self.pending[0].clone());
                self.pending[0].p = rest;
                room = 0;
            }
        }
        out
    }

    /// The pens, and undo and clear.
    fn tools(&mut self, ui: &mut egui::Ui, turn: u32) -> Option<Move> {
        let mut out = None;
        ui.horizontal(|ui| {
            for (i, wide) in WIDTHS.iter().enumerate() {
                let (rect, r) = ui.allocate_exact_size(vec2(26.0, 26.0), Sense::click());
                let name = ["Thin", "Medium", "Thick"][i];
                r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, name));
                ui.painter().circle_filled(rect.center(), wide / 2.0 + 1.0, kit::pal::warm_white());
                if usize::from(self.size) == i {
                    ui.painter().circle_stroke(rect.center(), 12.0, Stroke::new(2.0, kit::pal::cyan()));
                }
                if r.clicked() {
                    self.size = i as u8;
                }
            }
        });
        for row in INKS.chunks(3).enumerate() {
            ui.horizontal(|ui| {
                for (k, (name, color)) in row.1.iter().enumerate() {
                    let i = (row.0 * 3 + k) as u8;
                    let (rect, r) = ui.allocate_exact_size(vec2(26.0, 26.0), Sense::click());
                    r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, *name));
                    ui.painter().circle_filled(rect.center(), 9.0, *color);
                    if !self.eraser && self.colour == i {
                        ui.painter().circle_stroke(rect.center(), 12.0, Stroke::new(2.0, kit::pal::warm_white()));
                    }
                    if r.on_hover_text(*name).clicked() {
                        (self.colour, self.eraser) = (i, false);
                    }
                }
            });
        }
        if ui.selectable_label(self.eraser, "Eraser").clicked() {
            self.eraser = !self.eraser;
        }
        let key = ui.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, egui::Key::Z));
        if kit::secondary_button(ui, "Undo", !self.mine.is_empty()) || key {
            if let Some(line) = self.mine.pop() {
                self.pending.retain(|l| l.i != line.i);
                self.down = None;
                out = Some(Move::Undo { turn, i: line.i });
            }
        }
        if kit::secondary_button(ui, if self.sure { "Sure?" } else { "Clear" }, !self.mine.is_empty()) && std::mem::replace(&mut self.sure, true) {
            self.sure = false;
            self.mine.clear();
            self.pending.clear();
            self.down = None;
            out = Some(Move::Clear { turn, i: self.next.saturating_sub(1) });
        }
        out
    }

    fn canvas(&mut self, ui: &mut egui::Ui, view: &View, drawing: bool, size: egui::Vec2) {
        let (rect, response) = ui.allocate_exact_size(size, if drawing { Sense::click_and_drag() } else { Sense::hover() });
        let scale = rect.width() / f32::from(WIDTH);
        if drawing {
            ui.ctx().set_cursor_icon(if response.hovered() { egui::CursorIcon::Crosshair } else { egui::CursorIcon::Default });
            let at = response.interact_pointer_pos().map(|p| {
                let p = (p - rect.min) / scale;
                (p.x.clamp(0.0, f32::from(WIDTH)), p.y.clamp(0.0, f32::from(HEIGHT)))
            });
            match at {
                Some(at) if response.is_pointer_button_down_on() || response.clicked() => {
                    self.sure = false;
                    self.draw_to(at);
                }
                _ => {}
            }
            if !response.is_pointer_button_down_on() {
                self.down = None;
            }
        }
        let painter = ui.painter_at(rect);
        painter.rect_filled(rect, 8.0, SNOW_NIGHT);
        for line in if drawing { &self.mine } else { &view.lines } {
            let color = INKS.get(usize::from(line.c)).map_or(SNOW_NIGHT, |c| c.1);
            let wide = WIDTHS[usize::from(line.w).min(2)] * scale;
            let path: Vec<Pos2> = points(&line.p).map(|(x, y)| rect.min + vec2(f32::from(x), f32::from(y)) * scale).collect();
            for &p in &path {
                painter.circle_filled(p, wide / 2.0, color);
            }
            if path.len() > 1 {
                painter.add(Shape::line(path, Stroke::new(wide, color)));
            }
        }
        painter.rect_stroke(rect, 8.0, Stroke::new(2.0, kit::pal::muted()), StrokeKind::Inside);
    }
}

/// A row of the scoreboard.
fn score(ui: &mut egui::Ui, face: &SeatFace, seat: usize, view: &View, moves: bool) {
    let (rect, _) = ui.allocate_exact_size(vec2(SIDE, 38.0), Sense::hover());
    let painter = ui.painter_at(rect);
    let got = view.got.get(seat).copied().unwrap_or_default();
    if let Some(d) = &face.dressed {
        let size = 30.0;
        let hop = if got && moves { (ui.input(|i| i.time) * 6.0).sin().abs() as f32 * 4.0 } else { 0.0 };
        let foot = buddy::standing(d, pos2(rect.left() + 20.0, rect.bottom() - 2.0 - hop), size);
        art::paint_buddy(&painter, d, foot, size, Pose::default());
    }
    let gone = view.gone.get(seat).copied().unwrap_or_default();
    let color = if gone { kit::pal::muted() } else { kit::pal::warm_white() };
    let mut name = face.name.clone();
    if gone {
        name.push_str(" (left)");
    } else if seat == view.drawer && view.phase != Phase::Done {
        name.push_str(" (drawing)");
    }
    painter.text(pos2(rect.left() + 44.0, rect.center().y), egui::Align2::LEFT_CENTER, name, text_strong(13.0), color);
    let mut points = view.scores.get(seat).copied().unwrap_or(0).to_string();
    if let Some(gain) = view.gains.get(seat).filter(|g| **g > 0) {
        points = format!("+{gain}  {points}");
    }
    painter.text(pos2(rect.right() - 4.0, rect.center().y), egui::Align2::RIGHT_CENTER, points, text(13.0), color);
    if got {
        let c = pos2(rect.left() + 36.0, rect.top() + 9.0);
        painter.add(Shape::line(vec![c + vec2(-5.0, 0.0), c + vec2(-1.0, 4.0), c + vec2(6.0, -5.0)], Stroke::new(2.5, kit::pal::mint())));
    }
}

fn say(ui: &mut egui::Ui, line: impl Into<String>, size: f32, color: Color32) {
    ui.label(RichText::new(line.into()).font(text(size)).color(color));
}

impl Screen for Doodle {
    fn show(&mut self, ui: &mut egui::Ui, table: &Seated) -> Option<Value> {
        let view: View = serde_json::from_value(table.view.clone()).unwrap_or_default();
        let now = ui.input(|i| i.time);
        self.follow(&view, now);
        let left = (self.ends - now).max(0.0);
        let drawer = table.your == Some(view.drawer);
        let name = |s: usize| table.seats.get(s).map_or("", |f| f.name.as_str());
        let drawing = drawer && view.phase == Phase::Draw && !table.over;
        let mut out = None;

        ui.vertical_centered(|ui| {
            say(ui, format!("Round {} of {}", view.round, view.rounds), 13.0, kit::pal::muted());
            let blanks: String = view.mask.chars().flat_map(|c| [c, ' ']).collect();
            let head = match view.phase {
                _ if table.over => match table.winners {
                    [] => "The snow settles. No winner.".to_owned(),
                    [w] if table.your == Some(*w) => "Best doodler in the village: you!".to_owned(),
                    w => format!("Best doodler: {}", w.iter().map(|&s| name(s)).collect::<Vec<_>>().join(" and ")),
                },
                Phase::Pick if drawer => "Pick a word to draw.".to_owned(),
                Phase::Pick => format!("{} is picking a word.", name(view.drawer)),
                Phase::Draw if drawer => format!("Draw: {}", view.word),
                Phase::Draw => blanks,
                Phase::Show | Phase::Done if view.word.is_empty() => "Turn over.".to_owned(),
                Phase::Show | Phase::Done => format!("The word was {}.", view.word),
            };
            ui.label(RichText::new(head).font(text_strong(22.0)).color(kit::pal::warm_white()));
            let whole = match view.phase {
                Phase::Pick => PICK_MS,
                Phase::Draw => DRAW_MS,
                _ => SHOW_MS,
            } as f64
                / 1000.0;
            let (bar, _) = ui.allocate_exact_size(vec2(ui.available_width().min(420.0), 5.0), Sense::hover());
            if !table.over {
                ui.painter().rect_filled(bar, 2.0, kit::pal::muted().gamma_multiply(0.3));
                let mut full = bar;
                full.set_width(bar.width() * (left / whole).min(1.0) as f32);
                ui.painter().rect_filled(full, 2.0, if left <= 5.0 { kit::pal::amber() } else { kit::pal::cyan() });
                ui.ctx().request_repaint_after(std::time::Duration::from_millis(200));
            }
            let still = view.phase == Phase::Draw && view.lines.is_empty() && self.mine.is_empty();
            let nudge = still && left * 1000.0 <= (DRAW_MS - NUDGE_MS) as f64 && left * 1000.0 > (DRAW_MS - IDLE_MS) as f64;
            say(ui, if nudge { "Mr. Walrus: Draw something!" } else { " " }, 13.0, kit::pal::amber());
        });

        if view.phase == Phase::Pick && drawer {
            ui.horizontal(|ui| {
                for (i, word) in view.choices.iter().enumerate() {
                    if kit::secondary_button(ui, word, true) {
                        out = Some(Move::Pick { turn: view.turn, choice: i as u8 });
                    }
                }
            });
            ui.add_space(8.0);
        }

        let tools = if drawer { TOOLS } else { 0.0 };
        let gaps = 3.0 * ui.spacing().item_spacing.x;
        let wide = (ui.available_width() - tools - SIDE - gaps).min((ui.available_height() - 60.0) * 4.0 / 3.0).clamp(280.0, 800.0);
        ui.horizontal_top(|ui| {
            if drawer {
                ui.vertical(|ui| {
                    ui.set_width(TOOLS);
                    if drawing {
                        out = self.tools(ui, view.turn).or(out.take());
                    }
                });
            }
            self.canvas(ui, &view, drawing, vec2(wide, wide * 0.75));
            ui.vertical(|ui| {
                ui.set_width(SIDE);
                for (seat, face) in table.seats.iter().enumerate() {
                    score(ui, face, seat, &view, table.moves);
                }
                ui.add_space(6.0);
                for f in &view.feed {
                    let who = name(f.seat);
                    match () {
                        _ if f.got => say(ui, format!("{who} got it!"), 13.0, kit::pal::mint()),
                        _ => say(ui, format!("{who}: {}", f.text), 13.0, kit::pal::muted()),
                    }
                    if f.close {
                        say(ui, "So close!", 13.0, kit::pal::amber());
                    }
                }
            });
        });

        ui.add_space(8.0);
        if view.phase == Phase::Draw && !drawer && !table.over {
            if let Some(seat) = table.your {
                if view.got.get(seat) == Some(&true) {
                    say(ui, "You've got it! Shush now.", 15.0, kit::pal::mint());
                } else {
                    ui.horizontal(|ui| {
                        let edit = ui.add(egui::TextEdit::singleline(&mut self.guess).char_limit(GUESS_CHARS).hint_text("Type your guess").desired_width(wide.min(360.0)));
                        let entered = edit.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                        let pressed = kit::primary_button(ui, "Guess", !self.guess.trim().is_empty());
                        if (entered || pressed) && !self.guess.trim().is_empty() {
                            out = Some(Move::Guess { turn: view.turn, text: std::mem::take(&mut self.guess) });
                            edit.request_focus();
                        }
                    });
                }
            }
        }

        // Strokes go a second apart, in pieces.
        if drawing && !self.pending.is_empty() {
            let wait = self.sent_at + SEND_EVERY - now;
            if wait <= 0.0 && out.is_none() {
                self.sent_at = now;
                out = Some(Move::Ink { turn: view.turn, lines: self.post() });
            } else {
                ui.ctx().request_repaint_after(std::time::Duration::from_secs_f64(wait.max(0.05)));
            }
        }
        out.and_then(|m| serde_json::to_value(m).ok())
    }
}

//! Before it hatches: four quick questions, each a toy (a rope, a slider, a
//! sky, a grab). The answers tilt which buddy comes out and build its aura
//! (`banada_core::quiz`). Skippable, and asked once: a buddy that hatched
//! before there were questions gets them once too, only for its aura.

use banada_core::quiz::{self, Answers, Grab, Reply, BANANAS, GRAB_MS, HOURS, PULL};
use banada_ui::{
    self as kit,
    buddy::{self as art, glow_color, Dressed},
    mono, notch,
    quiz_art::{self, Thing, BANANA, FLOE, SKY},
    space,
    sprite::Pose,
    text_strong,
};
use eframe::egui::{
    self, emath::Rot2, epaint::TextShape, pos2, vec2, Align, Align2, Color32, CursorIcon, Layout, Pos2, Rect, Sense, Shape, Stroke, Vec2,
};

use super::met::part;

/// The boards' screen: 880 wide with 48 on both sides.
const WIDTH: f32 = 784.0;
/// Seconds a question takes to fade in, the things to tip away, and the
/// crack to run into the ice block.
const FADE: f64 = 0.2;
const TIP: f32 = 0.35;
const CRACK: f64 = 0.7;
/// What can be grabbed, and how each card leans, in degrees.
const CARDS: [(Grab, f32); 4] = [(Grab::Hand, -3.0), (Grab::Rod, 2.0), (Grab::Compass, -2.0), (Grab::Cocoa, 3.0)];

/// From the middle of the sun to the ends of its rays, on the board.
const SUN: f32 = 32.0;
/// The window the screens are drawn for, and how much larger they ever get.
const USUAL: Vec2 = Vec2::new(1280.0, 800.0);
const MOST_GROWN: f32 = 1.8;

/// How much larger than drawn a first-meeting screen is on `page`: it grows
/// with a big window, and never shrinks.
pub(super) fn grown(page: Vec2) -> f32 {
    (page.x / USUAL.x).min(page.y / USUAL.y).clamp(1.0, MOST_GROWN)
}
/// How much further the cards lean that weren't grabbed, in degrees. More, and
/// neighbours' corners meet.
const LEAN_MORE: f32 = 2.0;

/// Who the questions are for.
pub enum For<'a> {
    /// The block of ice at the door.
    Egg,
    /// A buddy that hatched before there were questions.
    Hatched(&'a Dressed),
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Done {
    Answered(Answers),
    Skipped,
}

pub struct Quiz {
    /// The question on screen, 0 to 3.
    at: usize,
    /// When it came up (egui time).
    since: Option<f64>,
    /// The notches the three sliders are on.
    pull: usize,
    banana: usize,
    hour: usize,
    /// What was grabbed, and after how many milliseconds.
    grab: Option<(Grab, u32)>,
    /// When the crack started to run.
    cracking: Option<f64>,
    /// How much larger than drawn (`grown`).
    k: f32,
}

impl Default for Quiz {
    fn default() -> Self {
        // Both, 5 / 10, the afternoon.
        Quiz { at: 0, since: None, pull: PULL as usize, banana: 4, hour: 2, grab: None, cracking: None, k: 1.0 }
    }
}

impl Quiz {
    fn answers(&self) -> Answers {
        let (grab, grab_ms) = self.grab.unwrap_or((Grab::Nothing, GRAB_MS));
        Answers { pull: self.pull(), banana: self.banana as u8 + 1, hour: self.hour as u8, grab, grab_ms }
    }

    /// -3 (cats) to 3 (dogs).
    fn pull(&self) -> i8 {
        self.pull as i8 - PULL
    }

    /// What the answer on screen says back. `None`: nothing grabbed yet.
    fn reply(&self) -> Option<Reply> {
        let a = self.answers();
        match self.at {
            0 => Some(quiz::pull_reply(a.pull)),
            1 => Some(quiz::banana_reply(a.banana)),
            2 => Some(quiz::hour_reply(a.hour)),
            _ => self.grab.map(|(grab, _)| quiz::grab_reply(grab)),
        }
    }

    #[cfg(debug_assertions)]
    pub fn preview(word: &str) -> Option<Quiz> {
        let base = Quiz { since: Some(-10.0), pull: 5, banana: 6, hour: 5, ..Quiz::default() };
        Some(match word {
            "q1" => Quiz { at: 0, ..base },
            "q2" => Quiz { at: 1, ..base },
            "q3" => Quiz { at: 2, ..base },
            "q3-day" => Quiz { at: 2, hour: 1, ..base },
            // The clock still runs.
            "q4" => Quiz { at: 3, since: Some(2.5), ..base },
            "q4-hand" => Quiz { at: 3, grab: Some((Grab::Hand, 1200)), ..base },
            "q4-late" => Quiz { at: 3, ..base },
            _ => return None,
        })
    }

    /// Past the first question.
    pub fn begun(&self) -> bool {
        self.at > 0
    }

    /// Draw the question on screen. Returns how it ended, once it did.
    pub fn show(&mut self, ui: &mut egui::Ui, who: &For, moves: bool) -> Option<Done> {
        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(kit::look().ground))
            .show(ui, |ui| {
                let page = ui.max_rect();
                let k = grown(page.size());
                self.k = k;
                let width = (WIDTH * k).min(page.width() - 96.0);
                let tight = page.height() < 700.0;
                let (top, bottom) = if tight { (24.0, 20.0) } else { (40.0 * k, 36.0 * k) };
                // In a tall window it stands in the middle.
                let tall = (page.height() - top - bottom).min(USUAL.y * k);
                let area = Rect::from_center_size(
                    pos2(page.center().x, page.top() + top + (page.height() - top - bottom) / 2.0),
                    vec2(width, tall),
                );
                match self.cracking {
                    Some(from) => self.crack(ui, area, from, moves),
                    None => self.question(ui, area, who, moves),
                }
            })
            .inner
    }

    fn question(&mut self, ui: &mut egui::Ui, area: Rect, who: &For, moves: bool) -> Option<Done> {
        let time = ui.input(|i| i.time);
        let shown_for = time - *self.since.get_or_insert(time);
        if moves && shown_for < FADE {
            ui.set_opacity(((shown_for / FADE) as f32).max(0.05));
            ui.ctx().request_repaint();
        }
        self.header(ui, area, who);
        let k = self.k;

        let title = ["Cat or dog?", "Rate a banana, 1 to 10", "When do you feel most like yourself?", "The ice cracks. Grab one thing."][self.at];
        // A hello before the very first question.
        let hello = self.at == 0 && matches!(who, For::Egg);
        if hello {
            let at = Rect::from_min_max(area.min + vec2(0.0, 64.0 * k), area.right_bottom());
            part(ui, at, Layout::top_down(Align::Min)).label(egui::RichText::new("Before anything else, somebody wants to meet you.").font(banada_ui::text(16.0 * k)).color(kit::pal::text()));
        }
        let titled = Rect::from_min_max(area.min + vec2(0.0, if hello { 86.0 } else { 76.0 } * k), area.right_bottom());
        kit::script_title(&mut part(ui, titled, Layout::top_down(Align::Min)), title, 46.0 * k);

        // From the bottom: the buttons under their line, then the reply.
        let foot = Rect::from_min_max(pos2(area.left(), area.bottom() - 62.0 * k), area.max);
        let reply = Rect::from_min_max(pos2(area.left(), foot.top() - 62.0 * k), pos2(area.right(), foot.top() - 10.0 * k));
        let middle = Rect::from_min_max(pos2(area.left(), area.top() + 142.0 * k), pos2(area.right(), reply.top() - 8.0 * k));
        match self.at {
            0 => self.cat_or_dog(ui, middle, moves),
            1 => self.rate_a_banana(ui, middle, moves),
            2 => self.your_hour(ui, middle, moves),
            _ => self.grab_one(ui, middle, shown_for, moves),
        }

        let mut words = part(ui, reply, Layout::left_to_right(Align::Center));
        words.spacing_mut().item_spacing.x = 14.0 * k;
        match self.reply() {
            Some((line, word)) => {
                words.label(egui::RichText::new(line).font(text_strong(22.0 * k)).color(kit::pal::warm_white()));
                kit::tag_scaled(&mut words, word, kit::pal::mint(), k);
            }
            None => drop(kit::mono_label(&mut words, "Tap one before the timer runs out", 12.0 * k, kit::pal::muted(), 0.18)),
        }

        ui.painter().hline(foot.x_range(), foot.top() + 0.5, Stroke::new(1.0, kit::look().line));
        let buttons = Rect::from_min_max(foot.min + vec2(0.0, 18.0 * k), foot.max);
        let mut left = part(ui, buttons, Layout::left_to_right(Align::Center));
        if quiet_button(&mut left, "Skip, surprise me", k) {
            return Some(Done::Skipped);
        }
        let mut right = part(ui, buttons, Layout::right_to_left(Align::Center));
        let next = match (self.at, who) {
            (..=2, _) => "Next →",
            (_, For::Egg) => "Crack it open →",
            (_, For::Hatched(_)) => "There it is →",
        };
        if kit::primary_button_scaled(&mut right, next, self.reply().is_some(), k) {
            if self.at < 3 {
                self.at += 1;
                self.since = None;
                // Or the next slider's arrow keys would go to a button that is gone.
                ui.memory_mut(|m| m.stop_text_input());
            } else if moves && matches!(who, For::Egg) {
                self.cracking = Some(time);
            } else {
                return Some(Done::Answered(self.answers()));
            }
            ui.ctx().request_repaint();
        }
        None
    }

    /// How far it is, and who is waiting.
    fn header(&self, ui: &mut egui::Ui, area: Rect, who: &For) {
        let k = self.k;
        let (eyebrow, waiting) = match who {
            For::Egg => ("Before it hatches", "Something's moving in there"),
            For::Hatched(_) => ("What's missing", "Something's coming together"),
        };
        let mut left = part(ui, area, Layout::top_down(Align::Min));
        kit::mono_label(&mut left, &format!("{eyebrow} · {} / 4", self.at + 1), 12.0 * k, kit::accent(), 0.25);
        let y = area.top() + 32.0 * k;
        for i in 0..4 {
            let x = area.left() + 34.0 * k * i as f32;
            let color = match i.cmp(&self.at) {
                std::cmp::Ordering::Less => kit::pal::mint(),
                std::cmp::Ordering::Equal => kit::accent(),
                std::cmp::Ordering::Greater => kit::pal::muted().gamma_multiply(0.45),
            };
            let line = [pos2(x, y), pos2(x + 28.0 * k, y)];
            if i <= self.at {
                kit::paint::neon_line(ui.painter(), line.to_vec(), 3.0 * k, color);
            } else {
                ui.painter().line_segment(line, Stroke::new(3.0 * k, color));
            }
        }

        let answered = self.at + usize::from(self.grab.is_some());
        let corner = Rect::from_min_size(pos2(area.right() - 64.0 * k, area.top()), Vec2::splat(64.0 * k));
        match who {
            For::Egg => quiz_art::paint_answered_ice(ui.painter(), corner, answered),
            For::Hatched(buddy) => art::paint_buddy(ui.painter(), buddy, corner.center_bottom(), 64.0 * k, Pose::default()),
        }
        // Two lines, against the ice.
        let (first, second) = waiting.rsplit_once(' ').map_or((waiting, ""), |(a, b)| match a.rsplit_once(' ') {
            Some((start, middle)) if start.contains(' ') => (start, &waiting[waiting.len() - middle.len() - b.len() - 1..]),
            _ => (a, b),
        });
        for (i, words) in [first, second].into_iter().enumerate() {
            let galley = ui.painter().layout_job(kit::spaced_job(&words.to_uppercase(), mono(11.0 * k), kit::pal::muted(), 0.16));
            let at = pos2(corner.left() - 12.0 * k - galley.size().x, corner.center().y + 17.0 * k * (i as f32 - 1.0));
            ui.painter().galley(at, galley, kit::pal::muted());
        }
    }

    /// A tug of war: the far side dims as the rope pulls.
    fn cat_or_dog(&mut self, ui: &mut egui::Ui, room: Rect, moves: bool) {
        let k = self.k;
        let pet = 132.0 * k;
        let y = room.center().y;
        let v = f32::from(self.pull());
        for (thing, name, middle, pulled) in
            [(Thing::Cat, "Cat", room.left() + pet / 2.0, v), (Thing::Dog, "Dog", room.right() - pet / 2.0, -v)]
        {
            let seen = 1.0 - pulled.max(0.0) * 0.22;
            let seen = ui.ctx().animate_value_with_time(ui.scope_id().with(name), seen, if moves { 0.12 } else { 0.0 });
            let rect = Rect::from_center_size(pos2(middle, y - 12.0 * k), Vec2::splat(pet));
            thing.paint(ui.painter(), rect, Pose { alpha: seen, ..Pose::default() });
            mono_at(ui, pos2(middle, rect.bottom() + 14.0 * k), name, 13.0 * k, kit::pal::warm_white().gamma_multiply(seen), 0.25);
        }
        let rope = Rect::from_min_max(pos2(room.left() + pet + 20.0 * k, y - 34.0 * k), pos2(room.right() - pet - 20.0 * k, y + 40.0 * k));
        mono_at(ui, pos2(rope.center().x, rope.top() + 6.0 * k), "Pull the knot", 11.0 * k, kit::pal::muted(), 0.2);
        self.pull = slider(ui, pos2(rope.left(), rope.top() + 14.0 * k), rope.width(), "Cat or dog", self.pull, 7, moves, k);
        for i in 0..7 {
            let long = if i % 3 == 0 { 14.0 } else { 8.0 } * k;
            let x = notch::notch_x_scaled(rope.left(), rope.width(), i as f32, 7, k);
            ui.painter().vline(x, rope.top() + 62.0 * k..=rope.top() + 62.0 * k + long, Stroke::new(1.0, kit::pal::muted()));
        }
    }

    fn rate_a_banana(&mut self, ui: &mut egui::Ui, room: Rect, moves: bool) {
        let n = usize::from(BANANAS);
        let by = self.k;
        let k = (room.height() / BANANA.y).min(by);
        let picture = Rect::from_center_size(pos2(room.left() + 150.0 * by, room.center().y), BANANA * k);
        let score = self.banana as u8 + 1;
        quiz_art::paint_banana(ui.painter(), picture, score, glow_color(quiz::banana_glow(score)));

        let left = room.left() + 340.0 * by;
        let width = room.right() - left;
        let top = room.center().y - 84.0 * by;
        let number = ui.painter().text(pos2(left, top), Align2::LEFT_TOP, score, mono(64.0 * by), kit::pal::warm_white());
        ui.painter().text(number.right_bottom() + vec2(10.0, -15.0) * by, Align2::LEFT_BOTTOM, "/ 10", mono(16.0 * by), kit::pal::muted());
        let label = ui.painter().layout_job(kit::spaced_job("SLIDE TO RATE", mono(11.0 * by), kit::pal::muted(), 0.2));
        ui.painter().galley(pos2(left, top + 86.0 * by), label, kit::pal::muted());
        self.banana = slider(ui, pos2(left, top + 100.0 * by), width, "Rate a banana", self.banana, n, moves, by);
        for i in 0..n {
            // The last one is off the scale.
            let color = if i + 1 == n { kit::pal::amber() } else { kit::pal::muted() };
            let x = notch::notch_x_scaled(left, width, i as f32, n, by);
            ui.painter().vline(x, top + 146.0 * by..=top + 156.0 * by, Stroke::new(1.0, color));
            ui.painter().text(pos2(x, top + 160.0 * by), Align2::CENTER_TOP, i + 1, mono(11.0 * by), color);
        }
    }

    /// The sun along its arc; past the sunset it is the moon.
    fn your_hour(&mut self, ui: &mut egui::Ui, room: Rect, moves: bool) {
        let by = self.k;
        let under = 62.0 * by;
        let k = ((room.height() - under - 24.0 * by) / SKY.y).clamp(0.5, by);
        let top = room.center().y - (SKY.y * k + under - 14.0 * by) / 2.0;
        let sky = Rect::from_min_size(pos2(room.center().x - SKY.x * k / 2.0, top), SKY * k);
        let glide = if moves { 0.18 } else { 0.0 };
        let at = ui.ctx().animate_value_with_time(ui.scope_id().with("sun"), self.hour as f32, glide);
        let night = ui.ctx().animate_value_with_time(ui.scope_id().with("stars"), if self.hour >= 4 { 1.0 } else { 0.0 }, glide);
        // The names under the ground, and what to do, stand on one line.
        let mut row = 0.0;
        for (i, name) in HOURS.into_iter().enumerate() {
            let stop = quiz_art::sky_stop(i as f32);
            let place = |p: Pos2| sky.min + p.to_vec2() * k;
            ui.painter().circle_filled(place(stop), 3.0, kit::pal::muted());
            let named = hour_name(ui, place(stop), k, i, name, by);
            if i == 0 {
                row = named.center().y;
            }
        }
        quiz_art::paint_sky(ui.painter(), sky, at, night);

        let width = 460.0 * by;
        let left = room.center().x - width / 2.0;
        let y = sky.bottom() + 8.0 * by;
        mono_at(ui, pos2(room.center().x, row), "Drag the sun", 11.0 * by, kit::pal::muted(), 0.2);
        self.hour = slider(ui, pos2(left, y + 10.0 * by), width, "When do you feel most like yourself", self.hour, 6, moves, by);
    }

    /// Four things on the cracking ice, and five seconds.
    fn grab_one(&mut self, ui: &mut egui::Ui, room: Rect, shown_for: f64, moves: bool) {
        let waited = ((shown_for * 1000.0).max(0.0) as u32).min(GRAB_MS);
        if self.grab.is_none() {
            if waited >= GRAB_MS {
                self.grab = Some((Grab::Nothing, GRAB_MS));
            }
            ui.ctx().request_repaint_after(std::time::Duration::from_millis(30));
        }
        let left = 1.0 - self.grab.map_or(waited, |(_, ms)| ms) as f32 / GRAB_MS as f32;
        let by = self.k;
        let block = (46.0 + 18.0 + 172.0 + 16.0 + 40.0) * by;
        let top = (room.center().y - block / 2.0).max(room.top() - 6.0);
        timer(ui, pos2(room.left() + 23.0 * by, top + 23.0 * by), left, by);
        let words = ui.painter().layout_job(kit::spaced_job("THE ICE WON'T WAIT. GRAB ONE.", mono(12.0 * by), kit::pal::amber(), 0.18));
        ui.painter().galley(pos2(room.left() + 60.0 * by, top + 23.0 * by - words.size().y / 2.0), words, kit::pal::amber());

        let gap = 18.0 * by;
        let each = (room.width() - 3.0 * gap) / 4.0;
        for (i, (grab, lean)) in CARDS.into_iter().enumerate() {
            let rect = Rect::from_min_size(pos2(room.left() + i as f32 * (each + gap), top + 64.0 * by), vec2(each, 172.0 * by));
            let sense = if self.grab.is_none() { Sense::click() } else { Sense::hover() };
            let response = ui.interact(rect, ui.scope_id().with(("grab", i)), sense);
            response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, grab.label()));
            if response.clicked() {
                self.grab = Some((grab, waited));
            }
            let picked = self.grab.is_some_and(|(g, _)| g == grab);
            let gone = self.grab.is_some() && !picked;
            let tip = ui.ctx().animate_bool_with_time(response.id.with("gone"), gone, if moves { TIP } else { 0.0 });
            let hovered = self.grab.is_none() && response.hovered();
            card(ui, rect, grab, lean, picked, hovered, response.has_focus(), tip, by);
            if hovered {
                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
            }
        }
        let k = (room.width() / FLOE.x).min(by);
        let floe = Rect::from_center_size(pos2(room.center().x, top + (64.0 + 172.0 + 16.0) * by + 20.0 * k), FLOE * k);
        quiz_art::paint_floe(ui.painter(), floe);
    }

    /// The crack runs from the floe into the ice block at the door.
    fn crack(&mut self, ui: &mut egui::Ui, area: Rect, from: f64, moves: bool) -> Option<Done> {
        let t = ((ui.input(|i| i.time) - from) / CRACK) as f32;
        if t >= 1.0 || !moves {
            return Some(Done::Answered(self.answers()));
        }
        ui.ctx().request_repaint();
        let ice = Rect::from_center_size(area.center(), Vec2::splat(190.0 * self.k));
        art::paint_ice(ui.painter(), ice, 0, Pose::default());
        // In a zigzag, ending inside the block.
        let start = pos2(area.left(), area.bottom() - 90.0 * self.k);
        let end = ice.center() + vec2(-6.0, 10.0);
        let across = (end - start).normalized().rot90();
        const TURNS: usize = 9;
        let bend = |i: usize| {
            let side = if i == 0 || i == TURNS { 0.0 } else { [16.0, -12.0, 20.0, -18.0][i % 4] };
            start + (end - start) * (i as f32 / TURNS as f32) + across * side
        };
        let reach = t * TURNS as f32;
        let mut crack: Vec<Pos2> = (0..=reach as usize).map(bend).collect();
        crack.push(bend(reach as usize).lerp(bend((reach as usize + 1).min(TURNS)), reach.fract()));
        kit::paint::neon_line(ui.painter(), crack, 2.0, kit::pal::amber());
        None
    }
}

/// An hour's name outside the arc, clear of it and of the sun that stops at
/// `stop`; the first and the last under the ground. Returns where it stands.
fn hour_name(ui: &egui::Ui, stop: Pos2, k: f32, i: usize, name: &str, by: f32) -> Rect {
    let words = ui.painter().layout_job(kit::spaced_job(&name.to_uppercase(), mono(11.0 * by), kit::pal::muted(), 0.18));
    let at = hour_at(stop, k, i, words.size());
    ui.painter().galley(at.min, words, kit::pal::muted());
    at
}

fn hour_at(stop: Pos2, k: f32, i: usize, size: Vec2) -> Rect {
    let sun = SUN * k + 4.0;
    let at = match i {
        0 | 5 => vec2(-size.x / 2.0, sun),
        1 => vec2(-sun - 6.0 - size.x, -size.y),
        2 => vec2(16.0 - size.x, -sun - size.y),
        3 => vec2(-16.0, -sun - size.y),
        _ => vec2(sun + 6.0, -size.y),
    };
    Rect::from_min_size(stop + at, size)
}

/// Small mono capitals around a point.
fn mono_at(ui: &egui::Ui, middle: Pos2, words: &str, size: f32, color: Color32, spacing: f32) {
    let galley = ui.painter().layout_job(kit::spaced_job(&words.to_uppercase(), mono(size), color, spacing));
    ui.painter().galley(middle - galley.size() / 2.0 + vec2(size * spacing / 2.0, 0.0), galley, color);
}

#[allow(clippy::too_many_arguments)] // one call
fn slider(ui: &mut egui::Ui, at: Pos2, width: f32, label: &str, mut notch: usize, n: usize, moves: bool, by: f32) -> usize {
    let mut ui = part(ui, Rect::from_min_size(at, vec2(width, 44.0 * by)), Layout::top_down(Align::Min));
    notch::slider_scaled(&mut ui, label, width, &mut notch, n, moves, by);
    notch
}

/// Words that can be pressed, for what is not the point of the screen.
fn quiet_button(ui: &mut egui::Ui, label: &str, by: f32) -> bool {
    let galley = ui.painter().layout_job(kit::spaced_job(&label.to_uppercase(), mono(12.0 * by), Color32::PLACEHOLDER, 0.2));
    let (rect, response) = ui.allocate_exact_size(galley.size() + vec2(0.0, 24.0 * by), Sense::click());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, label));
    let color = if response.hovered() { kit::pal::warm_white() } else { kit::pal::muted() };
    ui.painter().galley(rect.min + vec2(0.0, 12.0 * by), galley, color);
    if response.has_focus() {
        let around = rect.expand2(vec2(6.0, -4.0));
        notch::focus_outline(ui, &[around.left_top(), around.right_top(), around.right_bottom(), around.left_bottom()]);
    }
    response.on_hover_cursor(CursorIcon::PointingHand).clicked()
}

/// The ring that runs out, `left` from 1 to 0.
fn timer(ui: &egui::Ui, middle: Pos2, left: f32, by: f32) {
    let painter = ui.painter();
    painter.circle_stroke(middle, 19.0 * by, Stroke::new(2.0 * by, kit::pal::muted().gamma_multiply(0.35)));
    let steps = (left * 60.0).ceil() as usize;
    if steps > 0 {
        let arc = (0..=steps)
            .map(|i| middle + 19.0 * by * Vec2::angled((left * i as f32 / steps as f32 - 0.25) * std::f32::consts::TAU))
            .collect();
        kit::paint::neon_line(painter, arc, 2.4 * by, kit::pal::amber());
    }
    let seconds = (left * GRAB_MS as f32 / 1000.0).ceil();
    painter.text(middle, Align2::CENTER_CENTER, seconds, mono(15.0 * by), kit::pal::amber());
}

/// One thing to grab: a leaning card. `tip`: how far it has slid off the ice.
#[allow(clippy::too_many_arguments)] // one call
fn card(ui: &egui::Ui, rect: Rect, grab: Grab, lean: f32, picked: bool, hovered: bool, focused: bool, tip: f32, by: f32) {
    let Some(thing) = Thing::of(grab) else { return };
    let seen = 1.0 - 0.6 * tip;
    let angle = (lean + lean.signum() * LEAN_MORE * tip).to_radians();
    let middle = rect.center() + vec2(0.0, 10.0 * by * tip);
    let turn = Rot2::from_angle(angle);
    let place = |p: Pos2| middle + turn * (p - rect.center());
    let corners = |r: Rect| [r.left_top(), r.right_top(), r.right_bottom(), r.left_bottom()].map(place);
    let painter = ui.painter();
    if picked {
        kit::paint::neon_closed(painter, corners(rect).to_vec(), 1.0, kit::pal::mint());
    } else {
        let line = if hovered { kit::accent() } else { kit::pal::muted().gamma_multiply(0.35 * seen) };
        painter.add(Shape::closed_line(corners(rect).to_vec(), Stroke::new(1.0, line)));
    }
    if focused {
        notch::focus_outline(ui, &corners(rect.expand(4.0)));
    }
    let foot = place(pos2(rect.center().x, rect.top() + (18.0 + 96.0) * by));
    let picture = Rect::from_min_size(foot - vec2(48.0, 96.0) * by, Vec2::splat(96.0 * by));
    thing.paint(painter, picture, Pose { angle, alpha: seen, ..Pose::default() });
    let color = kit::pal::warm_white().gamma_multiply(seen);
    let name = painter.layout_no_wrap(grab.label().to_owned(), text_strong(14.0 * by), color);
    let at = place(pos2(rect.center().x - name.size().x / 2.0, rect.top() + (18.0 + 96.0 + space::S + 4.0) * by));
    painter.add(TextShape::new(at, name, color).with_angle(angle));
}

#[cfg(test)]
mod tests {
    use super::*;

    /// At each stop the sun and the arc stay off the hour's name, and the
    /// names off each other, in a big window and the smallest.
    #[test]
    fn the_sun_covers_no_hour() {
        for k in [0.5, 0.75, 1.0] {
            let size = vec2(76.0, 14.0);
            let names: Vec<Rect> = (0..6).map(|i| hour_at((quiz_art::sky_stop(i as f32).to_vec2() * k).to_pos2(), k, i, size)).collect();
            for (i, name) in names.iter().enumerate() {
                for at in (0..=50).map(|t| (quiz_art::sky_stop(t as f32 / 10.0).to_vec2() * k).to_pos2()) {
                    assert!(name.distance_to_pos(at) > 3.0, "the arc crosses name {i} at {k}");
                }
                let sun = (quiz_art::sky_stop(i as f32).to_vec2() * k).to_pos2();
                assert!(name.distance_to_pos(sun) >= SUN * k, "the sun covers name {i} at {k}");
                assert!(names[i + 1..].iter().all(|n| !n.intersects(*name)), "names meet at {k}");
            }
        }
    }

    /// The cards that weren't grabbed lean more, and their corners stay apart.
    #[test]
    fn leaning_cards_keep_apart() {
        let half = |lean: f32| 172.0 / 2.0 * (lean + LEAN_MORE).to_radians().sin();
        for pair in CARDS.windows(2) {
            assert!(half(pair[0].1.abs()) + half(pair[1].1.abs()) < 18.0 - 2.0);
        }
    }
    use eframe::egui::{Event, Key};

    struct Player {
        ctx: egui::Context,
        time: f64,
    }

    impl Player {
        fn new() -> Player {
            let ctx = egui::Context::default();
            kit::setup(&ctx);
            Player { ctx, time: 0.0 }
        }

        fn frame(&mut self, quiz: &mut Quiz, size: Vec2, events: Vec<Event>) -> Option<Done> {
            self.time += 0.1;
            let input = egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)),
                time: Some(self.time),
                events,
                ..Default::default()
            };
            let mut done = None;
            self.ctx.run_ui(input, |ui| done = quiz.show(ui, &For::Egg, true)).textures_delta.clear();
            done
        }

        fn click(&mut self, quiz: &mut Quiz, size: Vec2, at: Pos2) -> Option<Done> {
            let button = |pressed| Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed, modifiers: Default::default() };
            self.frame(quiz, size, vec![Event::PointerMoved(at)]);
            let first = self.frame(quiz, size, vec![button(true)]);
            first.or(self.frame(quiz, size, vec![button(false)]))
        }
    }

    fn press(key: Key) -> Vec<Event> {
        let event = |pressed| Event::Key { key, physical_key: None, pressed, repeat: false, modifiers: Default::default() };
        vec![event(true), event(false)]
    }

    /// Every size the window can have: the buttons and the cards are where
    /// they are drawn, inside the window.
    #[test]
    fn it_can_be_answered_with_the_mouse_and_the_arrow_keys() {
        for size in [vec2(1280.0, 764.0), vec2(960.0, 624.0), vec2(1920.0, 1044.0)] {
            let (mut player, mut quiz) = (Player::new(), Quiz::default());
            let by = grown(size);
            let edge = if size.y < 700.0 { 20.0 } else { 36.0 * by };
            let top = if size.y < 700.0 { 24.0 } else { 40.0 * by };
            let tall = (size.y - top - edge).min(USUAL.y * by);
            let middle = top + (size.y - top - edge) / 2.0;
            let next = pos2(size.x / 2.0 + (WIDTH / 2.0 - 50.0) * by, middle + tall / 2.0 - 22.0 * by);
            player.frame(&mut quiz, size, vec![]);
            for key in [Key::ArrowRight, Key::ArrowRight, Key::ArrowLeft] {
                player.frame(&mut quiz, size, press(key));
            }
            for question in 1..=3 {
                assert_eq!(player.click(&mut quiz, size, next), None);
                assert_eq!(quiz.at, question, "{size}");
                player.frame(&mut quiz, size, press(Key::ArrowRight));
            }
            // Nothing grabbed: it can't go on.
            assert_eq!(player.click(&mut quiz, size, next), None);
            assert_eq!((quiz.at, quiz.grab), (3, None));
            // The compass, the third card.
            player.click(&mut quiz, size, size.to_pos2() / 2.0 + vec2(100.0, 40.0) * by);
            let (grab, ms) = quiz.grab.expect("grabbed");
            assert_eq!(grab, Grab::Compass);
            assert!((500..GRAB_MS).contains(&ms), "{ms}");
            // One go only.
            player.click(&mut quiz, size, size.to_pos2() / 2.0 + vec2(-100.0, 40.0) * by);
            assert_eq!(quiz.grab, Some((grab, ms)));
            let mut done = player.click(&mut quiz, size, next);
            for _ in 0..12 {
                done = done.or(player.frame(&mut quiz, size, vec![]));
            }
            assert_eq!(done, Some(Done::Answered(Answers { pull: 1, banana: 6, hour: 3, grab, grab_ms: ms })), "{size}");
        }
    }

    #[test]
    fn too_slow_grabs_nothing() {
        let (mut player, mut quiz) = (Player::new(), Quiz { at: 3, ..Quiz::default() });
        let size = vec2(1280.0, 764.0);
        for _ in 0..49 {
            player.frame(&mut quiz, size, vec![]);
        }
        assert_eq!(quiz.grab, None);
        for _ in 0..4 {
            player.frame(&mut quiz, size, vec![]);
        }
        assert_eq!(quiz.reply(), Some(("You grabbed nothing. Bold.", "Froze solid")));
        assert_eq!(quiz.answers().grab_ms, GRAB_MS);
    }

    #[test]
    fn it_can_be_skipped_at_any_question() {
        let size = vec2(1280.0, 764.0);
        for at in 0..4 {
            let (mut player, mut quiz) = (Player::new(), Quiz { at, ..Quiz::default() });
            let skip = pos2(size.x / 2.0 - WIDTH / 2.0 + 40.0, size.y - 36.0 - 22.0);
            assert_eq!(player.click(&mut quiz, size, skip), Some(Done::Skipped), "{at}");
        }
    }
}

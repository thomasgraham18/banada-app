//! The shell total as a mechanical counter, every digit of it. It climbs
//! steadily to what is in the purse, never past it, and each digit turns like a
//! wheel: up when shells come in, down when they are spent. Digits are one
//! width, so nothing shifts, and one leaves its place as the next comes in,
//! never over each other. A long total is written smaller, then broken at its
//! commas: it is never cut or rounded. Its name ("1.23 billion") goes beside it.
//!
//! A click on your total switches it to the number with its name (46.4 billion)
//! and back, everywhere it shows. The app keeps the choice (`take_switch`).

use crate::smooth;
use banada_core::shells::Shells;
use eframe::egui::{self, pos2, vec2, Color32, FontId, Painter, Rect, Vec2};

/// Every digit of `n`, with commas.
pub fn digits(n: Shells) -> String {
    let plain = n.to_string();
    let mut out = String::with_capacity(plain.len() + plain.len() / 3);
    for (i, c) in plain.chars().enumerate() {
        if i > 0 && (plain.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    out
}

fn in_words_id() -> egui::Id {
    egui::Id::unique("shells in words")
}

fn switch_id() -> egui::Id {
    egui::Id::unique("shells notation clicked")
}

/// Is your total written as "46.4 billion"?
pub fn in_words(ctx: &egui::Context) -> bool {
    ctx.data(|d| d.get_temp(in_words_id())).unwrap_or(false)
}

pub fn set_in_words(ctx: &egui::Context, on: bool) {
    ctx.data_mut(|d| d.insert_temp(in_words_id(), on));
}

/// Your total was clicked: write it the other way.
pub fn switch(ctx: &egui::Context) {
    set_in_words(ctx, !in_words(ctx));
    ctx.data_mut(|d| d.insert_temp(switch_id(), true));
    ctx.request_repaint();
}

/// Was it clicked since the last ask? Then `in_words` is what to keep.
pub fn take_switch(ctx: &egui::Context) -> bool {
    ctx.data_mut(|d| d.remove_temp::<bool>(switch_id())).unwrap_or(false)
}

/// What a click on the total does now.
pub fn hint(ctx: &egui::Context) -> &'static str {
    if in_words(ctx) {
        "Click for every digit"
    } else {
        "Click for millions, billions and up"
    }
}

/// `n` as the live total writes it now: every digit, or "46.400 billion".
pub fn written(ctx: &egui::Context, n: Shells) -> String {
    if in_words(ctx) && n >= Shells::from(1_000_000u32) {
        n.long_steady()
    } else {
        digits(n)
    }
}

/// The widest `written` gets under the same name ("000.000 billion"): the room
/// to keep for it, so that nothing beside it moves while it counts.
pub fn room_for(written: &str) -> String {
    match written.split_once(' ') {
        Some((_, name)) => format!("000.000 {name}"),
        None => written.to_owned(),
    }
}

/// The longest `n` is ever written, whichever way the total is switched. The
/// room to keep for the purse, so that nothing beside it moves on a click.
pub fn widest(n: Shells) -> String {
    let digits = digits(n);
    if n < Shells::from(1_000_000u32) {
        return digits;
    }
    let words = room_for(&n.long_steady());
    if words.len() > digits.len() { words } else { digits }
}

/// How far the last figure of `n` in words is on its way to the next, 0 to 1.
fn towards_next(n: Shells) -> f64 {
    let plain = n.to_string();
    // What is left of it under the third decimal.
    let after = (plain.len() - 1) % 3 + 4;
    plain.get(after..).and_then(|rest| format!("0.{rest}").parse().ok()).unwrap_or(0.0)
}

/// `text` broken after commas into lines of at most `most` letters, filled
/// from the right so that only the first is short.
fn broken(text: &str, most: usize) -> Vec<&str> {
    let most = most.max(4);
    let mut lines = Vec::new();
    let mut rest = text;
    while rest.len() > most {
        let from = rest.len() - most;
        // The first comma that leaves a last line short enough.
        let Some(at) = rest[from - 1..].find(',').map(|i| from + i).filter(|at| *at < rest.len()) else { break };
        lines.push(&rest[at..]);
        rest = &rest[..at];
    }
    lines.push(rest);
    lines.reverse();
    lines
}

/// Spending rolls down in this long: quick, so what shows is what there is.
const DOWN: f64 = 0.35;
/// A win much bigger than the last step takes this long to count up.
const BIG: f64 = 1.4;
/// From one digit of a wheel to the next, as a share of the line's height:
/// a little more than a digit is tall.
const WAY: f32 = 0.62;
/// A turning digit is drawn in this many bands, fainter towards the edges.
const BANDS: usize = 12;
/// The fastest a wheel turns, in digits a second: a calm roll, however much
/// comes in. After spending it turns back faster, to what there is.
const FASTEST: f32 = 10.0;
const BACK: f32 = 24.0;

/// Where one total is on its way.
#[derive(Clone, Default)]
struct Counter {
    from: Shells,
    to: Shells,
    started: f64,
    takes: f64,
    /// The size of the last step up.
    step: f64,
    seen: f64,
    /// Each digit's wheel, from the right.
    wheels: Vec<f32>,
    /// The name the wheels turn under, with its space; empty for every digit.
    name: String,
}

impl Counter {
    /// What is painted for `shown`, with its wheels turned towards it. True
    /// while any is still turning.
    fn face(&mut self, shown: Shells, part: f64, words: bool, dt: f32) -> (String, bool) {
        let face = if words && shown >= Shells::from(1_000_000u32) { shown.long_steady() } else { digits(shown) };
        let name = face.find(' ').map_or("", |at| &face[at..]);
        // Under another name the old figures mean nothing: they don't turn.
        if name != self.name {
            self.name = name.to_owned();
            self.wheels.clear();
        }
        let part = if name.is_empty() {
            part
        } else if self.to > shown && self.to.long_steady() != face {
            // Only towards a figure that is really coming, so that a wheel is
            // never left to go all the way round.
            towards_next(shown)
        } else {
            0.0
        };
        let up = self.to >= self.from;
        let most = if words && self.to >= Shells::from(1_000_000u32) { self.to.long_steady() } else { digits(self.to) };
        // Going up, the wheels together never say more than there will be.
        let most = (up && most.find(' ').map_or("", |at| &most[at..]) == self.name).then_some(most);
        let turning = self.turn(&face, part, up, most.as_deref(), dt);
        (face, turning)
    }

    fn at(value: Shells, now: f64) -> Counter {
        Counter { from: value, to: value, started: now, takes: 0.0, seen: now, ..Counter::default() }
    }

    /// The amount on show at `now`, and how much of the next shell is in.
    fn shown(&self, now: f64) -> (Shells, f64) {
        if self.takes <= 0.0 || now >= self.started + self.takes {
            return (self.to, 0.0);
        }
        let t = ((now - self.started) / self.takes).clamp(0.0, 1.0);
        let up = self.to >= self.from;
        // Income climbs evenly; a big win and a spend slow down at the end.
        let t = if up && self.takes < BIG { t } else { 1.0 - (1.0 - t).powi(3) };
        // In whole shells all the way: every digit is on show.
        const PARTS: u64 = 1 << 20;
        let done = (t * PARTS as f64) as u64;
        if up {
            let all = self.to.saturating_sub(self.from);
            let come = all.roughly() * done as f64 / PARTS as f64;
            // Of many shells at once nobody sees a part of one.
            (self.from + all.part(done, PARTS), if come < 1e9 { come.fract() } else { 0.0 })
        } else {
            (self.from.saturating_sub(self.from.saturating_sub(self.to).part(done, PARTS)), 0.0)
        }
    }

    fn aim(&mut self, value: Shells, now: f64) {
        if value == self.to {
            return;
        }
        let shown = self.shown(now).0;
        let down = value < shown;
        let change = if down { -shown.saturating_sub(value).roughly() } else { value.saturating_sub(shown).roughly() };
        self.takes = if down {
            DOWN
        } else if self.step > 0.0 && change > self.step * 8.0 {
            BIG
        } else {
            // A little longer than the last step took to come: the next one is
            // there before this one is over, so it never stops between.
            ((now - self.started) * 1.1).clamp(0.3, 1.2)
        };
        if change > 0.0 && self.takes < BIG {
            self.step = change;
        }
        self.from = shown;
        self.to = value;
        self.started = now;
    }

    /// Turn the wheels towards `text`, with `part` of one more on its way in.
    /// A wheel waits while its next digit would make them say more than `most`:
    /// the smaller ones are still on their way round. True while any is still
    /// turning.
    fn turn(&mut self, text: &str, part: f64, up: bool, most: Option<&str>, dt: f32) -> bool {
        // Each digit stands a moment before it gives way.
        let t = ((part as f32 - 0.4) / 0.6).clamp(0.0, 1.0);
        let mut carry = t * t * (3.0 - 2.0 * t);
        let count = text.chars().filter(char::is_ascii_digit).count();
        self.wheels.truncate(count);
        if up && self.wheels.len() < count {
            // A new digit in front: the smaller ones start on their own figures,
            // or it would stand before what they still show.
            self.wheels.clear();
        }
        let most: Option<Vec<u32>> = most.map(|m| m.chars().rev().filter_map(|c| c.to_digit(10)).collect());
        let mut turning = false;
        for (i, digit) in text.chars().rev().filter_map(|c| c.to_digit(10)).enumerate() {
            // As in a car: a wheel moves on while the one after it leaves its
            // 9, so that together they never say more than there is.
            let want = digit as f32 + carry;
            carry = if digit == 9 { carry } else { 0.0 };
            let Some(wheel) = self.wheels.get_mut(i) else {
                self.wheels.push(want);
                continue;
            };
            let left = if up { want - *wheel } else { *wheel - want }.rem_euclid(10.0);
            let by = if up { FASTEST } else { BACK } * dt;
            let there = left <= by || left > 9.9;
            let before = *wheel;
            *wheel = if there { want } else { (before + if up { by } else { -by }).rem_euclid(10.0) };
            turning |= !there;
            if let Some(most) = &most {
                let after = std::mem::replace(&mut self.wheels[i], before);
                let already = says_more(&self.wheels, most);
                self.wheels[i] = after;
                if !already && says_more(&self.wheels, most) {
                    self.wheels[i] = before;
                    turning = true;
                }
            }
        }
        turning
    }
}

/// Do the wheels say more than the digits `most`, both from the right? One
/// that is turning counts as the digit coming in.
fn says_more(wheels: &[f32], most: &[u32]) -> bool {
    let said = |i: usize| wheels.get(i).map_or(0, |w| w.ceil() as u32 % 10);
    let all = wheels.len().max(most.len());
    (0..all).rev().map(|i| (said(i), most.get(i).copied().unwrap_or(0))).find(|(a, b)| a != b).is_some_and(|(a, b)| a > b)
}

/// A total ready to lay out and paint.
pub struct Rolled {
    /// Every digit of what is on show.
    pub text: String,
    /// "1.23 billion", from a million up.
    pub name: Option<String>,
    /// What is painted: `text`, or "46.400 billion".
    face: String,
    /// `widest` of what is on show.
    widest: String,
    wheels: Vec<f32>,
}

/// A total fitted into its room.
pub struct Laid {
    font: FontId,
    spacing: f32,
    /// Where each line ends in the text.
    ends: Vec<usize>,
    pub size: Vec2,
    line: f32,
    /// The width to keep for it: what is painted, or what the other way of
    /// writing it takes, whichever is wider (never more than the room given).
    pub keep: f32,
}

/// This frame of the total called `id`. Asks for the next one while it moves.
pub fn roll(ctx: &egui::Context, id: egui::Id, value: Shells) -> Rolled {
    let (now, dt) = ctx.input(|i| (i.time, i.stable_dt.min(0.5)));
    let looking = smooth::watched(ctx);
    let mut c = ctx.data_mut(|d| d.get_temp::<Counter>(id)).unwrap_or_else(|| Counter::at(value, now));
    // Just arrived on the page, or nobody is looking: no counting.
    if now - c.seen > 1.5 || !looking {
        c = Counter::at(value, now);
    }
    c.aim(value, now);
    c.seen = now;
    let (shown, part) = c.shown(now);
    let (face, turning) = c.face(shown, part, in_words(ctx), dt);
    if turning || shown != c.to {
        smooth::next(ctx);
    }
    let wheels = c.wheels.clone();
    ctx.data_mut(|d| d.insert_temp(id, c));
    let name = shown.name().map(|_| shown.words_steady());
    Rolled { text: digits(shown), name, face, widest: widest(shown), wheels }
}

impl Rolled {
    fn glyph(painter: &Painter, c: char, font: &FontId, color: Color32) -> std::sync::Arc<egui::Galley> {
        painter.layout_no_wrap(c.to_string(), font.clone(), color)
    }

    /// Fit into `room` points: at the size of `font` if it goes, smaller down
    /// to `least`, and past that on more lines. `spacing`: extra between
    /// letters, as a share of the font size. For a font of one width.
    pub fn lay(&self, painter: &Painter, room: f32, font: &FontId, least: f32, spacing: f32) -> Laid {
        let mut laid = self.lay_face(painter, room, font, least, spacing);
        let other = painter.layout_job(crate::spaced_job(&self.widest, font.clone(), Color32::WHITE, spacing)).size().x;
        laid.keep = laid.size.x.max(other.min(room));
        laid
    }

    fn lay_face(&self, painter: &Painter, room: f32, font: &FontId, least: f32, spacing: f32) -> Laid {
        if let Some(at) = self.face.find(' ') {
            // In words: the room of the widest number under this name.
            let room_for = room_for(&self.face);
            let (number, name) = room_for.split_at(room_for.find(' ').unwrap_or(0));
            let measure = |words: &str, size: f32| painter.layout_job(crate::spaced_job(words, FontId::new(size, font.family.clone()), Color32::WHITE, spacing)).size();
            // Too long even at the least size: the name goes under the number.
            let two = measure(&room_for, least).x > room;
            let wide = |size: f32| if two { measure(number, size).x.max(measure(name.trim_start(), size).x) } else { measure(&room_for, size).x };
            let full = wide(font.size);
            let size = if full <= room { font.size } else { (font.size * room / full).floor().max(least) };
            let line = measure(&room_for, size).y;
            let ends = if two { vec![at + 1, self.face.len()] } else { vec![self.face.len()] };
            return Laid { size: vec2(wide(size), line * ends.len() as f32), font: FontId::new(size, font.family.clone()), spacing, ends, line, keep: 0.0 };
        }
        let zero = Self::glyph(painter, '0', font, Color32::WHITE);
        // What one letter takes, for each point of font size.
        let each = zero.size().x / font.size + spacing;
        let tall = zero.size().y / font.size;
        let letters = self.face.len() as f32;
        let size = font.size.min((room / (letters * each)).floor().max(least));
        let most = (room / (size * each)).floor() as usize;
        let font = FontId::new(size, font.family.clone());
        let mut end = 0;
        let ends: Vec<usize> = broken(&self.face, most).iter().map(|l| {
            end += l.len();
            end
        }).collect();
        let longest = ends.iter().scan(0, |from, end| {
            let n = end - *from;
            *from = *end;
            Some(n)
        }).max().unwrap_or(0);
        let line = tall * size;
        Laid { size: vec2(longest as f32 * size * each, line * ends.len() as f32), font, spacing, ends, line, keep: 0.0 }
    }

    /// Paint into `rect`, against its right edge or its left.
    pub fn paint(&self, painter: &Painter, laid: &Laid, rect: Rect, right: bool, color: Color32) {
        let Laid { font, spacing, line: height, .. } = laid;
        let extra = font.size * spacing;
        let mut digit = self.face.chars().filter(char::is_ascii_digit).count();
        let mut from = 0;
        for (row, &end) in laid.ends.iter().enumerate() {
            let line = self.face[from..end].trim_end();
            from = end;
            let top = rect.top() + row as f32 * height;
            let whole = painter.layout_job(crate::spaced_job(line, font.clone(), color, *spacing));
            let left = if right { rect.right() - whole.size().x } else { rect.left() };
            let here = line.chars().filter(char::is_ascii_digit).count();
            // At rest it is painted as the words they are, in one piece.
            let still = line.chars().filter_map(|c| c.to_digit(10)).rev().enumerate().all(|(i, d)| {
                self.wheels.get(digit - here + i).is_some_and(|w| *w == d as f32)
            });
            if still {
                painter.galley(pos2(left, top), whole, color);
                digit -= here;
                continue;
            }
            let mut x = left;
            for c in line.chars() {
                let g = Self::glyph(painter, c, font, color);
                let wide = g.size().x;
                if c.is_ascii_digit() {
                    digit -= 1;
                    let at = self.wheels.get(digit).copied().unwrap_or(0.0);
                    let (low, part) = (at.floor() as u32 % 10, at.fract());
                    let glyph = |d: u32| Self::glyph(painter, char::from_digit(d, 10).unwrap_or('0'), font, color);
                    if part == 0.0 {
                        painter.galley(pos2(x, top), glyph(low), color);
                    } else {
                        // The next digit comes in right behind the last, as on
                        // a drum: never over each other, and gone before the
                        // edge, so none is cut or over what stands next to it.
                        let way = height * WAY;
                        let pair = [(glyph(low), top - part * way), (glyph((low + 1) % 10), top + (1.0 - part) * way)];
                        for band in 0..BANDS {
                            let from = band as f32 / BANDS as f32;
                            let window = Rect::from_min_size(pos2(x, top + from * height), vec2(wide + extra, height / BANDS as f32));
                            let off = (from + 0.5 / BANDS as f32 - 0.5).abs();
                            // Gone short of the line's edges, where a label may sit close.
                            let color = color.gamma_multiply(((0.42 - off) / 0.14).clamp(0.0, 1.0));
                            let window = painter.with_clip_rect(window.intersect(painter.clip_rect()));
                            for (galley, y) in &pair {
                                window.galley_with_override_text_color(pos2(x, *y), galley.clone(), color);
                            }
                        }
                    }
                } else {
                    painter.galley(pos2(x, top), g, color);
                }
                x += wide + extra;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn climbing_never_shows_more_than_there_is() {
        let mut c = Counter::at(100u32.into(), 0.0);
        c.aim(131u32.into(), 1.0);
        let mut last = Shells::from(100u32);
        for i in 0..=60 {
            let shown = c.shown(1.0 + f64::from(i) / 60.0).0;
            assert!(shown >= last && shown <= Shells::from(131u32), "{shown}");
            last = shown;
        }
        assert_eq!(c.shown(3.0).0, Shells::from(131u32));
    }

    #[test]
    fn the_total_keeps_one_room_however_it_is_written() {
        egui::__run_test_ui(|ui| {
            for n in [999_999u64, 1_500_000, 46_400_000_000] {
                let n = Shells::from(n);
                let keep = |face: String| {
                    let shells = Rolled { text: digits(n), name: None, face, widest: widest(n), wheels: Vec::new() };
                    shells.lay(ui.painter(), 1000.0, &FontId::monospace(30.0), 12.0, 0.0).keep
                };
                let words = if n >= Shells::from(1_000_000u32) { n.long_steady() } else { digits(n) };
                assert!((keep(digits(n)) - keep(words)).abs() < 0.5, "{n}");
            }
        });
    }

    #[test]
    fn income_every_second_is_one_long_roll() {
        let (mut c, mut purse) = (Counter::at(5_000u32.into(), 0.0), 5_000u32);
        let (mut due, mut last) = (1.0, Shells::from(5_000u32));
        for frame in 1..=1_200 {
            let now = f64::from(frame) / 60.0;
            // The village's second is up to two frames late.
            if now >= due {
                purse += 300;
                c.aim(purse.into(), now);
                due = now + 1.0 + f64::from(frame % 3) / 60.0;
            }
            let shown = c.shown(now).0;
            assert!(shown <= Shells::from(purse));
            // From the third second on it moves in every frame.
            assert!(now < 2.1 || shown > last, "it stands still at {now}");
            last = shown;
        }
    }

    #[test]
    fn spending_is_over_quickly_and_ends_exact() {
        let mut c = Counter::at(500_000_000u32.into(), 0.0);
        c.aim(200_000_000u32.into(), 1.0);
        assert!(c.shown(1.1).0 < Shells::from(500_000_000u32));
        assert_eq!(c.shown(1.0 + DOWN).0, Shells::from(200_000_000u32));
    }

    #[test]
    fn wheels_come_to_rest_on_the_number() {
        let mut c = Counter::at(0u32.into(), 0.0);
        c.turn("1,299", 0.0, true, None, 0.016);
        // The last shell half in: all three wheels leave together.
        assert!(!c.turn("1,299", 0.7, true, None, 0.1));
        assert_eq!(c.wheels, [9.5, 9.5, 2.5, 1.0]);
        for _ in 0..600 {
            c.turn("1,300", 0.0, true, None, 0.016);
        }
        assert_eq!(c.wheels, [0.0, 0.0, 3.0, 1.0]);
    }

    #[test]
    fn a_win_never_reads_more_than_there_is() {
        let read = |c: &Counter| c.wheels.iter().rev().fold(0u64, |n, w| n * 10 + w.ceil() as u64 % 10);
        for (from, won) in [(44_480_000_000u64, 60_000_000u64), (45_500_000_000, 1_234_567_890), (998_000, 5_300), (99_999_900_000, 777_000_000), (7, 95)] {
            for words in [false, true] {
                let mut c = Counter::at(from.into(), 0.0);
                // The village's income keeps coming in before and after the win.
                let (mut purse, mut due, mut settled) = (from, 1.0, 0);
                for frame in 0..900 {
                    let now = f64::from(frame) / 60.0;
                    if now >= due && now < 9.0 {
                        purse += if due == 3.0 { won } else { won / 900 };
                        c.aim(purse.into(), now);
                        due += 1.0;
                    }
                    let (shown, part) = c.shown(now);
                    let (face, turning) = c.face(shown, part, words, 1.0 / 60.0);
                    let most = if face.contains(' ') { Shells::from(purse).long_steady() } else { digits(purse.into()) };
                    let most: u64 = most.chars().filter(char::is_ascii_digit).collect::<String>().parse().unwrap();
                    // Under a new name the figures are of another size.
                    if Shells::from(purse).name() == shown.name() || !words {
                        assert!(read(&c) <= most, "{from} + {won} at {now}: {} is over {most}", read(&c));
                    }
                    settled = if turning || shown != c.to { frame } else { settled };
                }
                assert!(settled < 60 * 12, "{from} + {won} is still turning at frame {settled}");
                assert_eq!(c.shown(15.0).0, Shells::from(purse));
            }
        }
    }

    #[test]
    fn every_digit_is_written_and_long_ones_break_at_commas() {
        assert_eq!(digits(Shells::from(1_234_567_890u32)), "1,234,567,890");
        assert_eq!(digits(Shells::from(999u32)), "999");
        let all = digits(Shells::PURSE);
        assert_eq!((all.len(), all.matches('0').count()), (101, 75));
        for most in [8, 16, 40, 101] {
            let lines = broken(&all, most);
            assert_eq!(lines.concat(), all);
            assert!(lines.iter().all(|l| l.len() <= most), "{most}: {lines:?}");
            assert!(lines.iter().take(lines.len() - 1).all(|l| l.ends_with(',')), "{lines:?}");
        }
    }

    #[test]
    fn a_click_writes_the_total_with_its_name() {
        let ctx = egui::Context::default();
        let n = Shells::from(46_400_000_000u64);
        assert_eq!(written(&ctx, n), "46,400,000,000");
        assert!(!take_switch(&ctx));
        switch(&ctx);
        assert!(take_switch(&ctx) && !take_switch(&ctx));
        assert_eq!(written(&ctx, n), "46.400 billion");
        assert_eq!(written(&ctx, Shells::from(999_999u32)), "999,999");
        switch(&ctx);
        assert_eq!(written(&ctx, n), "46,400,000,000");
    }

    #[test]
    fn a_total_in_words_keeps_its_width_rolls_and_comes_to_rest() {
        let start = 1_064_000u32;
        let (mut c, mut purse) = (Counter::at(start.into(), 0.0), start);
        let (mut due, mut between) = (1.0, 0);
        for frame in 1..=1_200 {
            let now = f64::from(frame) / 60.0;
            if now >= due && purse < 1_075_000 {
                purse += 730;
                c.aim(purse.into(), now);
                due = now + 1.0;
            }
            let (shown, part) = c.shown(now);
            let (face, _) = c.face(shown, part, true, 1.0 / 60.0);
            // "1.064 million" to "1.075 million": never a figure more or less.
            assert_eq!(face.len(), "1.064 million".len(), "{face}");
            assert_eq!(room_for(&face), "000.000 million");
            between += usize::from(c.wheels.iter().any(|w| w.fract() != 0.0));
        }
        assert!(between > 30, "it jumps: {between} frames between figures");
        let (shown, part) = c.shown(30.0);
        let (face, turning) = c.face(shown, part, true, 1.0 / 60.0);
        assert!(!turning && face == "1.075 million", "{face} {:?}", c.wheels);
        assert_eq!(c.wheels, [5.0, 7.0, 0.0, 1.0]);
    }

    #[test]
    fn a_new_name_starts_on_its_own_figures() {
        let mut c = Counter::at(999_999_000u64.into(), 0.0);
        c.face(999_999_000u64.into(), 0.0, true, 0.016);
        c.aim(1_000_000_000u64.into(), 1.0);
        let (face, turning) = c.face(1_000_000_000u64.into(), 0.0, true, 0.016);
        assert!(!turning && face == "1.000 billion", "{face}");
        assert_eq!(towards_next(46_400_250_000u64.into()), 0.25);
        assert_eq!(towards_next(1_000_500u64.into()), 0.5);
    }

    #[test]
    fn counting_a_huge_total_stays_exact() {
        let big = Shells::pow10(40);
        let mut c = Counter::at(big, 0.0);
        c.aim(big + Shells::from(1_000u32), 1.0);
        let mid = c.shown(1.2).0;
        assert!(mid > big && mid < big + Shells::from(1_000u32), "{mid}");
        assert_eq!(c.shown(3.0).0, big + Shells::from(1_000u32));
    }
}

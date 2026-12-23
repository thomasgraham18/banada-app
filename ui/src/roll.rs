//! The shell total as a mechanical counter, every digit of it. It climbs
//! steadily to what is in the purse, never past it, and each digit turns like a
//! wheel: up when shells come in, down when they are spent. Digits are one
//! width, so nothing shifts. A long total is written smaller, then broken at its
//! commas: it is never cut or rounded. Its name ("1.23 billion") goes beside it.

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
/// The fastest a wheel turns, in digits a second.
const FASTEST: f32 = 30.0;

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
}

impl Counter {
    fn at(value: Shells, now: f64) -> Counter {
        Counter { from: value, to: value, started: now, takes: 0.0, seen: now, ..Counter::default() }
    }

    /// The amount on show at `now`.
    fn shown(&self, now: f64) -> Shells {
        if self.takes <= 0.0 || now >= self.started + self.takes {
            return self.to;
        }
        let t = ((now - self.started) / self.takes).clamp(0.0, 1.0);
        let up = self.to >= self.from;
        // Income climbs evenly; a big win and a spend slow down at the end.
        let t = if up && self.takes < BIG { t } else { 1.0 - (1.0 - t).powi(3) };
        // In whole shells all the way: every digit is on show.
        const PARTS: u64 = 1 << 20;
        let done = (t * PARTS as f64) as u64;
        if up {
            self.from + self.to.saturating_sub(self.from).part(done, PARTS)
        } else {
            self.from.saturating_sub(self.from.saturating_sub(self.to).part(done, PARTS))
        }
    }

    fn aim(&mut self, value: Shells, now: f64) {
        if value == self.to {
            return;
        }
        let shown = self.shown(now);
        let down = value < shown;
        let change = if down { -shown.saturating_sub(value).roughly() } else { value.saturating_sub(shown).roughly() };
        self.takes = if down {
            DOWN
        } else if self.step > 0.0 && change > self.step * 8.0 {
            BIG
        } else {
            // As long as the last step took to come, so it never stops between.
            (now - self.started).clamp(0.3, 1.2)
        };
        if change > 0.0 && self.takes < BIG {
            self.step = change;
        }
        self.from = shown;
        self.to = value;
        self.started = now;
    }

    /// Turn the wheels towards `text`. True while any is still turning.
    fn turn(&mut self, text: &str, up: bool, dt: f32) -> bool {
        let digits: Vec<f32> = text.chars().rev().filter_map(|c| c.to_digit(10)).map(|d| d as f32).collect();
        self.wheels.truncate(digits.len());
        let mut turning = false;
        for (i, &want) in digits.iter().enumerate() {
            let Some(wheel) = self.wheels.get_mut(i) else {
                self.wheels.push(want);
                continue;
            };
            let left = if up { want - *wheel } else { *wheel - want }.rem_euclid(10.0);
            if !(0.02..=9.98).contains(&left) {
                *wheel = want;
                continue;
            }
            let by = (left * 16.0).clamp(4.0, FASTEST) * dt;
            let by = by.min(left);
            *wheel = (*wheel + if up { by } else { -by }).rem_euclid(10.0);
            turning = true;
        }
        turning
    }
}

/// A total ready to lay out and paint.
pub struct Rolled {
    /// Every digit of what is on show.
    pub text: String,
    /// "1.23 billion", from a million up.
    pub name: Option<String>,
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
}

/// This frame of the total called `id`. Asks for the next one while it moves.
pub fn roll(ctx: &egui::Context, id: egui::Id, value: Shells) -> Rolled {
    let (now, dt) = ctx.input(|i| (i.time, i.stable_dt.min(0.05)));
    let looking = smooth::watched(ctx);
    let mut c = ctx.data_mut(|d| d.get_temp::<Counter>(id)).unwrap_or_else(|| Counter::at(value, now));
    // Just arrived on the page, or nobody is looking: no counting.
    if now - c.seen > 1.5 || !looking {
        c = Counter::at(value, now);
    }
    c.aim(value, now);
    c.seen = now;
    let shown = c.shown(now);
    let text = digits(shown);
    let turning = c.turn(&text, c.to >= c.from, dt);
    if turning || shown != c.to {
        smooth::next(ctx);
    }
    let wheels = c.wheels.clone();
    ctx.data_mut(|d| d.insert_temp(id, c));
    let name = shown.name().map(|_| shown.words_steady());
    Rolled { text, name, wheels }
}

impl Rolled {
    fn glyph(painter: &Painter, c: char, font: &FontId, color: Color32) -> std::sync::Arc<egui::Galley> {
        painter.layout_no_wrap(c.to_string(), font.clone(), color)
    }

    /// Fit into `room` points: at the size of `font` if it goes, smaller down
    /// to `least`, and past that on more lines. `spacing`: extra between
    /// letters, as a share of the font size. For a font of one width.
    pub fn lay(&self, painter: &Painter, room: f32, font: &FontId, least: f32, spacing: f32) -> Laid {
        let zero = Self::glyph(painter, '0', font, Color32::WHITE);
        // What one letter takes, for each point of font size.
        let each = zero.size().x / font.size + spacing;
        let tall = zero.size().y / font.size;
        let letters = self.text.len() as f32;
        let size = font.size.min((room / (letters * each)).floor().max(least));
        let most = (room / (size * each)).floor() as usize;
        let font = FontId::new(size, font.family.clone());
        let mut end = 0;
        let ends: Vec<usize> = broken(&self.text, most).iter().map(|l| {
            end += l.len();
            end
        }).collect();
        let longest = ends.iter().scan(0, |from, end| {
            let n = end - *from;
            *from = *end;
            Some(n)
        }).max().unwrap_or(0);
        let line = tall * size;
        Laid { size: vec2(longest as f32 * size * each, line * ends.len() as f32), font, spacing, ends, line }
    }

    /// Paint into `rect`, against its right edge or its left.
    pub fn paint(&self, painter: &Painter, laid: &Laid, rect: Rect, right: bool, color: Color32) {
        let Laid { font, spacing, line: height, .. } = laid;
        let extra = font.size * spacing;
        let mut digit = self.text.chars().filter(char::is_ascii_digit).count();
        let mut from = 0;
        for (row, &end) in laid.ends.iter().enumerate() {
            let line = &self.text[from..end];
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
                    let window = painter.with_clip_rect(Rect::from_min_size(pos2(x, top), vec2(wide + extra, *height)).intersect(painter.clip_rect()));
                    // One digit gives way to the next: a short way, fading, so
                    // that none is ever seen cut or over the line next to it.
                    let way = height * 0.2;
                    for (d, y, seen) in [(low, top - part * way, 1.0 - part), ((low + 1) % 10, top + (1.0 - part) * way, part)] {
                        let c = char::from_digit(d, 10).unwrap_or('0');
                        let color = color.gamma_multiply((seen * 2.2 - 0.85).clamp(0.0, 1.0));
                        window.galley(pos2(x, y), Self::glyph(painter, c, font, color), color);
                        if part == 0.0 {
                            break;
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
            let shown = c.shown(1.0 + f64::from(i) / 60.0);
            assert!(shown >= last && shown <= Shells::from(131u32), "{shown}");
            last = shown;
        }
        assert_eq!(c.shown(3.0), Shells::from(131u32));
    }

    #[test]
    fn spending_is_over_quickly_and_ends_exact() {
        let mut c = Counter::at(500_000_000u32.into(), 0.0);
        c.aim(200_000_000u32.into(), 1.0);
        assert!(c.shown(1.1) < Shells::from(500_000_000u32));
        assert_eq!(c.shown(1.0 + DOWN), Shells::from(200_000_000u32));
    }

    #[test]
    fn wheels_come_to_rest_on_the_number() {
        let mut c = Counter::at(0u32.into(), 0.0);
        c.turn("1,299", true, 0.016);
        for _ in 0..600 {
            c.turn("1,300", true, 0.016);
        }
        assert_eq!(c.wheels, [0.0, 0.0, 3.0, 1.0]);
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
    fn counting_a_huge_total_stays_exact() {
        let big = Shells::pow10(40);
        let mut c = Counter::at(big, 0.0);
        c.aim(big + Shells::from(1_000u32), 1.0);
        let mid = c.shown(1.2);
        assert!(mid > big && mid < big + Shells::from(1_000u32), "{mid}");
        assert_eq!(c.shown(3.0), big + Shells::from(1_000u32));
    }
}

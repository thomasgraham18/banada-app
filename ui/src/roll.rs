//! The shell total as a mechanical counter. It climbs steadily to what is in
//! the purse, never past it, and each digit turns like a wheel: up when shells
//! come in, down when they are spent. Digits are one width, so nothing shifts.

use crate::smooth;
use banada_core::shells::Shells;
use eframe::egui::{self, pos2, vec2, Color32, FontId, Painter, Pos2, Rect, Vec2};

/// How the total is worded.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Form {
    /// "12.8K", for tight spots.
    Short,
    /// "300 million".
    Words,
    /// "300 million shells".
    Count,
}

impl Form {
    fn word(self, n: Shells) -> String {
        match self {
            Form::Short => n.short_steady(),
            Form::Words => n.words_steady(),
            Form::Count => format!("{} shell{}", n.words_steady(), if n == 1 { "" } else { "s" }),
        }
    }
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
    from: f64,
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
        Counter { from: value.roughly(), to: value, started: now, takes: 0.0, seen: now, ..Counter::default() }
    }

    /// The amount on show at `now`.
    fn shown(&self, now: f64) -> Shells {
        if self.takes <= 0.0 || now >= self.started + self.takes {
            return self.to;
        }
        let t = ((now - self.started) / self.takes).clamp(0.0, 1.0);
        let up = self.to.roughly() >= self.from;
        // Income climbs evenly; a big win and a spend slow down at the end.
        let t = if up && self.takes < BIG { t } else { 1.0 - (1.0 - t).powi(3) };
        let between = self.from + (self.to.roughly() - self.from) * t;
        let between: Shells = format!("{:.0}", between.max(0.0).floor()).parse().unwrap_or(self.to);
        if up {
            between.min(self.to)
        } else {
            between.max(self.to)
        }
    }

    fn aim(&mut self, value: Shells, now: f64) {
        if value == self.to {
            return;
        }
        let shown = self.shown(now).roughly();
        let change = value.roughly() - shown;
        self.takes = if change < 0.0 {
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

/// A total ready to measure and paint.
pub struct Rolled {
    pub text: String,
    wheels: Vec<f32>,
}

/// This frame of the total called `id`. Asks for the next one while it moves.
pub fn roll(ctx: &egui::Context, id: egui::Id, value: Shells, form: Form) -> Rolled {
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
    let text = form.word(shown);
    let turning = c.turn(&text, c.to.roughly() >= c.from, dt);
    if turning || shown != c.to {
        smooth::next(ctx);
    }
    let wheels = c.wheels.clone();
    ctx.data_mut(|d| d.insert_temp(id, c));
    Rolled { text, wheels }
}

impl Rolled {
    fn glyph(painter: &Painter, c: char, font: &FontId, color: Color32) -> std::sync::Arc<egui::Galley> {
        painter.layout_no_wrap(c.to_string(), font.clone(), color)
    }

    /// `spacing`: extra between letters, as a share of the font size.
    pub fn size(&self, painter: &Painter, font: &FontId, spacing: f32) -> Vec2 {
        let extra = font.size * spacing;
        self.text.chars().fold(Vec2::ZERO, |size, c| {
            let g = Self::glyph(painter, c, font, Color32::WHITE);
            vec2(size.x + g.size().x + extra, size.y.max(g.size().y))
        })
    }

    /// Paint from the left, centred on the line. Returns its width.
    pub fn paint(&self, painter: &Painter, left_middle: Pos2, font: &FontId, spacing: f32, color: Color32) -> f32 {
        let extra = font.size * spacing;
        let height = self.size(painter, font, spacing).y;
        let top = left_middle.y - height / 2.0;
        // At rest it is painted as the words they are, in one piece.
        let mut digits = self.text.chars().rev().filter_map(|c| c.to_digit(10));
        if self.wheels.iter().all(|w| digits.next().is_some_and(|d| *w == d as f32)) {
            let g = painter.layout_job(crate::spaced_job(&self.text, font.clone(), color, spacing));
            let width = g.size().x;
            painter.galley(pos2(left_middle.x, top), g, color);
            return width;
        }
        let mut x = left_middle.x;
        let mut digit = self.text.chars().filter(char::is_ascii_digit).count();
        for c in self.text.chars() {
            let g = Self::glyph(painter, c, font, color);
            let wide = g.size().x;
            if c.is_ascii_digit() {
                digit -= 1;
                let at = self.wheels.get(digit).copied().unwrap_or(0.0);
                let (low, part) = (at.floor() as u32 % 10, at.fract());
                let window = painter.with_clip_rect(Rect::from_min_size(pos2(x, top), vec2(wide + extra, height)));
                for (d, y) in [(low, top - part * height), ((low + 1) % 10, top + (1.0 - part) * height)] {
                    let c = char::from_digit(d, 10).unwrap_or('0');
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
        x - left_middle.x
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
    fn words_keep_their_width() {
        assert_eq!(Form::Words.word(1_200_000u32.into()), "1.20 million");
        assert_eq!(Form::Words.word(300_000_000u32.into()), "300 million");
        assert_eq!(Form::Count.word(1u32.into()), "1 shell");
    }
}

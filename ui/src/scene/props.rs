//! The small things drawn rather than modelled: a lit door, smoke, strings of
//! lamps, the stakes and cord of an empty plot, a building going up, what
//! mirrors in the sea, and the lettering on the gate.

use eframe::egui::{
    epaint::{CubicBezierShape, PathShape, PathStroke},
    pos2, vec2, Align2, Color32, FontId, Painter, Pos2, Rect, Shape, Stroke,
};

use super::{
    layout::{depth, Place},
    mesh,
    palette::ink,
    stand::{Shown, Stage},
};
use crate::sticker::{self, Sticker};

/// A line with round ends.
fn round_line(painter: &Painter, points: Vec<Pos2>, width: f32, color: Color32) {
    if let [first, .., last] = points[..] {
        painter.circle_filled(first, width / 2.0, color);
        painter.circle_filled(last, width / 2.0, color);
    }
    painter.add(PathShape::line(points, PathStroke::new(width, color)));
}

impl<'a> Stage<'a> {
    /// The warm doorway of a lit little igloo standing at `at` (its width the
    /// igloo's).
    pub fn door(&mut self, at: Place) {
        let w = at.width * self.layout.per_unit(at.y);
        let foot = self.layout.to_screen(at.group, at.x, at.y);
        let (x, b, a, h) = (foot.x + w * 0.099, foot.y - w * 0.028, w * 0.092, w * 0.215);
        self.add(at, move |painter| {
            let arch: Vec<Pos2> = (0..=16)
                .map(|i| {
                    let (s, c) = (std::f32::consts::PI * (1.0 + i as f32 / 16.0)).sin_cos();
                    pos2(x + a * c, b - h + a + a * s)
                })
                .collect();
            let (top, low) = (Color32::from_rgb(0xff, 0x9a, 0x3d), Color32::from_rgb(0xff, 0xe0, 0x8a));
            let shade = |y: f32| top.lerp_to_gamma(low, ((y - (b - h)) / h).clamp(0.0, 1.0));
            let upper: Vec<(Pos2, Color32)> = arch.iter().map(|&p| (p, shade(p.y))).collect();
            let floor: Vec<(Pos2, Color32)> = arch.iter().map(|&p| (pos2(p.x, b), shade(b))).collect();
            painter.add(mesh::ribbon(&upper, &floor));
            // The jamb's shade down the left.
            let mut jamb = vec![pos2(x - a, b)];
            jamb.extend(&arch[..=8]);
            jamb.extend([pos2(x - a * 0.5, b - h * 0.7), pos2(x - a * 0.52, b - h * 0.35), pos2(x - a * 0.5, b)]);
            painter.add(Shape::convex_polygon(jamb, Color32::from_rgb(0xc7, 0x61, 0x2c).gamma_multiply(0.6), Stroke::NONE));
        });
    }

    /// Smoke rising from `at`, `size` of the usual.
    pub fn smoke(&mut self, at: Place, size: f32) {
        let s = size * self.layout.scale;
        let foot = self.layout.to_screen(at.group, at.x, at.y);
        let sway = self.time.map_or(0.0, |t| (t * 0.9 + f64::from(at.x)).sin() as f32 * 5.0);
        self.add(at, move |painter| {
            let p = |x: f32, y: f32, lean: f32| foot + vec2(x + sway * lean, y) * s;
            let color = Color32::from_rgb(0xb9, 0xc9, 0xff).gamma_multiply(0.45);
            let stroke = PathStroke::new(7.0 * s, color);
            for curve in [
                [p(0.0, 0.0, 0.0), p(-16.0, -22.0, 0.3), p(18.0, -38.0, 0.5), p(2.0, -64.0, 0.7)],
                [p(2.0, -64.0, 0.7), p(-14.0, -90.0, 0.9), p(18.0, -98.0, 1.0), p(6.0, -126.0, 1.2)],
            ] {
                painter.add(CubicBezierShape::from_points_stroke(curve, false, Color32::TRANSPARENT, stroke.clone()));
            }
        });
    }

    /// A string of lamps hung between two points of a group, sagging `sag`
    /// (negative arches over), a lamp every `step` units, `size` of the usual.
    /// `row`: how far down it stands among the things, in the group's units.
    pub fn lamps(&mut self, a: Place, b: (f32, f32), sag: f32, step: f32, size: f32, row: f32) {
        let layout = self.layout;
        let k = size * layout.scale;
        let from = pos2(a.x, a.y);
        let to = pos2(b.0, b.1);
        let middle = from.lerp(to, 0.5) + vec2(0.0, sag * 2.0);
        let count = (from.distance(to) / step).round().max(1.0) as usize;
        let screen = move |p: Pos2| layout.to_screen(a.group, p.x, p.y);
        self.add(Place { y: row, ..a }, move |painter| {
            let line = mesh::quadratic(screen(from), screen(middle), screen(to));
            painter.add(PathShape::line(line.clone(), PathStroke::new(7.0 * k, ink::WIRE)));
            painter.add(PathShape::line(line, PathStroke::new(3.0 * k, ink::WIRE_SHINE)));
            for i in 1..count {
                let t = i as f32 / count as f32;
                let u = 1.0 - t;
                let at = (from.to_vec2() * (u * u) + middle.to_vec2() * (2.0 * u * t) + to.to_vec2() * (t * t)).to_pos2();
                let at = screen(at) + vec2(0.0, 7.0 * k);
                let color = ink::LAMPS[i % ink::LAMPS.len()];
                painter.circle_filled(at, 14.0 * k, color.gamma_multiply(0.25));
                painter.circle(at, 6.5 * k, color, Stroke::new(2.0 * layout.scale, ink::WIRE));
            }
        });
    }

    /// Tamped snow with four little stakes and a cord: an empty place is a
    /// real thing. `half`: half its width in units; `lit` while something is
    /// being raised there.
    pub fn stakes(&mut self, at: Place, half: f32, cord: Option<Color32>, lit: bool) {
        let (p, s) = (self.palette, self.layout.scale);
        let middle = self.layout.to_screen(at.group, at.x, at.y);
        let k = 17.0 * depth(at.y) * s;
        let (size, rx) = (depth(at.y) * s, half * s);
        let ry = rx * 0.3;
        self.add(at, move |painter| {
            let disc = |dy: f32, color: Color32| {
                painter.add(Shape::ellipse_filled(middle + vec2(0.0, dy * s), vec2(rx, ry), color));
            };
            disc(-3.0, p.stakes_hole.gamma_multiply(0.65));
            disc(3.0, p.stakes_rim.gamma_multiply(0.55));
            disc(0.0, if lit { p.stakes_lit } else { p.stakes_snow });
            let Some(cord) = cord else { return };
            let posts = [(-0.7, -0.42), (0.7, -0.42), (0.9, 0.42), (-0.9, 0.42)].map(|(x, y)| middle + vec2(x * rx, y * ry * 1.6));
            for (a, b) in [(0, 1), (1, 2), (3, 0), (3, 2)] {
                let (from, to) = (posts[a] - vec2(0.0, k), posts[b] - vec2(0.0, k));
                let low = from.lerp(to, 0.5) + vec2(0.0, 12.0 * size);
                painter.add(PathShape::line(mesh::quadratic(from, low, to), PathStroke::new(3.0 * size + s, cord.gamma_multiply(0.85))));
            }
            for post in posts {
                let top = post - vec2(0.0, k * 1.35);
                round_line(painter, vec![post, top], 15.0 * size, Color32::from_rgb(0x0a, 0x14, 0x40));
                round_line(painter, vec![post, top], 8.0 * size, Color32::from_rgb(0xd9, 0x9a, 0x63));
                painter.circle_filled(post - vec2(0.0, k * 1.4), 6.0 * size, Color32::from_rgb(0xf3, 0xfb, 0xff));
            }
        });
    }

    /// The faint blue plan of a thing not there yet.
    pub(super) fn ghost(&mut self, what: Sticker, at: Place, alpha: f32) {
        let rect = self.layout.rect(at, what.size());
        self.add(at.moved(0.0, 1.0), move |painter| sticker::paint_ghost(painter, rect, what, alpha));
    }

    /// What the group is raising: a lit plot, the plan of the thing, as much of
    /// it as is `done` (0 to 1) filled up from the ground, and a line of light
    /// at its height. Gives where the whole picture is.
    pub fn site(&mut self, what: Sticker, at: Place, done: f32) -> Rect {
        let rect = self.layout.rect(at, what.size());
        let s = self.layout.scale;
        let half = at.width * depth(at.y) * 0.62;
        self.stakes(at.moved(0.0, -6.0), half, Some(ink::AMBER_LINE), true);
        self.ghost(what, at, 0.42);
        let done = done.clamp(0.0, 1.0);
        let level = rect.bottom() - rect.height() * done;
        self.add(at.moved(0.0, 2.0), move |painter| {
            let shown = Rect::from_min_max(pos2(rect.left() - rect.width(), level), pos2(rect.right() + rect.width(), rect.bottom()));
            sticker::paint_in(&painter.with_clip_rect(shown.intersect(painter.clip_rect())), rect, what, Default::default());
        });
        if done > 0.04 {
            let reach = rect.width() * 0.56;
            let ends = vec![pos2(rect.center().x - reach, level), pos2(rect.center().x + reach, level)];
            self.add(at.moved(0.0, 3.0), move |painter| {
                for (width, strength) in [(18.0, 0.12), (10.0, 0.22)] {
                    round_line(painter, ends.clone(), width * s, ink::GOLD.gamma_multiply(strength));
                }
                round_line(painter, ends, 4.0 * s, ink::AMBER_LINE);
            });
        }
        self.lights.glow(self.layout, at.moved(0.0, -10.0), at.width * depth(at.y) * 0.9, ink::GOLD, 0.5, super::light::FLAT);
        rect
    }

    /// Something standing in the sea, with its picture in the water.
    pub fn on_water(&mut self, what: Sticker, at: Place) -> Rect {
        let rect = self.sticker(what, at, Shown::default());
        let s = self.layout.scale;
        let lighthouse = what == Sticker::Lighthouse;
        // Where the water begins under each, from its foot.
        let water = self.layout.to_screen(at.group, at.x, at.y).y + if lighthouse { 68.0 } else { -34.0 } * s;
        self.lay(move |painter| {
            let mirror = move |p: Pos2| pos2(p.x, water + (rect.bottom() - p.y) * 0.55);
            sticker::paint_warped(painter, rect, what, Color32::WHITE.gamma_multiply(if lighthouse { 0.3 } else { 0.32 }), mirror);
        });
        if what == Sticker::Harbour {
            self.water_over_the_foot(at, rect.width());
        }
        rect
    }

    /// The sea lapping over the harbour's posts.
    fn water_over_the_foot(&mut self, at: Place, width: f32) {
        let foot = self.layout.to_screen(at.group, at.x, at.y);
        let s = self.layout.scale;
        let water = self.palette.sea_mid.lerp_to_gamma(self.palette.sea_top, 0.25);
        let shine = self.palette.wave_glint.gamma_multiply(0.6);
        self.add(at, move |painter| {
            // Waves 120 to 130 units long, from the left end rightwards.
            let waves = |from: Pos2, steps: &[(f32, f32, f32)]| {
                let mut points = vec![from];
                for &(long, rise, fall) in steps {
                    let a = points[points.len() - 1];
                    let b = a + vec2(long, fall) * s;
                    points.extend(mesh::quadratic(a, a.lerp(b, 0.5) + vec2(0.0, rise * s), b).into_iter().skip(1));
                }
                points
            };
            let steps = [(120.0, -26.0, -8.0), (130.0, 14.0, -6.0), (130.0, -14.0, 0.0), (120.0, 7.0, -14.0), (60.0, -8.0, 12.0)];
            let top = waves(foot + vec2(-width * 0.53, -14.0 * s), &steps);
            let upper: Vec<(Pos2, Color32)> = top.iter().map(|&p| (p, water)).collect();
            let lower: Vec<(Pos2, Color32)> = top.iter().map(|&p| (pos2(p.x.min(foot.x + width * 0.55), foot.y + 2.0 * s), water)).collect();
            painter.add(mesh::ribbon(&upper, &lower));
            let edge = waves(foot + vec2(-width * 0.5, -12.0 * s), &[(116.0, -24.0, -8.0), steps[1], steps[2], (120.0, 7.0, -14.0)]);
            painter.add(PathShape::line(edge, PathStroke::new(3.0 * s, shine)));
        });
    }

    /// The village's name in light on the gate, whose picture is `gate`.
    pub(super) fn sign_name(&mut self, at: Place, gate: Rect, name: String) {
        let s = self.layout.scale;
        let middle = pos2(gate.center().x - gate.width() * 0.005, gate.bottom() - gate.height() * 0.545);
        self.add(at, move |painter| {
            let font = FontId::new(46.0 * s, crate::script(1.0).family);
            if crate::look().glow > 0.0 {
                let glow = Color32::from_rgb(0xff, 0x6a, 0x4a).gamma_multiply(0.22);
                for (dx, dy) in [(-1.0, 0.0), (1.0, 0.0), (0.0, -1.0), (0.0, 1.0), (-0.7, -0.7), (0.7, 0.7)] {
                    painter.text(middle + vec2(dx, dy) * 5.0 * s, Align2::CENTER_CENTER, &name, font.clone(), glow);
                }
            }
            painter.text(middle, Align2::CENTER_CENTER, name, font, Color32::from_rgb(0xff, 0xf3, 0xe6));
        });
    }
}

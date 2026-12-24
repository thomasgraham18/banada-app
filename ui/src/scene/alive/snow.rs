//! Snow and rain in the air, and snow lying on what has a roof. Where a flake
//! is comes from the time alone, so nothing is kept between frames.

use std::sync::Arc;

use eframe::egui::{
    epaint::{Mesh, PathShape, PathStroke},
    pos2, vec2, Color32, Context, Id, Painter, Pos2, Rect, Shape,
};

use super::{Frame, Weather};
use crate::scene::mesh;

/// A square of the page, in points, to one near flake.
const ROOM: f32 = 28_000.0;

/// A number from 0 to 1 that is always the same for `i` and `of`.
pub(in super::super) fn chance(i: u32, of: u32) -> f32 {
    let mut x = i.wrapping_mul(0x9E37_79B1) ^ of.wrapping_mul(0x85EB_CA77);
    x = (x ^ (x >> 15)).wrapping_mul(0x2C1B_3C6D);
    ((x ^ (x >> 13)) >> 8) as f32 / (1u32 << 24) as f32
}

/// How much falls, for each of far, middle and near as a share of `ROOM`'s.
fn how_much(weather: Weather) -> [f32; 3] {
    match weather {
        Weather::Flurries => [2.0, 1.0, 0.35],
        Weather::Snow => [5.5, 2.8, 1.0],
        Weather::Blizzard => [7.0, 4.0, 1.6],
        Weather::Clear | Weather::Cloudy | Weather::Rain => [0.0; 3],
    }
}

/// A soft round flake: a middle and a clear rim.
fn flake(mesh: &mut Mesh, at: Pos2, r: f32, color: Color32) {
    const SIDES: u32 = 6;
    let first = mesh.vertices.len() as u32;
    mesh.colored_vertex(at, color);
    for k in 0..SIDES {
        let (sin, cos) = (k as f32 / SIDES as f32 * std::f32::consts::TAU).sin_cos();
        mesh.colored_vertex(at + vec2(cos, sin) * r * 1.45, Color32::TRANSPARENT);
        mesh.add_triangle(first, first + 1 + k, first + 1 + (k + 1) % SIDES);
    }
}

/// What falls through `area` in this frame.
pub(in super::super) fn fall(painter: &Painter, area: Rect, frame: &Frame) {
    let Some(time) = frame.time else { return };
    let weather = frame.air.weather;
    let (wide, high) = (area.width() + 200.0, area.height() + 40.0);
    let most = area.area() / ROOM;
    let along = |v: f64, over: f32| (v.rem_euclid(f64::from(over))) as f32;
    if weather == Weather::Rain {
        let mut mesh = Mesh::default();
        let color = Color32::from_rgb(170, 200, 245).gamma_multiply(0.5);
        for i in 0..(most * 9.0) as u32 {
            let speed = 850.0 + 300.0 * chance(i, 1);
            let y = along(time * f64::from(speed) + f64::from(chance(i, 2) * high), high);
            let x = along(f64::from(chance(i, 3) * wide + y * 0.16), wide);
            let top = area.min + vec2(x - 100.0, y - 20.0);
            let first = mesh.vertices.len() as u32;
            for (p, c) in [(top, Color32::TRANSPARENT), (top + vec2(3.2, 20.0), color)] {
                mesh.colored_vertex(p - vec2(0.7, 0.0), c);
                mesh.colored_vertex(p + vec2(0.7, 0.0), c);
            }
            mesh.add_triangle(first, first + 1, first + 2);
            mesh.add_triangle(first + 2, first + 1, first + 3);
        }
        painter.add(Shape::mesh(mesh));
        return;
    }
    let wind = if weather == Weather::Blizzard { 1.0 } else { 0.0 };
    let mut mesh = Mesh::default();
    for (layer, share) in how_much(weather).into_iter().enumerate() {
        let layer_u = layer as u32;
        let (r, speed, alpha) = [(1.0, 26.0, 0.45), (1.7, 42.0, 0.7), (2.8, 66.0, 0.85)][layer];
        let color = Color32::from_rgb(235, 245, 255).gamma_multiply(alpha);
        for n in 0..(most * share) as u32 {
            let i = n * 3 + layer_u;
            let (own, sway) = (chance(i, 4), chance(i, 5) * std::f32::consts::TAU);
            let speed = speed * (0.85 + 0.3 * own) * (1.0 + wind * 1.6);
            let y = along(time * f64::from(speed) + f64::from(chance(i, 2) * high), high);
            let drift = (time as f32 * 0.9 + sway).sin() * (6.0 + 5.0 * layer as f32);
            let blown = time * f64::from(wind * (120.0 + 80.0 * layer as f32));
            let x = along(f64::from(chance(i, 3) * wide + drift) + blown, wide);
            // The near ones move against the view the most.
            let against = frame.depth.at(area.bottom()).x * [0.3, 0.6, 1.1][layer];
            flake(&mut mesh, area.min + vec2(x - 100.0 + against, y - 20.0), r * (0.8 + 0.45 * own), color);
        }
    }
    painter.add(Shape::mesh(mesh));
}

/// A stretch of roof: across and down as shares of the picture, and how much
/// of the full depth of snow holds there.
pub(in super::super) type Run = Vec<[f32; 3]>;

/// Where snow can lie on a picture: along its upper edge, where that is not
/// too steep. `alpha` is the picture's, `wide` across. `down`: only as far
/// down it as this share.
pub(in super::super) fn runs(alpha: impl Fn(usize, usize) -> u8, [wide, high]: [usize; 2], down: f32) -> Vec<Run> {
    // As many places across as a roof on screen has use for.
    let step = (wide / 160).max(1);
    let tops: Vec<Option<usize>> =
        (0..wide).step_by(step).map(|x| (0..high).find(|&y| alpha(x, y) > 150).filter(|&y| y > 0 && (y as f32) < high as f32 * down)).collect();
    let jump = (step as f32 * 2.5).max(high as f32 * 0.02);
    let mut runs = Vec::new();
    let mut run: Vec<(f32, f32)> = Vec::new();
    let mut end = |run: &mut Vec<(f32, f32)>| {
        if run.len() >= 8 {
            let n = run.len();
            let near = |i: usize, by: usize| &run[i.saturating_sub(by)..(i + by + 1).min(n)];
            let smooth: Vec<f32> = (0..n).map(|i| near(i, 3).iter().map(|p| p.1).sum::<f32>() / near(i, 3).len() as f32).collect();
            runs.push(
                (0..n)
                    .map(|i| {
                        let (a, b) = (i.saturating_sub(1), (i + 1).min(n - 1));
                        let slope = ((smooth[b] - smooth[a]) / (run[b].0 - run[a].0).max(1.0)).abs();
                        let ends = (i.min(n - 1 - i) as f32 / 5.0).min(1.0).sqrt();
                        let lumps = 1.0 + 0.18 * (i as f32 * 0.6).sin() + 0.1 * (i as f32 * 1.7).sin();
                        let holds = (1.0 - slope / 1.6).clamp(0.0, 1.0) * ends * lumps;
                        [run[i].0 / wide as f32, smooth[i] / high as f32, holds]
                    })
                    .collect(),
            );
        }
        run.clear();
    };
    for (i, top) in tops.into_iter().enumerate() {
        let x = (i * step) as f32;
        match top {
            Some(y) => {
                if run.last().is_some_and(|last| (last.1 - y as f32).abs() > jump) {
                    end(&mut run);
                }
                run.push((x, y as f32));
            }
            None => end(&mut run),
        }
    }
    end(&mut run);
    runs
}

/// The runs kept under `key`, worked out the first time.
pub(in super::super) fn kept(ctx: &Context, key: Id, make: impl FnOnce() -> Vec<Run>) -> Arc<Vec<Run>> {
    if let Some(found) = ctx.data(|d| d.get_temp::<Arc<Vec<Run>>>(key)) {
        return found;
    }
    let made = Arc::new(make());
    ctx.data_mut(|d| d.insert_temp(key, made.clone()));
    made
}

/// Snow lying along `runs` of the picture over `rect`, `deep` points at its
/// deepest, multiplied by the `tint` of what it lies on.
pub(in super::super) fn lie(painter: &Painter, rect: Rect, runs: &[Run], deep: f32, tint: Color32) {
    if deep < 0.6 {
        return;
    }
    let shade = |c: Color32| {
        let [r, g, b, _] = c.to_array();
        let by = |v: u8, t: u8| (u16::from(v) * u16::from(t) / 255) as u8;
        Color32::from_rgb(by(r, tint.r()), by(g, tint.g()), by(b, tint.b()))
    };
    let (white, under) = (shade(Color32::from_rgb(236, 246, 255)), shade(Color32::from_rgb(178, 206, 244)));
    for run in runs {
        let edge = |k: f32| -> Vec<Pos2> {
            run.iter().map(|&[u, v, holds]| pos2(rect.left() + u * rect.width(), rect.top() + v * rect.height() + k * holds * deep)).collect()
        };
        let (top, low) = (edge(-0.75), edge(0.45));
        let upper: Vec<(Pos2, Color32)> = top.iter().map(|&p| (p, white)).collect();
        let lower: Vec<(Pos2, Color32)> = low.iter().map(|&p| (p, white)).collect();
        painter.add(mesh::ribbon(&upper, &lower));
        painter.add(PathShape::line(top, PathStroke::new(1.0, white)));
        painter.add(PathShape::line(low, PathStroke::new(1.0, under)));
    }
}

/// Seconds of standing still in a snowfall until a buddy is well covered.
const COVERS: f32 = 25.0;
/// The same after it only stretched or looked about, which it does often.
const GATHERS: f32 = 8.0;
/// How long a shake lasts, and what was shaken off takes to drop.
pub const SHAKE: f32 = 0.8;

/// The snow on one buddy this frame.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct Dust {
    /// 0 to 1.
    pub lying: f32,
    /// Seconds since it last shook itself, while what flew off is still falling.
    pub shaking: Option<f32>,
}

impl Dust {
    fn after(still: f32, shaken: Option<f32>) -> Dust {
        Dust { lying: (still / COVERS).clamp(0.0, 1.0), shaking: shaken.filter(|age| *age < SHAKE) }
    }

    /// A buddy that only stands about: every so often it shakes itself, each
    /// in its own time, which `seed` sets.
    pub(in super::super) fn idle(frame: &Frame, seed: u32) -> Dust {
        let Some(time) = frame.time.filter(|_| frame.air.weather.snows()) else {
            return Dust { lying: frame.lying.min(1.0), shaking: None };
        };
        let every = f64::from(COVERS + 15.0 + 30.0 * chance(seed, 20));
        let since = (time + every * f64::from(chance(seed, 21))).rem_euclid(every) as f32;
        Dust::after(since, Some(since))
    }

    /// The same on one that stretched or looked about: `stirred` is how many
    /// seconds ago that began and ended.
    pub(in super::super) fn stirred(self, stirred: Option<[f32; 2]>) -> Dust {
        let Some([began, ended]) = stirred else { return self };
        // Still at it, or only just done.
        let quiet = (ended - 0.5).max(0.0);
        let shaking = self.shaking.or(Some(began).filter(|age| *age < SHAKE && self.lying > 0.2));
        Dust { lying: self.lying.min(quiet / GATHERS), shaking }
    }

    /// How far aside it is as it shakes, as a share of its width.
    pub(in super::super) fn wiggle(self) -> f32 {
        self.shaking.map_or(0.0, |age| (age * 38.0).sin() * 0.035 * (1.0 - age / SHAKE))
    }
}

/// The snow on a buddy whose moves are known: it gathers while it keeps still
/// and flies off when it moves.
#[derive(Default)]
pub struct Dusting {
    still_since: Option<f64>,
    shaken: Option<f64>,
}

impl Dusting {
    /// `stirring`: it is doing more than standing there.
    pub fn frame(&mut self, frame: &Frame, stirring: bool) -> Dust {
        let Some(time) = frame.time else {
            return Dust { lying: frame.lying.min(1.0), shaking: None };
        };
        if !frame.air.weather.snows() {
            // What is left melts with the roofs'.
            self.still_since = None;
            return Dust { lying: frame.lying.min(1.0), shaking: None };
        }
        if stirring {
            // Only if there was something on it to fly off.
            if self.still_since.take().is_some_and(|since| time - since > f64::from(COVERS) / 5.0) {
                self.shaken = Some(time);
            }
            return Dust::after(0.0, self.shaken.map(|at| (time - at) as f32));
        }
        // Seen first in a snowfall, it has been out in it a while.
        let since = *self.still_since.get_or_insert(if self.shaken.is_some() { time } else { time - f64::from(COVERS * frame.lying) });
        Dust::after((time - since) as f32, self.shaken.map(|at| (time - at) as f32))
    }
}

/// The snow flying off `runs` of the picture over `rect`, `age` seconds after
/// the shake.
pub(in super::super) fn fly(painter: &Painter, rect: Rect, runs: &[Run], age: f32) {
    let mut mesh = Mesh::default();
    let left = 1.0 - age / SHAKE;
    let color = Color32::from_rgb(236, 246, 255).gamma_multiply(left.clamp(0.0, 1.0));
    let unit = rect.width() / 100.0;
    let mut n = 0;
    for run in runs {
        for &[u, v, holds] in run.iter().step_by(3) {
            n += 1;
            if holds < 0.2 {
                continue;
            }
            let from = rect.min + vec2(u, v) * rect.size();
            // Out to its own side, up a little, then down.
            let out = (u - 0.5) * 90.0 + 50.0 * (chance(n, 30) - 0.5);
            let up = 20.0 + 45.0 * chance(n, 31);
            let at = from + vec2(out * age, -up * age + 140.0 * age * age) * unit;
            flake(&mut mesh, at, (1.3 + 1.8 * chance(n, 32)) * unit, color);
        }
    }
    painter.add(Shape::mesh(mesh));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scene::alive::Air;

    #[test]
    fn a_buddy_gathers_snow_and_shakes_it_off_when_it_moves() {
        let at = |time: f64| Frame { time: Some(time), air: Air::default(), lying: 0.4, ..Frame::default() };
        let mut dusting = Dusting::default();
        assert!((dusting.frame(&at(100.0), false).lying - 0.4).abs() < 0.01);
        assert_eq!(dusting.frame(&at(130.0), false), Dust { lying: 1.0, shaking: None });
        let off = dusting.frame(&at(131.0), true);
        assert_eq!((off.lying, off.shaking), (0.0, Some(0.0)));
        assert_eq!(dusting.frame(&at(135.0), true).shaking, None, "once");
        assert!(dusting.frame(&at(136.0), false).lying < 0.05, "it begins again from nothing");
        assert!(dusting.frame(&at(148.0), false).lying > 0.4);
    }

    #[test]
    fn a_stretch_shakes_the_snow_off_too() {
        let full = Dust { lying: 1.0, shaking: None };
        assert_eq!(full.stirred(None), full);
        assert_eq!(full.stirred(Some([0.1, 0.0])), Dust { lying: 0.0, shaking: Some(0.1) });
        assert_eq!(full.stirred(Some([2.0, 0.0])), Dust::default(), "still at it");
        assert_eq!(full.stirred(Some([30.0, 20.0])), full, "covered again");
        assert_eq!(Dust::default().stirred(Some([0.1, 0.0])).shaking, None, "nothing to fly off");
    }

    #[test]
    fn snow_lies_on_the_flat_of_a_roof_and_not_its_walls() {
        // A block with a flat top from 20 to 180, ten down.
        let runs = runs(|x, y| if (20..180).contains(&x) && y >= 10 { 255 } else { 0 }, [200, 100], 0.9);
        assert_eq!(runs.len(), 1);
        let run = &runs[0];
        assert!(run.iter().all(|p| (p[1] - 0.1).abs() < 1e-3));
        assert!(run[0][2] < 0.1 && run[run.len() / 2][2] > 0.7, "thin at the ends, deep in the middle");
    }
}

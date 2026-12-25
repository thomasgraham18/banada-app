//! Where everything stands, in the drawing's units: four arrangements, each
//! scaled as a whole, so the page never scrolls.

use banada_ui::fit::Fit;
use eframe::egui::{pos2, vec2, Rect};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Arr {
    /// Three columns.
    Wide,
    /// Both lists under each other at the right.
    Side,
    /// The ice, and the lists in tabs beside it.
    Mid,
    /// The ice over the tabs.
    Tall,
}

pub(super) struct Layout {
    pub arr: Arr,
    /// Points a unit, with the page's top left as unit (0, 0).
    pub fit: Fit,
    /// The page's width in units.
    pub width: f32,
    pub stage: Rect,
    pub crew: Rect,
    pub village: Rect,
    pub tabs: Option<Rect>,
    /// Where Hunter's wall stands: under the crew, left of the ice. `None`:
    /// there is no room, so it is on the ice.
    pub wall: Option<Rect>,
}

/// The least width and height each arrangement is scaled from, and the most a
/// unit grows to.
const MOST: f32 = 1.8;

fn at(x: f32, y: f32, w: f32, h: f32) -> Rect {
    Rect::from_min_size(pos2(x, y), vec2(w, h))
}

impl Layout {
    pub fn of(page: Rect) -> Layout {
        let (w, h) = (page.width().max(1.0), page.height().max(1.0));
        let wide = (w / 1440.0).min(h / 812.0);
        // Squarer windows: both lists under each other, so the ice gets the height.
        let square = (w / 1380.0).min(h / 1170.0);
        let arr = match () {
            _ if w / h < 0.92 => Arr::Tall,
            _ if w / h < 1.5 && square >= 0.9 => Arr::Side,
            _ if w / h >= 1.5 && wide >= 0.83 => Arr::Wide,
            _ => Arr::Mid,
        };
        let s = match arr {
            Arr::Wide => wide,
            Arr::Side => square,
            Arr::Mid => (w / 1000.0).min(h / 664.0),
            Arr::Tall => (w / 620.0).min(h / 1100.0),
        }
        .min(MOST);
        let (vw, vh) = (w / s, h / s);
        let mut wall = None;
        let (stage, crew, village, tabs) = match arr {
            Arr::Wide => {
                let total = (vw - 56.0).min(1900.0);
                let left = (vw - total) / 2.0;
                let col = (total * 0.29).clamp(424.0, 480.0);
                let tall = (vh - 104.0).min(820.0);
                let top = 84.0 + ((vh - 104.0 - tall) * 0.42).max(0.0);
                let stage = at(left + col + 14.0, 76.0, total - 2.0 * col - 28.0, vh - 84.0);
                // Six kinds at most, whether they all show yet or not.
                let list = 44.0 + 6.0 * ((tall - 44.0 - 160.0) / 6.0).clamp(84.0, 110.0);
                wall = Some(at(left, top + list + 10.0, col, tall - list - 10.0));
                (stage, at(left, top, col, list), at(left + total - col, top, col, tall), None)
            }
            Arr::Side => {
                let col = 450.0;
                let left = vw - col - 28.0;
                let room = vh - 84.0 - 24.0 - 34.0;
                let half = room * 0.5 + 4.0;
                (at(16.0, 74.0, vw - col - 74.0, vh - 86.0), at(left, 84.0, col, half), at(left, 84.0 + half + 34.0, col, room - half), None)
            }
            Arr::Mid => {
                let col = 424.0;
                let left = vw - col - 28.0;
                let list = at(left, 142.0, col, (vh - 158.0).min(700.0));
                (at(16.0, 74.0, vw - col - 66.0, vh - 82.0), list, list, Some(at(left, 84.0, col, 42.0)))
            }
            Arr::Tall => {
                let col = (vw - 48.0).min(640.0);
                let tall = (vh * 0.46).clamp(528.0, 640.0);
                let top = vh - tall;
                let list = at((vw - col) / 2.0, top, col, tall - 14.0);
                (at(12.0, 74.0, vw - 24.0, top - 62.0 - 74.0), list, list, Some(at((vw - col) / 2.0, top - 52.0, col, 42.0)))
            }
        };
        Layout { arr, fit: Fit::new(page.min, s), width: vw, stage, crew, village, tabs, wall }
    }

    /// Both lists show at once.
    pub fn both(&self) -> bool {
        self.tabs.is_none()
    }

    /// A rect in units, in points.
    pub fn points(&self, r: Rect) -> Rect {
        self.fit.rect(r.left(), r.top(), r.width(), r.height())
    }
}

/// How far under the stage's top the arch's crown is, in points: the same fit
/// the ice makes of its room, so that the income can stand over it.
pub(super) fn arch_top(stage: eframe::egui::Vec2, head: f32, unit: f32) -> f32 {
    let (w, h, k) = (stage.x, stage.y, unit);
    let room = h - head;
    let u = (w / 10.1).min(room / 9.7).min(118.0);
    let (sin, cos) = 27.0_f32.to_radians().sin_cos();
    let dist = 40.0;
    let f = u * dist;
    let depth = ((room / u - 6.0) / 0.6).clamp(5.8, 9.4);
    let front_at = depth * 0.5 + 0.3;
    let back_at = front_at - depth;
    let front = f / (dist - front_at * cos - 0.5);
    let half_room = ((w / front - 0.9) / 2.0 - 0.5).clamp(3.4, 6.6);
    let up = |y: f32, z: f32| -(y * cos - z * sin) * f / (dist - (y * sin + z * cos));
    let oy = h - 10.0 * k - up(-0.62, front_at + 0.5);
    let base = oy + up(0.0, back_at - 0.5);
    let half = (half_room + 0.5) * f / (dist - (back_at - 0.5) * cos);
    let out = (half - 6.0 * k).min(u * 4.75).min(base - head - 6.0 * k);
    let leg = (base - head - 8.0 * k - out).min(out * 0.32).max(0.0);
    let mut middle = base - leg;
    let spare = middle - out - head;
    if spare > 30.0 * k {
        middle -= (spare * 0.5).min(h * 0.12);
    }
    middle - out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_drawings_windows_get_their_arrangements() {
        let of = |w: f32, h: f32| Layout::of(at(0.0, 0.0, w, h)).arr;
        assert_eq!([of(1440.0, 850.0), of(1720.0, 1300.0), of(960.0, 660.0), of(760.0, 1200.0), of(3440.0, 1440.0)], [Arr::Wide, Arr::Side, Arr::Mid, Arr::Tall, Arr::Wide]);
    }
}

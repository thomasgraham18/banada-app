//! The eye on the room: points in it (x right, y up, z towards the player)
//! to points of the window, in true perspective. There is no depth buffer:
//! the room is painted far things first, so nothing can flicker or poke
//! through.

use eframe::egui::{pos2, vec2, Pos2, Rect};

pub type P = [f32; 3];

/// Where it looks, and from which way.
const TARGET: P = [0.0, 1.7, 0.0];
const WAY: P = [0.0, 0.6, 1.0];
/// Half of what it takes in, up and down.
const HALF_ANGLE: f32 = 15.0 * std::f32::consts::PI / 180.0;

#[derive(Clone, Copy)]
pub struct Camera {
    eye: P,
    up: P,
    ahead: P,
    focal: f32,
    middle: Pos2,
}

fn sub(a: P, b: P) -> P {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn dot(a: P, b: P) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

impl Camera {
    fn at(far: f32, focal: f32, middle: Pos2) -> Camera {
        let long = dot(WAY, WAY).sqrt();
        let way = WAY.map(|v| v / long);
        Camera {
            eye: [TARGET[0] + way[0] * far, TARGET[1] + way[1] * far, TARGET[2] + way[2] * far],
            // Across the way it looks, leaning back.
            up: [0.0, way[2], -way[1]],
            ahead: way.map(|v| -v),
            focal,
            middle,
        }
    }

    /// As close as it can be with all of `keep` inside `area`, clear of
    /// `under` points at its foot.
    pub fn fit(area: Rect, under: f32, keep: &[P]) -> Camera {
        let focal = area.height() / 2.0 / HALF_ANGLE.tan();
        let room = vec2(area.width() * 0.98, (area.height() * 0.98 - under).max(area.height() * 0.3));
        let bounds = |far: f32| {
            let camera = Camera::at(far, focal, Pos2::ZERO);
            keep.iter().fold(Rect::NOTHING, |mut r, &p| {
                r.extend_with(camera.point(p));
                r
            })
        };
        let (mut near, mut far) = (3.0, 200.0);
        for _ in 0..40 {
            let half = (near + far) / 2.0;
            let size = bounds(half).size();
            if size.x < room.x && size.y < room.y { far = half } else { near = half }
        }
        let found = bounds(far);
        let middle = pos2(area.center().x, area.top() + area.height() * 0.02 + room.y / 2.0);
        Camera::at(far, focal, pos2(area.center().x - found.center().x, middle.y - found.center().y))
    }

    fn depth(&self, p: P) -> f32 {
        dot(sub(p, self.eye), self.ahead).max(0.5)
    }

    pub fn point(&self, p: P) -> Pos2 {
        let seen = sub(p, self.eye);
        let k = self.focal / self.depth(p);
        self.middle + vec2(seen[0] * k, -dot(seen, self.up) * k)
    }

    /// Points of the window to a unit of the room, at `p`.
    pub fn scale(&self, p: P) -> f32 {
        self.focal / self.depth(p)
    }

    /// Which side of an upright face at `x` it sees: -1 its left, 1 its right.
    pub fn x(&self) -> f32 {
        self.eye[0]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_it_keeps_is_inside_the_room_given() {
        let keep = [[-4.0, 0.0, 2.0], [4.0, 0.0, 2.0], [0.0, 4.9, -4.5], [-6.0, 2.0, -1.0]];
        for size in [vec2(810.0, 560.0), vec2(1770.0, 1020.0), vec2(3300.0, 1300.0), vec2(900.0, 1500.0)] {
            let area = Rect::from_min_size(pos2(150.0, 60.0), size);
            let camera = Camera::fit(area, 200.0, &keep);
            for p in keep {
                let at = camera.point(p);
                assert!(area.contains(at) && at.y <= area.bottom() - 200.0 + 2.0, "{p:?} at {at:?} in {area:?}");
            }
        }
    }
}

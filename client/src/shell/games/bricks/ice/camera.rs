//! Where things on the ice are on the screen: a true perspective from a little
//! above, sized to the room there is, and the rays back from the pointer.

use eframe::egui::{pos2, Pos2, Rect};
use rapier3d::prelude::{Rotation, Vector};

/// How far the eye looks down, and how far it stands.
pub(super) const PITCH: f32 = 27.0 * std::f32::consts::PI / 180.0;
pub(super) const DIST: f32 = 40.0;
/// The middle of the cube, front to back.
pub(super) const CZ: f32 = -0.5;

/// Where a point of the ice lands.
#[derive(Clone, Copy)]
pub(super) struct Seen {
    pub at: Pos2,
    /// How far away: bigger is drawn first.
    pub deep: f32,
    /// Points for one unit, there.
    pub q: f32,
}

#[derive(Clone, Copy)]
pub(super) struct Ray {
    pub from: Vector,
    pub dir: Vector,
}

/// The arch round the cube, in points.
#[derive(Clone, Copy, Default, Debug)]
pub(super) struct Door {
    pub at: Pos2,
    pub r: f32,
    pub t: f32,
    pub leg: f32,
}

/// The room on the ice and how it is looked at.
#[derive(Clone, Copy)]
pub(super) struct Camera {
    pub area: Rect,
    /// Points a drawing unit.
    pub k: f32,
    pub head: f32,
    /// Points an ice unit at the eye's distance.
    pub u: f32,
    f: f32,
    origin: Pos2,
    /// Half the room's width, its back and front, and its ceiling.
    pub hw: f32,
    pub d0: f32,
    pub d1: f32,
    pub roof: f32,
    pub door: Door,
}

impl Default for Camera {
    fn default() -> Self {
        Camera { area: Rect::NOTHING, k: 1.0, head: 0.0, u: 60.0, f: 2400.0, origin: Pos2::ZERO, hw: 4.0, d0: -3.0, d1: 3.0, roof: 8.0, door: Door::default() }
    }
}

impl Camera {
    pub fn fit(area: Rect, k: f32, head: f32) -> Camera {
        let (w, h) = (area.width().max(50.0), area.height().max(50.0));
        let cp = PITCH.cos();
        let room = (h - head).max(40.0);
        let u = (w / 10.1).min(room / 9.7).min(118.0);
        // Depth, then width, from what is left.
        let depth = ((room / u - 6.0) / 0.6).clamp(5.8, 9.4);
        let d1 = depth * 0.5 + 0.3;
        let d0 = d1 - depth;
        let f = u * DIST;
        let front = f / (DIST - d1 * cp - 0.5);
        let hw = (((w / front - 0.9) / 2.0) - 0.5).clamp(3.4, 6.6);
        let mut cam = Camera { area, k, head, u, f, origin: pos2(area.left() + w / 2.0, area.top()), hw, d0, d1, roof: 9.0, door: Door::default() };
        let low = cam.see(0.0, -0.62, d1 + 0.5).at.y - cam.origin.y;
        cam.origin.y += h - 10.0 * k - low;

        // The cube is the biggest thing in the arch: the arch goes round it
        // with air to spare.
        let top = area.top() + head;
        let yb = cam.see(0.0, 0.0, d0 - 0.5).at.y;
        let half = cam.see(hw + 0.5, 0.0, d0 - 0.5).at.x - cam.origin.x;
        let outer = (half - 6.0 * k).min(u * 4.75).min(yb - top - 6.0 * k).max(20.0);
        let leg = (yb - top - 8.0 * k - outer).min(outer * 0.32).max(0.0);
        cam.door = Door { at: pos2(cam.origin.x, yb - leg), t: outer * 0.27, r: outer * 0.73, leg };
        let spare = cam.door.at.y - outer - top;
        if spare > 30.0 * k {
            let up = (spare * 0.5).min(h * 0.12);
            cam.origin.y -= up;
            cam.door.at.y -= up;
        }
        while cam.roof > 4.5 && cam.see(0.0, cam.roof, d1).at.y < area.top() + 6.0 * k {
            cam.roof -= 0.1;
        }
        cam
    }

    /// The same eye on something that stands by itself: the point (0, 0, 0)
    /// lands on `at`, a unit there is `u` points.
    pub fn on(at: Pos2, u: f32, k: f32, area: Rect) -> Camera {
        Camera { area, k, u, f: u * DIST, origin: at, ..Camera::default() }
    }

    pub fn see(&self, x: f32, y: f32, z: f32) -> Seen {
        let (sp, cp) = PITCH.sin_cos();
        let deep = DIST - (y * sp + z * cp);
        let q = self.f / deep;
        Seen { at: pos2(self.origin.x + x * q, self.origin.y - (y * cp - z * sp) * q), deep, q }
    }

    /// How high a new cube starts to fall: as high as it can without lying
    /// behind the income.
    pub fn drop(&self) -> f32 {
        let mut high = 9.0;
        while high > 2.0 && self.see(0.0, 3.0 + high, CZ - 2.1).at.y < self.area.top() + self.head {
            high -= 0.1;
        }
        high
    }

    pub fn at(&self, p: Vector) -> Seen {
        self.see(p.x, p.y, p.z)
    }

    pub fn eye() -> Vector {
        Vector::new(0.0, PITCH.sin() * DIST, PITCH.cos() * DIST)
    }

    pub fn ray(&self, on: Pos2) -> Ray {
        let (sp, cp) = PITCH.sin_cos();
        let a = (on.x - self.origin.x) / self.f;
        let b = -(on.y - self.origin.y) / self.f;
        let dir = Vector::new(a, b * cp - sp, -b * sp - cp).normalize();
        Ray { from: Camera::eye(), dir }
    }

    /// The whole picture moved by `by`: a shake.
    pub fn shaken(&self, by: eframe::egui::Vec2) -> Camera {
        let mut cam = *self;
        cam.origin += by;
        cam.door.at += by;
        cam
    }
}

impl Ray {
    /// Where it crosses the level `y`, as (x, z).
    pub fn level(&self, y: f32) -> Option<(f32, f32)> {
        let t = (y - self.from.y) / self.dir.y;
        (t > 0.0).then_some((self.from.x + self.dir.x * t, self.from.z + self.dir.z * t))
    }

    /// How far along it meets a box, and where in the box's own measure.
    pub fn hits(&self, turn: Rotation, middle: Vector, half: Vector) -> Option<(f32, Vector)> {
        let back = turn.inverse();
        let o = back * (self.from - middle);
        let d = back * self.dir;
        let (mut near, mut far) = (-1e9_f32, 1e9_f32);
        for i in 0..3 {
            if d[i].abs() < 1e-9 {
                if o[i].abs() > half[i] {
                    return None;
                }
                continue;
            }
            let (a, b) = ((-half[i] - o[i]) / d[i], (half[i] - o[i]) / d[i]);
            near = near.max(a.min(b));
            far = far.min(a.max(b));
        }
        (near <= far && far > 0.0).then(|| (near, o + d * near))
    }
}

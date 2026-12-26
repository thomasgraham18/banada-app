//! Two spotlights on the rim of the board, and how dark the room is. The room
//! follows the arch behind Mr. Walrus: all the way when it pours, light again
//! as it empties. A 10x turns both lamps a soft gold, a 100x runs northern
//! lights through them.

use eframe::egui::{epaint::Mesh, pos2, vec2, Color32, Pos2, Rect, Shape};

use super::brush::{added, hex, rounded, turned, Brush, CYAN, PINK};
use super::layout::Layout;

const GOLD: u32 = 0xffcf6b;
const SKY: [u32; 4] = [0x5ef2c2, 0x7ff0ff, 0xb49cff, 0xff7fb8];
/// Each lamp's side and own colour.
const LAMPS: [(f32, u32); 2] = [(-1.0, CYAN), (1.0, PINK)];

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Look {
    /// Both keep their own colours.
    Own,
    Gold,
    /// Northern lights.
    Sky,
}

#[derive(Clone, Copy)]
struct Aim {
    x: f32,
    y: f32,
    look: Look,
    until: f64,
}

#[derive(Default)]
pub struct Lights {
    /// How dark the room is, 0 to 1.
    pub wild: f32,
    swing: f32,
    aim: Option<Aim>,
    angle: [f32; 2],
    on: [f32; 2],
    want: f32,
}

/// What the room goes by, each frame.
#[derive(Clone, Copy)]
pub struct Room {
    pub pouring: bool,
    pub banner: bool,
    /// The arch, 0 to 1.
    pub full: f32,
    /// The slots' heat, all together.
    pub hot: f32,
    /// The lamps wait for a chip that may get to a 100x.
    pub teasing: bool,
}

impl Lights {
    /// Look at a slot for a moment: longer for the big one.
    pub fn spot(&mut self, x: f32, y: f32, look: Look, now: f64, long: bool) {
        self.aim = Some(Aim { x, y, look, until: now + if long { 4.5 } else { 2.4 } });
    }

    /// Wait at the slot a chip may still get to. Asked every frame; a win's
    /// own colours are never cut short.
    pub fn wait_at(&mut self, x: f32, y: f32, now: f64) {
        if self.aim.is_none_or(|a| a.look == Look::Own) {
            self.spot(x, y, Look::Own, now, false);
            self.aim = self.aim.map(|a| Aim { until: now + 0.1, ..a });
        }
    }

    /// What it looked at has moved, with the window.
    pub fn look_away(&mut self) {
        self.aim = None;
    }

    /// Fiftieths of the way to black.
    pub fn dark(&self) -> u8 {
        (self.wild * 50.0).round().clamp(0.0, 50.0) as u8
    }

    /// Is the room still changing?
    pub fn changing(&self) -> bool {
        self.aim.is_some() || (self.want - self.wild).abs() > 0.005
    }

    pub fn step(&mut self, lay: &Layout, room: Room, now: f64, dt: f32, moves: bool) {
        self.want = if room.banner || room.pouring { 1.0 } else { (room.full.max(0.0).powf(0.75) * 1.05 + ((room.hot - 1.0).max(0.0) * 0.05).min(0.15)).min(1.0) };
        if room.teasing {
            self.want = self.want.max(0.6);
        }
        if room.pouring {
            match &mut self.aim {
                None => self.spot(lay.cx, lay.y0 + lay.dy * 5.0, Look::Own, now, false),
                Some(aim) if aim.y < lay.slots => aim.until = now + 0.3,
                Some(_) => {}
            }
        }
        self.wild += (self.want - self.wild) * (1.0 - (-dt * if self.want > self.wild { 1.5 } else { 0.6 }).exp());
        self.swing += dt * (0.42 + self.wild * 0.75);
        if self.aim.is_some_and(|a| now > a.until) {
            self.aim = None;
        }
        for (i, (side, _)) in LAMPS.into_iter().enumerate() {
            let (x, y) = (lay.cx + side * lay.lamp(), lay.top + 16.0);
            let away = (lay.slots - y).max(0.0);
            let sway = if moves { 0.16 + 0.2 * (self.swing + side * 0.9).sin() } else { 0.12 };
            let rest = (lay.cx + side * lay.half * sway - x).atan2(away);
            let want = self.aim.map_or(rest, |a| (a.x + if a.y < lay.slots { side * 85.0 } else { 0.0 } - x).atan2(a.y - y));
            self.angle[i] += (want - self.angle[i]) * (1.0 - (-dt * if self.aim.is_some() { 7.0 } else { 2.0 }).exp());
            let on = if self.aim.is_some() { 1.0 } else { 0.55 + 0.45 * self.wild };
            self.on[i] += (on - self.on[i]) * (1.0 - (-dt * 5.0).exp());
        }
    }

    /// A lamp's colours just now, and how much of each.
    fn inks(&self, side: f32, own: u32, now: f64, moves: bool) -> [(u32, f32); 2] {
        match self.aim.map(|a| a.look) {
            Some(Look::Sky) => {
                let p = now * 0.9 + if side > 0.0 { 1.5 } else { 0.0 };
                let i = p.floor() as usize;
                let f = if moves { (p - p.floor()) as f32 } else { 0.0 };
                let q = f * f * (3.0 - 2.0 * f);
                [(SKY[i % 4], 1.0 - q), (SKY[(i + 1) % 4], q)]
            }
            Some(Look::Gold) => [(GOLD, 1.0), (GOLD, 0.0)],
            _ => [(own, 1.0), (own, 0.0)],
        }
    }

    /// How much of a point one can see: all of it in a lit room, in the dark
    /// only what a beam falls on.
    pub fn seen(&self, lay: &Layout, x: f32, y: f32) -> f32 {
        if self.wild < 0.02 {
            return 1.0;
        }
        let light: f32 = LAMPS.into_iter().enumerate().map(|(i, (side, _))| {
            let d = (x - lay.cx - side * lay.lamp()).atan2(y - lay.top - 16.0) - self.angle[i];
            (-(d / 0.17) * (d / 0.17)).exp()
        }).sum();
        (1.0 - 0.84 * self.wild + light * self.wild).min(1.0)
    }

    pub fn beams(&self, brush: &Brush, now: f64, moves: bool) {
        let lay = &brush.lay;
        let clip = brush.rect(lay.cx - lay.half + 15.0, lay.top + 14.0, lay.half * 2.0 - 30.0, lay.bottom - lay.top - 28.0);
        let painter = brush.painter.with_clip_rect(brush.painter.clip_rect().intersect(clip));
        let gold = self.aim.is_some_and(|a| a.look == Look::Gold);
        let wild = self.wild;
        for (i, (side, own)) in LAMPS.into_iter().enumerate() {
            let at = pos2(lay.cx + side * lay.lamp(), lay.top + 16.0);
            let size = (lay.slots - at.y).max(0.0) * 1.5;
            let beam = |ink: u32, wide: f32, long: f32, alpha: f32| painter.add(beam(lay, at, self.angle[i], wide, long, ink, alpha));
            let (broad, thin) = (size * (1.0 + 0.45 * wild), size * 0.5);
            for (ink, a) in self.inks(side, own, now, moves) {
                if a <= 0.0 {
                    continue;
                }
                beam(ink, size, size, self.on[i] * a * if gold { 0.8 } else { 1.0 });
                // Brighter and wider as the room goes black.
                if wild > 0.05 && a > 0.01 {
                    let k = wild * a * if gold { 0.6 } else { 1.0 };
                    if !gold {
                        beam(ink, broad, size * 1.12, k);
                    }
                    beam(ink, size, size * 1.12, k);
                }
            }
            // With a white heart.
            if wild > 0.05 {
                beam(0x00ff_ffff, thin, size * 1.12, wild * if gold { 0.28 } else { 0.45 });
            }
        }
    }

    /// The lamps themselves, on the rim.
    pub fn lamps(&self, brush: &Brush, now: f64, moves: bool) {
        let lay = &brush.lay;
        for (i, (side, own)) in LAMPS.into_iter().enumerate() {
            let inks = self.inks(side, own, now, moves);
            let ink = if inks[1].1 > 0.0 { inks[1].0 } else { inks[0].0 };
            let c = pos2(lay.cx + side * lay.lamp(), lay.top + 7.0);
            let shape = |x: f32, y: f32, w: f32, h: f32, r: f32, angle: f32| {
                let at = rounded(Rect::from_min_size(c + vec2(x, y), vec2(w, h)), [r; 4]);
                at.into_iter().map(|p| turned(p, c, angle)).map(|p| brush.at(p.x, p.y)).collect::<Vec<Pos2>>()
            };
            let cap = hex(0x0a1130);
            brush.poly(shape(-17.0, -13.0, 34.0, 12.0, 5.0, 0.0), cap, 2.0, hex(0xa9b8ee));
            let turn = -self.angle[i];
            brush.poly(shape(-13.0, -6.0, 26.0, 24.0, 6.0, turn), cap, 2.0, hex(ink));
            brush.poly(shape(-9.0, 13.0, 18.0, 5.0, 2.5, turn), Color32::WHITE, 0.0, Color32::TRANSPARENT);
        }
    }
}

/// One beam: a cone from the lamp down, softest at its edges and gone at its
/// end. As the page's picture of one, `wide` by `long`.
fn beam(lay: &Layout, from: Pos2, angle: f32, wide: f32, long: f32, ink: u32, alpha: f32) -> Shape {
    // How far out, and how much is left there.
    const FADE: [(f32, f32); 4] = [(0.0, 1.0), (0.35, 0.66), (0.75, 0.28), (1.0, 0.0)];
    const HALF: i32 = 8;
    let mut mesh = Mesh::default();
    for i in -HALF..=HALF {
        let off = i as f32 / HALF as f32;
        let across = off * 0.17 * 1.5;
        let soft = (0.62 * (-(off * 2.1) * (off * 2.1)).exp() - 0.0075).max(0.0);
        for (out, left) in FADE {
            let p = from + vec2(across.sin() * out * wide, across.cos() * out * long);
            // It turns round the lamp.
            let p = turned(p, from, -angle);
            mesh.colored_vertex(lay.at(p.x, p.y), added(ink, soft * left * alpha));
        }
    }
    let rings = FADE.len() as u32;
    for i in 0..2 * HALF as u32 {
        for r in 0..rings - 1 {
            let (a, b) = (i * rings + r, (i + 1) * rings + r);
            mesh.add_triangle(a, a + 1, b);
            mesh.add_triangle(b, a + 1, b + 1);
        }
    }
    Shape::mesh(mesh)
}

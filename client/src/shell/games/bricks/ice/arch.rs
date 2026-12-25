//! The igloo arch: one block of light for every landmark, its picture on it,
//! and the arc that counts a flurry down inside it.

use banada_ui::{accent, brick_art, brick_art::Place, pal};
use eframe::egui::{epaint::Vertex, vec2, Color32, Mesh, Painter, Pos2, Rect, Shape, Stroke};

use super::{camera::Camera, ink, world::STEP, Ice};
use crate::games::bricks::Landmark;

/// How one block moves.
#[derive(Clone, Copy, Default)]
pub(super) struct Lit {
    /// 0: dark; up to 1 it flickers on.
    pub on: f32,
    pub glow: f32,
    pub hop: f32,
    /// Its picture still falling in, 1 to 0.
    pub drop: f32,
}

/// Where block `i` of `n` is: angles from the left (π) to the right (0).
fn span(n: usize) -> f32 {
    std::f32::consts::PI / n.max(1) as f32
}

fn around(cam: &Camera, a: f32, r: f32) -> Pos2 {
    cam.door.at + vec2(a.cos() * r, -a.sin() * r)
}

fn middle(cam: &Camera, i: usize, n: usize) -> Pos2 {
    around(cam, std::f32::consts::PI - (i as f32 + 0.5) * span(n), cam.door.r + cam.door.t / 2.0)
}

/// The outer and the inner edge of a block, point for point. The end ones
/// have legs down to the ice.
fn edges(cam: &Camera, i: usize, n: usize) -> (Vec<Pos2>, Vec<Pos2>) {
    let d = cam.door;
    let gap = 3.5 * cam.k;
    let a0 = std::f32::consts::PI - i as f32 * span(n);
    let a1 = a0 - span(n);
    let edge = |r: f32| {
        let e = gap / r / 1.6;
        let from = if i == 0 { a0 } else { a0 - e };
        let to = if i + 1 == n { a1 } else { a1 + e };
        let mut points: Vec<Pos2> = (0..=10).map(|j| around(cam, from + (to - from) * j as f32 / 10.0, r)).collect();
        if i == 0 {
            points.insert(0, d.at + vec2(-r, d.leg));
        }
        if i + 1 == n {
            points.push(d.at + vec2(r, d.leg));
        }
        points
    };
    (edge(d.r + d.t - gap / 2.0), edge(d.r + gap / 2.0))
}

fn outline(outer: &[Pos2], inner: &[Pos2]) -> Vec<Pos2> {
    outer.iter().chain(inner.iter().rev()).copied().collect()
}

fn fill(painter: &Painter, outer: &[Pos2], inner: &[Pos2], color: Color32) {
    let mut mesh = Mesh::default();
    for (&a, &b) in outer.iter().zip(inner) {
        mesh.vertices.extend([Vertex::untextured(a, color), Vertex::untextured(b, color)]);
    }
    for i in 0..outer.len().min(inner.len()).saturating_sub(1) as u32 {
        let v = i * 2;
        mesh.indices.extend([v, v + 1, v + 2, v + 1, v + 3, v + 2]);
    }
    painter.add(Shape::mesh(mesh));
}

/// The landmark's picture, `size` points across at most, about `at`.
fn picture(painter: &Painter, at: Pos2, size: f32, landmark: Landmark, night: u32, alpha: f32) {
    let foot = at + vec2(0.0, size * 0.48);
    let place = match landmark {
        Landmark::Igloo | Landmark::Guests => return brick_art::paint_hut(painter, foot, size, None, alpha),
        Landmark::Lanterns => {
            let lamp = [pal::amber(), accent(), pal::mint(), pal::violet()][night.saturating_sub(1) as usize % 4];
            return brick_art::paint_lantern(painter, foot, size * 0.92, lamp, alpha);
        }
        Landmark::Hut => Place::FishingHut,
        Landmark::Depot => Place::Depot,
        Landmark::Cocoa => Place::Cocoa,
        Landmark::Rink => Place::Rink,
        Landmark::Lighthouse => Place::Lighthouse,
        Landmark::HotSpring => Place::HotSpring,
        Landmark::Tower => Place::Tower,
    };
    brick_art::paint_place(painter, foot, size.min(size / place.shape()), place, alpha);
}

impl Ice {
    /// Whether block `i` shines: built, and not yet lost to spring.
    fn shines(&self, i: usize) -> bool {
        let b = &self.blocks[i];
        let thawed = self.thawed.is_some_and(|share| b.landmark != Landmark::Guests && (i as f32) < self.blocks.len() as f32 * share);
        b.built && self.lit[i].on > 0.0 && !thawed
    }

    pub(super) fn set_blocks(&mut self, list: &[super::Block]) {
        self.lit.resize(list.len(), Lit::default());
        for (lit, b) in self.lit.iter_mut().zip(list) {
            if b.built && lit.on == 0.0 {
                lit.on = 1.0;
            }
            if !b.built && lit.on >= 1.0 {
                lit.on = 0.0;
            }
        }
        if self.blocks != list {
            self.blocks = list.to_vec();
        }
    }

    pub(super) fn light_block(&mut self, i: usize) {
        if i >= self.lit.len() {
            return;
        }
        self.lit[i].on = if self.moves { 0.01 } else { 1.0 };
        self.lit[i].drop = if self.moves { 1.0 } else { 0.0 };
        if self.moves {
            self.fx.shake = 0.35;
        }
        self.landing = Some((i, self.clock + if self.moves { 0.23 } else { 0.0 }));
    }

    /// The picture has landed on the block just built.
    fn has_landed(&mut self, i: usize) {
        self.jolt(4.0);
        self.cheer_all();
        let at = middle(&self.cam, i, self.blocks.len());
        self.spray(at, pal::mint(), 16);
    }

    pub(super) fn press_block(&mut self, i: usize) {
        let color = if self.blocks[i].built { pal::mint() } else if self.blocks[i].next { pal::amber() } else { pal::violet() };
        self.lit[i].hop = 1.0;
        self.lit[i].glow = 1.0;
        let at = middle(&self.cam, i, self.blocks.len());
        self.spray(at, color, 8);
        self.did.push(super::Did::Block(i));
    }

    pub(super) fn pass_arch(&mut self) {
        for lit in &mut self.lit {
            lit.glow = (lit.glow - STEP * 2.6).max(0.0);
            lit.hop = (lit.hop - STEP * 3.0).max(0.0);
            lit.drop = (lit.drop - STEP * 4.3).max(0.0);
            if lit.on > 0.0 && lit.on < 1.0 {
                lit.on = (lit.on + STEP * 1.4).min(1.0);
            }
        }
        if let Some((i, at)) = self.landing {
            if self.clock >= at {
                self.landing = None;
                self.has_landed(i);
            }
        }
    }

    pub(super) fn arch_moving(&self) -> bool {
        self.landing.is_some() || self.lit.iter().any(|l| l.glow > 0.0 || l.hop > 0.0 || l.drop > 0.0 || (l.on > 0.0 && l.on < 1.0))
    }

    pub(super) fn block_at(&self, at: Pos2) -> Option<usize> {
        let d = self.cam.door;
        let n = self.blocks.len();
        let (dx, dy) = (at.x - d.at.x, d.at.y - at.y);
        let r = dx.hypot(dy);
        let on = if dy < 0.0 { dy > -d.leg && dx.abs() > d.r && dx.abs() < d.r + d.t } else { r > d.r && r < d.r + d.t };
        if n == 0 || !on {
            return None;
        }
        let a = if dy < 0.0 { if dx < 0.0 { std::f32::consts::PI } else { 0.0 } } else { dy.atan2(dx) };
        Some((((std::f32::consts::PI - a) / span(n)).floor().max(0.0) as usize).min(n - 1))
    }

    pub(super) fn block_rect(&self, i: usize) -> Rect {
        let (outer, inner) = edges(&self.cam, i, self.blocks.len());
        Rect::from_points(&outline(&outer, &inner))
    }

    pub(super) fn paint_arch(&self, painter: &Painter, cam: &Camera) {
        let k = cam.k;
        let n = self.blocks.len();
        let hovered = self.mouse.filter(|_| self.held.is_none() && self.over_brick.is_none()).and_then(|m| self.block_at(m));
        for (i, (block, lit)) in self.blocks.iter().zip(&self.lit).enumerate() {
            let on = self.shines(i);
            let flicker = if lit.on > 0.0 && lit.on < 1.0 && (lit.on * 60.0).sin() <= -0.2 { 0.25 } else { 1.0 };
            let (outer, inner) = edges(cam, i, n);
            fill(painter, &outer, &inner, ink::rgb(if on { 0x000d_2b3a } else { 0x000b_1330 }));
            let path = outline(&outer, &inner);
            if on {
                ink::neon(painter, path.clone(), true, pal::mint(), &[(9.0 * k, 0.16 * flicker), (2.4 * k, flicker)]);
            } else if block.next {
                let mut round = path.clone();
                round.push(path[0]);
                painter.extend(Shape::dashed_line(&round, Stroke::new(1.9 * k, pal::amber()), 8.0 * k, 7.0 * k));
            } else {
                let color = ink::rgb(if hovered == Some(i) { 0x0074_82b4 } else { 0x003f_4a78 });
                painter.add(Shape::closed_line(path, Stroke::new(1.3 * k, color)));
            }
            if lit.glow > 0.0 {
                let color = if on { pal::mint() } else if block.next { pal::amber() } else { ink::rgb(0x0074_82b4) };
                fill(painter, &outer, &inner, ink::faded(color, lit.glow * 0.5));
            }
            if hovered == Some(i) {
                fill(painter, &outer, &inner, ink::faded(ink::rgb(0x00df_e8ff), 0.1));
            }
            let size = (cam.door.t * 0.8).min(cam.door.r * span(n) * 0.92);
            let hop = (lit.hop.min(1.0) * std::f32::consts::PI).sin() * 16.0 * k;
            let fall = -lit.drop * lit.drop * 160.0 * k;
            let alpha = if on { 1.0 } else if block.next { 0.62 } else { 0.26 };
            picture(painter, middle(cam, i, n) + vec2(0.0, fall - hop), size, block.landmark, self.night, alpha);
        }
    }

    /// The arc that counts a flurry down, inside the arch.
    pub(super) fn paint_flurry(&self, painter: &Painter, cam: &Camera) {
        let Some(left) = self.flurry.filter(|l| *l > 0.0) else { return };
        let r = cam.door.r - 9.0 * cam.k;
        let half = left.min(1.0) * std::f32::consts::FRAC_PI_2;
        let top = std::f32::consts::FRAC_PI_2;
        let points = (0..=48).map(|i| around(cam, top - half + 2.0 * half * i as f32 / 48.0, r)).collect();
        ink::neon(painter, points, false, ink::pink(), &[(12.0 * cam.k, 0.2), (4.0 * cam.k, 1.0)]);
    }

}

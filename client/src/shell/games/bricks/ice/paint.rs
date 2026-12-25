//! A frame of the ice, back to front: the arch, light and shadows, the cube
//! with the bricks and buddies round it in depth order, then what flies.

use banada_ui::{look, pal};
use eframe::egui::{self, pos2, vec2, Align2, Color32, FontId, Painter, Pos2, Shape, Stroke};
use rapier3d::prelude::Vector;

use super::{
    backdrop,
    boxes::{self, Block},
    camera::{Camera, CZ, DIST, PITCH},
    cube::{upright_yaw, Shown},
    ink,
    world::{B, BH},
    Ice,
};

enum Item {
    Cell(usize),
    Toy(usize),
    Bud(usize),
    Hunter,
}

/// Words in the drawing's mono, ringed in the night so they read on anything.
fn outlined(painter: &Painter, at: Pos2, words: &str, size: f32, color: Color32, alpha: f32) {
    let font = FontId::monospace(size.round().max(10.0));
    let outline = ink::faded(look().ground, alpha);
    for off in [vec2(-2.0, 0.0), vec2(2.0, 0.0), vec2(0.0, -2.0), vec2(0.0, 2.0), vec2(-1.5, -1.5), vec2(1.5, -1.5), vec2(-1.5, 1.5), vec2(1.5, 1.5)] {
        painter.text(at + off, Align2::CENTER_CENTER, words, font.clone(), outline);
    }
    painter.text(at, Align2::CENTER_CENTER, words, font, ink::faded(color, alpha));
}

/// A shadow on the ice, `r` units wide, at (x, z).
fn shadow(painter: &Painter, cam: &Camera, x: f32, z: f32, r: f32, color: Color32) {
    let seen = cam.see(x, 0.0, z);
    ink::spot(painter, seen.at, vec2(r, r * PITCH.sin() * 1.05) * seen.q, color);
}

impl Ice {
    pub(super) fn paint(&mut self, ui: &egui::Ui) {
        let painter = ui.painter().with_clip_rect(self.cam.area.intersect(ui.clip_rect()));
        let shake = self.fx.shake;
        let by = if shake > 0.0 {
            vec2(self.dice.between(-1.0, 1.0) * 11.0, self.dice.between(-1.0, 1.0) * 9.0) * shake * self.cam.k
        } else {
            vec2(0.0, 0.0)
        };
        let cam = self.cam.shaken(by);
        if self.backdrop.is_empty() {
            self.backdrop = backdrop::build(&self.cam);
        }
        painter.extend(self.backdrop.iter().cloned().map(|mut shape| {
            if by != egui::Vec2::ZERO {
                shape.translate(by);
            }
            shape
        }));
        self.paint_arch(&painter, &cam);
        self.paint_flurry(&painter, &cam);
        self.paint_floor(&painter, &cam);
        self.paint_room(&painter, &cam);
        self.paint_mark(&painter, &cam);
        self.paint_things(ui, &painter, &cam);
        self.paint_flying(&painter, &cam);
    }

    /// Light and shadows on the ice, and the rings of a tap.
    fn paint_floor(&self, painter: &Painter, cam: &Camera) {
        let night = ink::rgb(0x0003_0614);
        let near = 1.0 / (1.0 + self.cube.fall * 0.35);
        shadow(painter, cam, 0.0, CZ, 2.9, ink::faded(ink::pink(), 0.13 * near));
        shadow(painter, cam, 0.0, CZ + 0.1, 2.2, ink::faded(night, 0.42 * near));
        for toy in self.toys.iter().filter(|t| t.size >= 1.0) {
            let p = self.body(toy).translation();
            let a = 1.0 / (1.0 + (p.y - BH).max(0.0) * 0.28);
            shadow(painter, cam, p.x, p.z, 0.76, ink::faded(toy.color, 0.13 * a));
            shadow(painter, cam, p.x, p.z, 0.53, ink::faded(night, 0.42 * a));
        }
        for u in &self.buds {
            shadow(painter, cam, u.x, u.z, 0.6, ink::faded(night, 0.45));
        }
        if let Some(p) = self.hunter_on_ice() {
            shadow(painter, cam, p.x, p.z, 1.25, ink::faded(night, 0.42));
        }
        for r in &self.fx.ripples {
            let a = r.t / 0.5;
            let seen = cam.see(r.x, 0.0, r.z);
            let wide = (0.2 + a * 1.2) * seen.q;
            let ring = ink::oval(seen.at, vec2(wide, wide * PITCH.sin()));
            let color = ink::faded(banada_ui::accent(), (1.0 - a) * 0.6);
            painter.add(Shape::closed_line(ring, Stroke::new(2.0 * cam.k, color)));
        }
    }

    /// The walls you play in, shown while you play. Their corners fade away
    /// upwards: the income is written up there.
    fn paint_room(&self, painter: &Painter, cam: &Camera) {
        let a = self.show_box;
        if a <= 0.02 {
            return;
        }
        let corners = [(-cam.hw, cam.d0), (cam.hw, cam.d0), (cam.hw, cam.d1), (-cam.hw, cam.d1)];
        let low: Vec<Pos2> = corners.iter().map(|&(x, z)| cam.see(x, 0.0, z).at).collect();
        let high: Vec<Pos2> = corners.iter().map(|&(x, z)| cam.see(x, cam.roof, z).at).collect();
        for (width, alpha) in [(7.0, 0.06), (1.4, 0.34)] {
            let stroke = |much: f32| Stroke::new(width * cam.k, ink::faded(banada_ui::accent(), alpha * a * much));
            painter.add(Shape::closed_line(low.clone(), stroke(1.0)));
            const STEPS: usize = 16;
            /// How much of the way up they are gone.
            const GONE: f32 = 0.3;
            for (&l, &h) in low.iter().zip(&high) {
                let at = |i: usize| l.lerp(h, GONE * i as f32 / STEPS as f32);
                for i in 0..STEPS {
                    painter.line_segment([at(i), at(i + 1)], stroke(1.0 - (i as f32 + 0.5) / STEPS as f32));
                }
            }
        }
    }

    /// Where the held brick will land.
    fn paint_mark(&self, painter: &Painter, cam: &Camera) {
        let Some(toy) = self.held.and_then(|id| self.toy(id)) else { return };
        let turn = upright_yaw();
        let mut square: Vec<Pos2> = [(-BH, -BH), (BH, -BH), (BH, BH), (-BH, BH)]
            .iter()
            .map(|&(a, b)| cam.at(self.hand + turn * Vector::new(a, 0.0, b) + Vector::new(0.0, 0.01, 0.0)).at)
            .collect();
        square.push(square[0]);
        let stroke = Stroke::new(2.0 * cam.k, ink::faded(toy.color, 0.8));
        painter.extend(Shape::dashed_line(&square, stroke, 5.0 * cam.k, 5.0 * cam.k));
    }

    fn paint_things(&mut self, ui: &egui::Ui, painter: &Painter, cam: &Camera) {
        let turn = self.cube.pose();
        let size = std::array::from_fn(|i| match &self.cube.cells[i] {
            c if !c.on => 0.0,
            c if c.grow >= 1.0 => 1.0,
            c => 0.3 + 0.7 * c.grow,
        });
        let shown = Shown { cam: *cam, turn, lift: self.cube.fall + self.cube.y, size };
        self.shown = shown;
        let middle = |at: [i32; 3]| shown.middle(at);
        let eye = Camera::eye();
        let back = upright_yaw().inverse();
        // A thing in front of a face of the cube you can see is drawn after the
        // whole cube, anything else before it.
        let layer = |p: Vector| {
            let l = back * (p - Vector::new(0.0, 1.5 + self.cube.fall, CZ));
            if l.y > 1.5 || l.x < -1.5 || l.z > 1.5 { 2 } else { 0 }
        };
        let deep = |p: Vector| DIST - (p.y * eye.y + p.z * eye.z) / DIST;
        let mut list: Vec<(u8, f32, Item)> = Vec::new();
        for (i, c) in self.cube.cells.iter().enumerate().filter(|(_, c)| c.on) {
            list.push((1, deep(middle(c.at)), Item::Cell(i)));
        }
        for (i, toy) in self.toys.iter().enumerate() {
            let p = self.body(toy).translation();
            list.push((layer(p), deep(p), Item::Toy(i)));
        }
        for (i, u) in self.buds.iter().enumerate() {
            let p = Vector::new(u.x, 0.9 + u.y, u.z);
            list.push((layer(p), deep(p), Item::Bud(i)));
        }
        if let Some(p) = self.hunter_on_ice() {
            list.push((layer(p), deep(p), Item::Hunter));
        }
        list.sort_by(|a, b| a.0.cmp(&b.0).then(b.1.total_cmp(&a.1)));
        let u = cam.u / 62.0;
        for (_, _, item) in list {
            match item {
                Item::Cell(i) => {
                    let c = &self.cube.cells[i];
                    let whole = c.grow >= 1.0;
                    let block = Block {
                        turn,
                        at: middle(c.at),
                        size: Vector::splat(shown.size[i]),
                        color: c.color,
                        flash: (self.cube.flash * 0.7).max(if whole { 0.0 } else { 0.7 * (1.0 - c.grow) }),
                        cell: whole.then_some((&self.cube, c.at)),
                    };
                    boxes::paint(painter, cam, &block, u);
                }
                Item::Toy(i) => self.paint_toy(painter, cam, i, u),
                Item::Bud(i) => self.paint_bud(ui, painter, cam, i),
                Item::Hunter => self.paint_hunter(ui, painter, cam),
            }
        }
    }

    fn paint_toy(&mut self, painter: &Painter, cam: &Camera, i: usize, u: f32) {
        let toy = &self.toys[i];
        let b = self.body(toy);
        let (mut at, turn) = (b.translation(), *b.rotation());
        let charge = self.press.as_ref().filter(|p| p.id == toy.id).map_or(0.0, |p| ((self.clock - p.since) / 0.9).min(1.0) as f32);
        let (color, born, free, flash, size) = (toy.color, toy.born, toy.free, toy.flash, toy.size);
        let over = self.over_brick == Some(toy.id);
        // Held down, it trembles with what is wound up.
        let j = if self.moves { charge * 0.05 } else { 0.0 };
        if j > 0.0 {
            at.x += self.dice.between(-j, j);
            at.y += self.dice.between(-j, j);
        }
        let full = if free { B } else { (1.0 - (self.clock - born) as f32 * 1.2).max(B) };
        let flash = flash.max(charge * 0.9).max(if over { 0.3 } else { 0.0 });
        boxes::paint(painter, cam, &Block { turn, at, size: Vector::splat(size.clamp(0.0, 1.0) * full), color, flash, cell: None }, u);
    }

    /// Sparks, the streak's count and the numbers floating up.
    fn paint_flying(&self, painter: &Painter, cam: &Camera) {
        let k = cam.k;
        for s in &self.fx.sparks {
            let square = egui::Rect::from_center_size(s.at, egui::Vec2::splat(s.r * 2.0));
            painter.rect_filled(square, 0.0, ink::faded(s.color, 1.0 - s.t / s.life));
        }
        if let Some(toy) = self.combo_brick.and_then(|id| self.toy(id)).filter(|t| t.combo > 2 && t.gone.is_none()) {
            let seen = cam.at(self.body(toy).translation());
            let swell = 1.0 + (0.35 - (self.clock - self.combo_at) as f32).max(0.0) * 1.2;
            let x = (seen.at.x + 0.95 * seen.q).clamp(cam.area.left() + 24.0 * k, (cam.area.right() - 24.0 * k).max(cam.area.left() + 24.0 * k));
            outlined(painter, pos2(x, seen.at.y - 0.7 * seen.q), &toy.combo.to_string(), 30.0 * k * swell, pal::mint(), 1.0);
        }
        for p in &self.fx.pops {
            let t = p.t / p.life;
            let e = 1.0 - (1.0 - t).powi(3);
            let alpha = if t > 0.6 { ((1.0 - t) / 0.4).clamp(0.0, 1.0) } else { 1.0 };
            let size = (22.0 * k * p.big * if t < 0.12 { 0.7 + t * 2.5 } else { 1.0 }).round().max(10.0);
            // Mono: each letter is as wide as the next.
            let half = p.words.chars().count() as f32 * size * 0.3 + 8.0 * k;
            let (low, high) = (cam.area.left() + half, cam.area.right() - half);
            let x = (p.at.x + p.drift * e * k).clamp(low, high.max(low));
            let y = (p.at.y - 62.0 * k * e).max(cam.area.top() + 18.0 * k);
            outlined(painter, pos2(x, y), &p.words, size, p.color, alpha);
        }
    }
}

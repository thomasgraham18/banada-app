//! The card box, a dealing shoe of black glass with a neon edge, and the
//! reshuffle: a penguin in a bow tie brings a full box, takes the old one away,
//! and Deal waits for it.
//!
//! The box is built in 3D and seen from one camera, as the drawing has it. Its
//! own measures are `u` from its back to its mouth, `v` up and `w` across; the
//! scene's are the drawing's, about the middle of the box's foot.

use std::{f32::consts::PI, sync::Arc};

use banada_core::{
    blackjack::{Table, CUT_LEFT},
    buddy::{Buddy, Glow, Species},
};
use banada_ui::{self as kit, buddy::Dressed, buddy3d, Item};
use eframe::egui::{self, epaint::Vertex, pos2, vec2, Color32, Mesh, Painter, Pos2, Rect, Shape, Stroke, Vec2};

use super::{
    draw::{rgb, rgba},
    places::Places,
};

/// How long a reshuffle takes, in seconds. The table makes you wait for it.
pub(in crate::shell::games) const LONG: f64 = 5.0;

/// What the box shows: how full it is, and how far into a swap.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(in crate::shell::games) struct Look {
    pub fill: f32,
    /// Seconds into the swap, and how full the box it takes away is.
    pub swap: Option<(f64, f32)>,
}

impl Default for Look {
    fn default() -> Self {
        Look { fill: 1.0, swap: None }
    }
}

/// The reshuffle of one table's shoe, kept while the page is left.
#[derive(Clone, Copy, Default, Debug)]
pub(in crate::shell::games) struct Swap {
    /// Since when it has been going on.
    since: Option<f64>,
    /// The shoe already swapped, by how many of its cards were gone.
    done: Option<usize>,
}

impl Swap {
    /// What the box shows at `now`. `cleared`: the table is clear for a bet,
    /// which is when a shoe that is due gets swapped.
    pub fn look(&mut self, table: &Table, cleared: bool, now: f64) -> Look {
        if !table.due() {
            *self = Swap::default();
            return Look { fill: table.left(), swap: None };
        }
        if self.done == Some(table.dealt()) {
            return Look::default();
        }
        if !cleared {
            return Look { fill: table.left(), swap: None };
        }
        let t = now - *self.since.get_or_insert(now);
        if t >= LONG {
            *self = Swap { since: None, done: Some(table.dealt()) };
            return Look::default();
        }
        Look { fill: table.left(), swap: Some((t, table.left().min(0.2))) }
    }
}

/// Drawing units to one of the drawing's box units. Poker's drawing has the
/// smaller box: its side seats' cards come close to it.
fn unit(places: &Places) -> f32 {
    if places.poker.is_some() {
        places.pick(0.62, 0.375)
    } else {
        places.pick(0.78, 0.47)
    }
}

/// The standing box's corners as the camera sees them, with the card waiting
/// on its lip, in units.
pub(super) fn corners(places: &Places) -> impl Iterator<Item = Pos2> {
    let (foot, unit) = (places.shoe, unit(places));
    let body = [-W, W].into_iter().flat_map(|w| [[BACK, 0.0, w], [LIP, 0.0, w], [LIP, SILL, w], [KNEE, HF, w], [BACK, HB, w]]);
    let lip = [[LIP + 24.0, 1.0, -26.0], [LIP + 24.0, 1.0, 26.0]];
    // As `Pen::shoe` places it.
    body.chain(lip).map(move |p| foot + (project(p) * 0.95 + vec2(0.0, -10.0)) * unit)
}

/// What the standing box covers, in units, with its glow.
pub(super) fn bounds(places: &Places) -> Rect {
    let mut seen = Rect::NOTHING;
    corners(places).for_each(|p| seen.extend_with(p));
    seen.expand(8.0 * 0.95 * unit(places))
}

/// How high the box reaches, in units from the room's top.
pub(super) fn top(places: &Places) -> f32 {
    bounds(places).top()
}

/// Where a card leaves the box, in units.
pub(super) fn mouth(places: &Places) -> Pos2 {
    places.shoe + vec2(-81.0, 19.0) * unit(places)
}

// ------------------------------------------------------------------ Box ---

const YAW: f32 = 33.0 * PI / 180.0;
const PITCH: f32 = 36.0 * PI / 180.0;
const FAR: f32 = 1100.0;
/// Half its width, and how thick its walls are.
const W: f32 = 46.0;
const T: f32 = 7.0;
/// Its ends, its heights, and where the back slopes down to the mouth.
const BACK: f32 = -92.0;
const LIP: f32 = 92.0;
const HB: f32 = 84.0;
const HF: f32 = 66.0;
const KNEE: f32 = 40.0;
const SILL: f32 = 14.0;

/// A point of the box as the camera sees it, about the middle of its foot.
fn project([u, v, w]: [f32; 3]) -> Vec2 {
    let ((sy, cy), (sp, cp)) = (YAW.sin_cos(), PITCH.sin_cos());
    let (x, y, z) = (-cy * u + sy * w, v, sy * u + cy * w);
    let k = FAR / (FAR - (z * cp + y * sp));
    vec2(x * k, (z * sp - y * cp) * k)
}

/// How one box stands in the scene.
#[derive(Clone, Copy)]
struct Stands {
    at: Vec2,
    scale: f32,
    tilt: f32,
    fill: f32,
    shadow: bool,
    /// The next cards are dropping in.
    pouring: bool,
    /// How far it is squashed by landing, 0 to 1 and back.
    thud: f32,
}

impl Stands {
    fn still(fill: f32) -> Stands {
        Stands { at: Vec2::ZERO, scale: 1.0, tilt: 0.0, fill, shadow: true, pouring: false, thud: 0.0 }
    }
}

/// The scene's painter: its units are the drawing's, about the box's foot.
struct Pen<'a> {
    painter: &'a Painter,
    places: &'a Places,
    look: &'a banada_ui::decks::Look,
    out: Vec<Shape>,
}

impl Pen<'_> {
    fn at(&self, p: Vec2) -> Pos2 {
        self.places.at(self.places.shoe + p * unit(self.places))
    }

    /// Points to one of the scene's units.
    fn len(&self, units: f32) -> f32 {
        self.places.len(units * unit(self.places))
    }

    fn flush(&mut self) {
        self.painter.extend(std::mem::take(&mut self.out));
    }

    /// A box, as `how` says.
    fn shoe(&mut self, how: Stands) {
        let squash = (how.thud.clamp(0.0, 1.0) * PI).sin() * 0.09;
        let (sin, cos) = how.tilt.sin_cos();
        let place = |p: [f32; 3]| {
            let v = (project(p) * 0.95 + vec2(0.0, -10.0)) * how.scale;
            let v = how.at + vec2(v.x * cos - v.y * sin, v.x * sin + v.y * cos);
            let foot = how.at + vec2(0.0, 24.0);
            foot + (v - foot) * vec2(1.0 + squash, 1.0 - squash)
        };
        let wide = how.scale * 0.95;
        let face = |pen: &mut Pen, p: &[[f32; 3]], fill: Color32, line: (f32, Color32)| {
            let at = p.iter().map(|p| pen.at(place(*p))).collect();
            pen.out.push(Shape::convex_polygon(at, fill, Stroke::new(pen.len(line.0 * wide), line.1)));
        };
        let ring = |pen: &mut Pen, p: &[[f32; 3]], width: f32, color: Color32| {
            let at = p.iter().map(|p| pen.at(place(*p))).collect();
            pen.out.push(Shape::closed_line(at, Stroke::new(pen.len(width * wide), color)));
        };
        let line = |pen: &mut Pen, a: [f32; 3], b: [f32; 3], width: f32, color: Color32| {
            let ends = [pen.at(place(a)), pen.at(place(b))];
            pen.out.push(Shape::line_segment(ends, Stroke::new(pen.len(width * wide), color)));
        };
        // A face shaded from `from` to `to`.
        let graded = |pen: &mut Pen, p: &[[f32; 3]], from: [f32; 3], to: [f32; 3], colors: [Color32; 3]| {
            let at: Vec<Pos2> = p.iter().map(|p| pen.at(place(*p))).collect();
            let (from, to) = (pen.at(place(from)), pen.at(place(to)));
            shade(&mut pen.out, &at, from, to, colors);
        };

        let (edge, rim, top, trim, light) = (rgb(0x05071a), rgb(0x2a3266), rgb(0x353f7c), rgb(0xb79cff), rgb(0x7ff0ff));
        let (card_back, card_line) = (rgb(0x3b2f7a), rgb(0xc4a8ff));
        let side = |w: f32| [[BACK, 0.0, w], [LIP, 0.0, w], [LIP, SILL, w], [KNEE, HF, w], [BACK, HB, w]];
        if how.shadow {
            face(self, &[[BACK - 6.0, 0.0, -W - 2.0], [LIP + 10.0, 0.0, -W - 2.0], [LIP + 14.0, 0.0, W + 16.0], [BACK - 2.0, 0.0, W + 16.0]], rgba(0x0204_1080), (0.0, edge));
        }
        // Its glow, then the far wall, inside face and top.
        for (width, alpha) in [(16.0, 0x17), (8.0, 0x2e)] {
            ring(self, &side(W), width, rgba(0xb79c_ff00 | alpha));
            ring(self, &side(-W), width, rgba(0xb79c_ff00 | alpha));
        }
        face(self, &side(-W), rgb(0x0b0e24), (2.0, edge));
        face(self, &[[BACK, 0.0, -W + T], [KNEE, 0.0, -W + T], [KNEE, HF, -W + T], [BACK, HB, -W + T]], rgb(0x070a1a), (0.0, edge));
        face(self, &[[BACK, HB, -W], [KNEE, HF, -W], [KNEE, HF, -W + T], [BACK, HB, -W + T]], rim, (1.5, edge));
        face(self, &[[BACK + T, 0.0, -W + T], [BACK + T, 0.0, W - T], [BACK + T, HB - 2.0, W - T], [BACK + T, HB - 2.0, -W + T]], rgb(0x12163a), (1.5, edge));
        face(self, &[[BACK, HB, -W], [BACK + T, HB - 2.0, -W], [BACK + T, HB - 2.0, W], [BACK, HB, W]], rim, (1.5, edge));

        // The cards, standing on edge and leaning to the mouth.
        let (floor, cw, front, start) = (6.0, W - T - 3.0, KNEE - 4.0, BACK + T + 4.0);
        let first = front - how.fill.clamp(0.08, 1.0) * (front - start - 16.0);
        let high = |u: f32| HF - 9.0 + (KNEE - u) / (KNEE - BACK) * (HB - HF);
        let card = |pen: &mut Pen, u: f32, lift: f32, fill: Color32, line: (f32, Color32)| {
            let t = high(u) + lift;
            face(pen, &[[u + 7.0, floor + lift, -cw], [u + 7.0, floor + lift, cw], [u - 5.0, t, cw], [u - 5.0, t, -cw]], fill, line);
        };
        let n = ((front - first) / 4.4).round().max(2.0) as usize;
        // The cut card lies where the shoe will be shuffled.
        let marker = ((how.fill - CUT_LEFT).max(0.0) / how.fill.max(0.01) * n as f32).round().min(n as f32 - 1.0) as usize;
        // The weight that pushes them.
        let wu = first - 10.0;
        face(self, &[[wu, floor, -cw], [wu, floor, cw], [wu - 9.0, high(wu) - 8.0, cw], [wu - 9.0, high(wu) - 8.0, -cw]], trim, (1.5, edge));
        face(self, &[[wu - 9.0, high(wu) - 8.0, -cw], [wu - 9.0, high(wu) - 8.0, cw], [wu - 2.0, high(wu) - 10.0, cw], [wu - 2.0, high(wu) - 10.0, -cw]], light, (1.5, edge));
        for i in (0..n).rev() {
            let u = front - i as f32 * (front - first) / n as f32;
            match i {
                _ if i == marker => card(self, u, 0.0, rgb(0xff7d6e), (1.6, rgb(0x8f2f2c))),
                _ => card(self, u, 0.0, rgb(if i % 2 == 1 { 0xd9d6ef } else { 0xf7f5ff }), (1.0, rgb(0x8b88b4))),
            }
        }
        if how.pouring {
            for j in 1..=3 {
                let u = first - 6.0 - j as f32 * 5.0;
                if u > BACK + T + 8.0 {
                    card(self, u, j as f32 * 6.0, rgb(0xf7f5ff), (1.0, rgb(0x8b88b4)));
                }
            }
        }
        // The card at the mouth shows its back.
        card(self, front + 4.0, 0.0, card_back, (2.0, card_line));
        // A bought deck's back over the plain one.
        let laid = |pen: &mut Pen, corners: [[f32; 3]; 3]| {
            let corners = corners.map(|p| pen.at(place(p)));
            pen.out.extend(banada_ui::decks::back_on(pen.painter.ctx(), pen.look, corners));
        };
        laid(self, [[front - 1.0, high(front + 4.0), -cw], [front - 1.0, high(front + 4.0), cw], [front + 11.0, floor, -cw]]);
        // The plain back's own mark.
        if self.look.deck.is_none() {
            ring(self, &[[front + 6.0, floor + 14.0, -12.0], [front + 3.0, floor + 26.0, 0.0], [front + 6.0, floor + 14.0, 12.0], [front + 9.0, floor + 2.0, 0.0]], 1.8, light);
        }

        // The near wall, see-through.
        graded(self, &side(W), [BACK, HB, W], [LIP, 0.0, W], [rgba(0x303a_709e), rgba(0x181e_4475), rgba(0x0c0f_2ab3)]);
        ring(self, &side(W), 2.4, edge);
        for (a, b) in [((-80.0, 56.0), (-60.0, 70.0)), ((-74.0, 34.0), (-44.0, 56.0)), ((20.0, 10.0), (44.0, 30.0))] {
            line(self, [a.0, a.1, W], [b.0, b.1, W], 2.5, rgba(0xffff_ff99));
        }
        face(self, &[[BACK, HB, W], [KNEE, HF, W], [KNEE, HF, W - T], [BACK, HB, W - T]], top, (1.5, edge));
        // The mouth: a sloped plate over an open slot.
        let plate = [[LIP, SILL, -W], [LIP, SILL, W], [KNEE, HF, W], [KNEE, HF, -W]];
        graded(self, &plate, [KNEE, HF, -W], [LIP, SILL, W], [rgba(0x5460_a8d1), rgba(0x262e_60ad), rgba(0x1216_38d1)]);
        ring(self, &plate, 2.4, rgb(0x5a48a8));
        face(self, &[[LIP - 9.0, SILL + 10.0, -13.0], [LIP - 9.0, SILL + 10.0, 13.0], [LIP - 1.0, SILL + 1.0, 9.0], [LIP - 1.0, SILL + 1.0, -9.0]], edge, (1.5, rgb(0x5a48a8)));
        line(self, [KNEE + 8.0, HF - 9.0, -W + 12.0], [KNEE + 8.0, HF - 9.0, W - 12.0], 2.5, rgba(0xffff_ff8c));
        face(self, &[[LIP, 0.0, -W], [LIP, 0.0, W], [LIP, 4.0, W], [LIP, 4.0, -W]], trim, (1.5, rgb(0x5a48a8)));
        face(self, &[[LIP, 4.0, -W + 8.0], [LIP, 4.0, W - 8.0], [LIP, SILL, W - 8.0], [LIP, SILL, -W + 8.0]], edge, (0.0, edge));
        // The card waiting to be drawn, flat on the lip.
        face(self, &[[LIP - 6.0, 7.0, -26.0], [LIP + 24.0, 1.0, -26.0], [LIP + 24.0, 1.0, 26.0], [LIP - 6.0, 7.0, 26.0]], rgb(0xf4f1ff), (1.5, rgb(0x6b66a0)));
        face(self, &[[LIP - 3.0, 7.0, -21.0], [LIP + 20.0, 2.0, -21.0], [LIP + 20.0, 2.0, 21.0], [LIP - 3.0, 7.0, 21.0]], card_back, (1.6, card_line));
        laid(self, [[LIP - 3.0, 7.0, -21.0], [LIP - 3.0, 7.0, 21.0], [LIP + 20.0, 2.0, -21.0]]);
        // The neon edges.
        line(self, [BACK, HB, W], [KNEE, HF, W], 3.5, trim);
        line(self, [KNEE, HF, W], [LIP, SILL, W], 3.5, trim);
        line(self, [BACK, 0.0, W], [LIP, 0.0, W], 4.0, trim);
        line(self, [BACK, 0.0, W], [BACK, HB, W], 4.0, trim);
        line(self, [BACK, HB, -W], [BACK, HB, W], 3.5, trim);
        // A white igloo on the side.
        for (steps, r, width) in [(12, 17.0, 2.0), (8, 7.0, 1.6)] {
            let arc = (0..=steps).map(|i| {
                let a = PI * i as f32 / steps as f32;
                self.at(place([-22.0 + a.cos() * r, 22.0 + a.sin() * r, W]))
            });
            let arc: Vec<Pos2> = arc.collect();
            self.out.push(Shape::closed_line(arc, Stroke::new(self.len(width * wide), Color32::WHITE)));
        }
        self.flush();
    }

    /// Snow puffing up round a box set down at `at`, `k` of the way through.
    fn dust(&mut self, at: Vec2, k: f32) {
        if k <= 0.0 || k >= 1.0 {
            return;
        }
        let color = Color32::from_rgba_unmultiplied(214, 236, 255, (128.0 * (1.0 - k)) as u8);
        for (dx, r) in [(-105.0, 15.0), (-72.0, 10.0), (70.0, 11.0), (104.0, 16.0), (-40.0, 7.0), (38.0, 8.0)] {
            let middle = self.at(at + vec2(dx * (1.0 + k * 0.45), 14.0 - k * 16.0));
            let radius = vec2(self.len(r * (0.6 + k)), self.len(r * (0.4 + k * 0.6)));
            self.out.push(Shape::ellipse_filled(middle, radius, color));
        }
        self.flush();
    }
}

/// A convex face shaded along `from` to `to`, its middle colour half way.
fn shade(out: &mut Vec<Shape>, face: &[Pos2], from: Pos2, to: Pos2, [first, middle, last]: [Color32; 3]) {
    let along = to - from;
    let t = |p: Pos2| (p - from).dot(along) / along.length_sq().max(1e-6);
    for (low, high, a, b) in [(f32::MIN, 0.5, first, middle), (0.5, f32::MAX, middle, last)] {
        let part = clip(&clip(face, |p| t(p) - low.max(-1e3)), |p| high.min(1e3) - t(p));
        if part.len() < 3 {
            continue;
        }
        let start = if low < 0.0 { 0.0 } else { 0.5 };
        let vertices = part.iter().map(|&pos| Vertex { pos, uv: egui::epaint::WHITE_UV, color: a.lerp_to_gamma(b, ((t(pos) - start) * 2.0).clamp(0.0, 1.0)) }).collect();
        let indices = (1..part.len() as u32 - 1).flat_map(|i| [0, i, i + 1]).collect();
        out.push(Shape::Mesh(Arc::new(Mesh { vertices, indices, ..Mesh::default() })));
    }
}

/// What of a convex shape lies where `side` isn't negative.
fn clip(shape: &[Pos2], side: impl Fn(Pos2) -> f32) -> Vec<Pos2> {
    let mut out = Vec::new();
    for (i, &a) in shape.iter().enumerate() {
        let b = shape[(i + 1) % shape.len()];
        let (x, y) = (side(a), side(b));
        if x >= 0.0 {
            out.push(a);
        }
        if (x >= 0.0) != (y >= 0.0) {
            out.push(a.lerp(b, x / (x - y)));
        }
    }
    out
}

// ----------------------------------------------------------------- Swap ---

/// Where the penguin stands to set the new box down and to pick the old one
/// up, its feet below the box's, and where the new box waits.
const SIDE: f32 = 250.0;
const STEP: f32 = 135.0;
const FEET: f32 = 6.0;
const REST: Vec2 = vec2(285.0, 40.0);
/// How small a box is in its flippers.
const HELD: f32 = 0.6;
/// From its feet to the top of its head.
const TALL: f32 = 218.0;
/// How it turns: walking in, standing, walking out.
const IN: f32 = -1.0;
const STANDING: f32 = -0.5;

fn ease(v: f32) -> f32 {
    let v = v.clamp(0.0, 1.0);
    v * v * (3.0 - 2.0 * v)
}

/// A little past, and settle.
fn settle(v: f32) -> f32 {
    let v = v.clamp(0.0, 1.0) - 1.0;
    1.0 + v * v * (2.2 * v + 1.2)
}

fn mix(a: f32, b: f32, k: f32) -> f32 {
    a + (b - a) * k
}

fn part(t: f32, from: f32, to: f32) -> f32 {
    ((t - from) / (to - from)).clamp(0.0, 1.0)
}

/// The box in the penguin's flippers, `side` of it, waddling with it.
fn carried(x: f32, side: f32, fill: f32, t: f32, walking: bool) -> Stands {
    let step = if walking { (t * 9.5).sin() } else { 0.0 };
    Stands { at: vec2(x + side * 66.0, -44.0 - step.abs() * 6.0), scale: HELD, tilt: step * 0.05, shadow: false, ..Stands::still(fill) }
}

/// The one that swaps the box.
fn waiter() -> Dressed {
    let buddy = Buddy { species: Species::Penguin, glow: Glow::Cyan, accent: Glow::Violet, ..Buddy::of("card box") };
    Dressed { wear: Some(Item::BowTie), ..Dressed::plain(buddy) }
}

/// Moments of its moves.
struct Penguin {
    x: f32,
    yaw: f32,
    walk: bool,
    t: f32,
    arms: f32,
    dip: f32,
}

impl Pen<'_> {
    /// The penguin, behind the table: nothing of it shows below the rim.
    fn penguin(&mut self, how: Penguin) {
        self.flush();
        // The table's top edge (`ice::outline`).
        let rim = self.places.at(pos2(0.0, self.places.yb - self.places.rim * 0.35)).y;
        let painter = self.painter.with_clip_rect(self.painter.clip_rect().with_max_y(rim.min(self.painter.clip_rect().bottom())));
        let foot = self.at(vec2(how.x, FEET + how.dip));
        buddy3d::paint_carrier(&painter, &waiter(), foot, self.len(TALL), how.yaw, how.walk, f64::from(how.t), how.arms);
    }

    /// The swap, `t` seconds into it: the penguin brings the new box in, sets
    /// it down, picks the old one up, slides the new one into place, the last
    /// cards drop in, and off it goes. `far`: the screen's right edge.
    fn swap(&mut self, t: f32, far: f32, old: f32) {
        let stands = |x: f32, arms: f32, dip: f32| Penguin { x, yaw: STANDING, walk: false, t, arms, dip };
        let walks = |x: f32, yaw: f32, rate: f32, arms: f32| Penguin { x, yaw, walk: true, t: t * rate, arms, dip: 0.0 };
        let full = 0.72;
        let waiting = Stands { at: REST, scale: 0.86, ..Stands::still(full) };
        if t < 1.5 {
            let x = mix(far, SIDE, 1.0 - (1.0 - t / 1.5).powf(1.7));
            self.shoe(Stands::still(old));
            self.penguin(walks(x, IN, 1.7, 1.0));
            self.shoe(carried(x, -1.0, full, t, t < 1.35));
        } else if t < 2.0 {
            let k = ease(part(t, 1.5, 1.9));
            let from = carried(SIDE, -1.0, full, 0.0, false);
            self.shoe(Stands::still(old));
            self.penguin(stands(SIDE, 1.0 - k, 0.0));
            let at = from.at + (REST - from.at) * k - vec2(0.0, (k * PI).sin() * 30.0);
            self.shoe(Stands { at, scale: mix(HELD, 0.86, k), shadow: false, ..waiting });
            self.dust(REST, part(t, 1.9, 2.3));
        } else if t < 2.4 {
            let x = mix(SIDE, STEP, ease(part(t, 2.0, 2.4)));
            self.shoe(Stands::still(old));
            self.penguin(walks(x, -1.15, 1.7, 0.0));
            self.shoe(waiting);
            self.dust(REST, part(t, 1.9, 2.3));
        } else if t < 2.95 {
            let k = ease(part(t, 2.55, 2.95));
            let to = carried(STEP, -1.0, old, 0.0, false);
            let dip = (part(t, 2.4, 2.6) * PI).sin() * 9.0;
            self.penguin(stands(STEP, ease(part(t, 2.4, 2.75)), dip));
            let lift = (k * PI).sin();
            self.shoe(Stands { at: to.at * k - vec2(0.0, lift * 34.0), scale: mix(1.0, HELD, k), tilt: -lift * 0.12, shadow: k < 0.2, ..Stands::still(old) });
            self.shoe(waiting);
        } else if t < 3.95 {
            let k = settle(part(t, 2.95, 3.4));
            let pour = part(t, 3.4, 3.9);
            // It steps back to make room.
            let x = mix(STEP, STEP + 75.0, ease(part(t, 2.95, 3.4)));
            self.penguin(stands(x, 1.0, 0.0));
            self.shoe(carried(x, -1.0, old, t, t < 3.4));
            if t < 3.4 {
                self.shoe(Stands { at: REST * (1.0 - k), scale: mix(0.86, 1.0, k.clamp(0.0, 1.0)), ..Stands::still(full) });
            } else {
                self.shoe(Stands { pouring: pour < 0.9, thud: part(t, 3.4, 3.62), ..Stands::still(mix(full, 1.0, ease(pour))) });
            }
            self.dust(Vec2::ZERO, part(t, 3.36, 3.85));
        } else {
            let k = part(t, 3.95, LONG as f32);
            let x = mix(STEP + 75.0, far + 80.0, k * k * (1.5 - 0.5 * k));
            self.shoe(Stands::still(1.0));
            self.penguin(walks(x, -IN, 1.9, 1.0));
            self.shoe(carried(x, 1.0, old, t, true));
        }
    }
}

/// The box on its table, or the swap. `moves`: things may move; if not, the
/// box just stands until the new one is there.
pub(super) fn paint(painter: &Painter, places: &Places, deck: &banada_ui::decks::Look, look: Look, moves: bool) {
    if places.shoeless {
        return;
    }
    let painter = painter.with_clip_rect(places.rect.intersect(painter.clip_rect()));
    let mut pen = Pen { painter: &painter, places, look: deck, out: Vec::new() };
    match look.swap {
        Some((t, old)) if moves => {
            let far = (places.vw - places.shoe.x) / unit(places) + 150.0;
            pen.swap(t as f32, far, old);
        }
        Some((_, old)) => pen.shoe(Stands::still(old)),
        None => pen.shoe(Stands::still(look.fill)),
    }
}

/// Over the Deal button (`area`, in points) while the box is swapped: how far
/// along it is.
pub(in crate::shell::games) fn progress(ui: &egui::Ui, places: &Places, area: Rect, t: f64) {
    let done = (t / LONG).clamp(0.0, 1.0) as f32;
    let round = places.len(16.0);
    let painter = ui.painter();
    let filled = painter.with_clip_rect(area.with_max_x(area.left() + area.width() * done).intersect(painter.clip_rect()));
    filled.rect_filled(area, round, rgba(0x7ff0_ff33));
    painter.rect_stroke(area, round, Stroke::new(places.len(2.0), rgb(0x7ff0ff)), egui::StrokeKind::Inside);
    if kit::smooth::watched(ui.ctx()) {
        kit::smooth::next(ui.ctx());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shoe(gone: usize) -> Table {
        serde_json::from_str(&format!(r#"{{"seed":7,"gone":{gone},"round":null}}"#)).expect("a table")
    }

    #[test]
    fn a_due_shoe_is_swapped_once_the_table_is_clear_and_takes_five_seconds() {
        let mut swap = Swap::default();
        assert_eq!(swap.look(&shoe(104), true, 0.0), Look { fill: 0.75, swap: None });
        // The cut card is out mid-hand: nothing yet.
        assert_eq!(swap.look(&shoe(320), false, 1.0).swap, None);
        assert_eq!(swap.look(&shoe(320), true, 10.0).swap.map(|s| s.0), Some(0.0));
        assert_eq!(swap.look(&shoe(320), true, 14.9).swap.map(|s| s.0.round()), Some(5.0));
        // Then the box is full, until the fresh shoe empties again.
        assert_eq!(swap.look(&shoe(320), true, 15.0), Look::default());
        assert_eq!(swap.look(&shoe(320), true, 90.0), Look::default());
        assert_eq!(swap.look(&shoe(6), false, 91.0).swap, None);
        assert_eq!(swap.look(&shoe(315), true, 92.0).swap.map(|s| s.0), Some(0.0));
    }
}

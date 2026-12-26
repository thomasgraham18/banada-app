//! The chip: each camo's rim and side in the value's own colour, and the black
//! chip's one line mark. Faces are drawn 100 units from the middle to the edge.

use std::f32::consts::{PI, TAU};

use resvg::tiny_skia::{FillRule, LineCap, LineJoin, Path, Pixmap};

use super::{
    back::{diamond, gold, slash},
    canvas::{arc, circle, ellipse, hex, mix, path, rect, rgba, svg, through, Canvas, Ink, Rgba},
    field::{smooth_step, Dice},
    Camo, ROUND, VALUES,
};

const WHITE: Rgba = hex(0xffffff);
const BLACK: Rgba = hex(0);
/// Where the rim begins, of the way from a chip's middle to its edge: inside
/// it the face is the chip set's.
pub const RIM: f32 = 0.66;

fn clamp(x: f32) -> f32 {
    x.clamp(0.0, 1.0)
}

/// The colours a rim is drawn in: a value's, or the black chip's.
#[derive(Clone, Copy)]
struct Paints {
    base: Rgba,
    lite: Rgba,
    ink: Rgba,
    /// The value, and `None` on the black chip.
    value: Option<usize>,
}

fn paints(camo: Camo, value: Option<usize>) -> Paints {
    match value {
        None => Paints { base: hex(0x17171c), lite: camo.light(), ink: camo.light(), value },
        Some(v) => {
            let own = hex(VALUES[v]);
            Paints { base: mix(own, BLACK, 0.22), lite: mix(own, WHITE, 0.55), ink: camo.edge(), value }
        }
    }
}

fn polar(r: f32, a: f32) -> [f32; 2] {
    [a.cos() * r, a.sin() * r]
}

/// A band from `r0` to `r1` out, from angle `a0` to `a1`.
fn wedge(a0: f32, a1: f32, r0: f32, r1: f32) -> Option<Path> {
    let steps = 6;
    let at = |i: i32| a0 + (a1 - a0) * i as f32 / steps as f32;
    let points: Vec<[f32; 2]> = (0..=steps).map(|i| polar(r1, at(i))).chain((0..=steps).rev().map(|i| polar(r0, at(i)))).collect();
    through(&points, true)
}

fn ornament(c: &mut Canvas, camo: Camo, t: f32, v: Paints) {
    let (beat, turn) = (t % 5.0, TAU * t / ROUND);
    match camo {
        Camo::Yeti => {
            let mut r = Dice::new(2);
            for i in 0..12 {
                let a0 = i as f32 * TAU / 12.0 + r.next() * 0.12;
                let ink = if i & 1 == 1 { rgba(0xffffff, 0.2) } else { rgba(0x000a1e, 0.22) };
                c.fill(wedge(a0, (i + 1) as f32 * TAU / 12.0, 64.0, 98.0).as_ref(), ink);
            }
            let mut q = Dice::new(4);
            for i in 0..12 {
                let a = i as f32 * TAU / 12.0 + q.next() * 0.12;
                c.stroke(through(&[polar(66.0, a), polar(80.0, a + 0.05), polar(96.0, a - 0.03)], false).as_ref(), rgba(0xffffff, 0.75), 1.2);
            }
            for i in 0..40 {
                let a = i as f32 * TAU / 40.0;
                let h = 5.0 + q.next() * 9.0;
                c.fill(through(&[polar(97.0, a - 0.06), polar(97.0, a + 0.06), polar(97.0 - h, a)], true).as_ref(), rgba(0xf4fcff, 0.92));
            }
        }
        Camo::Mothman => {
            for k in 0..3 {
                let (r, n) = (70.0 + k as f32 * 10.0, 14 + k * 3);
                for i in 0..n {
                    let a = (i as f32 + if k & 1 == 1 { 0.5 } else { 0.0 }) * TAU / n as f32;
                    let [x, y] = polar(r, a);
                    c.stroke(arc(x, y, 8.0, a - 1.2, a + 1.2).as_ref(), v.lite.alpha(0.7), 1.5);
                }
            }
            // His eyes, blinking.
            let lid = 1.0 - 0.9 * (-((beat - 0.55) / 0.09).powi(2)).exp();
            for a in [0.0, PI] {
                c.save();
                let [x, y] = polar(81.0, a);
                c.translate(x, y);
                c.dot(0.0, 0.0, 12.5, hex(0x07040f));
                c.stroke(circle(0.0, 0.0, 10.6).as_ref(), hex(0xffb36b), 1.6);
                c.scale(1.0, lid);
                c.glow(circle(0.0, 0.0, 5.0).as_ref(), hex(0xff2a44), 4.0, 8.0);
                c.dot(0.0, 0.0, 7.0, hex(0xff2a44));
                c.dot(0.0, 0.0, 4.0, WHITE);
                c.dot(0.0, 0.0, 2.8, hex(0x07040f));
                c.restore();
            }
        }
        Camo::Minotaur => {
            let n = 14;
            let d = TAU / n as f32;
            let key = [[0.0, 72.0], [0.0, 90.0], [0.7, 90.0], [0.7, 78.0], [0.35, 78.0], [0.35, 72.0], [1.0, 72.0]];
            let points: Vec<[f32; 2]> = (0..n).flat_map(|i| key.map(|[a, r]| polar(r, i as f32 * d + a * d))).collect();
            let maze = through(&points, true);
            let maze = maze.as_ref();
            c.stroke_as(maze, rgba(0x0a0401, 0.8), 5.4, LineCap::Butt, LineJoin::Miter, None);
            c.stroke_as(maze, v.lite.alpha(0.55), 1.3, LineCap::Butt, LineJoin::Miter, None);
            c.save();
            c.add();
            let run = Some(([60.0, 340.0], -t / 5.0 * 400.0));
            c.stroke_as(maze, rgba(0xff8a2a, 0.35), 9.0, LineCap::Butt, LineJoin::Miter, run);
            c.stroke_as(maze, hex(0xffe2a8), 3.0, LineCap::Butt, LineJoin::Miter, run);
            c.restore();
        }
        Camo::Griffin => {
            let n = 20;
            let feather = path(|p| {
                p.move_to(63.0, 0.0);
                p.cubic_to(74.0, -15.0, 90.0, -13.0, 98.0, 0.0);
                p.cubic_to(90.0, 13.0, 74.0, 15.0, 63.0, 0.0);
                p.close();
            });
            for i in 0..n {
                let a = i as f32 * TAU / n as f32;
                let gust = (-((a / TAU - beat / 2.0 + 0.5).rem_euclid(1.0) - 0.5).powi(2) / 0.01).exp();
                let w = clamp(gust + 0.3 * (0.5 + 0.5 * (a * 2.0 - turn * 4.0).sin()));
                c.save();
                c.rotate(a);
                let ink = Ink::Linear([64.0, 0.0], [98.0, 0.0], vec![(0.0, mix(v.base, BLACK, 0.6)), (0.6, mix(v.base, v.lite, w)), (1.0, mix(hex(0xffe9a8), WHITE, w))]);
                c.fill(feather.as_ref(), ink);
                c.stroke(feather.as_ref(), rgba(0x140a00, 0.7), 1.2);
                c.stroke(through(&[[67.0, 0.0], [95.0, 0.0]], false).as_ref(), rgba(0xfffae0, 0.6), 0.9);
                c.restore();
            }
        }
        Camo::Cerberus => {
            let mut r = Dice::new(15);
            for i in 0..9 {
                let a0 = i as f32 * TAU / 9.0 + 0.07 + r.next() * 0.05;
                let a1 = (i + 1) as f32 * TAU / 9.0 - 0.05;
                let (out, inner) = (94.0 + r.next() * 3.0, 67.0 + r.next() * 3.0);
                let points: Vec<[f32; 2]> = (0..=6).map(|k| polar(out, a0 + (a1 - a0) * k as f32 / 6.0)).chain((0..=6).map(|k| polar(inner, a1 - 0.03 + (a0 + 0.05 - a1 + 0.03) * k as f32 / 6.0))).collect();
                c.fill(through(&points, true).as_ref(), rgba(0x060303, 0.7));
            }
            // Three heads, waking in turn, all at once on the beat.
            let flare = (-beat * 1.3).exp();
            for s in 0..3 {
                let wake = (TAU * (t / 5.0 - s as f32 / 3.0) + 1.0).sin().max(0.0).powi(3);
                let on = clamp(flare.max(wake));
                c.save();
                c.rotate(-PI / 2.0 + s as f32 * TAU / 3.0);
                c.translate(81.0, 0.0);
                c.rotate(PI / 2.0);
                for d in [-1.0, 1.0] {
                    let eye = through(&[[d * 2.5, 2.0], [d * 12.0, -4.5], [d * 11.0, 2.5], [d * 5.0, 4.5]], true);
                    c.glow(eye.as_ref(), hex(0xff3a10), 1.0, 3.0 + 9.0 * on);
                    c.fill(eye.as_ref(), mix(hex(0x7a1606), hex(0xffe08a), on));
                }
                c.restore();
            }
        }
        Camo::Kraken => {
            // An arm curled round the rim.
            let n = 44;
            let at = |k: usize| {
                let k = k as f32;
                (-1.2 + k * 0.135, 81.0 + (k * 0.4 + turn * 4.0).sin() * 3.0, 14.5 - k * 0.26)
            };
            for k in 0..n {
                let (a, r, size) = at(k);
                let [x, y] = polar(r, a);
                c.dot(x, y + 1.5, size + 1.6, rgba(0x0a0214, 0.7));
                c.dot(x, y, size, mix(v.base, v.lite, 0.25 + 0.3 * k as f32 / n as f32));
            }
            for k in (0..n).step_by(2) {
                let (a, r, size) = at(k);
                let [x, y] = polar(r - 3.0, a);
                let pulse = (0.5 + 0.5 * (k as f32 * 0.4 - turn * 8.0).sin()).powi(4);
                c.dot(x, y, size * 0.34, mix(v.ink, WHITE, pulse).alpha(0.6 + 0.4 * pulse));
                c.dot(x, y, size * 0.13, rgba(0x3c0a3c, 0.7));
            }
        }
        Camo::Megalodon => {
            // Two rows of teeth that bite on the beat.
            let bite = if beat >= 3.0 { -smooth_step(3.9, 4.9, beat) } else { (-beat * 2.2).exp() };
            let long = 11.0 + 7.0 * bite.max(0.0) - 3.0 * (-bite).max(0.0);
            let n = 18;
            let half = TAU / n as f32 * 0.46;
            for i in 0..n {
                let a = i as f32 * TAU / n as f32;
                let b = a + TAU / n as f32 / 2.0;
                for tooth in [through(&[polar(97.0, a - half), polar(97.0, a + half), polar(97.0 - long - 4.0, a)], true), through(&[polar(65.0, b - half), polar(65.0, b + half), polar(65.0 + long, b)], true)] {
                    c.fill(tooth.as_ref(), hex(0xf6fcff));
                    c.stroke(tooth.as_ref(), rgba(0x041a3c, 0.85), 1.1);
                }
            }
        }
        Camo::FrostDragon => {
            let scale = path(|p| {
                p.move_to(-5.0, -9.0);
                p.quad_to(7.0, -8.0, 9.0, 0.0);
                p.quad_to(7.0, 8.0, -5.0, 9.0);
                p.close();
            });
            let lit = path(|p| {
                p.move_to(-2.0, -8.4);
                p.quad_to(7.0, -7.0, 8.6, 0.0);
                p.quad_to(7.0, 7.0, -2.0, 8.4);
            });
            for k in (0..3).rev() {
                let n = 22;
                for i in 0..n {
                    c.save();
                    c.rotate((i as f32 + if k & 1 == 1 { 0.5 } else { 0.0 }) * TAU / n as f32);
                    c.translate(69.0 + k as f32 * 9.0, 0.0);
                    c.fill(scale.as_ref(), Ink::Linear([-6.0, 0.0], [8.0, 0.0], vec![(0.0, rgba(0x020c18, 0.6)), (1.0, rgba(0x020c18, 0.0))]));
                    c.stroke(lit.as_ref(), rgba(0xe6fcff, 0.7), 1.1);
                    c.restore();
                }
            }
            for i in 0..22 {
                let a = i as f32 * TAU / 22.0;
                c.fill(through(&[polar(89.0, a - 0.06), polar(98.0, a), polar(89.0, a + 0.06)], true).as_ref(), rgba(0xecfdff, 0.95));
            }
            let frost = if beat < 3.2 { clamp(beat / 0.8) } else { (1.0 - (beat - 3.2) / 1.2).max(0.0) };
            if frost > 0.0 {
                let crystal = path(|p| {
                    p.move_to(0.0, 0.0);
                    p.line_to(8.0 * frost, 0.0);
                    for s in [-1.0, 1.0] {
                        p.move_to(4.6 * frost, 0.0);
                        p.line_to(6.6 * frost, s * 2.4 * frost);
                    }
                });
                for i in 0..11 {
                    c.save();
                    c.rotate(i as f32 * TAU / 11.0 + 0.2);
                    c.translate(81.0, 0.0);
                    for _ in 0..6 {
                        c.rotate(TAU / 6.0);
                        c.line(crystal.as_ref(), rgba(0xf0fdff, frost * 0.9), 1.5);
                    }
                    c.restore();
                }
            }
        }
        Camo::Fenrir => {
            // A broken chain round the rim, and his claw on the beat.
            let n = 16;
            let flare = (-beat * 2.4).exp();
            for k in 0..n {
                if k == 4 {
                    continue;
                }
                c.save();
                c.rotate(k as f32 * TAU / n as f32);
                c.translate(81.0, 0.0);
                c.rotate(PI / 2.0);
                if k & 1 == 1 {
                    let link = through(&[[-8.0, 0.0], [8.0, 0.0]], false);
                    c.line(link.as_ref(), rgba(0x020808, 0.9), 7.0);
                    c.line(link.as_ref(), v.lite, 3.4);
                } else {
                    let link = ellipse(0.0, 0.0, 12.0, 7.4);
                    c.stroke(link.as_ref(), rgba(0x020808, 0.9), 6.4);
                    c.stroke(link.as_ref(), mix(v.lite, WHITE, 0.25), 3.0);
                }
                c.restore();
            }
            let [x, y] = polar(81.0, 4.0 * TAU / n as f32);
            c.save();
            c.add();
            c.soft(x, y, 16.0, if v.value.is_none() { hex(0x5ef2c2) } else { WHITE }, 0.45 + 0.5 * flare);
            c.restore();
            let cut = flare.max(if beat < 3.0 { 0.5 * (1.0 - beat / 3.0) } else { 0.0 });
            if cut > 0.01 {
                let shape = slash();
                c.save();
                c.alpha(cut * 1.6);
                c.rotate(-0.5);
                for i in -1..=1 {
                    c.save();
                    c.translate(i as f32 * 34.0, -80.0 + (i as f32).abs() * 8.0);
                    c.scale(0.5, 0.42);
                    c.glow(shape.as_ref(), hex(0x5ef2c2), 1.0, 3.0 + 8.0 * flare);
                    c.fill(shape.as_ref(), mix(hex(0x010604), hex(0xf2fff9), flare));
                    c.restore();
                }
                c.restore();
            }
        }
        Camo::Walrus => {
            // Six ivory tusks and six jewels between two gold rings.
            let flare = (-beat * 1.6).exp();
            let golden = |v: Paints| if v.value.is_none() { Ink::Solid(rgba(0xffd978, 0.8)) } else { gold(-90.0, -90.0, 90.0, 90.0) };
            let tusk = path(|p| {
                p.move_to(-11.0, -68.0);
                p.quad_to(-13.0, -84.0, -1.0, -94.0);
                p.quad_to(7.0, -84.0, 9.0, -68.0);
                p.close();
            });
            for i in 0..6 {
                c.save();
                c.rotate(i as f32 * TAU / 6.0);
                let (top, foot) = if v.value.is_none() { (hex(0x5c5030), hex(0x2a2414)) } else { (WHITE, hex(0xd8c49a)) };
                c.fill(tusk.as_ref(), Ink::Linear([0.0, -94.0], [0.0, -68.0], vec![(0.0, top), (1.0, foot)]));
                c.stroke(tusk.as_ref(), rgba(0x3c2404, 0.8), 1.0);
                c.rotate(TAU / 12.0);
                let jewel = v.value.map_or(hex(0xffd978), |v| hex(VALUES[v]));
                let stone = diamond(0.0, -81.0, 9.0);
                c.glow(stone.as_ref(), jewel, 1.0, 5.0);
                c.fill(stone.as_ref(), jewel);
                c.stroke(stone.as_ref(), golden(v), 1.6);
                c.fill(through(&[[0.0, -90.0], [3.4, -81.0], [0.0, -81.0]], true).as_ref(), rgba(0xffffff, 0.7));
                c.restore();
            }
            for r in [68.0, 94.0] {
                c.stroke(circle(0.0, 0.0, r).as_ref(), golden(v), 3.4);
            }
            c.save();
            c.add();
            for r in [68.0, 94.0] {
                let from = turn * 2.0 + if r > 80.0 { 0.0 } else { PI };
                let glint = arc(0.0, 0.0, r, from, from + 0.6);
                c.glow(glint.as_ref(), hex(0xffd978), 3.6, 6.0);
                c.line(glint.as_ref(), rgba(0xfffce8, 0.95), 3.6);
            }
            c.restore();
            if v.value.is_some() {
                for i in 0..6 {
                    let a = i as f32 * TAU / 6.0 + 0.26;
                    let [x, y] = polar(81.0, a);
                    let twinkle = flare.max((turn * 4.0 - i as f32 * 1.3).sin().max(0.0).powi(6));
                    c.spark(x, y, 9.0 + 8.0 * flare, twinkle, hex(0xfffbe6));
                }
            }
        }
    }
}

/// The ring from the chip set's part to the edge: the material in `v`'s colour
/// with the camo's ornament on it.
fn ring(c: &mut Canvas, camo: Camo, t: f32, material: &Pixmap, v: Paints) {
    let ground = v.value.map_or(hex(0x050507), |v| mix(hex(VALUES[v]), BLACK, 0.72));
    let outer = path(|p| {
        p.push_circle(0.0, 0.0, 100.0);
        p.push_circle(0.0, 0.0, RIM * 100.0);
    });
    c.fill_rule(outer.as_ref(), ground, FillRule::EvenOdd);
    c.save();
    let within = path(|p| {
        p.push_circle(0.0, 0.0, 96.0);
        p.push_circle(0.0, 0.0, RIM * 100.0);
    });
    c.clip(within.as_ref(), FillRule::EvenOdd);
    c.image(material.as_ref(), -100.0, -100.0, 200.0, 200.0);
    if v.value.is_none() {
        c.alpha(0.5);
    }
    ornament(c, camo, t, v);
    c.alpha(1.0);
    let light = vec![(0.0, rgba(0xffffff, 0.2)), (0.5, rgba(0xffffff, 0.0)), (1.0, rgba(0x000000, 0.35))];
    c.fill(rect(-100.0, -100.0, 200.0, 200.0).as_ref(), Ink::Linear([-80.0, -80.0], [80.0, 80.0], light));
    if v.value.is_none() {
        c.rect(-100.0, -100.0, 200.0, 200.0, rgba(0x030305, 0.3));
    }
    c.restore();
    c.stroke(circle(0.0, 0.0, RIM * 100.0 + 0.8).as_ref(), rgba(0x020615, 0.8), 1.6);
}

/// The face of a chip of value `v` (0 to 4): only the rim, the middle left
/// clear for the chip set. The canvas is centred on the chip.
pub(super) fn face(c: &mut Canvas, camo: Camo, t: f32, material: &Pixmap, v: usize) {
    ring(c, camo, t, material, paints(camo, Some(v)));
}

/// The black chip, whole.
pub(super) fn black(c: &mut Canvas, camo: Camo, t: f32, material: &Pixmap) {
    c.dot(0.0, 0.0, 100.0, hex(0x050507));
    ring(c, camo, t, material, paints(camo, None));
    c.dot(0.0, 0.0, RIM * 100.0, Ink::Radial([-18.0, -22.0, 4.0], [0.0, 0.0, 66.0], vec![(0.0, hex(0x17171b)), (1.0, hex(0x050506))]));
    let light = camo.light();
    let inner = circle(0.0, 0.0, 64.0);
    c.glow(inner.as_ref(), light, 3.2, 9.0);
    c.stroke(inner.as_ref(), light, 3.2);
    c.save();
    let k = if camo == Camo::Walrus { 0.8 } else { 1.02 };
    c.scale(k, k);
    mark(c, camo, t, light, 3.6 / k);
    c.restore();
}

const MOTH_WING: &str = "M6,-14 C14,-38 30,-50 41,-45 C39,-32 41,-18 39,-5 C37,6 38,18 34,31 C31,25 28,30 25,39 C22,31 19,36 16,43 C13,33 10,24 8,12Z";
const MOTH_BODY: &str = "M-4.6,-22 C-4.6,-28.5 4.6,-28.5 4.6,-22 L4.4,-19 C11,-19 15,-15 15.5,-9 L13,5 L9.4,-3 L8,12 C8,24 5,38 0,50 C-5,38 -8,24 -8,12 L-9.4,-3 L-13,5 L-15.5,-9 C-15,-15 -11,-19 -4.4,-19Z";
const BULL_HORN: &str = "M8,-18 C20,-20 31,-28 33,-45 C42,-28 35,-8 13,-4Z";
const BULL_HEAD: &str = "M0,-21 C8,-21 13,-17 14,-10 L25,-13 L16,-2 C16,6 12,14 10,22 C9,30 6,35 0,35 C-6,35 -9,30 -10,22 C-12,14 -16,6 -16,-2 L-25,-13 L-14,-10 C-13,-17 -8,-21 0,-21Z";
const EAGLE_HEAD: &str = "M-14,8 C-17,-6 -9,-17 2,-17 C9,-17 14,-13 16,-7 L15,6 C10,11 4,14 -3,14 C-8,14 -12,12 -14,8Z";
const EAGLE_BEAK: &str = "M15,-7.4 C22,-8 27.5,-3 28,4 C28.3,8 27,11.5 24.5,14 C24.5,10 23,7 19,6.5 L15,6Z";
const HOUND: &str = "M0,-11 C3,-11 5,-12 6,-13 L10,-26 L14,-10 C16,-4 14,3 11,8 C9,12 7,15 5.5,19 C4.5,22.5 2.5,24 0,24 C-2.5,24 -4.5,22.5 -5.5,19 C-7,15 -9,12 -11,8 C-14,3 -16,-4 -14,-10 L-10,-26 L-6,-13 C-5,-12 -3,-11 0,-11Z";
const SHARK: &str = "M0,-27 C15,-27 25,-13 25,3 C25,17 15,27 0,27 C-15,27 -25,17 -25,3 C-25,-13 -15,-27 0,-27Z";
const SHARK_FIN: &str = "M-5,-22 C-3,-34 1,-42 4.5,-47 C5.5,-38 7,-28 8,-22";
const DRAGON_HEAD: &str = "M0,-20 C7,-20 13,-16 16,-9 L23,-2 L15,4 C14,11 12.5,17 11.5,22 C10.5,29 6,36 0,38 C-6,36 -10.5,29 -11.5,22 C-12.5,17 -14,11 -15,4 L-23,-2 L-16,-9 C-13,-16 -7,-20 0,-20Z";
const DRAGON_HORN: &str = "M7,-14 C12,-26 20,-37 31,-46 C28,-32 23,-19 15,-9Z";
const WOLF: &str = "M0,-20 L5,-22 L12,-40 L19,-18 L24,-10 L20,-6 L26,0 L20,3 L23,10 L15,11 C12,17 9,23 7,28 C5,32 3,34 0,34 C-3,34 -5,32 -7,28 C-9,23 -12,17 -15,11 L-23,10 L-20,3 L-26,0 L-20,-6 L-24,-10 L-19,-18 L-12,-40 L-5,-22Z";
const WALRUS_PAD: &str = "M0,3 C4,-1 14,-1 19,5 C23,11 20,19 13,20 C8,21 2,18 0,13Z";
const WALRUS_TUSK: &str = "M5.5,13 C4,32 6.5,48 11.5,58 C15.5,48 16.6,31 15.5,13Z";
const WALRUS_CROWN: &str = "M-13,-33 L-15.5,-47 L-7.5,-40.5 L0,-51 L7.5,-40.5 L15.5,-47 L13,-33Z";

/// Twice, the second time mirrored.
fn mirrored(c: &mut Canvas, mut f: impl FnMut(&mut Canvas)) {
    f(c);
    c.save();
    c.scale(-1.0, 1.0);
    f(c);
    c.restore();
}

/// The one line mark: the camo's beast in its light.
fn mark(c: &mut Canvas, camo: Camo, t: f32, light: Rgba, width: f32) {
    let turn = TAU * t / ROUND;
    let line = |c: &mut Canvas, p: Option<Path>, w: f32| {
        c.glow(p.as_ref(), light, w, 4.0);
        c.line(p.as_ref(), light, w);
    };
    let dark = hex(0x050507);
    let eyes = |c: &mut Canvas, d: &str| mirrored(c, |c| c.fill(svg(d).as_ref(), light));
    let dot = |c: &mut Canvas, x: f32, y: f32, r: f32| c.dot(x, y, r, light);
    c.save();
    match camo {
        Camo::Yeti => {
            line(c, ellipse(0.0, 10.0, 15.0, 21.0), width);
            for [x, y, r] in [[-17.0, -16.0, 5.0], [-6.0, -24.0, 6.0], [7.0, -24.0, 6.0], [18.0, -15.0, 5.0]] {
                line(c, circle(x, y, r), width);
            }
        }
        Camo::Mothman => {
            c.translate(0.0, 2.0);
            c.scale(0.92, 0.92);
            mirrored(c, |c| line(c, svg(MOTH_WING), width));
            c.fill(svg(MOTH_BODY).as_ref(), dark);
            line(c, svg(MOTH_BODY), width);
            c.dot(-2.3, -23.6, 1.7, hex(0xff3b55));
            c.dot(2.3, -23.6, 1.7, hex(0xff3b55));
        }
        Camo::Minotaur => {
            c.translate(0.0, -2.0);
            c.scale(1.12, 1.12);
            let width = width / 1.12;
            line(c, svg(BULL_HEAD), width);
            mirrored(c, |c| line(c, svg(BULL_HORN), width));
            line(c, arc(0.0, 31.4, 4.6, -0.15, PI + 0.15), width);
            eyes(c, "M5,-4.4 L12,-7.4 L11.4,-4.4 L6.4,-2.6Z");
        }
        Camo::Griffin => {
            c.translate(-9.0, 2.0);
            c.scale(1.7, 1.7);
            let width = width / 1.7;
            line(c, svg(EAGLE_HEAD), width);
            line(c, svg(EAGLE_BEAK), width);
            dot(c, 9.4, -4.2, 1.6);
            line(c, through(&[[3.0, -9.6], [15.0, -7.6]], false), width);
        }
        Camo::Cerberus => {
            for [x, y, a, k] in [[-21.0, 8.0, -0.36, 0.8], [21.0, 8.0, 0.36, 0.8], [0.0, -3.0, 0.0, 1.12]] {
                c.save();
                c.translate(x, y);
                c.rotate(a);
                c.scale(k, k);
                c.fill(svg(HOUND).as_ref(), dark);
                line(c, svg(HOUND), width / k);
                eyes(c, "M3,-1.6 L9.4,-5 L8.8,-1.2 L4.6,.8Z");
                c.restore();
            }
        }
        Camo::Kraken => {
            let at = |k: usize, less: f32| {
                let a = k as f32 * 0.2 + turn * 2.0;
                polar(3.0 + k as f32 * 0.48 - less, a)
            };
            let spiral: Vec<[f32; 2]> = (0..70).map(|k| at(k, 0.0)).collect();
            line(c, through(&spiral, false), width);
            for k in (20..70).step_by(8) {
                let [x, y] = at(k, 5.0);
                dot(c, x, y, 2.0);
            }
        }
        Camo::Megalodon => {
            c.scale(1.15, 1.15);
            let width = width / 1.15;
            line(c, svg(SHARK), width);
            line(c, svg(SHARK_FIN), width);
            let mouth = path(|p| {
                p.move_to(-17.5, 14.0);
                p.quad_to(0.0, -5.0, 17.5, 14.0);
                p.quad_to(0.0, 20.0, -17.5, 14.0);
                p.close();
            });
            line(c, mouth, width);
            for k in 0..7 {
                let s = (k + 1) as f32 / 8.0;
                let m = 1.0 - s;
                let x = m * m * -17.5 + s * s * 17.5;
                let y = m * m * 14.0 + 2.0 * m * s * -5.0 + s * s * 14.0;
                c.fill(through(&[[x - 1.6, y], [x, y + 4.0], [x + 1.6, y]], true).as_ref(), light);
            }
            dot(c, -18.5, -2.4, 1.6);
            dot(c, 18.5, -2.4, 1.6);
        }
        Camo::FrostDragon => {
            c.translate(0.0, -2.0);
            c.scale(1.1, 1.1);
            let width = width / 1.1;
            line(c, svg(DRAGON_HEAD), width);
            mirrored(c, |c| line(c, svg(DRAGON_HORN), width));
            eyes(c, "M5,-2 L13,-5.2 L11.6,-1 L6.2,.5Z");
        }
        Camo::Fenrir => {
            c.translate(0.0, 3.0);
            c.scale(1.08, 1.08);
            line(c, svg(WOLF), width / 1.08);
            eyes(c, "M4,-2.6 L11.8,-6.8 L11.2,-2.4 L5.8,-.4Z");
            c.fill(svg("M-3.4,19.6 L3.4,19.6 L1.8,23.2 L0,24.4 L-1.8,23.2Z").as_ref(), light);
        }
        Camo::Walrus => {
            c.translate(0.0, 6.0);
            c.scale(1.02, 1.02);
            line(c, svg(WALRUS_CROWN), width);
            line(c, through(&[[-14.0, -33.0], [14.0, -33.0]], false), width);
            mirrored(c, |c| {
                line(c, svg(WALRUS_PAD), width);
                c.fill(svg(WALRUS_TUSK).as_ref(), light.alpha(0.9));
            });
            dot(c, -9.5, -9.0, 2.0);
            dot(c, 9.5, -9.0, 2.0);
        }
    }
    c.restore();
}

/// The strip once round a chip's side, `wide` by `high` pixels: the material,
/// and the fourteen edge spots that every chip has, lit in turn. `v` `None`:
/// the black chip's.
pub(super) fn side(c: &mut Canvas, camo: Camo, t: f32, material: &Pixmap, v: Option<usize>, [wide, high]: [f32; 2]) {
    let turn = TAU * t / ROUND;
    let base = v.map_or(hex(0x101014), |v| mix(hex(VALUES[v]), BLACK, if camo == Camo::Walrus { 0.55 } else { 0.3 }));
    c.rect(0.0, 0.0, wide, high, base);
    // The material goes round twice, so that it isn't stretched flat.
    c.save();
    c.alpha(if v.is_none() { 0.9 } else { 0.6 });
    let tall = high * 4.4;
    for k in 0..2 {
        c.image(material.as_ref(), k as f32 * wide / 2.0, -tall * 0.45, wide / 2.0, tall);
    }
    c.restore();
    let n = 14;
    let stripe = wide * 0.13 / TAU;
    for s in 0..n {
        let x = (s as f32 + 0.35) / n as f32 * wide;
        let lit = 0.5 + 0.5 * (s as f32 * TAU / 7.0 - turn * 4.0).sin();
        let ink = match v {
            None => camo.light().alpha(0.2 + 0.55 * lit),
            Some(v) => mix(mix(camo.edge(), hex(VALUES[v]), if camo == Camo::Walrus { 0.25 } else { 0.2 }), WHITE, lit * 0.5).alpha(0.9),
        };
        c.rect(x, 0.0, stripe, high, ink);
    }
}

//! The card: each camo's back over its material, and the six units round a
//! face. Everything is drawn in the card's own units, 84 by 118.

use std::f32::consts::{PI, TAU};

use resvg::tiny_skia::{FillRule, LineCap, LineJoin, Path, Pixmap};

use super::{
    beast::Beast,
    canvas::{arc, circle, ellipse, hex, mix, path, rgba, round, round_into, through, Canvas, Ink, Rgba},
    field::{smooth_step, Dice},
    Camo, ROUND,
};

const WHITE: Rgba = hex(0xffffff);

fn clamp(x: f32) -> f32 {
    x.clamp(0.0, 1.0)
}

pub(super) fn gold(x0: f32, y0: f32, x1: f32, y1: f32) -> Ink {
    Ink::Linear([x0, y0], [x1, y1], vec![(0.0, hex(0x9a6a18)), (0.3, hex(0xffd978)), (0.5, hex(0xfff3c4)), (0.7, hex(0xe0a52e)), (1.0, hex(0x8a5a12))])
}

/// A band of light across the card at `x`.
fn sheen(c: &mut Canvas, x: f32, a: f32) {
    c.save();
    c.add();
    c.rect(0.0, 0.0, 84.0, 118.0, Ink::Linear([x - 34.0, 0.0], [x + 34.0, 44.0], vec![(0.0, WHITE.alpha(0.0)), (0.5, WHITE.alpha(a)), (1.0, WHITE.alpha(0.0))]));
    c.restore();
}

fn down(y0: f32, y1: f32, top: Rgba, foot: Rgba) -> Ink {
    Ink::Linear([0.0, y0], [0.0, y1], vec![(0.0, top), (1.0, foot)])
}

/// The beast, standing at the card's foot: fitted, moved by `by`, `k` times as
/// large, `a` solid.
fn beast(c: &mut Canvas, camo: Camo, b: Option<&Beast>, t: f32, by: [f32; 2], k: f32, a: f32) {
    let Some(b) = b else { return };
    let tall = if camo == Camo::Walrus { 84.0 } else { 98.0 };
    let f = (80.0 / b.picture.width() as f32).min(tall / b.picture.height() as f32) * k;
    let (w, h) = (b.picture.width() as f32 * f, b.picture.height() as f32 * f);
    let breath = 1.0 + 0.012 * (TAU * t / ROUND * 8.0).sin();
    c.save();
    c.alpha(a);
    c.translate(42.0 + by[0], 114.0 + by[1]);
    c.save();
    c.multiply();
    c.soft(0.0, -h * 0.45, w.max(h) * 0.62, hex(0), 0.55 * a);
    c.restore();
    let pad = b.pad * f;
    c.image(b.halo.as_ref(), -w / 2.0 - pad, -h * breath - pad, w + 2.0 * pad, h * breath + 2.0 * pad);
    c.image(b.picture.as_ref(), -w / 2.0, -h * breath, w, h * breath);
    c.restore();
}

/// The Yeti's broken ice: pieces of the card, and how far each is shifted.
const SHARDS: [(&[[f32; 2]], [f32; 2]); 7] = [
    (&[[0.0, 0.0], [40.0, 0.0], [52.0, 20.0], [30.0, 44.0], [0.0, 30.0]], [-1.6, 1.0]),
    (&[[40.0, 0.0], [84.0, 0.0], [84.0, 34.0], [52.0, 20.0]], [2.0, -1.2]),
    (&[[52.0, 20.0], [84.0, 34.0], [84.0, 84.0], [60.0, 70.0], [30.0, 44.0]], [1.6, 1.6]),
    (&[[0.0, 30.0], [30.0, 44.0], [22.0, 80.0], [0.0, 92.0]], [-2.2, -0.6]),
    (&[[30.0, 44.0], [60.0, 70.0], [46.0, 118.0], [18.0, 118.0], [22.0, 80.0]], [1.0, -2.0]),
    (&[[60.0, 70.0], [84.0, 84.0], [84.0, 118.0], [46.0, 118.0]], [-1.2, 2.0]),
    (&[[0.0, 92.0], [22.0, 80.0], [18.0, 118.0], [0.0, 118.0]], [2.0, 1.0]),
];

fn yeti(c: &mut Canvas, t: f32, b: Option<&Beast>) {
    let beat = t % 5.0;
    let sweep = -70.0 + beat / 2.0 * 270.0;
    let turn = TAU * t / ROUND;
    if let Some(b) = b {
        // Frozen inside: seen broken through the cracked ice.
        let f = (78.0 / b.picture.width() as f32).min(94.0 / b.picture.height() as f32);
        let (w, h) = (b.picture.width() as f32 * f, b.picture.height() as f32 * f);
        let frozen = |c: &mut Canvas, o: [f32; 2]| c.image(b.dulled.as_ref(), 42.0 - w / 2.0 + o[0], 112.0 - h + o[1], w, h);
        for (shard, off) in SHARDS {
            c.save();
            c.clip(through(shard, true).as_ref(), FillRule::Winding);
            frozen(c, off);
            c.restore();
        }
        // His face stays whole.
        c.save();
        c.clip(ellipse(42.0, 46.0, 19.0, 18.0).as_ref(), FillRule::Winding);
        frozen(c, [0.0, 0.0]);
        c.restore();
    }
    c.save();
    let outside_face = path(|p| {
        p.push_rect(resvg::tiny_skia::Rect::from_ltrb(0.0, 0.0, 84.0, 118.0).expect("a card"));
        p.push_oval(resvg::tiny_skia::Rect::from_ltrb(22.0, 27.0, 62.0, 65.0).expect("an oval"));
    });
    c.clip(outside_face.as_ref(), FillRule::EvenOdd);
    for (shard, _) in SHARDS {
        c.stroke(through(shard, true).as_ref(), rgba(0xe1f6ff, 0.4), 0.45);
    }
    c.add();
    for (shard, _) in SHARDS {
        c.stroke(through(shard, true).as_ref(), rgba(0xa0dcff, 0.16), 1.6);
    }
    c.restore();
    let mut r = Dice::new(5);
    for i in 0..9 {
        let (x, y) = (6.0 + r.next() * 72.0, 18.0 + r.next() * 84.0);
        let d = x + y * 0.5 - sweep;
        let size = 1.6 + r.next() * 2.0;
        c.spark(x, y, size, (-d * d / 300.0).exp() + 0.2 * (turn * 3.0 + i as f32 * 2.0).sin().max(0.0), WHITE);
    }
    // Icicles.
    let mut f = Dice::new(9);
    let mut x = 1.0;
    while x < 84.0 {
        let (h, w) = (5.0 + f.next() * 13.0, 1.5 + f.next() * 1.6);
        c.fill(through(&[[x - w, 0.0], [x + w, 0.0], [x + 0.2, h]], true).as_ref(), down(0.0, h, rgba(0xf0fbff, 0.96), rgba(0x96d7ff, 0.28)));
        c.rect(x - w * 0.5, 0.0, 0.35, h * 0.55, rgba(0xffffff, 0.75));
        x += 3.0 + f.next() * 3.4;
    }
    // The snow drift along the foot.
    let drift = path(|p| {
        p.move_to(0.0, 118.0);
        p.line_to(0.0, 110.0);
        for x in (0..=84).step_by(6) {
            let x = x as f32;
            p.quad_to(x + 3.0, 105.0 + ((x * 7.0) % 5.0), x + 6.0, 110.0 + ((x * 3.0) % 4.0));
        }
        p.line_to(84.0, 118.0);
        p.close();
    });
    c.fill(drift.as_ref(), down(104.0, 118.0, rgba(0xf0faff, 0.0), rgba(0xf0faff, 0.9)));
    sheen(c, sweep * 0.5 + 20.0, 0.1);
}

fn mothman(c: &mut Canvas, t: f32, b: Option<&Beast>) {
    let turn = TAU * t / ROUND;
    c.rect(0.0, 0.0, 84.0, 118.0, down(0.0, 118.0, rgba(0x05030e, 0.62), rgba(0x030209, 0.9)));
    let mut st = Dice::new(6);
    for i in 0..24 {
        let (x, y, r) = (st.next() * 84.0, st.next() * 118.0, 0.6 + st.next() * 1.1);
        c.spark(x, y, r, 0.2 + 0.5 * (turn * (2 + i % 3) as f32 + i as f32).sin().max(0.0), hex(0xe6dcff));
    }
    c.save();
    c.add();
    c.soft(42.0, 33.0, 40.0, hex(0xb9a4ff), 0.4);
    c.restore();
    c.dot(42.0, 33.0, 16.5, Ink::Radial([37.0, 28.0, 2.0], [42.0, 33.0, 17.0], vec![(0.0, WHITE), (0.75, hex(0xddd2ff)), (1.0, hex(0xa996ee))]));
    for (x, y, r) in [(36.0, 28.0, 3.2), (48.0, 39.0, 2.2), (47.0, 26.0, 1.6)] {
        c.dot(x, y, r, rgba(0x8c78d2, 0.3));
    }
    beast(c, Camo::Mothman, b, t, [0.0, (turn * 2.0).sin() * 0.8], 1.0, 1.0);
    // Dust falling.
    let mut r = Dice::new(3);
    for i in 0..30 {
        let x = r.next() * 84.0;
        let speed = (1 + (r.next() * 2.0) as u32) as f32;
        let y = (r.next() * 118.0 + t / ROUND * 118.0 * speed) % 118.0;
        let size = 0.8 + r.next() * 1.3;
        c.spark(x + (turn * 2.0 + i as f32).sin(), y, size, 0.2 + 0.5 * r.next(), hex(0xd9ccff));
    }
}

/// The maze cut into the Minotaur's bronze.
fn maze() -> Option<Path> {
    path(|p| {
        for k in 0..5 {
            let odd = k % 2 == 1;
            let sign = if odd { -1.0 } else { 1.0 };
            let (m, gap) = (6.0 + k as f32 * 6.2, 9.0);
            let (near, far) = if odd { (m, 84.0 - m) } else { (84.0 - m, m) };
            p.move_to(42.0 + sign * gap / 2.0, m);
            p.line_to(near, m);
            p.line_to(near, 118.0 - m);
            p.line_to(far, 118.0 - m);
            p.line_to(far, m);
            p.line_to(42.0 - sign * gap / 2.0 - 5.0, m);
            if k < 4 {
                let m2 = m + 6.2;
                p.move_to(if odd { 84.0 - m - 3.1 } else { m + 3.1 }, 30.0 + k as f32 * 9.0);
                p.line_to(if odd { 84.0 - m2 } else { m2 }, 30.0 + k as f32 * 9.0);
            }
        }
    })
}

fn minotaur(c: &mut Canvas, t: f32, b: Option<&Beast>) {
    let beat = t % 5.0;
    let maze = maze();
    let maze = maze.as_ref();
    c.stroke_as(maze, rgba(0x080301, 0.9), 3.0, LineCap::Butt, LineJoin::Miter, None);
    c.save();
    c.translate(0.55, 0.55);
    c.stroke(maze, rgba(0xffd6a0, 0.3), 0.45);
    c.restore();
    c.stroke(maze, rgba(0xff681a, 0.42), 1.1);
    // Molten metal runs it.
    c.save();
    c.add();
    let run = Some(([22.0, 70.0], -t / 5.0 * 92.0));
    c.stroke_as(maze, rgba(0xff8a2a, 0.25), 4.0, LineCap::Butt, LineJoin::Miter, run);
    c.stroke_as(maze, hex(0xffc46a), 1.5, LineCap::Butt, LineJoin::Miter, run);
    c.restore();
    let flare = (-beat * 1.6).exp();
    beast(c, Camo::Minotaur, b, t, [0.0, 0.0], 1.0 + 0.04 * flare, 1.0);
    if beat < 1.5 {
        // He snorts.
        let p = beat / 1.5;
        c.save();
        c.add();
        for s in [-1.0, 1.0] {
            c.soft(42.0 + s * (6.0 + p * 18.0), 62.0 + p * 10.0, 3.0 + p * 11.0, hex(0xffe6c8), (1.0 - p) * 0.5);
        }
        c.restore();
    }
    sheen(c, -30.0 + ((t / 5.0) % 1.0) * 200.0, 0.08);
}

fn leaf(len: f32, wide: f32) -> Option<Path> {
    path(|p| {
        p.move_to(-len * 0.5, 0.0);
        p.cubic_to(-len * 0.2, -wide, len * 0.3, -wide * 0.85, len * 0.52, 0.0);
        p.cubic_to(len * 0.3, wide * 0.85, -len * 0.2, wide, -len * 0.5, 0.0);
        p.close();
    })
}

fn griffin(c: &mut Canvas, t: f32, b: Option<&Beast>) {
    let (beat, turn) = (t % 5.0, TAU * t / ROUND);
    let (cx, cy) = (38.0, 44.0);
    c.rect(0.0, 0.0, 84.0, 118.0, rgba(0x020806, 0.45));
    for k in (2..=10).rev() {
        let radius = 6.0 + k as f32 * 9.6;
        let n = (5.0 + k as f32 * 3.1).round() as usize;
        let (len, wide) = (13.0 + k as f32 * 1.8, 4.4 + k as f32 * 0.55);
        // The gust runs out through every ring.
        let gust = (-(radius - beat * 52.0).powi(2) / 240.0).exp();
        let w = clamp(gust + 0.2 * (0.5 + 0.5 * (turn * 4.0 - radius * 0.11).sin()));
        let (half_x, half_y) = (len * 0.5, 0.0);
        let along = |stops| Ink::Linear([-half_x, half_y], [half_x, half_y], stops);
        let ink = if k == 6 {
            along(vec![(0.0, hex(0x021810)), (0.5, hex(0x0c6a4a)), (0.85, mix(hex(0xc9a23a), hex(0xffe9a0), w)), (1.0, hex(0xfff6cc))])
        } else {
            along(vec![(0.0, hex(0x140a01)), (0.45, mix(hex(0x6a450b), hex(0xb98a1f), w)), (0.85, mix(hex(0xd9a932), hex(0xffe9a0), w)), (1.0, mix(hex(0xffe08a), WHITE, w))])
        };
        let shape = leaf(len, wide);
        let shade = path(|p| {
            p.move_to(-len * 0.5, 0.0);
            p.cubic_to(-len * 0.2, wide, len * 0.3, wide * 0.85, len * 0.52, 0.0);
            p.close();
        });
        for j in 0..n {
            let a = (j as f32 + if k % 2 == 1 { 0.5 } else { 0.0 }) / n as f32 * TAU;
            let (x, y) = (cx + a.cos() * radius * 0.9, cy + a.sin() * radius * 0.9);
            // Off the card: not worth drawing.
            if !(-len..84.0 + len).contains(&x) || !(-len..118.0 + len).contains(&y) {
                continue;
            }
            c.save();
            c.translate(x, y);
            c.rotate(a + gust * 0.16 * if j % 2 == 1 { 1.0 } else { -1.0 });
            c.fill(shape.as_ref(), ink.clone());
            c.stroke(shape.as_ref(), rgba(0x0a0500, 0.9), 0.5);
            c.fill(shade.as_ref(), rgba(0x0a0500, 0.28));
            c.stroke(through(&[[-len * 0.42, 0.0], [len * 0.46, 0.0]], false).as_ref(), rgba(0xfff6d6, 0.3 + 0.6 * w), 0.3);
            c.restore();
        }
    }
    beast(c, Camo::Griffin, b, t, [0.0, (turn * 4.0).sin() * 0.6], 1.0, 1.0);
    // Loose feathers blow across.
    let loose = path(|p| {
        p.move_to(-5.5, 0.0);
        p.quad_to(0.0, -2.6, 5.5, 0.0);
        p.quad_to(0.0, 2.6, -5.5, 0.0);
        p.close();
    });
    for i in 0..3 {
        let p = (t / 5.0 + i as f32 * 0.37) % 1.0;
        c.save();
        c.translate(-12.0 + p * 112.0, 24.0 + i as f32 * 34.0 + (p * 7.0 + i as f32).sin() * 8.0);
        c.rotate(p * 5.0 + i as f32);
        c.alpha(0.9 * (p * PI).sin());
        c.fill(loose.as_ref(), Ink::Linear([-5.0, 0.0], [5.0, 0.0], vec![(0.0, hex(0xa8761a)), (1.0, hex(0xfff6cc))]));
        c.restore();
    }
    sheen(c, -30.0 + beat / 2.0 * 200.0, 0.09);
}

fn cerberus(c: &mut Canvas, t: f32, b: Option<&Beast>) {
    let (beat, turn) = (t % 5.0, TAU * t / ROUND);
    let flare = (-beat * 1.3).exp();
    c.save();
    c.add();
    c.rect(0.0, 70.0, 84.0, 48.0, down(70.0, 118.0, rgba(0xff460a, 0.0), rgba(0xff5a14, 0.3 + 0.12 * (turn * 4.0).sin())));
    c.restore();
    beast(c, Camo::Cerberus, b, t, [0.5, 0.0], 0.92 + 0.02 * flare, 1.0);
    // Embers.
    let mut r = Dice::new(8);
    c.save();
    c.add();
    for i in 0..34 {
        let x = r.next() * 84.0;
        let k = (1 + (r.next() * 2.0) as u32) as f32;
        let p = (r.next() + t / 5.0 * k) % 1.0;
        let flicker = 0.6 + 0.4 * (turn * 9.0 + i as f32 * 3.0).sin();
        let size = 1.1 + r.next() * 1.2;
        c.soft(x + (p * 9.0 + i as f32).sin() * 4.0, 118.0 - p * 124.0, size, hex(if i % 4 != 0 { 0xff9a3a } else { 0xffe6a0 }), (1.0 - p) * flicker);
    }
    c.restore();
}

fn kraken(c: &mut Canvas, t: f32, b: Option<&Beast>) {
    let turn = TAU * t / ROUND;
    let mut r = Dice::new(4);
    for i in 0..22 {
        let x = r.next() * 84.0;
        let p = (r.next() + t / 5.0 * (1 + i % 2) as f32) % 1.0;
        let size = 0.7 + r.next() * 1.5;
        c.stroke(circle(x + (p * 8.0 + i as f32).sin() * 2.0, 118.0 - p * 122.0, size).as_ref(), rgba(0xffc4e2, 0.5 * (1.0 - p)), 0.35);
    }
    beast(c, Camo::Kraken, b, t, [0.0, (turn * 4.0).sin() * 1.2], 1.0, 1.0);
    let mut m = Dice::new(41);
    for _ in 0..16 {
        let x = m.next() * 84.0;
        let y = (m.next() * 118.0 + t / ROUND * 118.0) % 118.0;
        c.dot(x, y, 0.35, rgba(0xd6f4ff, 0.2 + 0.3 * m.next()));
    }
}

fn megalodon(c: &mut Canvas, t: f32, b: Option<&Beast>) {
    let (beat, turn) = (t % 5.0, TAU * t / ROUND);
    // He comes out of the dark, bites on the beat, sinks back.
    let (near, solid) = if beat >= 3.0 {
        let p = (beat - 3.0) / 2.0;
        (0.42 + 0.58 * p * p, smooth_step(0.0, 0.7, p))
    } else if beat < 1.5 {
        (1.0 + 0.04 * (beat * 22.0).sin() * (-beat * 4.0).exp(), 1.0)
    } else {
        let p = (beat - 1.5) / 1.5;
        (1.0 - 0.58 * p, 1.0 - p)
    };
    beast(c, Camo::Megalodon, b, t, [0.0, (near - 1.0) * 10.0 - 22.0], near * 0.94, solid);
    if beat < 1.8 {
        let (mut r, p) = (Dice::new(17), beat / 1.8);
        for _ in 0..18 {
            let a = r.next() * TAU;
            let d = (6.0 + r.next() * 34.0) * p.sqrt();
            let size = 0.8 + r.next() * 1.8;
            c.stroke(circle(14.0 + a.cos() * d * 0.45, 62.0 + a.sin() * d * 0.5 - p * 30.0, size).as_ref(), rgba(0xe6f6ff, (1.0 - p) * 0.9), 0.4);
        }
    }
    c.save();
    c.add();
    for k in 0..3 {
        let k = k as f32;
        let x = 14.0 + k * 26.0 + (turn * 2.0 + k * 2.0).sin() * 6.0;
        let shaft = through(&[[x - 3.0, 0.0], [x + 5.0, 0.0], [x + 16.0 + k * 3.0, 118.0], [x - 12.0 - k * 3.0, 118.0]], true);
        c.fill(shaft.as_ref(), down(0.0, 118.0, rgba(0xaae1ff, 0.13), rgba(0xaae1ff, 0.0)));
    }
    c.restore();
    let mut m = Dice::new(23);
    for i in 0..18 {
        let x = m.next() * 84.0;
        let y = (m.next() * 118.0 + 118.0 - (t / ROUND * 118.0 * (1 + i % 2) as f32) % 118.0) % 118.0;
        c.dot(x, y, 0.35, rgba(0xd6f4ff, 0.2 + 0.35 * m.next()));
    }
}

/// Frost crystals: lines from three seeds, each with how late it grows and how
/// deep its branch is.
fn fern() -> &'static [([f32; 4], f32, u8)] {
    static FERN: std::sync::OnceLock<Vec<([f32; 4], f32, u8)>> = std::sync::OnceLock::new();
    FERN.get_or_init(|| {
        fn grow(out: &mut Vec<([f32; 4], f32, u8)>, r: &mut Dice, [x, y]: [f32; 2], a: f32, len: f32, depth: u8, at: f32) {
            let (x1, y1) = (x + a.cos() * len, y + a.sin() * len);
            out.push(([x, y, x1, y1], at, depth));
            if depth > 1 || len < 2.6 {
                return;
            }
            let turn = (r.next() - 0.5) * 0.2;
            grow(out, r, [x1, y1], a + turn, len * 0.8, depth, at + 0.09);
            for s in [-1.0, 1.0] {
                grow(out, r, [x + (x1 - x) * 0.55, y + (y1 - y) * 0.55], a + s * 1.05, len * 0.55, depth + 1, at + 0.14);
            }
        }
        let (mut out, mut r) = (Vec::new(), Dice::new(31));
        for (k, seed) in [[42.0, 105.0], [13.0, 111.0], [71.0, 110.0]].into_iter().enumerate() {
            for j in 0..6 {
                let len = 7.5 + r.next() * 3.0;
                grow(&mut out, &mut r, seed, j as f32 * TAU / 6.0 + k as f32 * 0.5, len, 0, k as f32 * 0.05);
            }
        }
        out
    })
}

fn frost_dragon(c: &mut Canvas, t: f32, b: Option<&Beast>) {
    let (beat, turn) = (t % 5.0, TAU * t / ROUND);
    let sweep = beat / 2.2 * 250.0 - 40.0;
    // Scales, 10 by 8 apart.
    for j in (-1..=16).rev() {
        for i in -1..=9 {
            let (x, y) = (i as f32 * 10.0 + if j & 1 == 1 { 5.0 } else { 0.0 }, j as f32 * 8.0);
            let d = x + y - sweep;
            let w = (-d * d / 600.0).exp();
            let scale = path(|p| {
                p.move_to(x - 5.2, y);
                p.quad_to(x - 4.6, y + 7.0, x, y + 10.0);
                p.quad_to(x + 4.6, y + 7.0, x + 5.2, y);
                p.close();
            });
            c.fill(scale.as_ref(), down(y, y + 10.0, rgba(0x020c18, 0.0), rgba(0x020c18, 0.66)));
            let lit = path(|p| {
                p.move_to(x - 4.9, y + 2.4);
                p.quad_to(x - 4.0, y + 7.4, x, y + 9.6);
                p.quad_to(x + 4.0, y + 7.4, x + 4.9, y + 2.4);
            });
            c.stroke(lit.as_ref(), rgba(0xe1fcff, 0.22 + 0.6 * w), 0.45);
        }
    }
    let breath = if beat < 1.6 { (PI * clamp(beat / 1.6)).sin() } else { 0.0 };
    beast(c, Camo::FrostDragon, b, t, [0.0, (turn * 4.0).sin() * 0.5], 1.0 + 0.04 * breath, 1.0);
    if beat < 1.8 {
        // His breath, down the card.
        let p = beat / 1.8;
        let strong = (PI * p.powf(0.6)).sin().max(0.0);
        c.save();
        c.clip(through(&[[39.0, 80.0], [45.0, 80.0], [104.0, 124.0], [-20.0, 124.0]], true).as_ref(), FillRule::Winding);
        c.add();
        let reach = (62.0 * (p * 2.6).min(1.0)).max(1.5);
        c.rect(0.0, 70.0, 84.0, 50.0, Ink::Radial([42.0, 80.0, 1.0], [42.0, 80.0, reach], vec![(0.0, rgba(0xebfeff, 0.95 * strong)), (0.5, rgba(0x96ecff, 0.5 * strong)), (1.0, rgba(0x78dcff, 0.0))]));
        let mut r = Dice::new(21);
        for _ in 0..40 {
            let a = PI / 2.0 + (r.next() - 0.5) * 1.5;
            let d = (4.0 + r.next() * 60.0) * (p * 2.4).min(1.0);
            let size = 1.0 + r.next() * 2.2;
            c.spark(42.0 + a.cos() * d, 82.0 + a.sin() * d, size, strong * (0.4 + 0.6 * r.next()), hex(0xf2ffff));
        }
        c.restore();
    }
    // Frost crystals grow over him, then melt.
    let grown = clamp((beat - 0.25) / 1.1);
    let there = if beat < 0.25 { 0.0 } else if beat < 3.2 { 1.0 } else { (1.0 - (beat - 3.2) / 1.2).max(0.0) };
    if there > 0.0 {
        c.rect(0.0, 70.0, 84.0, 48.0, down(70.0, 118.0, rgba(0xe1faff, 0.0), rgba(0xe1faff, 0.3 * there * grown)));
        for &([x0, y0, x1, y1], at, depth) in fern() {
            if at > grown {
                continue;
            }
            let k = clamp((grown - at) / 0.12);
            let depth = f32::from(depth);
            let twig = through(&[[x0, y0], [x0 + (x1 - x0) * k, y0 + (y1 - y0) * k]], false);
            c.line(twig.as_ref(), rgba(0x9ff0ff, there * 0.25), 1.6 - depth * 0.3);
            c.line(twig.as_ref(), rgba(0xf0fdff, there * (0.95 - depth * 0.2)), 0.6 - depth * 0.14);
        }
    }
    sheen(c, sweep * 0.5, 0.08);
}

/// A claw cut, pointed at both ends.
pub(super) fn slash() -> Option<Path> {
    path(|p| {
        p.move_to(13.0, -36.0);
        p.quad_to(3.0, 0.0, -15.0, 36.0);
        p.quad_to(-1.0, 2.0, 13.0, -36.0);
        p.close();
    })
}

/// A broken chain from one point to another, hanging by `sag`.
fn chain(c: &mut Canvas, [x0, y0]: [f32; 2], [x1, y1]: [f32; 2], n: usize, sag: f32) {
    for k in 0..n {
        let f = (k as f32 + 0.5) / n as f32;
        let (x, y) = (x0 + (x1 - x0) * f, y0 + (y1 - y0) * f + (f * PI).sin() * sag);
        let a = (y1 - y0 + (f * PI).cos() * sag * 3.0).atan2(x1 - x0);
        c.save();
        c.translate(x, y);
        c.rotate(a);
        if k & 1 == 1 {
            let link = through(&[[-2.4, 0.0], [2.4, 0.0]], false);
            c.stroke(link.as_ref(), hex(0x0a1414), 2.6);
            c.stroke(link.as_ref(), hex(0x8fb0aa), 1.3);
        } else {
            let link = ellipse(0.0, 0.0, 3.2, 1.9);
            c.stroke(link.as_ref(), hex(0x0a1414), 2.3);
            c.stroke(link.as_ref(), hex(0xa8c8c0), 1.1);
        }
        c.restore();
    }
}

fn fenrir(c: &mut Canvas, t: f32, b: Option<&Beast>) {
    let (beat, turn) = (t % 5.0, TAU * t / ROUND);
    let flare = (-beat * 2.4).exp();
    let mut st = Dice::new(6);
    for i in 0..26 {
        let (x, y, r) = (st.next() * 84.0, st.next() * 70.0, 0.6 + st.next() * 1.1);
        c.spark(x, y, r, 0.25 + 0.5 * (turn * (2 + i % 3) as f32 + i as f32).sin().max(0.0), hex(0xeafff6));
    }
    c.save();
    c.add();
    c.soft(42.0, 40.0, 44.0, hex(0x8fffd8), 0.3);
    c.restore();
    c.dot(42.0, 40.0, 24.5, Ink::Radial([36.0, 33.0, 2.0], [42.0, 40.0, 25.0], vec![(0.0, WHITE), (0.7, hex(0xd2fbe8)), (1.0, hex(0x8fdcc0))]));
    for (x, y, r) in [(33.0, 31.0, 4.0), (51.0, 30.0, 2.6), (29.0, 44.0, 2.2), (54.0, 46.0, 3.2)] {
        c.dot(x, y, r, rgba(0x6ebea5, 0.28));
    }
    let swing = (turn * 4.0).sin() * 1.4 + flare * 3.0;
    chain(c, [-2.0, 84.0], [22.0, 108.0 + swing], 7, 3.0);
    chain(c, [86.0, 84.0], [62.0, 108.0 - swing], 7, 3.0);
    c.save();
    c.add();
    c.soft(24.0, 110.0 + swing, 5.0, hex(0x8fffd8), 0.35 + 0.6 * flare);
    c.soft(60.0, 110.0 - swing, 5.0, hex(0x8fffd8), 0.35 + 0.6 * flare);
    c.restore();
    // Three claw cuts.
    let cut = flare.max(if beat < 3.0 { 0.55 * (1.0 - beat / 3.0) } else { 0.0 });
    if cut > 0.01 {
        let shape = slash();
        for i in -1..=1 {
            c.save();
            c.translate(42.0 + i as f32 * 18.0, 59.0);
            c.scale(1.42, 1.5);
            c.alpha(cut * 1.6);
            c.glow(shape.as_ref(), hex(0x5ef2c2), 0.5, 3.0 + 3.0 * flare);
            c.fill(shape.as_ref(), mix(hex(0x010604), hex(0xf2fff9), flare * 0.4));
            c.stroke(shape.as_ref(), mix(hex(0x5ef2c2), WHITE, flare), 0.5);
            c.restore();
        }
    }
    beast(c, Camo::Fenrir, b, t, [0.0, -2.0], 1.0 + 0.03 * flare, 1.0);
    c.rect(0.0, 0.0, 84.0, 118.0, rgba(0xbeffe6, flare * 0.05));
}

pub(super) fn diamond(x: f32, y: f32, r: f32) -> Option<Path> {
    through(&[[x, y - r], [x + r, y], [x, y + r], [x - r, y]], true)
}

fn walrus(c: &mut Canvas, t: f32, b: Option<&Beast>) {
    let (beat, turn) = (t % 5.0, TAU * t / ROUND);
    let flare = (-beat * 1.6).exp();
    c.rect(0.0, 0.0, 84.0, 118.0, Ink::Radial([42.0, 44.0, 20.0], [42.0, 60.0, 84.0], vec![(0.0, rgba(0x040308, 0.0)), (1.0, rgba(0x040308, 0.9))]));
    let mut st = Dice::new(77);
    for i in 0..22 {
        let (x, y, r) = (8.0 + st.next() * 68.0, 9.0 + st.next() * 56.0, 0.7 + st.next() * 1.2);
        c.spark(x, y, r, 0.2 + 0.6 * (turn * (2 + i % 3) as f32 + i as f32 * 1.9).sin().max(0.0), hex(0xfff3c4));
    }
    // Sunburst and halo behind him.
    c.save();
    c.translate(42.0, 60.0);
    c.add();
    c.rotate(turn * 0.5);
    for k in 0..28 {
        c.rotate(TAU / 28.0);
        let long = if k & 1 == 1 { 46.0 } else { 64.0 };
        let ray = through(&[[-1.5, -27.0], [1.5, -27.0], [0.2, -long], [-0.2, -long]], true);
        c.fill(ray.as_ref(), down(-27.0, -long, rgba(0xffd978, 0.3 + 0.2 * flare), rgba(0xffd978, 0.0)));
    }
    c.restore();
    c.save();
    c.translate(42.0, 60.0);
    c.dot(0.0, 0.0, 30.0, rgba(0x06040c, 0.55));
    let halo = circle(0.0, 0.0, 30.5);
    c.glow(halo.as_ref(), hex(0xffd978), 1.4, 2.0 + 3.0 * flare);
    c.stroke(halo.as_ref(), gold(-30.0, -30.0, 30.0, 30.0), 1.4);
    c.stroke(circle(0.0, 0.0, 27.4).as_ref(), gold(-30.0, -30.0, 30.0, 30.0), 0.45);
    for k in 0..36 {
        let a = k as f32 * TAU / 36.0;
        let (ink, r) = if k % 3 != 0 { (rgba(0xffd978, 0.6), 0.3) } else { (hex(0xfff3c4), 0.55) };
        c.dot(a.cos() * 29.0, a.sin() * 29.0, r, ink);
    }
    c.add();
    for from in [turn * 2.0, turn * 2.0 + PI] {
        c.line(arc(0.0, 0.0, 30.5, from, from + 0.5).as_ref(), rgba(0xfffae0, 0.9), 1.5);
    }
    c.restore();
    if beat < 2.0 {
        // The gold ring the crown flash sends out.
        let p = beat / 2.0;
        c.save();
        c.add();
        c.stroke(circle(42.0, 60.0, 6.0 + p * 92.0).as_ref(), rgba(0xffecaa, (1.0 - p) * 0.8), 1.6 * (1.0 - p) + 0.3);
        c.restore();
    }
    let frame = path(|p| {
        round_into(p, 3.5, 3.5, 77.0, 111.0, 5.5);
        round_into(p, 6.4, 6.4, 71.2, 105.2, 4.0);
    });
    c.stroke(frame.as_ref(), gold(0.0, 0.0, 84.0, 118.0), 1.15);
    c.save();
    c.add();
    let run = Some(([12.0, 364.0], -t / 5.0 * 376.0));
    c.stroke_as(frame.as_ref(), rgba(0xffd978, 0.3), 3.0, LineCap::Butt, LineJoin::Round, run);
    c.stroke_as(frame.as_ref(), rgba(0xfffce8, 0.9), 1.0, LineCap::Butt, LineJoin::Round, run);
    c.restore();
    beast(c, Camo::Walrus, b, t, [3.5, -9.0 + (turn * 4.0).sin() * 0.5], 0.9 + 0.02 * flare, 1.0);
    // In front of everything: colour sweep, studs, sparkles, snow.
    if beat < 2.2 {
        let x = -50.0 + beat / 2.2 * 220.0;
        let stops = vec![(0.0, rgba(0xff5a78, 0.0)), (0.25, rgba(0xffc85a, 0.13)), (0.5, rgba(0x78ffbe, 0.13)), (0.75, rgba(0x6ebeff, 0.13)), (1.0, rgba(0xc88cff, 0.0))];
        c.save();
        c.add();
        c.rect(0.0, 0.0, 84.0, 118.0, Ink::Linear([x - 36.0, -10.0], [x + 36.0, 36.0], stops));
        c.restore();
    }
    for [x, y] in [[6.4, 6.4], [77.6, 6.4], [6.4, 111.6], [77.6, 111.6], [42.0, 4.9], [42.0, 113.1]] {
        let stud = diamond(x, y, 3.3);
        c.fill(stud.as_ref(), gold(x - 3.0, y - 3.0, x + 3.0, y + 3.0));
        c.stroke(stud.as_ref(), rgba(0x3c2404, 0.9), 0.35);
    }
    let mut r = Dice::new(70);
    for i in 0..14 {
        let (x, y) = (9.0 + r.next() * 66.0, 10.0 + r.next() * 98.0);
        let twinkle = (turn * (2 + i % 3) as f32 + i as f32 * 1.9).sin();
        let size = 2.2 + r.next() * 2.4;
        c.spark(x, y, size, twinkle.max(0.0) * 0.9, hex(0xfff3c4));
    }
    for i in 0..18 {
        let x = 9.0 + r.next() * 66.0;
        let p = (r.next() + t / ROUND * (1 + i % 2) as f32) % 1.0;
        c.dot(x + (p * 7.0 + i as f32).sin() * 2.0, 8.0 + p * 102.0, 0.45, rgba(0xffffff, 0.75));
    }
}

/// The whole back: `material` is the camo's field in colour.
pub(super) fn back(c: &mut Canvas, camo: Camo, t: f32, material: &Pixmap, b: Option<&Beast>) {
    c.save();
    c.clip(round(0.0, 0.0, 84.0, 118.0, 7.0).as_ref(), FillRule::Winding);
    c.image(material.as_ref(), 0.0, 0.0, 84.0, 118.0);
    match camo {
        Camo::Yeti => yeti(c, t, b),
        Camo::Mothman => mothman(c, t, b),
        Camo::Minotaur => minotaur(c, t, b),
        Camo::Griffin => griffin(c, t, b),
        Camo::Cerberus => cerberus(c, t, b),
        Camo::Kraken => kraken(c, t, b),
        Camo::Megalodon => megalodon(c, t, b),
        Camo::FrostDragon => frost_dragon(c, t, b),
        Camo::Fenrir => fenrir(c, t, b),
        Camo::Walrus => walrus(c, t, b),
    }
    c.restore();
    c.stroke(round(0.4, 0.4, 83.2, 117.2, 7.0).as_ref(), camo.light().alpha(0.8), 0.8);
}

// ------------------------------------------------------------------ The face

/// How far into a face the camo reaches.
pub const BAND: f32 = 6.0;

/// Calls `f` at every `step` along the middle of the band, turned so that its
/// foot is towards the card's middle.
fn along(c: &mut Canvas, step: f32, mut f: impl FnMut(&mut Canvas, f32, f32)) {
    let mut at = |c: &mut Canvas, x: f32, y: f32, a: f32| {
        c.save();
        c.translate(x, y);
        c.rotate(a);
        f(c, x, y);
        c.restore();
    };
    let mut x = step / 2.0;
    while x < 84.0 {
        at(c, x, 3.2, 0.0);
        at(c, x, 114.8, PI);
        x += step;
    }
    let mut y = step / 2.0 + 6.0;
    while y < 112.0 {
        at(c, 3.2, y, -PI / 2.0);
        at(c, 80.8, y, PI / 2.0);
        y += step;
    }
}

/// The small things in the band.
fn ornaments(c: &mut Canvas, camo: Camo, t: f32) {
    let turn = TAU * t / ROUND;
    match camo {
        Camo::Yeti => along(c, 4.2, |c, x, y| c.fill(through(&[[-1.5, -3.2], [1.5, -3.2], [0.2, 1.6 + ((x * 7.0 + y * 3.0) % 3.0)]], true).as_ref(), rgba(0xf5fcff, 0.9))),
        Camo::Mothman => along(c, 4.6, |c, _, _| c.stroke(arc(0.0, -2.8, 3.4, 0.3, PI - 0.3).as_ref(), rgba(0xdcc8ff, 0.6), 0.4)),
        Camo::Minotaur => {
            let key = through(&[[-2.6, 1.6], [-2.6, -1.6], [1.4, -1.6], [1.4, 0.4], [-0.6, 0.4]], false);
            along(c, 6.6, |c, _, _| c.stroke_as(key.as_ref(), rgba(0x0a0401, 0.85), 1.1, LineCap::Butt, LineJoin::Miter, None));
        }
        Camo::Griffin => {
            let feather = path(|p| {
                p.move_to(-2.2, -3.0);
                p.quad_to(-2.4, 1.0, 0.0, 2.6);
                p.quad_to(2.4, 1.0, 2.2, -3.0);
                p.close();
            });
            along(c, 4.6, |c, _, _| {
                c.fill(feather.as_ref(), down(-3.0, 2.6, hex(0x4a2e08), hex(0xffe9a8)));
                c.stroke(feather.as_ref(), rgba(0x140a00, 0.7), 0.3);
            });
        }
        Camo::Cerberus => along(c, 7.4, |c, _, _| c.fill(through(&[[-3.2, -3.4], [2.6, -3.4], [3.2, 2.4], [-2.4, 2.6]], true).as_ref(), rgba(0x060303, 0.6))),
        Camo::Kraken => along(c, 5.4, |c, x, y| {
            let pulse = (0.5 + 0.5 * ((x + y) * 0.2 - turn * 8.0).sin()).powi(4);
            c.dot(0.0, 0.0, 1.35, mix(hex(0xffd6ea), WHITE, pulse));
            c.dot(0.0, 0.0, 0.55, hex(0x8a2f7a));
        }),
        Camo::Megalodon => {
            let tooth = through(&[[-2.0, -3.2], [2.0, -3.2], [0.0, 2.2]], true);
            along(c, 5.2, |c, _, _| {
                c.fill(tooth.as_ref(), hex(0xf4fbff));
                c.stroke(tooth.as_ref(), rgba(0x082850, 0.8), 0.25);
            });
        }
        Camo::FrostDragon => {
            let scale = path(|p| {
                p.move_to(-2.4, -3.0);
                p.quad_to(-2.0, 1.0, 0.0, 2.4);
                p.quad_to(2.0, 1.0, 2.4, -3.0);
            });
            along(c, 4.9, |c, _, _| c.stroke(scale.as_ref(), rgba(0xe6fcff, 0.7), 0.4));
        }
        Camo::Fenrir => {
            let claws = path(|p| {
                for d in [-1.6, 0.0, 1.6] {
                    p.move_to(d + 1.0, -2.2);
                    p.line_to(d - 1.0, 2.2);
                }
            });
            along(c, 11.8, |c, _, _| c.line(claws.as_ref(), rgba(0xeafff6, 0.8), 0.5));
        }
        Camo::Walrus => {
            c.stroke(round(1.9, 1.9, 80.2, 114.2, 6.0).as_ref(), gold(0.0, 0.0, 84.0, 118.0), 0.7);
            c.stroke(round(4.8, 4.8, 74.4, 108.4, 4.6).as_ref(), gold(0.0, 0.0, 84.0, 118.0), 0.7);
            along(c, 9.4, |c, x, y| c.spark(0.0, 0.0, 1.7, 0.35 + 0.65 * (turn * 4.0 - (x + y) * 0.12).sin().max(0.0), hex(0xfff3c4)));
        }
    }
}

/// The band round a face, its middle left clear for the deck.
pub(super) fn band(c: &mut Canvas, camo: Camo, t: f32, material: &Pixmap) {
    let inner = BAND + 0.5;
    c.save();
    c.clip(round(0.0, 0.0, 84.0, 118.0, 7.0).as_ref(), FillRule::Winding);
    let ring = path(|p| {
        p.push_rect(resvg::tiny_skia::Rect::from_ltrb(0.0, 0.0, 84.0, 118.0).expect("a card"));
        round_into(p, inner, inner, 84.0 - 2.0 * inner, 118.0 - 2.0 * inner, 4.0);
    });
    c.save();
    c.clip(ring.as_ref(), FillRule::EvenOdd);
    c.image(material.as_ref(), 0.0, 0.0, 84.0, 118.0);
    ornaments(c, camo, t);
    let shade = vec![(0.0, rgba(0xffffff, 0.14)), (0.5, rgba(0xffffff, 0.0)), (1.0, rgba(0x000000, 0.3))];
    c.rect(0.0, 0.0, 84.0, 118.0, Ink::Linear([0.0, 0.0], [84.0, 118.0], shade));
    c.stroke(round(inner, inner, 71.0, 105.0, 4.0).as_ref(), rgba(0x000000, 0.55), 1.6);
    c.restore();
    // The lit line, inside the six units, and a light running round it.
    let lit = round(6.5, 6.5, 71.0, 105.0, 3.7);
    c.glow(lit.as_ref(), camo.light(), 0.7, 1.6);
    c.stroke(lit.as_ref(), camo.light(), 0.7);
    c.stroke_as(lit.as_ref(), WHITE, 0.9, LineCap::Round, LineJoin::Round, Some(([18.0, 332.6], -(t % 5.0) / 5.0 * 350.6)));
    c.restore();
    c.stroke(round(0.4, 0.4, 83.2, 117.2, 7.0).as_ref(), camo.light().alpha(0.9), 0.8);
}

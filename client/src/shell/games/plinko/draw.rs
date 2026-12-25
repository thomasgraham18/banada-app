//! The board as it is this frame, in the page's order: the arch, the lights,
//! the blocks, the slots, the chips and what flies over them.

use std::f32::consts::PI;

use banada_core::shells::Shells;
use banada_ui as kit;
use eframe::egui::{self, emath::TSTransform, epaint::Mesh, vec2, Align2, Color32, Pos2, Shape, Stroke, TextureId};

use super::{
    atlas,
    board::{slot_ink, Board, INKS, SPECIAL},
    brush::{faded, hex, mix, mono, Brush, AMBER, BG, CYAN, LINE, MINT, PINK},
    layout::SLOT,
    lights::Lights,
};
use crate::games::plinko::{BLOCKS, PAYS, ROWS};

/// The arch's blocks: how many are lit, and the light on them.
pub fn arch(brush: &Brush, level: f32, pouring: bool, now: f64) {
    let lay = &brush.lay;
    let (cx, top) = (lay.cx, lay.top);
    let full = (level + 0.02).floor() as u32;
    let on = |rx: f32, ry: f32, a: f32| brush.at(cx + a.cos() * rx, top + a.sin() * ry);
    // A piece of the ring from angle `a` to `z`: its fill, and its outline.
    let piece = |a: f32, z: f32, fill: Color32| {
        const N: u32 = 6;
        let mut mesh = Mesh::default();
        let (mut outer, mut inner) = (Vec::new(), Vec::new());
        for i in 0..=N {
            let t = a + (z - a) * i as f32 / N as f32;
            outer.push(on(184.0, 192.0, t));
            inner.push(on(160.0, 168.0, t));
            mesh.colored_vertex(on(184.0, 192.0, t), fill);
            mesh.colored_vertex(on(160.0, 168.0, t), fill);
        }
        for i in 0..N {
            let k = 2 * i;
            mesh.add_triangle(k, k + 1, k + 2);
            mesh.add_triangle(k + 1, k + 3, k + 2);
        }
        outer.extend(inner.into_iter().rev());
        (Shape::mesh(mesh), outer)
    };
    for i in 0..BLOCKS {
        let a = PI + i as f32 * PI / BLOCKS as f32 + 0.012;
        let z = a + PI / BLOCKS as f32 - 0.024;
        let lit = i < full;
        let part = if i == full { (level - full as f32).max(0.0) } else { 0.0 };
        let alpha = match (lit, pouring) {
            (true, true) => 0.75 + 0.25 * (now as f32 * 14.0 + i as f32).sin(),
            (true, false) => 0.8,
            _ => 1.0,
        };
        let (fill, outline) = piece(a, z, faded(if lit { AMBER } else { 0x132048 }, alpha));
        brush.add(fill);
        brush.add(Shape::closed_line(outline, Stroke::new(brush.len(1.6), hex(if lit { 0xffe0b8 } else { LINE }))));
        if part > 0.02 {
            brush.add(piece(a, a + (z - a) * part, faded(0xffd9a8, 0.9)).0);
        }
    }
}

/// One block out of the igloo's wall with its middle at `at` (units). `lit`
/// sinks it and lights it in `ink`; `alpha` of all of it.
fn block(brush: &Brush, at: Pos2, ink: u32, lit: f32, alpha: f32) {
    let sink = (lit * 1.6).min(1.0) * 3.0;
    let on = lit > 0.1;
    let (x, y) = (at.x - 14.0, at.y + sink);
    let k = |c: u32| faded(c, alpha);
    brush.fill(brush.rect(x, y - 5.0, 28.0, 14.0), 4.0, k(if on { ink } else { 0x34508c }));
    brush.fill(brush.rect(x, y - 8.0, 28.0, 11.0), 4.0, k(if on { mix(ink, 0xffffff, 0.35) } else { 0xa9c6f5 }));
    brush.frame(brush.rect(x, y - 8.0, 28.0, 17.0), 4.0, 1.5, k(if on { 0xffffff } else { 0xd9e8ff }));
}

/// The wall of blocks, those just touched sunk and glowing.
pub fn blocks(brush: &Brush, board: &Board, lights: &Lights) {
    let lay = &brush.lay;
    for (r, row) in board.hit.iter().enumerate() {
        for (i, &(lit, ink)) in row.iter().take(r + 3).enumerate() {
            let at = lay.peg(r, i as i32 - 1);
            if lit < 0.03 {
                block(brush, at, CYAN, 0.0, lights.seen(lay, at.x, at.y));
                continue;
            }
            brush.glow(at.x - 32.0, at.y - 32.0, 64.0, 64.0, ink, lit * 0.8);
            block(brush, at, ink, 0.0, 1.0);
            block(brush, at, ink, lit, (lit * 1.5).min(1.0));
        }
    }
}

/// The slots are keys, and a chip presses them.
pub fn slots(brush: &Brush, board: &Board, moves: bool) {
    let lay = &brush.lay;
    for (k, p) in board.keys.iter().enumerate() {
        let ink = slot_ink(k);
        let x = lay.slot_x(k) - SLOT.x / 2.0;
        let shiver = if moves { (p.heat - 1.0).clamp(0.0, 1.0) * 1.3 } else { 0.0 };
        let y = lay.slots + p.y + shiver * (board.time * 31.0 + k as f64 * 2.0).sin() as f32;
        let warm = (p.heat / 1.2).min(1.0);
        let big = PAYS[k] >= 1000;
        if p.glow > 0.03 || big {
            brush.glow(x - 34.0, lay.slots - 44.0, 140.0, 134.0, ink, p.glow.max(if big { 0.45 } else { 0.0 }));
        }
        brush.fill(brush.rect(x, lay.slots + 6.0, SLOT.x, SLOT.y), 11.0, hex(ink));
        let cap = brush.rect(x, y, SLOT.x, SLOT.y);
        brush.fill(cap, 11.0, super::brush::CAP);
        if p.glow > 0.03 {
            brush.fill(cap, 11.0, faded(ink, p.glow * 0.4));
        }
        brush.frame(cap, 11.0, 2.0, hex(ink));
        let size = 21.0 + 4.0 * (p.heat / 2.0).min(1.0);
        let words = format!("{}\u{d7}", PAYS[k] as f32 / 10.0);
        let (mx, my) = (x + SLOT.x / 2.0, y + 23.0);
        brush.words(mx, my, &words, mono, size, hex(ink));
        let white = p.glow.max(warm).min(1.0);
        if white > 0.02 {
            brush.words(mx, my, &words, mono, size, Color32::WHITE.gamma_multiply(white));
        }
    }
}

/// The chips in the air, their trails, and the glow round a close one. All the
/// chips are one mesh.
pub fn balls(brush: &Brush, board: &Board, pictures: Option<TextureId>) {
    let crowded = board.balls.len() > 160;
    let mut chips = pictures.map(Mesh::with_texture);
    for b in &board.balls {
        let (x, y) = b.place(board.clock, 0.0);
        let small = if b.rain { 0.8 } else { 1.0 };
        let ink = INKS[if b.rain { 5 } else { usize::from(b.chip.min(4)) }];
        if !crowded {
            let (x1, y1) = b.place(board.clock, 0.075);
            let (from, to, wide) = (brush.at(x, y), brush.at(x1, y1), brush.len(9.0 * small));
            let color = faded(ink, 0.4);
            brush.add(Shape::line_segment([from, to], Stroke::new(wide, color)));
            brush.add(Shape::circle_filled(to, wide / 2.0, color));
        }
        if board.closing() && !b.rain && b.row >= ROWS - 1 && (b.right == 0 || b.right >= b.row) {
            brush.glow(x - 90.0, y - 90.0, 180.0, 180.0, PINK, 1.0);
        }
        let c = brush.at(x, y);
        let v = usize::from(if b.rain { SPECIAL } else { b.chip });
        match &mut chips {
            Some(mesh) => atlas::add(mesh, c, brush.len(56.0 * small), v, b.angle(board.clock) * 1.3, b.lean),
            None => brush.add(Shape::circle_filled(c, brush.len(20.0 * small), hex(ink))),
        }
    }
    if let Some(mesh) = chips {
        brush.add(mesh);
    }
}

/// Winnings as they rise: "+1,500", "+1.2 million".
fn plus(sum: Shells) -> String {
    format!("+{}", sum.words())
}

pub fn pops(brush: &Brush, board: &Board) {
    let lay = &brush.lay;
    for p in &board.pops {
        let age = (board.time - p.at) as f32;
        let born = (board.time - p.born) as f32;
        // Every second one higher, so that neighbours never cover each other.
        let y = lay.slots - 26.0 - (p.k % 2) as f32 * 34.0 - if born > 0.3 { 14.0 } else { born * 46.0 } - (age - 0.5).max(0.0) * 40.0;
        let alpha = ((1.1 - age) * 2.5).clamp(0.0, 1.0);
        let size = if PAYS[p.k] >= 100 { 26.0 } else { 19.0 } + 5.0 * board.keys[p.k].heat.min(2.0);
        let words = plus(p.sum);
        let galley = brush.painter.layout_no_wrap(words, mono(brush.font(size)), Color32::PLACEHOLDER);
        // Never over the rim, however long.
        let most = (lay.half - 30.0 - galley.size().x / 2.0 / lay.u).max(0.0);
        let x = lay.cx + (lay.slot_x(p.k) - lay.cx).clamp(-most, most);
        let at = brush.at(x, y) - galley.size() / 2.0;
        let out = brush.len(3.0);
        for i in 0..8 {
            let off = egui::Vec2::angled(i as f32 * PI / 4.0) * out;
            brush.painter.galley(at + off, galley.clone(), faded(0x070b1f, alpha));
        }
        brush.painter.galley(at, galley, faded(slot_ink(p.k), alpha));
    }
}

pub fn bits(brush: &Brush, board: &Board, pictures: Option<TextureId>) {
    let mut chips = pictures.map(Mesh::with_texture);
    for b in &board.bits {
        let alpha = ((b.life - b.age) * 2.0).clamp(0.0, 1.0);
        if b.chip {
            if let Some(mesh) = &mut chips {
                let first = mesh.vertices.len();
                atlas::add(mesh, brush.at(b.x, b.y), brush.len(52.0), usize::from(SPECIAL), b.age * 7.0 + b.turn, 0.0);
                mesh.vertices[first..].iter_mut().for_each(|v| v.color = Color32::WHITE.gamma_multiply(alpha));
            }
        } else {
            brush.fill(brush.rect(b.x - b.size, b.y - b.size, b.size * 2.0, b.size * 2.0), 2.0, faded(b.ink, alpha));
        }
    }
    if let Some(mesh) = chips {
        brush.add(mesh);
    }
}

/// The 100x.
pub fn banner(brush: &Brush, board: &Board, moves: bool) {
    let Some((sum, at)) = board.banner else { return };
    let lay = &brush.lay;
    let age = (board.time - at) as f32;
    let z = if moves { 1.0 + 0.5 * (-age * 9.0).exp() } else { 1.0 };
    let alpha = ((3.0 - age) * 2.0).clamp(0.0, 1.0);
    let y = lay.y0 + lay.dy * 5.0;
    let c = brush.at(lay.cx, y);
    let grow = TSTransform::new(c.to_vec2() * (1.0 - z), z);
    let show = |mut shape: Shape| {
        shape.transform(grow);
        brush.add(shape);
    };
    let card = brush.rect(lay.cx - 250.0, y - 105.0, 500.0, 210.0);
    let round = brush.len(30.0).round().min(255.0) as u8;
    show(Shape::rect_filled(card, round, BG.gamma_multiply(0.9 * alpha)));
    show(Shape::rect_stroke(card, round, Stroke::new(brush.len(3.0), faded(PINK, alpha)), egui::StrokeKind::Middle));
    let words = |at: Pos2, text: &str, font: egui::FontId, color: Color32| {
        brush.painter.fonts_mut(|f| Shape::text(f, at, Align2::CENTER_CENTER, text, font, color))
    };
    show(words(c - vec2(0.0, brush.len(28.0)), "100\u{d7}", kit::script(brush.font(92.0)), faded(0xfff3e0, alpha)));
    show(words(c + vec2(0.0, brush.len(58.0)), &plus(sum), mono(brush.font(44.0f32.min(740.0 / plus(sum).chars().count() as f32))), faded(MINT, alpha)));
}

/// The sparks that jump between two chips at the side.
pub fn arcs(brush: &Brush, arcs: &[(f64, [Pos2; 8])], now: f64) {
    for (at, line) in arcs {
        let v = (1.0 - (now - at) as f32 / 0.3).clamp(0.0, 1.0);
        let points: Vec<Pos2> = line.iter().map(|p| brush.at(p.x, p.y)).collect();
        brush.add(Shape::line(points.clone(), Stroke::new(brush.len(9.0), faded(0xb49cff, v * 0.5))));
        brush.add(Shape::line(points, Stroke::new(brush.len(2.2), Color32::WHITE.gamma_multiply(v))));
    }
}


//! Chips: the rack's, seen from the front, and piles lying on the table
//! (`chipFace` and `chipPile` in the drawing), made from an amount.

use banada_ui::{
    self as kit,
    chip_sets::{self, ChipSet, BIG},
};
use eframe::egui::{epaint::Mesh, epaint::Vertex, pos2, vec2, Color32, Painter, Pos2, Shape, Stroke, TextureId};

use super::draw::{self, ink, rgb, rgba};
use crate::shell::games::tabletop::LEAST_LABEL;

/// The chips' colours, the least worth first: mint, sky, amber, pink, violet.
/// The dark fill and the middle one of each.
const SHADES: [(u32, u32, u32); 5] = [(0x5ef2c2, 0x0f3a3b, 0x1c6a60), (0x6fc3ff, 0x10294a, 0x1f5486), (0xffb36b, 0x43291f, 0x7d5233), (0xff7fc0, 0x42193a, 0x85336c), (0xb49cff, 0x2a2358, 0x53469a)];
/// Where the squares lie round a chip, in degrees (clockwise from the right,
/// as the screen has it), and half as wide as each is.
const SQUARES: [f32; 6] = [30.0, 90.0, 150.0, 210.0, 270.0, 330.0];
const SQUARE: f32 = 8.0;
/// No pile is higher than this. Enough for every bet, a double and most of
/// what one pays to add up to the number on it; a very large side win is more
/// chips than any pile holds, and its number says it.
const HIGH: usize = 8;
/// The most the top chip of a pile rises: tall piles lie closer together.
const RISE: f32 = 36.0;
/// How far each chip of a pile lies above the one under it, of 100 across.
const LIFT: f32 = 9.0;
/// How far below a pile's place its lowest face lies, of 100 across, for `n`
/// chips (negative: above it). A chip and a small pile stand with what is seen
/// of them, side and all, in the middle of the place; a tall one only grows
/// upwards.
pub(super) fn sits(n: usize) -> f32 {
    ((n as f32 - 2.0) * lift(n) / 2.0).min(LIFT)
}

/// How far one of `n` piled chips lies above the next, of 100 across.
pub(super) fn lift(n: usize) -> f32 {
    LIFT.min(RISE / n.saturating_sub(1).max(1) as f32)
}

/// A chip's own colour, by its place in the rack.
pub(super) fn color(chip: usize) -> eframe::egui::Color32 {
    rgb(SHADES[chip.min(SHADES.len() - 1)].0)
}

/// The chips an amount is shown as, from the bottom up: the largest lowest, at
/// most five. `values`: what the rack's chips are worth, the least first.
pub(super) fn stack(amount: u64, values: &[u64]) -> Vec<usize> {
    let least = values.first().copied().unwrap_or(1).max(1);
    let mut left = amount.div_ceil(least).saturating_mul(least);
    let mut out = Vec::new();
    for chip in (0..values.len()).rev() {
        let worth = values[chip].max(1);
        while left >= worth && out.len() < HIGH {
            out.push(chip);
            left -= worth;
        }
    }
    out
}

/// What the chip on top of a pile of `amount` is worth; all of it, if no chip
/// is that small.
pub(super) fn top(amount: u64, values: &[u64]) -> u64 {
    stack(amount, values).last().map_or(amount, |&chip| values[chip].min(amount))
}

/// Words with their middle at `c`, `size` points high.
pub(super) fn label(painter: &Painter, c: Pos2, words: &str, size: f32, color: eframe::egui::Color32) -> Shape {
    let galley = painter.layout_no_wrap(words.to_owned(), kit::mono_bold(size), color);
    // A middle as SVG reckons it sits a little under the line's.
    Shape::galley(c - galley.size() / 2.0 - vec2(0.0, 0.08 * size), galley, color)
}

/// The number on a chip with a picture, its middle at `c`, on a chip `across`
/// points wide and `high` points high.
fn number(painter: &Painter, set: Option<ChipSet>, chip: usize, c: Pos2, [across, high]: [f32; 2], words: &str) -> Vec<Shape> {
    let n = chip_sets::number(set, chip, words, across);
    let size = (n.size * across).max(LEAST_LABEL);
    let c = c + vec2(0.0, n.down * high + 0.01 * across);
    let mut out = Vec::new();
    if let Some(edge) = n.edge {
        let r = (0.07 * size).max(0.8);
        for i in 0..8 {
            let (s, co) = (i as f32 * std::f32::consts::FRAC_PI_4).sin_cos();
            out.push(label(painter, c + vec2(co, s) * r, words, size, edge));
        }
    }
    out.push(label(painter, c, words, size, n.color));
    out
}

/// The front of a chip's side, as deep as `lift`, with its strip round it.
fn rim(texture: TextureId, on: &dyn Fn(f32, f32, f32) -> Pos2, y: f32, lift: f32) -> Shape {
    const STEPS: u32 = 30;
    let mut mesh = Mesh::with_texture(texture);
    for i in 0..=STEPS {
        let a = i as f32 / STEPS as f32 * 180.0;
        mesh.vertices.push(Vertex { pos: on(y, a, 1.0), uv: pos2(a / 360.0, 0.0), color: Color32::WHITE });
        mesh.vertices.push(Vertex { pos: on(y + lift, a, 1.0), uv: pos2(a / 360.0, 1.0), color: Color32::WHITE });
    }
    for i in 0..STEPS {
        let k = 2 * i;
        mesh.add_triangle(k, k + 1, k + 2);
        mesh.add_triangle(k + 1, k + 3, k + 2);
    }
    Shape::mesh(mesh)
}

/// Whose art chip `chip` wears. The plain set's big chip is the approved
/// sheet's matte black and red one, which the Tactical set shares (#99).
fn art_of(set: Option<ChipSet>, chip: usize) -> Option<ChipSet> {
    set.or((chip >= BIG).then_some(ChipSet::Tactical))
}

/// A chip of the rack, `d` points across, its middle at `c`.
pub(in crate::shell::games) fn face(painter: &Painter, set: Option<ChipSet>, c: Pos2, d: f32, chip: usize, words: &str) -> Vec<Shape> {
    let k = d / 100.0;
    let set = art_of(set, chip);
    if let Some(mut out) = chip_sets::face(painter, set, chip, c, 48.6 * k, 48.6 * k) {
        out.push(draw::closed(draw::ellipse(c, 48.6 * k, 48.6 * k), 1.4 * k, rgb(0x020615)));
        out.extend(number(painter, set, chip, c, [97.2 * k; 2], words));
        return out;
    }
    let (main, dark, _) = SHADES[chip.min(SHADES.len() - 1)];
    let (main, dark) = (rgb(main), rgb(dark));
    let ring = |r: f32, fill, width: f32| {
        let points = draw::ellipse(c, r * k, r * k);
        [draw::filled(points.clone(), fill), draw::closed(points, width * k, main)]
    };
    let mut out = ring(47.0, dark, 2.5).to_vec();
    for i in 0..6 {
        let a = (i as f32 * 60.0 + 30.0).to_radians();
        let (up, side) = (vec2(a.sin(), -a.cos()), vec2(a.cos(), a.sin()));
        let at = |r: f32, w: f32| c + (up * r + side * w) * k;
        out.push(draw::filled(vec![at(45.0, -6.5), at(45.0, 6.5), at(31.0, 6.5), at(31.0, -6.5)], main));
    }
    out.extend(ring(33.0, rgb(0x0a1130), 1.6));
    out.push(Shape::line(draw::arc(c, 43.0 * k, 43.0 * k, 3.45, 4.5, 14), Stroke::new(2.4 * k, rgba(0xffff_ff80))));
    out.push(draw::closed(draw::ellipse(c, 48.6 * k, 48.6 * k), 1.4 * k, rgb(0x020615)));
    let size = if words.chars().count() > 4 { 19.0_f32 } else { 22.0 };
    out.push(label(painter, c + vec2(0.0, 1.0) * k, words, (size * k).max(1150.0 * k / 100.0).max(LEAST_LABEL), ink::WARM));
    out
}

/// A piece of a chip's side, from `from` to `to` degrees round it: the face's
/// edge there, carried `lift` down.
fn band(on: &dyn Fn(f32, f32, f32) -> Pos2, y: f32, lift: f32, from: f32, to: f32, color: eframe::egui::Color32) -> Shape {
    draw::filled(vec![on(y, from, 1.0), on(y, to, 1.0), on(y + lift, to, 1.0), on(y + lift, from, 1.0)], color)
}

/// Chips lying on the table: `colors` from the bottom up, `words` on top
/// (empty: none). The lowest chip's face has its middle at `at`; `d` points
/// across. A tall pile's chips lie closer together.
pub(in crate::shell::games) fn pile(painter: &Painter, set: Option<ChipSet>, at: Pos2, d: f32, _small: bool, colors: &[usize], words: &str) -> Vec<Shape> {
    let k = d / 100.0;
    let between = colors.len().saturating_sub(1).max(1) as f32;
    let lift = LIFT.min(RISE / between);
    let at = at + vec2(0.0, sits(colors.len()) * k);
    // The drawing's box is 100 by 86, and `at` is (50, 40) in it.
    let p = |x: f32, y: f32| at + vec2(x - 50.0, y - 40.0) * k;
    // A point of a chip's face (`y` its middle) at `a` degrees round it, `r`
    // of the way out. The face and the side are both measured with this, so
    // that a square on the face runs on straight down the side.
    let on = |y: f32, a: f32, r: f32| {
        let (s, c) = a.to_radians().sin_cos();
        p(50.0 + 48.0 * r * c, y + 34.0 * r * s)
    };
    let mut out = vec![draw::filled(draw::ellipse(p(50.0, 49.0), 51.0 * k, 37.0 * k), rgba(0x0206_1580))];
    for (i, &chip) in colors.iter().enumerate() {
        // Every chip of a pile lies the same way: a clean stack.
        let y = 40.0 - i as f32 * lift;
        let set = art_of(set, chip);
        if let Some(side) = chip_sets::side(painter.ctx(), set, chip, 0.96 * d) {
            out.push(rim(side, &on, y, lift));
            // Light from the top left: the side turns into shade to the right.
            for (from, to, dim) in [(0.0, 28.0, 0x55), (28.0, 58.0, 0x2a), (150.0, 180.0, 0x20)] {
                out.push(band(&on, y, lift, from, to, rgba(0x0206_1500 | dim)));
            }
            let mut edge = draw::arc(p(50.0, y + lift), 48.0 * k, 34.0 * k, std::f32::consts::PI, 0.0, 28);
            edge.insert(0, p(2.0, y));
            edge.push(p(98.0, y));
            out.push(Shape::line(edge, Stroke::new(1.4 * k, rgb(0x020615))));
            // The chip above hides every face but the top one.
            if i + 1 == colors.len() {
                out.extend(chip_sets::face(painter, set, chip, p(50.0, y), 48.0 * k, 34.0 * k).into_iter().flatten());
                out.push(draw::closed(draw::ellipse(p(50.0, y), 48.0 * k, 34.0 * k), 1.2 * k, rgb(0x020615)));
                if !words.is_empty() {
                    out.extend(number(painter, set, chip, p(50.0, y), [96.0 * k, 68.0 * k], words));
                }
            }
            continue;
        }
        let (main, dark, mid) = SHADES[chip.min(BIG - 1)];
        let (main, dark, mid) = (rgb(main), rgb(dark), rgb(mid));
        let mut side = vec![p(2.0, y)];
        side.extend(draw::arc(p(50.0, y + lift), 48.0 * k, 34.0 * k, std::f32::consts::PI, 0.0, 28));
        side.push(p(98.0, y));
        out.push(draw::filled(side.clone(), mid));
        // Light from the top left: the side turns into shade to the right.
        for (from, to, dim) in [(0.0, 28.0, 0x55), (28.0, 58.0, 0x2a)] {
            out.push(band(&on, y, lift, from, to, rgba(0x0206_1500 | dim)));
        }
        // The squares of the face, folded over the rim: the front half only,
        // narrower the nearer they are to the left and right edges.
        for square in SQUARES {
            let (from, to) = ((square - SQUARE).max(0.0), (square + SQUARE).min(180.0));
            if from >= to {
                continue;
            }
            out.push(band(&on, y, lift, from, to, main));
        }
        out.push(draw::closed(side, 1.6 * k, main));
        if i + 1 < colors.len() {
            continue;
        }
        let top = draw::ellipse(p(50.0, y), 48.0 * k, 34.0 * k);
        out.push(draw::filled(top.clone(), dark));
        for square in SQUARES {
            let q = |d: f32, r: f32| on(y, square + d, r);
            out.push(draw::filled(vec![q(-SQUARE, 1.0), q(0.0, 1.0), q(SQUARE, 1.0), q(SQUARE + 1.0, 0.74), q(-SQUARE - 1.0, 0.74)], main));
        }
        out.push(draw::closed(top, 2.0 * k, main));
        let middle = draw::ellipse(p(50.0, y), 35.0 * k, 24.0 * k);
        out.push(draw::filled(middle.clone(), rgb(0x0a1130)));
        out.push(draw::closed(middle, 1.4 * k, main));
        // The rim catches the light at the top left.
        let arc = |r: f32| draw::arc(p(50.0, y), 48.0 * r * k, 34.0 * r * k, 3.45, 4.5, 14);
        out.push(Shape::line(arc(0.93), Stroke::new(2.4 * k, rgba(0xffff_ff80))));
        if !words.is_empty() {
            let size = match words.chars().count() {
                n if n > 5 => 17.0,
                5 => 19.0,
                _ => 23.0,
            };
            out.push(label(painter, pos2(p(50.0, y + 1.0).x, p(50.0, y + 1.0).y), words, (size * k).max(LEAST_LABEL), ink::WARM));
        }
    }
    // One clean outline round the whole stack.
    let above = 40.0 - colors.len().saturating_sub(1) as f32 * lift;
    let mut round = draw::arc(p(50.0, above), 49.2 * k, 35.2 * k, std::f32::consts::PI, std::f32::consts::TAU, 28);
    round.extend(draw::arc(p(50.0, 40.0 + lift), 49.2 * k, 35.2 * k, 0.0, std::f32::consts::PI, 28));
    out.push(draw::closed(round, 1.4 * k, rgb(0x020615)));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_pile_is_made_greedily_the_largest_lowest_and_no_higher_than_five() {
        let v = &[5, 10, 25, 50, 100];
        assert_eq!(stack(0, v), Vec::<usize>::new());
        assert_eq!(stack(5, v), [0]);
        assert_eq!(stack(30, v), [2, 0]);
        assert_eq!(stack(135, v), [4, 2, 1]);
        // Not a whole number of chips: the next one up.
        assert_eq!(stack(7, v), [1]);
        assert_eq!(stack(495, v), [4, 4, 4, 4, 3, 2, 1, 1]);
        assert_eq!(stack(u64::MAX, v), [4; 8]);
        // Every bet and double adds up.
        for amount in (5..=400).step_by(5) {
            assert_eq!(stack(amount, v).iter().map(|&c| v[c]).sum::<u64>(), amount);
        }
        for amount in 0..2000 {
            let s = stack(amount, v);
            assert!(amount == 0 || top(amount, v) <= amount, "{amount}");
            assert!(s.len() <= HIGH && s.windows(2).all(|w| w[0] >= w[1]), "{amount}: {s:?}");
            let worth: u64 = s.iter().map(|&c| v[c]).sum();
            // All of it, unless five chips can't hold it.
            assert!(worth >= amount.min(worth) && (s.len() == HIGH || worth == amount.div_ceil(5) * 5), "{amount}: {s:?}");
        }
    }

    /// Thomas, 0.120.0: a single chip sat low in its ring.
    #[test]
    fn a_chip_and_a_small_pile_sit_in_the_middle_of_their_place() {
        let ctx = eframe::egui::Context::default();
        banada_ui::setup(&ctx);
        let (at, d) = (pos2(300.0, 300.0), 100.0);
        let sets = std::iter::once(None).chain(ChipSet::ALL.into_iter().map(Some));
        for set in sets {
            for n in 1..=4 {
                let mut out = ctx.run_ui(Default::default(), |ui| {
                    let shapes = pile(ui.painter(), set, at, d, false, &vec![2; n], "25");
                    // Not the shadow it casts, which lies first.
                    let seen = shapes.iter().skip(1).fold(eframe::egui::Rect::NOTHING, |r, s| r.union(s.visual_bounding_rect()));
                    let off = seen.center() - at;
                    assert!(off.x.abs() < 0.8 && off.y.abs() < 0.8, "{set:?}, {n}: {off:?} of {seen:?}");
                });
                out.textures_delta.clear();
            }
        }
    }
}

#[cfg(test)]
mod big_chip {
    use super::*;

    /// #99: the plain set's big chip is the black one, and its other chips
    /// stay plain.
    #[test]
    fn the_plain_big_chip_is_the_black_one() {
        assert_eq!(art_of(None, BIG), Some(ChipSet::Tactical));
        assert_eq!(art_of(None, BIG - 1), None);
        assert_eq!(art_of(Some(ChipSet::Campfire), BIG), Some(ChipSet::Campfire));
    }
}

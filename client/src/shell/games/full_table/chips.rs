//! Chips: the rack's, seen from the front, and piles lying on the table
//! (`chipFace` and `chipPile` in the drawing), made from an amount.

use banada_ui as kit;
use eframe::egui::{pos2, vec2, Painter, Pos2, Shape, Stroke};

use super::draw::{self, ink, rgb, rgba};
use crate::shell::games::tabletop::LEAST_LABEL;

/// The three chips' colours, the least worth first: mint, amber, violet. The
/// dark fill and the middle one of each.
const SHADES: [(u32, u32, u32); 3] = [
    (0x5ef2c2, 0x0f3a3b, 0x1c6a60),
    (0xffb36b, 0x43291f, 0x7d5233),
    (0xb49cff, 0x2a2358, 0x53469a),
];
/// No pile is higher than this.
const HIGH: usize = 5;
/// How far each chip of a pile lies above the one under it, of 100 across.
const LIFT: f32 = 9.0;
/// The most the top chip rises in a small window, where a tall pile would lie
/// over the hand's total.
const SMALL_RISE: f32 = 14.0;

/// A chip's own colour, 0 to 2.
pub(super) fn color(chip: usize) -> eframe::egui::Color32 {
    rgb(SHADES[chip.min(2)].0)
}

/// The chips an amount is shown as, from the bottom up: the largest lowest, at
/// most five. `values`: what the three are worth, the least first.
pub(super) fn stack(amount: u64, values: [u64; 3]) -> Vec<usize> {
    let least = values[0].max(1);
    let mut left = amount.div_ceil(least).saturating_mul(least);
    let mut out = Vec::new();
    for chip in [2, 1, 0] {
        let worth = values[chip].max(1);
        while left >= worth && out.len() < HIGH {
            out.push(chip);
            left -= worth;
        }
    }
    out
}

/// Words with their middle at `c`, `size` points high.
pub(super) fn label(
    painter: &Painter,
    c: Pos2,
    words: &str,
    size: f32,
    color: eframe::egui::Color32,
) -> Shape {
    let galley = painter.layout_no_wrap(words.to_owned(), kit::mono_bold(size), color);
    // A middle as SVG reckons it sits a little under the line's.
    Shape::galley(
        c - galley.size() / 2.0 - vec2(0.0, 0.08 * size),
        galley,
        color,
    )
}

/// A chip of the rack, `d` points across, its middle at `c`.
pub(super) fn face(painter: &Painter, c: Pos2, d: f32, chip: usize, words: &str) -> Vec<Shape> {
    let k = d / 100.0;
    let (main, dark, _) = SHADES[chip.min(2)];
    let (main, dark) = (rgb(main), rgb(dark));
    let ring = |r: f32, fill, width: f32| {
        let points = draw::ellipse(c, r * k, r * k);
        [
            draw::filled(points.clone(), fill),
            draw::closed(points, width * k, main),
        ]
    };
    let mut out = ring(47.0, dark, 2.5).to_vec();
    for i in 0..6 {
        let a = (i as f32 * 60.0 + 30.0).to_radians();
        let (up, side) = (vec2(a.sin(), -a.cos()), vec2(a.cos(), a.sin()));
        let at = |r: f32, w: f32| c + (up * r + side * w) * k;
        out.push(draw::filled(
            vec![at(45.0, -6.5), at(45.0, 6.5), at(31.0, 6.5), at(31.0, -6.5)],
            main,
        ));
    }
    out.extend(ring(33.0, rgb(0x0a1130), 1.6));
    let size = if words.chars().count() > 4 {
        17.0
    } else {
        21.0
    };
    out.push(label(
        painter,
        c + vec2(0.0, 1.0) * k,
        words,
        (size * k).max(LEAST_LABEL),
        ink::WARM,
    ));
    out
}

/// Chips lying on the table: `colors` from the bottom up, `words` on top
/// (empty: none). The lowest chip's face has its middle at `at`; `d` points
/// across. `small`: the chips of a tall pile lie closer together.
pub(super) fn pile(
    painter: &Painter,
    at: Pos2,
    d: f32,
    small: bool,
    colors: &[usize],
    words: &str,
) -> Vec<Shape> {
    let k = d / 100.0;
    let between = colors.len().saturating_sub(1).max(1) as f32;
    let lift = if small {
        LIFT.min(SMALL_RISE / between)
    } else {
        LIFT
    };
    // The drawing's box is 100 by 86, and `at` is (50, 40) in it.
    let p = |x: f32, y: f32| at + vec2(x - 50.0, y - 40.0) * k;
    let mut out = vec![draw::filled(
        draw::ellipse(p(50.0, 49.0), 51.0 * k, 37.0 * k),
        rgba(0x0206_1580),
    )];
    for (i, &chip) in colors.iter().enumerate() {
        let y = 40.0 - i as f32 * lift;
        let (main, dark, mid) = SHADES[chip.min(2)];
        let (main, dark, mid) = (rgb(main), rgb(dark), rgb(mid));
        let mut side = vec![p(2.0, y)];
        side.extend(draw::arc(
            p(50.0, y + lift),
            48.0 * k,
            34.0 * k,
            std::f32::consts::PI,
            0.0,
            28,
        ));
        side.push(p(98.0, y));
        out.push(draw::filled(side.clone(), mid));
        out.push(draw::closed(side, 1.6 * k, main));
        for a in [25.0_f32, 62.0, 98.0, 135.0] {
            let (s, c) = a.to_radians().sin_cos();
            let top = p(50.0 + 48.0 * c, y + 34.0 * s);
            out.push(Shape::line_segment(
                [top, top + vec2(0.0, lift * k)],
                Stroke::new((3.0 + 7.0 * s) * k, main),
            ));
        }
        if i + 1 < colors.len() {
            continue;
        }
        let top = draw::ellipse(p(50.0, y), 48.0 * k, 34.0 * k);
        out.push(draw::filled(top.clone(), dark));
        out.push(draw::closed(top, 2.0 * k, main));
        for j in 0..6 {
            let a = j as f32 * 60.0 + 30.0;
            let q = |d: f32, r: f32| {
                let (s, c) = (a + d).to_radians().sin_cos();
                p(50.0 + 47.0 * r * c, y + 33.0 * r * s)
            };
            out.push(draw::filled(
                vec![q(-8.0, 1.0), q(8.0, 1.0), q(9.0, 0.74), q(-9.0, 0.74)],
                main,
            ));
        }
        let middle = draw::ellipse(p(50.0, y), 35.0 * k, 24.0 * k);
        out.push(draw::filled(middle.clone(), rgb(0x0a1130)));
        out.push(draw::closed(middle, 1.4 * k, main));
        if !words.is_empty() {
            let size = match words.chars().count() {
                n if n > 5 => 17.0,
                5 => 19.0,
                _ => 23.0,
            };
            out.push(label(
                painter,
                pos2(p(50.0, y + 1.0).x, p(50.0, y + 1.0).y),
                words,
                (size * k).max(LEAST_LABEL),
                ink::WARM,
            ));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_pile_is_made_greedily_the_largest_lowest_and_no_higher_than_five() {
        let v = [5, 25, 100];
        assert_eq!(stack(0, v), Vec::<usize>::new());
        assert_eq!(stack(5, v), [0]);
        assert_eq!(stack(30, v), [1, 0]);
        assert_eq!(stack(135, v), [2, 1, 0, 0]);
        // Not a whole number of chips: the next one up.
        assert_eq!(stack(7, v), [0, 0]);
        assert_eq!(stack(495, v), [2, 2, 2, 2, 1]);
        assert_eq!(stack(u64::MAX, v), [2; 5]);
        for amount in 0..2000 {
            let s = stack(amount, v);
            assert!(
                s.len() <= HIGH && s.windows(2).all(|w| w[0] >= w[1]),
                "{amount}: {s:?}"
            );
            let worth: u64 = s.iter().map(|&c| v[c]).sum();
            // All of it, unless five chips can't hold it.
            assert!(
                worth >= amount.min(worth) && (s.len() == HIGH || worth == amount.div_ceil(5) * 5),
                "{amount}: {s:?}"
            );
        }
    }
}

//! The storm in the doorway behind the table: the night whitens and the snow
//! drives harder with every step, and one of ten stones round the door turns
//! white. The drawing's `tick()`: cheap painter lines, never more than 440.

use std::f32::consts::PI;

use banada_core::games_cards::STORM_END;
use banada_ui::{self as kit, text, text_strong};
use eframe::egui::{self, epaint::Vertex, pos2, vec2, Align2, Color32, Mesh, Painter, Pos2, Shape, Stroke, TextureId};

use super::layout::{Layout, SQUASH};
use crate::shell::games::tabletop::{self as top, Type, LEAST_WORDS};

/// Flakes at step `storm`.
pub fn flakes(storm: u8) -> usize {
    20 + 42 * usize::from(storm.min(STORM_END))
}

/// The `n`th number of flake `i`: the same every time.
fn chance(i: usize, n: f64) -> f32 {
    let v = ((i as f64 + 1.0) * n).sin() * 9999.0;
    (v - v.floor()) as f32
}

/// The snow and the white over the night, at `time` seconds.
pub fn snow(painter: &Painter, at: &Layout, storm: u8, time: f64) {
    let (places, a) = (&at.places, at.places.arch);
    let k = f32::from(storm.min(STORM_END)) / f32::from(STORM_END);
    let (spring, foot) = (at.spring(), places.yb - 1.0);
    let top = spring - a * SQUASH;
    let high = foot - top;

    let mut door: Vec<Pos2> = vec![places.at(pos2(places.cx - a, foot))];
    door.extend((0..=32).map(|i| {
        let t = i as f32 / 32.0 * PI;
        places.at(pos2(places.cx - a * t.cos(), spring - a * SQUASH * t.sin()))
    }));
    door.push(places.at(pos2(places.cx + a, foot)));
    painter.add(Shape::convex_polygon(door, Color32::from_rgb(214, 232, 255).gamma_multiply(k * k * 0.62), Stroke::NONE));

    let inside = |p: Pos2| {
        let (x, y) = ((p.x - places.cx) / a, ((spring - p.y) / (a * SQUASH)).max(0.0));
        x * x + y * y <= 1.0 && p.y <= foot
    };
    // (The drawing's canvas is half again as fine as its units.)
    let t = (time % 3600.0) as f32 * (0.1 + k * 0.55);
    for i in 0..flakes(storm) {
        let (across, down, s) = (chance(i, 12.9898), chance(i, 78.233), 0.4 + chance(i, 37.719));
        let y = top + (down + t * s).rem_euclid(1.0) * high;
        let x = places.cx - a + (across - t * s * k * 1.4).rem_euclid(1.0) * 2.0 * a;
        let from = pos2(x, y);
        let to = from + vec2(k * 16.0 * s, -(0.1 + k * 7.0) * s) / 1.5;
        if !inside(from) || !inside(to) {
            continue;
        }
        let color = Color32::from_rgb(0xf2, 0xf8, 0xff).gamma_multiply(0.35 + s * 0.4);
        let wide = places.len((1.5 + s * 2.2) / 1.5);
        let (from, to) = (places.at(from), places.at(to));
        // Short ones are round flakes: a line has no round ends.
        if from.distance(to) < wide {
            painter.circle_filled(from, wide / 2.0, color);
        } else {
            painter.line_segment([from, to], Stroke::new(wide, color));
        }
    }
}

/// The ten stones round the doorway, and how far the storm has come in words.
pub fn stones(ui: &egui::Ui, at: &Layout, storm: u8) {
    let (places, painter) = (&at.places, ui.painter());
    let (inner, outer) = (places.arch + 3.0, at.stones() - 2.0);
    let on = |r: f32, t: f32| places.at(pos2(places.cx - t.cos() * r, at.spring() - t.sin() * r * SQUASH));
    for i in 0..STORM_END {
        let ends = [(f32::from(i) + 0.06) / 10.0 * PI, (f32::from(i) + 0.94) / 10.0 * PI];
        let arc = |r: f32| (0..=8).map(move |j| on(r, ends[0] + (ends[1] - ends[0]) * j as f32 / 8.0));
        let lit = i < storm;
        let outline: Vec<Pos2> = arc(outer).chain(arc(inner).collect::<Vec<_>>().into_iter().rev()).collect();
        // They glow once the storm is close.
        if lit && storm > 7 {
            for wide in [12.0, 7.0, 3.5] {
                painter.add(Shape::closed_line(outline.clone(), Stroke::new(places.len(wide), Color32::from_rgb(0xcf, 0xe6, 0xff).gamma_multiply(0.12))));
            }
        }
        let fill = if lit { Color32::from_rgb(0xe9, 0xf4, 0xff) } else { Color32::from_rgb(0x0a, 0x11, 0x30) };
        let vertices = arc(outer).zip(arc(inner)).flat_map(|(a, b)| [a, b]).map(|pos| Vertex { pos, uv: egui::epaint::WHITE_UV, color: fill }).collect();
        let indices = (0..8u32).flat_map(|j| [2 * j, 2 * j + 1, 2 * j + 2, 2 * j + 2, 2 * j + 1, 2 * j + 3]).collect();
        painter.add(Shape::mesh(Mesh { indices, vertices, texture_id: TextureId::default() }));
        let edge = if lit { Color32::WHITE } else { kit::tokens::LINE };
        painter.add(Shape::closed_line(outline, Stroke::new(places.len(1.4).max(1.0), edge)));
    }

    // Left of the doorway.
    let size = places.font(at.p(18.0, 14.0));
    let right = places.cx - at.stones() - at.p(14.0, 10.0);
    let spot = places.at(pos2(right, at.arch_top() + at.p(16.0, 8.0)));
    let wide = places.len(at.p(200.0, 150.0));
    let strong = Type { font: text_strong(size), spacing: 0.0, floor: LEAST_WORDS, glow: false, caps: false };
    let plain = Type { font: text(size), ..strong.clone() };
    let count = top::words(painter, spot, Align2::RIGHT_TOP, wide, &format!("{storm} of {STORM_END}"), &strong, kit::pal::warm_white());
    let word = top::words(painter, pos2(count.left() - size * 0.28, spot.y), Align2::RIGHT_TOP, wide, "Storm", &plain, kit::pal::text_body());
    top::named(ui, word.union(count), &format!("Storm {storm} of {STORM_END}"));
    if storm > 6 {
        let under = pos2(spot.x, count.bottom() + size * 0.3);
        let r = top::words(painter, under, Align2::RIGHT_TOP, wide, &format!("at {STORM_END} the game ends"), &plain, kit::pal::amber());
        top::named(ui, r, &format!("at {STORM_END} the game ends"));
    }
}

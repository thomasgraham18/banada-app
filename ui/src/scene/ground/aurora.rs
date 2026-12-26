//! The northern lights over the mountains: upright rows of blocks along two
//! wavy lines, painted over the sky so they can be dimmed.

use eframe::egui::{pos2, vec2, Color32, Mesh, Painter, Pos2, Rect, Shape};

use crate::scene::palette::Palette;

const BLOCK: f32 = 26.0;

/// At `origin`, `scale` points to a unit; `across`: the scene's width in units.
pub fn paint(painter: &Painter, origin: Pos2, scale: f32, across: f32, p: &Palette, strength: f32) {
    // Drawn on a picture this wide.
    let right = across - 2854.0;
    let mut mesh = Mesh::default();
    let mut curtain = |line: &[(f32, f32)], color: Color32, foot: Color32, tall: f32| {
        let (from, to) = (line[0].0, line[line.len() - 1].0);
        for n in 0..((to - from) / BLOCK).ceil() as usize {
            let x = from + n as f32 * BLOCK;
            let i = line.iter().rposition(|p| p.0 <= x).unwrap_or(0).min(line.len() - 2);
            let along = (x - line[i].0) / (line[i + 1].0 - line[i].0);
            let eased = (1.0 - (along * std::f32::consts::PI).cos()) / 2.0;
            let y = ((line[i].1 + (line[i + 1].1 - line[i].1) * eased) / BLOCK).round() * BLOCK;
            // The waves go by where it was drawn to begin.
            let u = (x - from) / (to - from);
            let at = x + right;
            let high = (tall * (0.55 + 0.45 * (at * 0.011).sin() * (at * 0.0037 + 1.0).sin() + 0.12 * (at * 0.9).sin()) / BLOCK).round();
            let ends = (22.0 * u * u).min(1.0) * (22.0 * (1.0 - u) * (1.0 - u)).min(1.0);
            let column = 0.5 * (std::f32::consts::PI * u).sin().max(0.0).powf(0.6) * ends * strength;
            for j in 0..high.max(0.0) as usize {
                let up = j as f32;
                let (color, more) = if j == 0 { (foot, 1.2) } else { (color, 1.0) };
                let opacity = column * (1.0 - up / high).powf(1.3) * more;
                let corner = origin + vec2(at, y - up * BLOCK) * scale;
                mesh.add_colored_rect(Rect::from_min_size(corner, vec2(BLOCK - 2.0, BLOCK - 2.0) * scale), color.gamma_multiply(opacity));
            }
        }
    };
    curtain(&[(1050.0, 300.0), (1500.0, 330.0), (1950.0, 230.0), (2350.0, 310.0), (3000.0, 210.0)], p.aurora_mint, p.aurora_mint_foot, 330.0);
    curtain(&[(1300.0, 190.0), (1800.0, 150.0), (2300.0, 215.0), (2900.0, 130.0)], p.aurora_violet, p.aurora_violet_foot, 210.0);
    painter.add(Shape::mesh(mesh));
}

/// Where the moon hangs: in the open, and in the canyon between its walls.
pub fn moon(scenery: banada_core::village::Scenery, across: f32) -> Pos2 {
    match scenery {
        banada_core::village::Scenery::Waterfall => pos2(across * 0.5 + 280.0, 160.0),
        _ => crate::scene::places::MOON,
    }
}

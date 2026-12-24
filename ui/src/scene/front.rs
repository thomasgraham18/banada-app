//! What is nearer than everything: the corners dimmed, a few dark trees at the
//! bottom right, and snow in the air.

use eframe::egui::{pos2, vec2, Color32, Painter, Pos2, Shape, Stroke};

use super::{alive, layout::Layout, mesh, palette::Palette, rng::Scatter};

pub(super) fn paint(painter: &Painter, layout: &Layout, p: &Palette, frame: &alive::Frame) {
    if layout.bare {
        return;
    }
    // The dimmed corners are the window's, so they stay; the trees are near.
    vignette(painter, layout, p);
    if !layout.crowded() {
        let by = frame.depth.at(layout.scene.bottom());
        alive::moved(painter, |_| by, |painter| trees(painter, layout, p));
    }
    // Where snow falls, or rain does, the still flakes are not wanted.
    if frame.time.is_none() {
        snow(painter, layout, p);
    }
}

fn vignette(painter: &Painter, layout: &Layout, p: &Palette) {
    const ACROSS: usize = 32;
    const DOWN: usize = 20;
    // Over all that is seen, so no shade ends where the sidebar does.
    let from = layout.ground().min;
    let size = layout.map * layout.scale + vec2(layout.beside, 0.0);
    let row = |j: usize| -> Vec<(Pos2, Color32)> {
        let v = j as f32 / DOWN as f32;
        (0..=ACROSS)
            .map(|i| {
                let u = i as f32 / ACROSS as f32;
                let far = (u - 0.5).hypot(v - 0.55) / 0.75;
                let dim = ((far - 0.62) / 0.38).clamp(0.0, 1.0) * 0.7;
                (from + vec2(u * size.x, v * size.y), p.vignette.gamma_multiply(dim))
            })
            .collect()
    };
    for j in 0..DOWN {
        painter.add(mesh::ribbon(&row(j), &row(j + 1)));
    }
}

fn trees(painter: &Painter, layout: &Layout, p: &Palette) {
    let s = layout.scale;
    // Kept to the picture's bottom right corner.
    let corner = layout.scene.min + (layout.map - vec2(3440.0, 1440.0)) * s;
    let edge = Stroke::new(4.0 * s, p.near_tree_edge);
    for (x, y, high) in [(3330.0, 1500.0, 420.0), (3190.0, 1490.0, 250.0), (3430.0, 1490.0, 300.0), (3080.0, 1470.0, 150.0)] {
        for tier in 0..3 {
            let tier = tier as f32;
            let (a, w) = (y - high + high * tier * 0.24, high * (0.17 + tier * 0.07));
            let b = a + high * 0.46;
            let at = |x: f32, y: f32| corner + vec2(x, y) * s;
            let mut skirt = vec![at(x, a)];
            skirt.extend(mesh::quadratic(at(x + w, b), at(x, b + high * 0.07), at(x - w, b)));
            painter.add(Shape::convex_polygon(skirt, p.near_tree, edge));
            let lit = vec![at(x, a), at(x - w * 0.1, a + (b - a) * 0.42), at(x - w * 0.55, a + (b - a) * 0.55)];
            painter.add(Shape::convex_polygon(lit, p.near_tree_light, Stroke::NONE));
        }
    }
}

fn snow(painter: &Painter, layout: &Layout, p: &Palette) {
    let beside = layout.beside_units();
    if beside > 0.0 {
        // As thick as over the scene.
        flakes(painter, layout, p, 3024, (170.0 * beside / layout.map.x).round() as usize, -beside..0.0);
    }
    flakes(painter, layout, p, 2024, 170, 0.0..layout.map.x);
}

/// `count` flakes over the picture from one side of `across` to the other.
fn flakes(painter: &Painter, layout: &Layout, p: &Palette, seed: u32, count: usize, across: std::ops::Range<f32>) {
    let mut scatter = Scatter::new(seed);
    for _ in 0..count {
        let big = scatter.next() > 0.94;
        let (x, y) = (across.start + scatter.next() * (across.end - across.start), scatter.next() * layout.map.y);
        let r = if big { scatter.between(6.0, 11.0) } else { scatter.between(1.0, 3.2) };
        let strength = if big { 0.13 } else { scatter.between(0.2, 0.7) };
        // None over the words at the top left.
        if (0.0..1250.0).contains(&x) && y < 300.0 {
            continue;
        }
        let at = layout.scene.min + pos2(x, y).to_vec2() * layout.scale;
        painter.circle_filled(at, r * layout.scale, p.flake.gamma_multiply(strength));
    }
}

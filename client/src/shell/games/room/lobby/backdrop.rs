//! Mr. Walrus at his table with Igloo 21 on it and a buddy beside it, as a
//! picture behind a playtest's words. Drawn on a board of 1290 by 940 units.

use banada_ui::{
    self as kit,
    buddy::{self as art, Dressed},
    fit::Fit,
    igloo_art, mono_bold,
};
use eframe::egui::{self, vec2, Align, Mesh, Painter, Pos2, Rect, Shape, Stroke, Vec2};

use crate::shell::{
    buddy,
    games::{at_the_table, pictures},
};

/// The board it is drawn on.
const WIDTH: f32 = 1290.0;
/// The cloth's radius, and where its top is.
const HALF: f32 = 160.0;
const TABLE_TOP: f32 = 565.0;

/// The board's top middle at `top`, `width` points wide.
pub fn draw(ui: &egui::Ui, top: Pos2, width: f32, dressed: Dressed, moves: bool) {
    let fit = Fit::new(top - vec2(width / 2.0, 0.0), width / WIDTH);
    let painter = ui.painter();
    let middle = TABLE_TOP + HALF;
    // The lamp's light.
    kit::fit::pool(painter, fit.pos(645.0, 330.0), fit.vec(600.0, 390.0), kit::pal::cards().gamma_multiply(0.12 * kit::look().glow));

    let still = at_the_table(ui, moves);
    igloo_art::paint_walrus(painter, fit.pos(645.0, 625.0), fit.len(405.0), igloo_art::Walrus::Calm, still);
    // Alone, without its aura, looking at the table.
    let size = fit.len(330.0);
    let feet = buddy::standing(&dressed, fit.pos(187.0, 690.0), size);
    art::paint_buddy(painter, &dressed, feet, size, still);

    let color = kit::pal::mint();
    cloth(painter, fit, color, middle);
    let art = Rect::from_center_size(fit.pos(645.0, middle - 27.0), fit.vec(340.0, 215.0));
    pictures::igloo21(painter, art, color);
    fit.words(painter, 220.0, middle + 11.0, Align::Center, mono_bold, 16.0, 0.16, kit::accent(), 200.0, "YOU");
}

/// The points of an ellipse, closed.
fn ellipse(center: Pos2, radius: Vec2) -> Vec<Pos2> {
    const AROUND: usize = 96;
    (0..=AROUND)
        .map(|i| {
            let angle = i as f32 / AROUND as f32 * std::f32::consts::TAU;
            center + vec2(angle.cos() * radius.x, angle.sin() * radius.y)
        })
        .collect()
}

/// A line that shines.
fn neon(painter: &Painter, fit: Fit, points: Vec<Pos2>, width: f32, color: egui::Color32) {
    let strength = kit::look().glow;
    for (extra, alpha) in [(22.0, 0.05), (14.0, 0.09), (8.0, 0.16), (4.0, 0.22)] {
        painter.add(Shape::line(points.clone(), Stroke::new(fit.len(width + extra), color.gamma_multiply(alpha * strength))));
    }
    painter.add(Shape::line(points, Stroke::new(fit.len(width).max(1.0), color)));
}

/// The table: its side, and its cloth lit in the game's colour.
fn cloth(painter: &Painter, fit: Fit, color: egui::Color32, middle: f32) {
    let ground = kit::look().ground;
    let rim = color.lerp_to_gamma(kit::pal::violet().lerp_to_gamma(kit::pal::run(), 0.5), 0.5);
    let dark = ground.lerp_to_gamma(rim, 0.06);
    // The side hangs below the front half: heights from the cloth's middle.
    let at = |x: f32, down: f32| fit.pos(x, middle + down);
    let bezier = |p: [(f32, f32); 4]| {
        (0..=32).map(move |i| {
            let t = i as f32 / 32.0;
            let u = 1.0 - t;
            let along = |f: fn(&(f32, f32)) -> f32| u * u * u * f(&p[0]) + 3.0 * u * u * t * f(&p[1]) + 3.0 * u * t * t * f(&p[2]) + t * t * t * f(&p[3]);
            at(along(|p| p.0), along(|p| p.1))
        })
    };
    let mut side = vec![at(45.0, 0.0)];
    side.extend(bezier([(45.0, 20.0), (45.0, 120.0), (315.0, 205.0), (645.0, 200.0)]));
    side.extend(bezier([(645.0, 200.0), (975.0, 195.0), (1245.0, 120.0), (1245.0, 20.0)]));
    side.push(at(1245.0, 0.0));
    painter.add(Shape::convex_polygon(side.clone(), dark, Stroke::NONE));
    neon(painter, fit, side, 3.0, rim);

    // The cloth, lighter towards the back of its middle.
    let (center, radius) = (fit.pos(645.0, middle), fit.vec(600.0, HALF));
    let lit = ground.lerp_to_gamma(color, 0.17);
    let edge = ground.lerp_to_gamma(color, 0.04);
    let ring = ellipse(center, radius);
    let mut mesh = Mesh::default();
    mesh.colored_vertex(center - vec2(0.0, radius.y * 0.3), lit);
    ring.iter().for_each(|p| mesh.colored_vertex(*p, edge));
    for i in 1..ring.len() as u32 {
        mesh.add_triangle(0, i, i + 1);
    }
    painter.add(Shape::mesh(mesh));
    neon(painter, fit, ring, 4.0, color);
    painter.add(Shape::line(ellipse(center, fit.vec(545.0, HALF - 25.0)), Stroke::new(fit.len(2.0).max(1.0), color.gamma_multiply(0.35))));
}

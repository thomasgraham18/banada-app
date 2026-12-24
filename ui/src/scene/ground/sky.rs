//! The sky: its fall of colour, the stars, the moon and the aurora.

use eframe::egui::Color32;

use super::{fall, stop, Built, SKY};
use crate::{
    scene::{
        layout::{Group, Layout},
        palette::Palette,
        places::MOON,
        rng::Scatter,
    },
    sprite::hex,
};

pub(super) fn sky(out: &mut String, layout: &Layout, built: Built, p: &Palette) {
    let beside = layout.beside_units();
    let width = layout.scene.width().max(layout.map.x * layout.scale) / layout.scale;
    // Down to the mountains' feet, however much sky is added.
    let high = SKY + layout.offset(Group::Village).y;
    out.push_str(&fall("sky", 0.0, high, &[(0.0, p.sky_top), (0.6, p.sky_mid), (1.0, p.sky_low)]));
    out.push_str(&format!(r#"<rect x="{}" width="{}" height="{high}" fill="url(#sky)"/>"#, -beside, width + beside));
    stars(out, width, beside, high / SKY, p);
    if built.moon {
        moon(out, p);
    }
}

fn stars(out: &mut String, width: f32, beside: f32, tall: f32, p: &Palette) {
    // Those over the sidebar have a scatter of their own, so the others stay.
    let mut scatter = Scatter::new(8);
    for _ in 0..(55.0 * tall) as usize {
        let (x, y) = (-scatter.next() * 1300.0, scatter.next().powf(1.3) * 430.0 * tall);
        let r = scatter.between(0.5, 2.2);
        let star = star(&mut scatter, x, y, r, p);
        if x > -beside {
            out.push_str(&star);
        }
    }
    let mut scatter = Scatter::new(7);
    // As thick as on the widest drawing, however wide the picture is.
    let count = (230.0 * tall * width.max(5600.0) / 5600.0) as usize;
    for _ in 0..count {
        let x = scatter.next() * width.max(5600.0);
        let y = scatter.next().powf(1.3) * 430.0 * tall;
        let r = scatter.between(0.5, 2.2);
        // None behind the words at the top left.
        if x < 1100.0 && y > 150.0 && y < 290.0 {
            continue;
        }
        out.push_str(&star(&mut scatter, x, y, r, p));
    }
}

fn star(scatter: &mut Scatter, x: f32, y: f32, r: f32, p: &Palette) -> String {
    let color = if scatter.next() > 0.75 { p.star_violet } else { p.star };
    let opacity = scatter.between(0.25, 0.85);
    format!(r#"<circle cx="{x:.0}" cy="{y:.0}" r="{r:.1}" fill="{}" opacity="{opacity:.2}"/>"#, hex(color))
}

fn moon(out: &mut String, p: &Palette) {
    let (x, y) = (MOON.x, MOON.y);
    let halo = [stop(0.0, p.moon_halo, 0.5), stop(0.35, p.moon_halo, 0.16), stop(1.0, p.moon_halo, 0.0)].concat();
    out.push_str(&format!(
        r#"<radialGradient id="halo">{halo}</radialGradient><circle cx="{x}" cy="{y}" r="300" fill="url(#halo)"/><path d="M{} {}A70 70 0 1 0 {} {}A56 56 0 0 1 {} {}Z" fill="{}" stroke="{}" stroke-width="4"/>"#,
        x + 22.0,
        y - 67.0,
        x + 62.0,
        y + 35.0,
        x + 22.0,
        y - 67.0,
        hex(p.moon),
        hex(p.moon_edge),
    ));
}

/// A curtain: upright rays along a wavy line, blurred into one.
fn curtain(out: &mut String, scatter: &mut Scatter, line: &[(f32, f32)], fill: &str, height: f32, opacity: f32) {
    const RAYS: usize = 150;
    out.push_str(r#"<g filter="url(#soft)">"#);
    for i in 0..RAYS {
        let t = i as f32 / (RAYS - 1) as f32;
        let k = t * (line.len() - 1) as f32;
        let a = (k as usize).min(line.len() - 2);
        let along = k - a as f32;
        let eased = (1.0 - (along * std::f32::consts::PI).cos()) / 2.0;
        let x = line[a].0 + (line[a + 1].0 - line[a].0) * along;
        let y = line[a].1 + (line[a + 1].1 - line[a].1) * eased;
        let i = i as f32;
        let tall = height * (0.55 + 0.45 * (i * 0.23).sin() * (i * 0.071 + 1.0).sin() + 0.15 * scatter.next());
        let strength = opacity * (std::f32::consts::PI * t).sin().max(0.0).powf(0.6);
        out.push_str(&format!(
            r#"<rect x="{:.0}" y="{:.0}" width="34" height="{tall:.0}" fill="url(#{fill})" opacity="{strength:.3}"/>"#,
            x - 14.0,
            y - tall,
        ));
    }
    out.push_str("</g>");
}

pub(super) fn aurora(p: &Palette) -> String {
    let ramp = |id: &str, body: (Color32, f32), foot: Color32| {
        let stops = [stop(0.0, body.0, 0.0), stop(0.8, body.0, body.1), stop(1.0, foot, 0.1)].concat();
        format!(r#"<linearGradient id="{id}" x1="0" y1="0" x2="0" y2="1">{stops}</linearGradient>"#)
    };
    let mut out = ramp("mint", (p.aurora_mint, 0.55), p.aurora_mint_foot);
    out.push_str(&ramp("violet", (p.aurora_violet, 0.55), p.aurora_violet_foot));
    out.push_str(r#"<filter id="soft" x="-10%" y="-50%" width="120%" height="200%"><feGaussianBlur stdDeviation="9 14"/></filter>"#);
    let mut scatter = Scatter::new(1789);
    let low = [(1250.0, 250.0), (1700.0, 330.0), (2150.0, 210.0), (2600.0, 300.0), (3000.0, 200.0), (3500.0, 290.0)];
    curtain(&mut out, &mut scatter, &low, "mint", 260.0, 0.55);
    curtain(&mut out, &mut scatter, &[(1500.0, 190.0), (2000.0, 140.0), (2500.0, 215.0), (3100.0, 120.0)], "violet", 170.0, 0.5);
    out
}

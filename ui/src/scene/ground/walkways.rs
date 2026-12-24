//! What feet and weather leave on the ground: paths with their footprints, the
//! square, the frozen pond, drifts and sparkles.

use super::{group, Built, Growth};
use crate::{
    scene::{
        curve::Flat,
        layout::{depth, Group, Layout},
        palette::Palette,
        rng::Scatter,
        walks::{walks, Walk},
    },
    sprite::hex,
};

pub(super) fn walkways(out: &mut String, layout: &Layout, built: Built, p: &Palette) {
    paths(out, layout, built, p);
    if built.pond {
        group(out, layout.offset(Group::Yard), &pond(p));
    }
    // Somebody has just walked over to where the first snowman will go.
    if built.growth == Growth::Start {
        group(out, layout.offset(Group::Yard), &trail(p));
    }
    drifts(out, layout, p);
    sparkles(out, layout, p);
}

/// A path's outline, wider where it is nearer, and the footprints in it.
fn ribbon(walk: &Walk, tread: f32, scatter: &mut Scatter, prints: &mut String, p: &Palette) -> String {
    const PARTS: usize = 60;
    let flat = Flat::new(&walk.points);
    let length = flat.length();
    let (mut left, mut right) = (Vec::new(), Vec::new());
    for i in 0..=PARTS {
        let far = length * i as f32 / PARTS as f32;
        let at = flat.at(far);
        // The direction here, depth seen flat.
        let (from, to) = if i == PARTS { (flat.at(length - 1.0), at) } else { (at, flat.at(far + 1.0)) };
        let (tx, ty) = (to.x - from.x, (to.y - from.y) / 0.33);
        let m = tx.hypot(ty).max(f32::EPSILON);
        let i = i as f32;
        let half = walk.width * depth(at.y) / 2.0 * tread * (1.0 + 0.06 * (i * 0.33).sin() + 0.03 * (i * 0.71).sin());
        let (ox, oy) = (-ty / m * half, tx / m * half * 0.33);
        left.push(format!("{:.1} {:.1}", at.x + ox, at.y + oy));
        right.push(format!("{:.1} {:.1}", at.x - ox, at.y - oy));
        for _ in 0..2 {
            let u = (scatter.next() - 0.5) * 1.3;
            let s = depth(at.y);
            let (x, y) = (at.x + ox * u + scatter.next() * 10.0, at.y + oy * u + scatter.next() * 10.0);
            prints.push_str(&format!(
                r#"<ellipse cx="{x:.0}" cy="{y:.0}" rx="{:.1}" ry="{:.1}" fill="{}"/><path d="M{:.1} {:.1}q{:.1} {:.1} {:.1} 0" stroke="{}" stroke-width="1.6" fill="none"/>"#,
                8.0 * s,
                4.5 * s,
                hex(p.print),
                x - 8.0 * s,
                y + 3.0 * s,
                8.0 * s,
                4.0 * s,
                16.0 * s,
                hex(p.print_rim),
            ));
        }
    }
    right.reverse();
    format!("M{}L{}Z", left.join("L"), right.join("L"))
}

/// Paths and the square, in three layers: the dug edge, its lit rim, the tread.
fn paths(out: &mut String, layout: &Layout, built: Built, p: &Palette) {
    let mut scatter = Scatter::new(4321);
    let mut prints = String::new();
    let ribbons: Vec<String> =
        walks(layout, built.harbour_path).iter().map(|w| ribbon(w, built.growth.tread(), &mut scatter, &mut prints, p)).collect();
    let square = layout.in_map(Group::Village, 1790.0, 900.0);
    let half = built.growth.square();
    let disc = |dy: f32, rx: f32, color| {
        format!(r#"<ellipse cx="{}" cy="{}" rx="{rx}" ry="{}" fill="{}"/>"#, square.x, square.y + dy, rx * 0.3, hex(color))
    };
    let all = |color, more: &str| -> String {
        ribbons
            .iter()
            .map(|d| format!(r#"<path d="{d}" fill="{c}" stroke="{c}" stroke-linejoin="round" {more}/>"#, c = hex(color)))
            .collect()
    };
    out.push_str(&disc(-6.0, half, p.path_edge));
    out.push_str(&all(p.path_edge, r#"stroke-width="6" transform="translate(0 -5)""#));
    out.push_str(&disc(4.0, half, p.path_rim));
    out.push_str(&all(p.path_rim, r#"stroke-width="5" transform="translate(0 3)""#));
    out.push_str(&disc(0.0, half - 2.0, p.path));
    out.push_str(&all(p.path, r#"stroke-width="1""#));
    out.push_str(&prints);
}

/// Twelve footprints from the igloo's path, left and right in turn.
fn trail(p: &Palette) -> String {
    const STEPS: usize = 12;
    let (from, bend, to) = ((640.0, 1050.0), (480.0, 1150.0), (400.0, 1190.0));
    (0..STEPS)
        .map(|i| {
            let t = i as f32 / (STEPS - 1) as f32;
            let u = 1.0 - t;
            let at = |a: f32, b: f32, c: f32| u * u * a + 2.0 * u * t * b + t * t * c;
            let (x, y) = (at(from.0, bend.0, to.0), at(from.1, bend.1, to.1));
            let s = depth(y);
            let y = y + if i % 2 == 1 { 9.0 } else { -9.0 } * s;
            format!(
                r#"<ellipse cx="{x:.0}" cy="{y:.0}" rx="{:.1}" ry="{:.1}" fill="{}"/><path d="M{:.1} {:.1}q{:.1} {:.1} {:.1} 0" stroke="{}" stroke-width="2" fill="none"/>"#,
                10.0 * s,
                4.6 * s,
                hex(p.stakes_hole),
                x - 10.0 * s,
                y + 3.0 * s,
                10.0 * s,
                5.0 * s,
                20.0 * s,
                hex(p.stakes_rim),
            )
        })
        .collect()
}

fn pond(p: &Palette) -> String {
    let ice = "M60 1400C80 1330 300 1310 480 1318C660 1326 760 1320 900 1322C1060 1326 1130 1360 1120 1400C1110 1450 980 1470 900 1480H120C70 1470 50 1440 60 1400Z";
    format!(
        r#"<g transform="translate(0 -22)"><path d="{ice}" fill="{}" transform="translate(0 -8)"/><path d="{ice}" fill="{}" stroke="{edge}" stroke-width="4"/><g stroke="{edge}" stroke-width="4" stroke-linecap="round" fill="none" opacity=".55"><path d="M700 1350l60 -8M690 1368l110 -12M1000 1350l54 6M130 1385l40 -14M1040 1420l36 -16"/></g></g>"#,
        hex(p.pond_face),
        hex(p.pond),
        edge = hex(p.pond_edge),
    )
}

/// Low drifts over open snow, drawn flat as the rest.
fn drifts(out: &mut String, layout: &Layout, p: &Palette) {
    #[rustfmt::skip]
    const AT: [(f32, f32); 21] = [
        (420.0, 640.0), (720.0, 600.0), (880.0, 700.0), (180.0, 730.0), (600.0, 740.0), (1010.0, 820.0), (1780.0, 600.0),
        (1930.0, 745.0), (1660.0, 730.0), (2240.0, 1290.0), (2060.0, 1330.0), (2480.0, 1330.0), (2760.0, 1370.0),
        (1420.0, 1230.0), (1480.0, 1380.0), (3080.0, 1400.0), (1990.0, 1010.0), (2560.0, 980.0), (1180.0, 890.0),
        (640.0, 900.0), (2660.0, 1290.0),
    ];
    let mut scatter = Scatter::new(88);
    let mut spots: Vec<(f32, f32)> = AT.to_vec();
    let sky = layout.lift;
    // A tall picture has more open snow below.
    if layout.between.0 == 1 {
        for _ in 0..9 {
            spots.push((
                1500.0 + scatter.next() * (layout.map.x - 1600.0),
                1450.0 + scatter.next() * (layout.map.y - sky - 1500.0),
            ));
        }
    }
    for (x, y) in spots {
        let w = 150.0 * depth(y) * scatter.between(0.7, 1.6);
        let y = y + sky;
        let crest = format!("M{} {y}Q{} {} {} {}", x - w, x - w * 0.3, y - w * 0.2, x + w * 0.2, y - w * 0.08);
        out.push_str(&format!(
            r#"<path d="{crest}T{} {y}Q{} {} {} {y}Z" fill="{}" opacity=".3"/><path d="{crest}" stroke="{}" stroke-width="2.5" fill="none" opacity=".4" stroke-linecap="round"/>"#,
            x + w,
            x + w * 0.2,
            y + w * 0.02,
            x - w,
            hex(p.drift),
            hex(p.drift_edge),
        ));
    }
}

fn sparkles(out: &mut String, layout: &Layout, p: &Palette) {
    let mut scatter = Scatter::new(300);
    for _ in 0..150 {
        let x = scatter.next() * layout.map.x;
        let y = 560.0 + layout.lift + scatter.next() * (layout.map.y - 600.0 - layout.lift);
        let r = scatter.between(2.0, 6.0);
        out.push_str(&format!(
            r#"<path d="M{:.0} {y:.0}H{:.0}M{x:.0} {:.0}V{:.0}" stroke="{}" stroke-width="1.6" opacity="{:.2}"/>"#,
            x - r,
            x + r,
            y - r,
            y + r,
            hex(p.sparkle),
            scatter.between(0.2, 0.7),
        ));
    }
}

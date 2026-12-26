//! What feet dig in the ground, for the plan of it: paths, the square and the
//! frozen pond.

use super::{group, Built};
use crate::scene::{
    curve::Flat,
    layout::{depth, Group, Layout},
    walks::{walks, Walk},
};

/// A path's outline, wider where it is nearer.
fn ribbon(walk: &Walk, tread: f32) -> String {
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
    }
    right.reverse();
    format!("M{}L{}Z", left.join("L"), right.join("L"))
}

/// Paths and the square, all of one colour, and the pond in another.
pub(super) fn walkways(out: &mut String, layout: &Layout, built: Built, path: &str, pond: &str) {
    let square = layout.in_map(Group::Village, 1790.0, 900.0);
    let half = built.growth.square();
    out.push_str(&format!(r#"<ellipse cx="{}" cy="{}" rx="{half}" ry="{}" fill="{path}"/>"#, square.x, square.y, half * 0.3));
    for walk in walks(layout, built.harbour_path) {
        let d = ribbon(&walk, built.growth.tread());
        out.push_str(&format!(r#"<path d="{d}" fill="{path}" stroke="{path}" stroke-width="10" stroke-linejoin="round"/>"#));
    }
    if built.pond {
        let ice = "M60 1400C80 1330 300 1310 480 1318C660 1326 760 1320 900 1322C1060 1326 1130 1360 1120 1400C1110 1450 980 1470 900 1480H120C70 1470 50 1440 60 1400Z";
        let ice = format!(r#"<path d="{ice}" fill="{pond}" stroke="{pond}" stroke-width="4" transform="translate(0 -22)"/>"#);
        group(out, layout.offset(Group::Yard), &ice);
    }
}

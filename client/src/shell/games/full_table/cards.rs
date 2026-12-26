//! A card as the drawing has it (`cardHtml` and `.card`): rank and suit in
//! lines, or the violet back with its igloo.

use banada_ui as kit;
use banada_ui::camos::{self, Camo, Part};
use banada_ui::decks::{self, Look};
use banada_core::blackjack::Card;
use eframe::egui::{self, epaint::Shadow, pos2, vec2, Painter, Pos2, Rect, Shape, Stroke, StrokeKind};

use super::draw::{self, ink, rgb, rgba};

/// Snowflake, fish, moon, star, in a box of 24.
const SUITS: [&str; 4] = [
    "M12 2V22M3.3 7L20.7 17M3.3 17L20.7 7M9 3.5L12 6.5L15 3.5M9 20.5L12 17.5L15 20.5",
    "M2 12Q9 4 16 12L22 7V17L16 12Q9 20 2 12Z",
    "M15 3Q5 5 5 13Q6 21 14 21.5Q19 21 20.5 17Q12 18 11.5 11Q11.5 6 15 3Z",
    "M12 2.5L14.8 9L21.8 9.6L16.5 14.2L18.1 21L12 17.4L5.9 21L7.5 14.2L2.2 9.6L9.2 9Z",
];

/// How far the next card lies over this one.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub(in crate::shell::games) enum Cover {
    #[default]
    No,
    /// Part of it: the suit shows small on what is left.
    Under,
    /// Most of it: a "10" is squeezed too.
    Tight,
}

impl Cover {
    /// Card `i` of a fan.
    pub fn of(fan: &super::Fan, i: usize) -> Cover {
        match () {
            _ if fan.tight(i) => Cover::Tight,
            _ if fan.under(i) => Cover::Under,
            _ => Cover::No,
        }
    }
}

/// A card filling `rect` (points), `s` points a unit; `None`: face down.
/// `camo`: the whole back, or on a face the band round its edge.
pub(in crate::shell::games) fn shapes(painter: &Painter, rect: Rect, s: f32, face: Option<Card>, cover: Cover, camo: Option<Camo>) -> Vec<Shape> {
    let corners = [rect.left_top(), rect.right_top(), rect.left_bottom()];
    let w = rect.width() / s;
    // The corners of `border-radius: 9%/6.5%`, which come out round.
    let corner = rect.width() * 0.09;
    let shadow = Shadow { offset: [0, (5.0 * s).round() as i8], blur: (10.0 * s).round() as u8, spread: 0, color: rgba(0x0206_158c) };
    let (fill, edge) = if face.is_some() { (rgb(0x0b1230), rgb(0x8893bf)) } else { (rgb(0x0d1034), ink::VIOLET) };
    let mut out: Vec<Shape> = vec![
        shadow.as_shape(rect, corner).into(),
        Shape::rect_filled(rect, corner, fill),
        Shape::rect_stroke(rect, corner, Stroke::new(1.5 * s, edge), StrokeKind::Inside),
    ];
    // Inside the border, in points from its corner.
    let inside = rect.shrink(1.5 * s);
    let (iw, ih) = (inside.width(), inside.height());
    let Some(card) = face else {
        if let Some(back) = camo.and_then(|c| camos::on(painter.ctx(), c, Part::Back, corners)) {
            // The camo is the whole back: nothing of the plain one under it.
            out.truncate(1);
            out.push(back);
            return out;
        }
        let k = iw * 0.72 / 60.0;
        let at = inside.min + vec2(iw * 0.14, ih * 0.28);
        let p = |x: f32, y: f32| at + vec2(x, y) * k;
        let dome = |x: f32, y: f32, r: f32| draw::arc(p(x, y), r * k, r * k, std::f32::consts::PI, std::f32::consts::TAU, 24);
        let mut door = vec![p(31.0, 32.0)];
        door.extend(dome(37.0, 28.0, 6.0));
        door.push(p(43.0, 32.0));
        let lines = vec![dome(30.0, 32.0, 22.0), vec![p(4.0, 32.0), p(56.0, 32.0)], door];
        out.extend(lines.into_iter().map(|line| Shape::line(line, Stroke::new(1.6 * k, ink::VIOLET))));
        return out;
    };
    let rank = if card.face() == "T" { "10" } else { card.face() };
    let size = w * 0.44 * s;
    let squeeze = if cover == Cover::Tight && rank == "10" { 0.55 } else { 1.0 };
    let galley = painter.layout_job(kit::spaced_job(rank, kit::text_strong(size), ink::WARM, -0.04));
    // Line height 1: the line's middle is half the size under its top.
    let at = inside.min + vec2(iw * 0.09, ih * 0.06 + size / 2.0 - galley.size().y / 2.0);
    if squeeze < 1.0 {
        let text = Shape::galley(at, galley, ink::WARM);
        for mut mesh in draw::tessellate(painter, vec![text]) {
            for v in &mut mesh.vertices {
                v.pos.x = at.x + (v.pos.x - at.x) * squeeze;
            }
            out.push(Shape::mesh(mesh));
        }
    } else {
        out.push(Shape::galley(at, galley, ink::WARM));
    }
    if cover == Cover::No {
        let side = iw * 0.44;
        let corner_of = pos2(inside.right() - iw * 0.09 - side, inside.bottom() - ih * 0.07 - side);
        out.extend(suit(corner_of, side, card.suit()));
    } else {
        out.extend(suit(inside.min + vec2(iw * 0.10, ih * 0.41), iw * 0.30, card.suit()));
    }
    out.extend(camo.and_then(|c| camos::on(painter.ctx(), c, Part::Band, corners)));
    out
}

/// A card of a deck (or the bought back), which keeps its own drawing, moved
/// as `xf` says (its sprite turns round the middle of its foot). `false`: the
/// plain card, which `shapes` draws.
pub(super) fn themed(painter: &Painter, rect: Rect, xf: draw::Xf, look: &Look, face: Option<Card>, cover: Cover) -> bool {
    let covered = cover != Cover::No;
    if look.deck.is_none() && (face.is_some() || !look.aurora && look.camo.is_none()) {
        return false;
    }
    // Turned slowly: drawn flat where it lies, then bent.
    if xf.depth > 0.0 {
        let layer = painter.layer_id();
        let next = || painter.ctx().graphics(|g| g.get(layer).map_or(0, |list| list.next_idx().0));
        let from = next();
        let pose = kit::sprite::Pose { alpha: xf.alpha, ..Default::default() };
        match face {
            Some(card) => decks::paint_face_covered(painter, rect, look, card.face(), card.suit(), covered, pose),
            None => decks::paint_back(painter, rect, look, pose),
        };
        let to = next();
        painter.ctx().graphics_mut(|g| {
            for i in from..to {
                g.entry(layer).mutate_shape(egui::layers::ShapeIdx(i), |s| {
                    if let Shape::Mesh(mesh) = &mut s.shape {
                        draw::bend(std::sync::Arc::make_mut(mesh), xf);
                    }
                });
            }
        });
        return true;
    }
    // Stretched by the pose, so the card is drawn once and not at every width
    // of its turning over.
    let scale = xf.scale.abs();
    let middle = xf.point(rect.center());
    // (The same as under its middle, unless it leans.)
    let foot = xf.point(rect.center_bottom());
    let at = Rect::from_min_size(foot - vec2(rect.width() / 2.0, rect.height()), rect.size());
    let pose = kit::sprite::Pose { angle: xf.angle, scale, alpha: xf.alpha, ..Default::default() };
    match face {
        Some(card) => decks::paint_face_covered(painter, at, look, card.face(), card.suit(), covered, pose),
        None => decks::paint_back(painter, at, look, pose),
    };
    // A hand out of play is darkened and stays solid: nothing shows through.
    if xf.light < 1.0 {
        let shade = eframe::egui::Color32::from_rgba_unmultiplied(7, 11, 31, (130.0 * xf.alpha) as u8);
        painter.rect_filled(Rect::from_center_size(middle, rect.size() * scale), rect.width() * scale.x * 0.09, shade);
    }
    true
}

/// A suit in a box `side` points across from `at`.
fn suit(at: Pos2, side: f32, which: u8) -> Vec<Shape> {
    let k = side / 24.0;
    let color = [ink::CYAN, ink::MINT, ink::VIOLET, ink::AMBER][usize::from(which.min(3))];
    let p = |x: f32, y: f32| at + vec2(x, y) * k;
    let mut out = draw::round_lines(draw::path(SUITS[usize::from(which.min(3))], p), 2.0 * k, color);
    if which == 1 {
        out.push(draw::closed(draw::ellipse(p(6.5, 11.5), k, k), 2.0 * k, color));
    }
    out
}

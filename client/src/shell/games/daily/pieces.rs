//! What the hands of the day's screens share: who somebody is, their buddy, the
//! won / lost / even square and the crown.

use banada_core::buddy::Friend;
use banada_ui::{
    self as kit,
    buddy::{self as art, Dressed},
};
use eframe::egui::{self, epaint::Vertex, pos2, vec2, Color32, Mesh, Painter, Pos2, Rect, Shape, Stroke, StrokeKind, Vec2};

use crate::{
    services::settings::Settings,
    shell::{
        buddy::{self, lineup},
        games::full_table::ink,
    },
};

/// Somebody on the board: the player, or a friend of the lineup.
pub(super) struct Face {
    pub buddy: Dressed,
    pub pal: String,
    pub owner: String,
}

/// A key nobody knows is left out.
pub(super) fn face(key: &str, me: &str, settings: &Settings, friends: &[Friend]) -> Option<Face> {
    if key == me {
        return Some(Face { buddy: buddy::of(settings), pal: settings.buddy.name.clone(), owner: "You".into() });
    }
    let f = friends.iter().find(|f| f.key == key)?;
    Some(Face { buddy: Dressed::from_card(&f.card), pal: f.card.name.clone(), owner: lineup::owner(f).to_owned() })
}

/// A buddy standing with its feet at `foot`, `size` points for a grown one.
/// `flip`: it looks the other way.
pub(super) fn stand(painter: &Painter, d: &Dressed, foot: Pos2, size: f32, flip: bool) {
    let size = size * (0.5 + 0.5 * d.relative_size().min(1.0));
    let pose = kit::sprite::Pose { flip, ..Default::default() };
    art::paint_buddy(painter, d, buddy::standing(d, foot, size), size, pose);
}

/// Won, lost or even as a square `side` points wide; a dot for a hand that
/// wasn't played. `corner`: how round, in points.
pub(super) fn mark(painter: &Painter, at: Pos2, side: f32, corner: f32, gain: Option<i64>) {
    let rect = Rect::from_center_size(at, Vec2::splat(side));
    let edge = Color32::from_rgb(0x69, 0x74, 0x9f);
    let line = (side / 10.0).max(1.0);
    match gain {
        None => {
            painter.circle_filled(at, (side / 8.0).max(1.0), edge);
        }
        Some(1..) => {
            painter.rect_filled(rect, corner, ink::MINT);
        }
        Some(gain) => {
            let color = if gain == 0 { ink::WARM } else { edge };
            painter.rect_stroke(rect, corner, Stroke::new(line, color), StrokeKind::Inside);
        }
    }
}

/// Yesterday's winner's crown, `wide` points, its top left at `at`.
pub(super) fn crown(painter: &Painter, at: Pos2, wide: f32) {
    let k = wide / 40.0;
    let p = |x: f32, y: f32| at + vec2(x, y) * k;
    let edge = [p(4.0, 25.0), p(2.0, 7.0), p(12.0, 14.0), p(20.0, 2.0), p(28.0, 14.0), p(38.0, 7.0), p(36.0, 25.0)];
    // Not convex: a fan from the jewel, which sees every point.
    let jewel = p(20.0, 19.0);
    let vertex = |pos| Vertex { pos, uv: egui::epaint::WHITE_UV, color: ink::AMBER };
    let vertices = std::iter::once(jewel).chain(edge).map(vertex).collect();
    let n = edge.len() as u32;
    let indices = (0..n).flat_map(|i| [0, 1 + i, 1 + (i + 1) % n]).collect();
    painter.add(Shape::mesh(Mesh { indices, vertices, texture_id: Default::default() }));
    painter.add(Shape::closed_line(edge.to_vec(), Stroke::new(2.5 * k, Color32::from_rgb(0x1a, 0x21, 0x50))));
    painter.circle_filled(jewel, 3.0 * k, ink::CORAL);
}

/// A chip pile's box is 100 wide and 86 high; its lowest chip's face sits at
/// (50, 40) of it.
pub(super) fn chips_at(left: f32, middle: f32, wide: f32) -> Pos2 {
    pos2(left + wide / 2.0, middle - wide * 0.86 / 2.0 + wide * 0.4)
}

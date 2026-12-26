//! Decks fanned out and chips in piles, as they lie in a slot and on the stage.

use banada_ui::{
    camos::{self, Camo},
    chip_sets::ChipSet,
    decks::{self, Deck, Look},
    sprite::Pose,
};

use super::*;
use crate::shell::games::full_table::chips;

/// The player's cards as they would be with `deck`, their camo off so that
/// the deck shows whole.
pub(super) fn look(desk: &Desk, deck: Option<Deck>) -> Look {
    Look { deck, camo: None, court: Some(desk.dressed()), ..desk.card_look() }
}

/// The plain cards with `camo` on them.
pub(super) fn camo_look(desk: &Desk, camo: Option<Camo>) -> Look {
    Look { deck: None, camo, aurora: false, ..desk.card_look() }
}

/// `n` cards of `look` in a fan filling the middle of `rect`.
pub(super) fn fan(painter: &Painter, rect: Rect, look: &Look, faces: &[(&str, u8)]) {
    // A camo's back is its picture: it stands clear of the faces, and two
    // faces are enough to show the band.
    let ends;
    let faces = match faces {
        [first, .., last] if look.camo.is_some() => {
            ends = [*first, *last];
            &ends[..]
        }
        all => all,
    };
    let n = faces.len() + 1;
    let apart = if look.camo.is_some() && faces.len() > 1 { 0.5 } else { 0.0 };
    let tall = (rect.height() * 0.93).min(rect.width() / (0.55 * n as f32 + 0.8 + apart) * igloo_art::CARD.y / igloo_art::CARD.x);
    let size = vec2(tall * igloo_art::CARD.x / igloo_art::CARD.y, tall);
    let middle = (n - 1) as f32 / 2.0;
    for i in 0..n {
        let off = i as f32 - middle;
        let clear = if i == 0 { -apart / 2.0 } else { apart / 2.0 };
        let at = rect.center() + vec2((off * 0.55 + clear) * size.x, off * off * size.y * 0.025);
        let card = Rect::from_center_size(at, size);
        let pose = Pose { angle: off * 0.1, ..Default::default() };
        match i.checked_sub(1) {
            None => {
                if !decks::paint_back(painter, card, look, pose) {
                    igloo_art::paint_card_back(painter, card, false, pose);
                }
            }
            Some(face) => {
                let (rank, suit) = faces[face];
                if !decks::paint_face(painter, card, look, rank, suit, pose) {
                    plain_face(painter, card, rank, suit, pose, look.camo.is_none());
                    if let Some(camo) = look.camo {
                        camos::paint_band(painter, card, camo, pose);
                    }
                }
            }
        }
    }
}

/// A plain card, tilted as a picture can be.
fn plain_face(painter: &Painter, card: Rect, rank: &str, suit: u8, pose: Pose, edged: bool) {
    let turn = egui::emath::Rot2::from_angle(pose.angle);
    let foot = card.center_bottom();
    let place = |p: egui::Pos2| foot + turn * (p - foot);
    // Round cornered, so that nothing square shows past a camo's frame.
    let round = card.width() * 7.0 / 84.0;
    let inner = card.shrink(round);
    let mut corners = Vec::new();
    for (i, about) in [inner.left_top(), inner.right_top(), inner.right_bottom(), inner.left_bottom()].into_iter().enumerate() {
        for step in 0..=6 {
            let a = (i as f32 + 2.0 + step as f32 / 6.0) * std::f32::consts::FRAC_PI_2;
            corners.push(place(about + egui::Vec2::angled(a) * round));
        }
    }
    // A camo's band is its own edge.
    let edge = if edged { Stroke::new((card.width() * 0.016).max(1.3), kit::pal::muted()) } else { Stroke::NONE };
    painter.add(egui::Shape::convex_polygon(corners, kit::look().ground, edge));
    let galley = painter.layout_no_wrap(rank.to_owned(), text_strong(card.width() * 0.4), kit::pal::warm_white());
    let at = place(card.min + vec2(0.1, 0.04) * card.width());
    painter.add(egui::epaint::TextShape::new(at, galley, kit::pal::warm_white()).with_angle(pose.angle));
    let side = card.width() * 0.46;
    let spot = Rect::from_center_size(place(card.max - Vec2::splat(side * 0.68)), Vec2::splat(side));
    igloo_art::paint_suit(painter, spot, suit);
}

/// `n` piles of `set` side by side, filling the middle of `rect`, the big chip
/// last. `camo` on them, and not the one they play with.
pub(super) fn piles(painter: &Painter, rect: Rect, set: Option<ChipSet>, camo: Option<Camo>, colors: &[&[usize]]) {
    let worn = camos::chips(painter.ctx());
    camos::set_chips(painter.ctx(), camo);
    let n = colors.len() as f32;
    let d = (rect.width() / (n * 1.12)).min(rect.height() * 0.84);
    for (i, pile) in colors.iter().enumerate() {
        let at = rect.center() + vec2((i as f32 - (n - 1.0) / 2.0) * d * 1.12, d * 0.12);
        painter.extend(chips::pile(painter, set, at, d, false, pile, ""));
    }
    camos::set_chips(painter.ctx(), worn);
}

//! The Cards tab: the decks on their shelves and the one looked at, fanned out
//! on the stage. The first is the plain cards everybody has.

use banada_ui::decks::{self, Deck, Look};

use super::*;
use crate::games::decks as rules;

/// What is on the shelves: the plain cards, then the decks.
fn all() -> Vec<Option<Deck>> {
    [None].into_iter().chain(Deck::ALL.map(Some)).collect()
}

fn name(deck: Option<Deck>) -> &'static str {
    deck.map_or("Plain cards", Deck::label)
}

/// The player's cards as they would be with `deck`.
fn look(desk: &Desk, deck: Option<Deck>) -> Look {
    Look { deck, court: Some(desk.dressed()), ..desk.card_look() }
}

/// `n` cards of `look` in a fan filling the middle of `rect`.
fn fan(painter: &Painter, rect: Rect, look: &Look, faces: &[(&str, u8)]) {
    let n = faces.len() + 1;
    let tall = (rect.height() * 0.62).min(rect.width() / (0.55 * n as f32 + 1.2) * igloo_art::CARD.y / igloo_art::CARD.x);
    let size = vec2(tall * igloo_art::CARD.x / igloo_art::CARD.y, tall);
    let middle = (n - 1) as f32 / 2.0;
    for i in 0..n {
        let off = i as f32 - middle;
        let at = rect.center() + vec2(off * size.x * 0.55, off * off * size.y * 0.025);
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
                    plain_face(painter, card, rank, suit, pose);
                }
            }
        }
    }
}

/// A plain card, tilted as a picture can be.
fn plain_face(painter: &Painter, card: Rect, rank: &str, suit: u8, pose: Pose) {
    let turn = egui::emath::Rot2::from_angle(pose.angle);
    let foot = card.center_bottom();
    let place = |p: egui::Pos2| foot + turn * (p - foot);
    let corners = [card.left_top(), card.right_top(), card.right_bottom(), card.left_bottom()].map(place);
    painter.add(egui::Shape::convex_polygon(corners.to_vec(), kit::look().ground, Stroke::new((card.width() * 0.016).max(1.3), kit::pal::muted())));
    let galley = painter.layout_no_wrap(rank.to_owned(), text_strong(card.width() * 0.4), kit::pal::warm_white());
    let at = place(card.min + vec2(0.1, 0.04) * card.width());
    painter.add(egui::epaint::TextShape::new(at, galley, kit::pal::warm_white()).with_angle(pose.angle));
    let side = card.width() * 0.46;
    let spot = Rect::from_center_size(place(card.max - Vec2::splat(side * 0.68)), Vec2::splat(side));
    igloo_art::paint_suit(painter, spot, suit);
}

impl Market {
    pub(super) fn deck_shelves(&mut self, ui: &mut egui::Ui, sheet: &Sheet, at: Columns, desk: &Desk, y: f32, lowest: f32) -> f32 {
        let decks = all();
        let save = desk.igloo.get();
        let goods: Vec<goods::Good> = decks
            .iter()
            .map(|&deck| {
                let state = if save.deck == deck {
                    goods::State::InUse
                } else if deck.is_none_or(|d| rules::owns(save, d)) {
                    goods::State::Yours
                } else {
                    let price = deck.map_or(Shells::ZERO, rules::price);
                    goods::State::Price { words: price.short(), can: save.shells >= price, back: false }
                };
                let look = look(desk, deck);
                let art = Box::new(move |painter: &Painter, rect: Rect| fan(painter, rect.expand2(vec2(0.0, rect.height() * 0.18)), &look, &[("K", 1)]));
                goods::Good { name: name(deck), state, art }
            })
            .collect();
        let chosen = decks.iter().position(|d| *d == self.deck);
        let (columns, height) = goods::shape(sheet, at, decks.len(), false);
        let tall = goods::tall(decks.len(), columns, height);
        let top = y + ((lowest - y - tall) / 2.0).max(0.0);
        if let Some(i) = goods::shelves(ui, sheet.fit, 0.0, top, at.left, columns, height, &goods, chosen) {
            (self.deck, self.reveal) = (decks[i], true);
        }
        top + tall
    }

    pub(super) fn deck_stage(&mut self, ui: &mut egui::Ui, fit: Fit, place: (f32, f32, f32, f32), desk: &mut Desk) -> f32 {
        let deck = self.deck;
        let save = desk.igloo.get();
        let used = save.deck == deck;
        let toggle = match (deck, used) {
            (Some(_), true) => "Back to plain cards",
            (None, true) => "In use",
            _ => "Play with these",
        };
        let subject = aside::Subject {
            name: name(deck),
            words: deck.map_or("The ones everybody starts with.", Deck::about),
            thing: None,
            owned: deck.is_none_or(|d| rules::owns(save, d)),
            on_stall: true,
            price: deck.map_or(Shells::ZERO, rules::price),
            toggle,
            floe: false,
        };
        let look = look(desk, deck);
        let (bottom, act) = aside::show(ui, fit, place, desk, &subject, None, |_, painter, rect, _| fan(painter, rect, &look, &[("A", 0), ("J", 1), ("Q", 2), ("K", 3)]));
        match (act, deck) {
            (Some(aside::Act::Buy), Some(deck)) => {
                desk.igloo.update(|s| rules::buy(s, deck));
            }
            (Some(aside::Act::Toggle), _) => desk.igloo.update(|s| rules::play_with(s, if used { None } else { deck })),
            _ => {}
        }
        bottom
    }
}

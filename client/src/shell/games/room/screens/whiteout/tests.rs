//! Where everything stands, and the screen frame by frame.

use std::collections::HashSet;

use banada_core::games_cards::{Card, Face, Move, View};
use eframe::egui::{pos2, vec2, Rect};

use super::{layout, Asking, Layout, Whiteout};

/// The page's room in windows from the smallest to an ultrawide.
const PAGES: [(f32, f32); 6] = [(960.0, 624.0), (1280.0, 764.0), (1920.0, 1044.0), (2560.0, 1404.0), (3440.0, 1404.0), (900.0, 1300.0)];

#[test]
fn seats_and_hand_stay_inside_the_window() {
    for (w, h) in PAGES {
        let at = Layout::new(Rect::from_min_size(pos2(0.0, 36.0), vec2(w, h)));
        let page = at.places.page().expand(0.5);
        let inside = |r: Rect, what: &str| assert!(page.contains_rect(r), "{what} at {w} by {h}: {r:?} outside {page:?}");
        for players in 2..=6 {
            let order = layout::order(players - 1);
            assert_eq!(order.len(), players - 1);
            assert_eq!(order.iter().collect::<HashSet<_>>().len(), order.len(), "two in one seat");
            for &slot in order {
                let s = at.seat(slot);
                // The drawing's box has air round the buddy: this is what is drawn.
                let drawn = s.size * 0.76;
                inside(Rect::from_min_max(s.foot - vec2(drawn / 2.0, drawn), s.foot + vec2(drawn / 2.0, 0.0)), "buddy");
                inside(Rect::from_center_size(s.cards, vec2(at.p(96.0, 65.0), at.p(70.0, 48.0))), "fan");
                // Their two lines of words and a clock.
                if !s.mid {
                    inside(Rect::from_min_size(s.foot + vec2(0.0, 4.0), vec2(0.0, at.p(62.0, 52.0))), "name");
                    assert!(s.foot.x >= 30.0 && s.foot.x <= at.places.vw - 30.0, "no room for a name at {w} by {h}");
                }
            }
        }
        for held in 1..=25 {
            let first = at.hand(held, 0);
            let last = at.hand(held, held - 1);
            inside(first.translate(vec2(0.0, -at.raise().1)), "first card");
            inside(last, "last card");
            // Centred, and each shows enough of itself to be read and pressed.
            assert!(((first.left() + last.right()) / 2.0 - at.places.cx).abs() < 0.01);
            if held > 1 {
                let step = at.hand(held, 1).left() - first.left();
                assert!(step >= first.width() * 0.24, "{held} cards at {w} by {h}: {step}");
                assert!(last.right() - first.left() <= at.p(800.0, 540.0) + 0.01);
            }
        }
        let (pile, top) = at.pile_and_top(true);
        inside(Layout::card(pile, at.middle_wide()), "pile");
        inside(Layout::card(top, at.middle_wide()), "top card");
        inside(Rect::from_min_size(pos2(at.places.cx - 100.0, at.act()), vec2(200.0, at.p(80.0, 62.0))), "button");
        let (foot, size) = at.me();
        inside(Rect::from_min_max(foot - vec2(size / 2.0, size * 0.91), pos2(foot.x + size / 2.0, foot.y)), "your buddy");
    }
}

fn number(colour: u8, n: u8) -> Card {
    Card { colour: Some(colour), face: Face::Number(n) }
}

const WILD: Card = Card { colour: None, face: Face::Sky };
const SLED: Card = Card { colour: None, face: Face::SledSwap };

fn view(hand: &[Card]) -> View {
    View { hand: hand.to_vec(), top: Some(number(2, 4)), colour: 2, counts: vec![hand.len(), 5], ..View::default() }
}

#[test]
fn a_card_is_lifted_and_a_second_press_plays_it() {
    let mut screen = Whiteout::default();
    let v = view(&[number(2, 7), number(0, 1)]);
    assert_eq!(screen.press(&v, number(2, 7), 0.0), None);
    assert_eq!(screen.lifted, Some(number(2, 7)));
    assert_eq!(screen.press(&v, number(2, 7), 0.1), Some(Move::Play { card: number(2, 7), colour: None, with: None }));
    // One that doesn't fit shakes and stays down.
    assert_eq!(screen.press(&v, number(0, 1), 0.2), None);
    assert_eq!(screen.lifted, Some(number(2, 7)));
    assert!(screen.moving.nudged.is_some());
}

#[test]
fn a_card_with_every_colour_asks_for_one_and_a_sled_swap_for_who() {
    let mut screen = Whiteout::default();
    let v = view(&[WILD, SLED]);
    screen.press(&v, WILD, 0.0);
    assert_eq!(screen.press(&v, WILD, 0.1), None);
    assert_eq!(screen.asking, Some(Asking::Colour));
    assert_eq!(screen.colour(&v, 1), Some(Move::Play { card: WILD, colour: Some(1), with: None }));
    screen.asking = None;
    screen.press(&v, SLED, 0.2);
    screen.press(&v, SLED, 0.3);
    assert_eq!(screen.colour(&v, 3), None);
    assert_eq!(screen.asking, Some(Asking::Partner(3)));
    // Going out with it, there is nobody to swap with.
    let last = view(&[SLED]);
    assert_eq!(screen.colour(&last, 3), Some(Move::Play { card: SLED, colour: Some(3), with: None }));
}

#[test]
fn a_drawn_card_is_lifted_and_nothing_is_kept_off_turn() {
    let mut screen = Whiteout::default();
    let mut v = view(&[number(2, 7), number(2, 1)]);
    v.drawn = Some(number(2, 1));
    screen.tidy(&v, true);
    assert_eq!(screen.lifted, Some(number(2, 1)));
    screen.tidy(&v, false);
    assert_eq!(screen.lifted, None);
}

#[test]
fn only_what_arrives_later_moves() {
    let mut screen = Whiteout::default();
    let mut v = view(&[number(2, 7)]);
    v.pile = 80;
    screen.arrivals(&v, 1.0, true);
    assert!(screen.moving.drawn.is_empty() && screen.moving.played.is_none());
    v.pile = 79;
    v.hand.push(number(2, 7));
    screen.arrivals(&v, 2.0, true);
    assert_eq!(screen.moving.drawn, vec![(number(2, 7), 2.0)]);
    screen.arrivals(&v, 3.0, true);
    assert!(screen.moving.drawn.is_empty());
}

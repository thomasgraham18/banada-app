use eframe::egui::Rect;

use super::*;

const CHIPS: [u64; 3] = [5, 25, 100];

fn flights(moves: bool) -> Flights {
    Flights { values: CHIPS.to_vec(), moves, ..Flights::default() }
}

#[test]
fn a_pile_shows_only_what_has_landed() {
    let mut f = flights(true);
    let pile = Pile::Bet(Place::Middle);
    let lands = f.fly(Flight::new(25, Spot::Rack(1), Spot::Bet(Place::Middle), 10.0).onto(pile));
    assert_eq!(lands, 10.43);
    // Waiting for its turn: in the air already.
    f.fly(Flight::new(100, Spot::Purse, Spot::Bet(Place::Middle), 11.0).onto(pile).ms(520.0));
    assert_eq!((f.lying(pile, 130, 9.0), f.in_air(pile, 9.0)), (5, 125));
    assert_eq!(f.lying(pile, 130, 10.43), 30);
    assert_eq!(f.lying(pile, 130, 11.519), 30);
    assert_eq!(f.lying(pile, 130, 11.53), 130);
    assert!(f.moving(11.9) && !f.moving(12.0));
}

#[test]
fn chips_taken_back_no_longer_count_and_knock_nothing() {
    let mut f = flights(true);
    let pile = Pile::Bet(Place::Middle);
    f.fly(Flight::new(25, Spot::Rack(1), Spot::Bet(Place::Middle), 0.0).onto(pile));
    f.take_back(pile, 0.1);
    assert_eq!(f.lying(pile, 0, 0.1), 0);
    assert_eq!(f.squash(pile, 0.5), (1.0, 1.0, 0.0));
    assert!(f.moving(0.2) && !f.moving(0.44));
}

#[test]
fn a_landing_squashes_the_pile_and_is_over() {
    let mut f = flights(true);
    let pile = Pile::Seat(2);
    f.fly(Flight::new(5, Spot::Buddy(2), Spot::Seat(2), 0.0).onto(pile));
    assert_eq!(f.squash(pile, 0.4), (1.0, 1.0, 0.0));
    assert_eq!(f.squash(pile, 0.4301), {
        let (w, h, down) = f.squash(pile, 0.4301);
        assert!(w > 1.09 && h < 0.87 && down > 4.0);
        (w, h, down)
    });
    assert_eq!(f.squash(pile, 0.75), (1.0, 1.0, 0.0));
    f.knock(pile, Spot::Seat(2), Width::SIDE, draw::ink::MINT, 1.0);
    assert!(f.squash(pile, 1.01).0 > 1.0 && f.moving(1.4) && !f.moving(1.47));
}

#[test]
fn a_flight_arcs_from_one_named_place_to_another_even_as_the_window_changes() {
    let at = |w: f32, h: f32| Places::new(Rect::from_min_size(Pos2::ZERO, vec2(w, h)));
    let flight = Flight::new(5, Spot::Rack(0), Spot::Bet(Place::Middle), 0.0).widths(Width::RACK, Width::BET).ms(1000.0);
    for p in [at(1920.0, 1080.0), at(960.0, 660.0)] {
        let (from, size) = Flights::whereabouts(&p, &flight, 0.0).unwrap();
        assert_eq!((from, size), (p.spot_at(flight.from), p.width(Width::RACK) / p.width(Width::BET)));
        let (top, _) = Flights::whereabouts(&p, &flight, 0.45).unwrap();
        assert!((top.y - (p.rack - 46.0)).abs() < 0.1, "{top:?}");
        let (end, size) = Flights::whereabouts(&p, &flight, 0.9999).unwrap();
        assert!(end.distance(p.spot_at(flight.to)) < 1.0 && (size - 1.0).abs() < 0.01);
        assert_eq!(Flights::whereabouts(&p, &flight, 1.0), None);
    }
}

/// Made-up evenings of chips going to and from piles: at every moment a pile
/// and what flies to it add up, and in the end it is as if nothing moved.
#[test]
fn amounts_always_add_up_and_end_where_they_would_without_movement() {
    let piles = [Pile::Bet(Place::Middle), Pile::Side(Place::Left, 1), Pile::Hand(3), Pile::Seat(0)];
    let mut seed = 12345_u64;
    let mut roll = move |n: u64| {
        seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        (seed >> 33) % n
    };
    for _ in 0..200 {
        let (mut moving, mut still) = (flights(true), flights(false));
        let mut totals = [0_u64; 4];
        let mut sent: Vec<(usize, u64, f64)> = Vec::new();
        let mut now = 0.0;
        for _ in 0..40 {
            now += roll(200) as f64 / 1000.0;
            let i = roll(4) as usize;
            let amount = 5 * (1 + roll(40));
            totals[i] += amount;
            let flight = Flight::new(amount, Spot::Purse, Spot::Walrus, now + roll(300) as f64 / 1000.0).onto(piles[i]).ms(100.0 + roll(600) as f32);
            let lands = moving.fly(flight);
            sent.push((i, amount, lands));
            assert_eq!(still.fly(flight), flight.start);
            for (i, pile) in piles.into_iter().enumerate() {
                let landed: u64 = sent.iter().filter(|s| s.0 == i && now >= s.2).map(|s| s.1).sum();
                assert_eq!(moving.lying(pile, totals[i], now), landed);
                assert_eq!(moving.lying(pile, totals[i], now) + moving.in_air(pile, now), totals[i]);
                assert_eq!(still.lying(pile, totals[i], now), totals[i]);
            }
        }
        for (i, pile) in piles.into_iter().enumerate() {
            assert_eq!(moving.lying(pile, totals[i], now + 2.0), still.lying(pile, totals[i], now + 2.0));
        }
        assert!(!moving.moving(now + 2.0) && !still.moving(now));
    }
}

#[test]
fn chips_are_heard_where_they_land() {
    card_sounds::waiting();
    let mut flights = Flights { moves: true, ..Flights::default() };
    let bet = Flight::new(5, Spot::Purse, Spot::Bet(Place::Middle), 1.0);
    flights.fly(bet);
    flights.fly(Flight::new(5, Spot::Bet(Place::Middle), Spot::Walrus, 2.0));
    flights.fly(Flight::new(5, Spot::Pay, Spot::Purse, 3.0));
    let heard = card_sounds::waiting();
    assert_eq!(heard.iter().map(|h| h.1).collect::<Vec<_>>(), [Cue::Bet, Cue::Sweep, Cue::Win]);
    assert_eq!(heard[0].0, bet.lands());
    // Nothing moves, nothing is heard.
    flights.moves = false;
    flights.fly(bet);
    assert!(card_sounds::waiting().is_empty());
}

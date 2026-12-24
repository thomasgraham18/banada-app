//! What moves when a step is taken, and how long the table waits between
//! steps: the drawing's flights and pace, the same for solo and for the hands
//! of the day. It only sends chips and moves Mr. Walrus; what lies where is
//! `show`'s.

use banada_core::blackjack::Table;

use super::super::*;
use super::show::{self, Show, Step};
use super::{hand_spot, place_at, side_pile, side_spot, MINT};
use crate::shell::games::full_table::{self as ft, Clip, Flight, Knock, Pile, Place, Spot, Width};

/// Has the time for `step` come? Without movement everything is where it goes
/// at once; what was paid still stands for its moment.
pub(in crate::shell::games) fn due(step: Step, time: f64, ready_at: f64, moves: bool) -> bool {
    let holds = matches!(step, Step::Home | Step::Count | Step::Clear);
    time >= ready_at || !moves && !holds
}

/// When the step after `step` may be taken. `long`: more than one hand is on.
pub(in crate::shell::games) fn after(
    ready_at: &mut f64,
    step: Step,
    wait: f64,
    time: f64,
    moves: bool,
    long: bool,
) {
    if moves {
        *ready_at = time + wait;
    } else if step == Step::Pay {
        *ready_at = time + if long { SPLIT_STANDS } else { STANDS };
    }
}

/// Send what `step` moves: `before` is what lay there, `show` what lies there
/// now.
pub(in crate::shell::games) fn send(
    scene: &mut ft::Scene,
    step: Step,
    before: &Show,
    show: &Show,
    table: &Table,
) {
    let now = scene.now();
    let of = show.hands.len();
    let flights = &mut scene.flights;
    match step {
        Step::Start => {
            for (h, hand) in show.hands.iter().enumerate() {
                if hand.bet > 0 {
                    let f = Flight::new(
                        hand.bet.into(),
                        Spot::Bet(place_at(hand.spot)),
                        hand_spot(h, of),
                        now,
                    );
                    flights.fly(
                        f.widths(Width::BET, Width::hand(of))
                            .onto(Pile::Hand(hand.key))
                            .ms(260.0),
                    );
                }
            }
            for (i, side) in show.sides.iter().enumerate() {
                let (spot, width) = side_spot(show, i);
                let from = Spot::Tab(place_at(side.spot), super::kind_at(side.kind));
                let f = Flight::new(side.pile.into(), from, spot, now + 0.06 * i as f64);
                flights.fly(
                    f.widths(Width::SIDE, width)
                        .onto(side_pile(side.spot, side.kind))
                        .ms(320.0),
                );
            }
            scene.play(Clip::Deal);
        }
        Step::Card(h) => {
            if show.hands[h].cards.len() > 2 {
                scene.play(Clip::Deal);
            }
        }
        Step::Dealer => {
            if show.open() {
                scene.play(Clip::Deal);
            }
        }
        Step::Sides => {
            for (i, side) in before.sides.iter().enumerate() {
                let (spot, width) = side_spot(before, i);
                if show
                    .sides
                    .iter()
                    .any(|s| s.spot == side.spot && s.kind == side.kind)
                {
                    flights.knock(side_pile(side.spot, side.kind), spot, width, MINT, now);
                } else {
                    let f =
                        Flight::new(side.pile.into(), spot, Spot::Walrus, now + 0.07 * i as f64);
                    flights.fly(f.widths(width, width.times(0.6)).ms(520.0));
                }
            }
        }
        Step::Split(h) => {
            if let Some(hand) = show.hands.get(h + 1) {
                let f = Flight::new(hand.bet.into(), Spot::Purse, hand_spot(h + 1, of), now);
                flights.fly(
                    f.widths(Width::both(30.0), Width::hand(of))
                        .onto(Pile::Hand(hand.key))
                        .ms(520.0),
                );
            }
            scene.play(Clip::Deal);
        }
        Step::Double(h) => {
            let hand = &show.hands[h];
            let more = hand.bet.saturating_sub(before.hands[h].bet);
            if more > 0 {
                let f = Flight::new(more.into(), Spot::Purse, hand_spot(h, of), now);
                flights.fly(
                    f.widths(Width::both(30.0), Width::hand(of))
                        .onto(Pile::Hand(hand.key))
                        .ms(520.0),
                );
            }
        }
        Step::Insure(spot) => {
            let f = Flight::new(show.insured[spot].into(), Spot::Purse, Spot::Walrus, now);
            flights.fly(f.widths(Width::both(30.0), Width::SIDE).ms(520.0));
        }
        Step::Result => {
            let gain = table.hand_gain();
            let net = gain.shells + gain.sardines + gain.salmon;
            scene.play(match () {
                _ if net > 0 => Clip::Groan,
                _ if net < 0 => Clip::Pleased,
                _ => Clip::Nod,
            });
        }
        Step::Pay => {
            for (h, (hand, was)) in show.hands.iter().zip(&before.hands).enumerate() {
                let width = Width::hand(of);
                if hand.bet < was.bet {
                    let f = Flight::new(
                        (was.bet - hand.bet).into(),
                        hand_spot(h, of),
                        Spot::Pay,
                        now,
                    );
                    flights.fly(f.widths(width, width.times(0.5)).ms(560.0));
                } else if hand.bet > was.bet {
                    let f = Flight::new(
                        (hand.bet - was.bet).into(),
                        Spot::Pay,
                        hand_spot(h, of),
                        now,
                    );
                    flights.fly(
                        f.widths(width.times(0.5), width)
                            .onto(Pile::Hand(hand.key))
                            .knock(Knock::Mint)
                            .ms(620.0),
                    );
                }
            }
            for (i, side) in show.sides.iter().enumerate() {
                let (spot, width) = side_spot(show, i);
                let f = Flight::new(
                    side.pile.saturating_sub(side.bet).into(),
                    Spot::Pay,
                    spot,
                    now + 0.14 + 0.12 * i as f64,
                );
                flights.fly(
                    f.widths(Width::both(24.0), width)
                        .onto(side_pile(side.spot, side.kind))
                        .knock(Knock::Mint)
                        .ms(620.0),
                );
            }
        }
        Step::Home => {
            for (h, was) in before.hands.iter().enumerate() {
                if was.bet > 0 {
                    let f = Flight::new(was.bet.into(), hand_spot(h, of), Spot::Purse, now);
                    flights.fly(f.widths(Width::BET, Width::both(26.0)).ms(620.0));
                }
            }
            for (i, side) in before.sides.iter().enumerate() {
                let (spot, width) = side_spot(before, i);
                if side.pile > 0 {
                    let f = Flight::new(side.pile.into(), spot, Spot::Purse, now + 0.08 * i as f64);
                    flights.fly(f.widths(width, Width::both(22.0)).ms(620.0));
                }
            }
            let insurance: u32 = table.rounds().map(show::insurance_home).sum();
            if insurance > 0 {
                flights.fly(
                    Flight::new(insurance.into(), Spot::Pay, Spot::Purse, now)
                        .widths(Width::SIDE, Width::both(22.0))
                        .ms(620.0),
                );
            }
        }
        Step::SidesSaid | Step::Walrus | Step::Open | Step::Count | Step::Clear => {}
    }
}

/// A bet of `n` is put back on `place` from the purse.
pub(in crate::shell::games) fn back(scene: &mut ft::Scene, place: Place, n: u32) {
    let now = scene.now();
    scene.flights.fly(
        Flight::new(n.into(), Spot::Purse, Spot::Bet(place), now)
            .widths(Width::both(30.0), Width::BET)
            .onto(Pile::Bet(place)),
    );
}

/// A press changed what is on `pile`, which lies at `at`, from `was` to `is`:
/// the chips that came fly there from `from`, those taken back to the rack.
pub(in crate::shell::games) fn moved(
    scene: &mut ft::Scene,
    now: f64,
    pile: Pile,
    (from, width): (Spot, Width),
    (at, wide): (Spot, Width),
    is: u32,
    was: u32,
) {
    if is > was {
        scene.flights.fly(
            Flight::new((is - was).into(), from, at, now)
                .widths(width, wide)
                .onto(pile),
        );
    } else if was > is {
        scene.flights.take_back(pile, now);
        scene.flights.fly(
            Flight::new((was - is).into(), at, Spot::RackMiddle, now)
                .widths(wide, Width::BACK)
                .ms(300.0),
        );
    }
}

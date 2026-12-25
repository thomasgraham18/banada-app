//! What moves when a step is taken, and how long the table waits between
//! steps: the drawing's flights and pace, the same for solo and for the hands
//! of the day. It only sends chips and moves Mr. Walrus; what lies where is
//! `show`'s.

use banada_core::blackjack::{Outcome, Stake, Table};
use banada_ui::feel::Blow;

use super::super::*;
use super::show::{self, Show, Step};
use super::{hand_spot, place_at, side_pile, side_spot, MINT};
use crate::shell::games::full_table::{self as ft, Clip, Flight, Knock, Pile, Place, Spot, Width};

/// When the winnings reach their piles, after `Step::Pay`.
const PAID_LANDS: f64 = 0.62;
pub(in crate::shell::games) const BIG_SIDE: u32 = 10;

/// A win worth a jolt: a blackjack, two bets or more ahead on the hands, or a
/// side bet paying ten times or better.
fn big_win(table: &Table) -> bool {
    table.rounds().enumerate().any(|(i, round)| {
        let n = match round.stake {
            Stake::Shells(n) => i64::from(n),
            _ => 0,
        };
        let natural = round.hands.iter().any(|h| h.outcome == Some(Outcome::Blackjack));
        let ahead: i64 = round.hands.iter().enumerate().map(|(h, hand)| i64::from(show::home(round, h)) - n * (1 + i64::from(hand.doubled))).sum();
        natural || n > 0 && ahead >= 2 * n || round.sides.iter().any(|s| show::side_pays(table, table.spot(i), s.kind, true) >= BIG_SIDE)
    })
}

/// Has the time for `step` come? Without movement everything is where it goes
/// at once; what was paid still stands for its moment.
pub(in crate::shell::games) fn due(step: Step, time: f64, ready_at: f64, moves: bool) -> bool {
    let holds = matches!(step, Step::Home | Step::Count | Step::Clear);
    time >= ready_at || !moves && !holds
}

/// When the step after `step` may be taken. `long`: more than one hand is on.
pub(in crate::shell::games) fn after(ready_at: &mut f64, step: Step, wait: f64, time: f64, moves: bool, long: bool) {
    if moves {
        *ready_at = time + wait;
    } else if step == Step::Pay {
        *ready_at = time + if long { SPLIT_STANDS } else { STANDS };
    }
}

/// Send what `step` moves: `before` is what lay there, `show` what lies there
/// now.
pub(in crate::shell::games) fn send(scene: &mut ft::Scene, step: Step, before: &Show, show: &Show, table: &Table, unit: banada_core::shells::Shells) {
    let now = scene.now();
    // A counted win is one moment of its own: no jolt before it, and the
    // count sends what is won.
    if step == Step::Pay && show.told && big_win(table) {
        scene.blow(PAID_LANDS, Blow::BigWin);
    }
    let flights = &mut scene.flights;
    match step {
        Step::Start => {
            for (h, hand) in show.hands.iter().enumerate() {
                if hand.bet > 0 {
                    let f = Flight::new(hand.bet.into(), Spot::Bet(place_at(hand.spot)), hand_spot(show, h), now);
                    flights.fly(f.widths(Width::BET, Width::BET).onto(Pile::Hand(hand.key)).ms(260.0));
                }
            }
            for (i, side) in show.sides.iter().enumerate() {
                let (spot, width) = side_spot(show, i);
                let from = Spot::Tab(place_at(side.spot), super::kind_at(side.kind));
                let f = Flight::new(side.pile.into(), from, spot, now + 0.06 * i as f64);
                flights.fly(f.widths(Width::SIDE, width).onto(side_pile(side.spot, side.kind)).ms(320.0));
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
            let counted = counted_sides(show);
            for (i, side) in before.sides.iter().enumerate() {
                let (spot, width) = side_spot(before, i);
                if let Some(won) = show.sides.iter().find(|s| s.spot == side.spot && s.kind == side.kind) {
                    let more = won.pile.saturating_sub(side.pile);
                    if more > 0 && !counted {
                        let f = Flight::new(more.into(), Spot::Pay, spot, now + 0.12 * i as f64);
                        flights.fly(f.widths(Width::both(24.0), width).onto(side_pile(side.spot, side.kind)).knock(Knock::Mint).ms(560.0));
                    } else if more == 0 {
                        flights.knock(side_pile(side.spot, side.kind), spot, width, MINT, now);
                    }
                } else {
                    let f = Flight::new(side.pile.into(), spot, Spot::Walrus, now + 0.07 * i as f64);
                    flights.fly(f.widths(width, width.times(0.6)).ms(520.0));
                }
            }
        }
        Step::Split(h) => {
            if let Some(hand) = show.hands.get(h + 1) {
                let f = Flight::new(hand.bet.into(), Spot::Purse, hand_spot(show, h + 1), now);
                flights.fly(f.widths(Width::both(30.0), Width::BET).onto(Pile::Hand(hand.key)).ms(520.0));
            }
            scene.play(Clip::Deal);
        }
        Step::Double(h) => {
            let hand = &show.hands[h];
            let more = hand.bet.saturating_sub(before.hands[h].bet);
            if more > 0 {
                let f = Flight::new(more.into(), Spot::Purse, hand_spot(show, h), now);
                flights.fly(f.widths(Width::both(30.0), Width::BET).onto(Pile::Hand(hand.key)).ms(520.0));
            }
        }
        Step::Insure(spot) => {
            let f = Flight::new(show.insured[spot].into(), Spot::Purse, Spot::Walrus, now);
            flights.fly(f.widths(Width::both(30.0), Width::SIDE).ms(520.0));
        }
        Step::Result if show.told => cheer(scene, show, table, unit),
        Step::Landed => cheer(scene, show, table, unit),
        Step::Result => {}
        Step::Pay => {
            for (h, (hand, was)) in show.hands.iter().zip(&before.hands).enumerate() {
                let width = Width::BET;
                if hand.bet < was.bet {
                    let f = Flight::new((was.bet - hand.bet).into(), hand_spot(show, h), Spot::Pay, now);
                    flights.fly(f.widths(width, width.times(0.5)).ms(560.0));
                } else if hand.bet > was.bet && show.told {
                    let f = Flight::new((hand.bet - was.bet).into(), Spot::Pay, hand_spot(show, h), now);
                    flights.fly(f.widths(width.times(0.5), width).onto(Pile::Hand(hand.key)).knock(Knock::Mint).ms(620.0));
                }
            }
            for (i, side) in show.sides.iter().enumerate() {
                let (spot, width) = side_spot(show, i);
                if side.pile == 0 {
                    flights.fly(Flight::new(side.bet.into(), spot, Spot::Walrus, now + 0.07 * i as f64).widths(width, width.times(0.6)).ms(520.0));
                    continue;
                }
                let had = before.sides.iter().find(|s| s.spot == side.spot && s.kind == side.kind).map_or(0, |s| s.pile);
                if side.pile <= had || !show.told {
                    continue;
                }
                let f = Flight::new((side.pile - had).into(), Spot::Pay, spot, now + 0.14 + 0.12 * i as f64);
                flights.fly(f.widths(Width::both(24.0), width).onto(side_pile(side.spot, side.kind)).knock(Knock::Mint).ms(620.0));
            }
        }
        Step::Home => {
            let home = scene.home();
            let flights = &mut scene.flights;
            for (h, was) in before.hands.iter().enumerate() {
                if was.bet > 0 {
                    let mut f = Flight::new(was.bet.into(), hand_spot(before, h), home, now);
                    f.says = before.of(table, h).and_then(|(r, i)| show::exact_pile(r, i, was.bet, unit));
                    flights.fly(f.widths(Width::BET, Width::both(26.0)).ms(620.0));
                }
            }
            for (i, side) in before.sides.iter().enumerate() {
                let (spot, width) = side_spot(before, i);
                if side.pile > 0 {
                    let f = Flight::new(side.pile.into(), spot, home, now + 0.08 * i as f64);
                    flights.fly(f.widths(width, Width::both(22.0)).ms(620.0));
                }
            }
            let insurance: u32 = table.rounds().map(show::insurance_home).sum();
            if insurance > 0 {
                flights.fly(Flight::new(insurance.into(), Spot::Pay, home, now).widths(Width::SIDE, Width::both(22.0)).ms(620.0));
            }
        }
        Step::Peek => scene.play(Clip::Peek),
        Step::SidesSaid | Step::Walrus | Step::Lift | Step::Open | Step::Turned | Step::Count | Step::Clear => {}
    }
}

/// Are the side bets' wins the first cards brought counted up? (A table that
/// takes no chips counts nothing.)
pub(super) fn counted_sides(show: &Show) -> bool {
    show.counted && show.side_head && show.sides.iter().any(|s| s.bet > 0 && s.pile > s.bet)
}

/// The blackjacks burst, and he groans, is pleased or nods.
fn cheer(scene: &mut ft::Scene, show: &Show, table: &Table, unit: banada_core::shells::Shells) {
    for h in 0..show.hands.len() {
        let natural = show.of(table, h).and_then(|(r, i)| r.hands.get(i)).is_some_and(|h| h.outcome == Some(Outcome::Blackjack));
        if natural {
            scene.celebrate(hand_spot(show, h));
        }
    }
    let net = super::words::net_of(table, unit);
    scene.play(match () {
        _ if net > 0 => Clip::Groan,
        _ if net < 0 => Clip::Pleased,
        _ => Clip::Nod,
    });
}

/// A bet of `n` is put back on `place` from the purse.
pub(in crate::shell::games) fn back(scene: &mut ft::Scene, place: Place, n: u32) {
    let now = scene.now();
    scene.flights.fly(Flight::new(n.into(), Spot::Purse, Spot::Bet(place), now).widths(Width::both(30.0), Width::BET).onto(Pile::Bet(place)));
}

/// A press changed what is on `pile`, which lies at `at`, from `was` to `is`:
/// the chips that came fly there from `from`, those taken back to the rack.
pub(in crate::shell::games) fn moved(scene: &mut ft::Scene, now: f64, pile: Pile, (from, width): (Spot, Width), (at, wide): (Spot, Width), is: u32, was: u32) {
    if is > was {
        scene.flights.fly(Flight::new((is - was).into(), from, at, now).widths(width, wide).onto(pile));
    } else if was > is {
        scene.flights.take_back(pile, now);
        scene.flights.fly(Flight::new((was - is).into(), at, Spot::RackMiddle, now).widths(wide, Width::BACK).ms(300.0));
    }
}

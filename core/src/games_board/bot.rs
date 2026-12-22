//! How a buddy plays, by temper. It reads only the `View`.

use super::*;
use crate::{
    buddy::Temper,
    rooms::{BotStyle, Dice},
};

/// Spots it will not spend below.
fn reserve(temper: Temper) -> i32 {
    match temper {
        Temper::Sleepy => 120,
        Temper::Chatty => 50,
        Temper::Nosy => 40,
        Temper::Brave | Temper::Gremlin => 0,
    }
}

/// A receipt it will shout about. Whether it notices is fixed by the receipt,
/// so asking twice doesn't give it a second look.
fn spots_one(v: &View, seat: usize, temper: Temper) -> Option<u32> {
    v.receipts
        .iter()
        .filter(|r| !r.closed)
        .find(|r| {
            let look = (r.id.wrapping_mul(2_654_435_761) ^ (seat as u32).wrapping_mul(40_503)) % 100;
            if r.counted == r.right {
                // A Gremlin shouts for the fun of it.
                return temper == Temper::Gremlin && look < 10;
            }
            let own = r.seat == seat;
            look < match temper {
                Temper::Sleepy => 5,
                Temper::Nosy if own => 50,
                Temper::Nosy => 25,
                Temper::Brave | Temper::Chatty => 25,
                Temper::Gremlin => 20,
            }
        })
        .map(|r| r.id)
}

/// How much it likes ending up on a space.
fn worth(v: &View, seat: usize, space: usize, temper: Temper) -> i32 {
    let cash = v.players[seat].cash;
    match BOARD[space] {
        Space::Spot(spot) => match v.spots[spot].owner {
            None if cash - SPOT_LIST[spot].1 >= reserve(temper) => {
                let beside = [(spot + SPOTS - 1) % SPOTS, (spot + 1) % SPOTS].iter().filter(|&&n| v.spots[n].owner == Some(seat)).count() as i32;
                40 + beside * if temper == Temper::Chatty { 30 } else { 15 }
            }
            None => 0,
            Some(o) if o == seat => 5,
            Some(_) => -v.rent(spot),
        },
        Space::Hearth => 40,
        Space::FishingHole => 25,
        Space::HotSpring | Space::ThinIce => 20,
        Space::Stall => 22,
        Space::IceBlock => 15,
    }
}

/// The best of `spots` by price: what a buddy would rather own.
fn dearest(spots: Vec<usize>) -> Option<usize> {
    spots.into_iter().max_by_key(|&s| SPOT_LIST[s].1)
}

pub(super) fn choose(v: &View, seat: usize, style: BotStyle, dice: &mut Dice) -> Move {
    let temper = style.temper;
    if let Some(receipt) = spots_one(v, seat, temper) {
        return Move::Hey { receipt };
    }
    let cash = v.players[seat].cash;
    let keeps = |price: i32| cash - price >= reserve(temper);
    match v.phase {
        Phase::Roll | Phase::Over => Move::Roll,
        Phase::Pick => {
            let (a, b) = (worth(v, seat, v.landing(0), temper), worth(v, seat, v.landing(1), temper));
            let best = usize::from(b > a);
            // The young ones don't always look first.
            let die = if style.skill == 0 && dice(4) == 0 {
                dice(2) as usize
            } else {
                match temper {
                    Temper::Sleepy => {
                        let low = usize::from(v.dice[1] < v.dice[0]);
                        if worth(v, seat, v.landing(low), temper) < -20 {
                            best
                        } else {
                            low
                        }
                    }
                    Temper::Brave if dice(5) < 2 => usize::from(v.dice[1] > v.dice[0]),
                    Temper::Gremlin => dice(2) as usize,
                    _ => best,
                }
            };
            Move::Pick { die }
        }
        Phase::Buy { spot } if keeps(SPOT_LIST[spot].1) => Move::Buy,
        Phase::Buy { .. } => Move::Skip,
        Phase::BuyOut { spot } => {
            let out = keeps(2 * SPOT_LIST[spot].1)
                && match temper {
                    Temper::Sleepy => false,
                    Temper::Nosy => dice(2) == 0,
                    Temper::Brave => true,
                    Temper::Chatty => dice(4) == 0,
                    Temper::Gremlin => dice(10) < 7,
                };
            if out {
                Move::BuyOut
            } else {
                Move::Skip
            }
        }
        Phase::Stall => {
            if let Some(spot) = dearest(v.kit_spots(seat)).filter(|&s| keeps(kit_cost(s))) {
                Move::Kit { spot }
            } else if let Some(spot) = dearest(v.unowned()).filter(|&s| v.can_sled(seat) && keeps(SLED_FARE + SPOT_LIST[s].1)) {
                Move::Sled { spot }
            } else {
                Move::Supper
            }
        }
        Phase::FreeIgloo => dearest(v.bare(seat)).map_or(Move::Skip, |spot| Move::Choose { spot }),
        Phase::SledDog => {
            let all = v.unowned();
            let affordable = dearest(all.iter().copied().filter(|&s| keeps(SPOT_LIST[s].1)).collect());
            affordable.or_else(|| all.first().copied()).map_or(Move::Skip, |spot| Move::Choose { spot })
        }
        Phase::Build => {
            let floor = if temper == Temper::Sleepy { 150 } else { reserve(temper) };
            let pick = v.buildable(seat).into_iter().filter(|&s| cash - cost(s, v.spots[s].level) >= floor).max_by_key(|&s| SPOT_LIST[s].1);
            pick.map_or(Move::Skip, |spot| Move::Build { spot })
        }
    }
}

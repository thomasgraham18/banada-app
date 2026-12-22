//! What leaves a `Hand`: these are the only ways out of one. `table` takes no
//! viewer, so nothing private can end up in it; a seat's hidden cards come out
//! only through its own `mine`, and what everyone sees of them is decided by
//! `Shown::of` alone.

use serde::{Deserialize, Deserializer, Serialize};

use super::{wire, words_so_far, Card, Hand, Legal, Move, Street, BLINDS, SEATS};

/// Which hole cards lie open. Nothing, unless `Shown::of` says so.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Shown {
    /// Per seat: `FIRST`, `SECOND` or both.
    open: [u8; SEATS],
}

impl Shown {
    pub const FIRST: u8 = 1;
    pub const SECOND: u8 = 2;

    /// The one place that decides it. A showdown, or an all-in runout (two or
    /// more hands in and no more betting), opens every hand still in. A hand
    /// won because everyone else folded opens only what its winner chose
    /// (`chose`, by seat; anything chosen by another seat, or any earlier, is
    /// not looked at).
    pub fn of(hand: &Hand, chose: [u8; SEATS]) -> Shown {
        let live = hand.live();
        let all = live >= 2 && (hand.is_over() || hand.no_more_betting());
        let alone = live == 1 && hand.is_over();
        let open = std::array::from_fn(|i| {
            if !hand.seat(i).is_some_and(|s| s.live()) {
                0
            } else if all {
                Shown::FIRST | Shown::SECOND
            } else if alone {
                chose[i] & (Shown::FIRST | Shown::SECOND)
            } else {
                0
            }
        });
        Shown { open }
    }
}

/// One seat as everyone sees it.
#[derive(Clone, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Spot {
    pub stack: u32,
    /// Put in on this street.
    pub bet: u32,
    pub folded: bool,
    pub all_in: bool,
    /// Not dealt into this hand (empty, busted, or seated since).
    pub out: bool,
    /// Only what is open.
    #[serde(skip_serializing_if = "Vec::is_empty", deserialize_with = "wire::cards")]
    pub cards: Vec<Card>,
    #[serde(skip_serializing_if = "Option::is_none", deserialize_with = "wire::maybe")]
    pub last: Option<Move>,
}

/// One pot and who took it, the first one left of the button first.
#[derive(Clone, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
pub struct Taken {
    pub amount: u32,
    pub winners: Vec<usize>,
}

/// How the hand ended.
#[derive(Clone, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct HandEnd {
    /// The uncalled bet given back: seat and chips.
    pub returned: Option<(usize, u32)>,
    /// The main pot first.
    pub pots: Vec<Taken>,
    /// By seat.
    pub won: Vec<u32>,
    /// By seat, at a showdown: "Pair of nines". "" otherwise.
    pub words: Vec<String>,
    /// By seat, at a showdown: the five cards that count. Empty otherwise.
    pub five: Vec<Vec<Card>>,
}

/// The table as anyone may see it.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub struct TableView {
    /// The hand's number in the game, from 1.
    pub hand: u32,
    pub step: u32,
    pub street: Street,
    pub button: usize,
    pub blinds: (u32, u32),
    /// The blind level, from 0.
    pub level: usize,
    #[serde(deserialize_with = "wire::cards")]
    pub board: Vec<Card>,
    /// The main pot first.
    pub pots: Vec<u32>,
    pub bet: u32,
    pub turn: Option<usize>,
    /// Always `SEATS` of them.
    #[serde(deserialize_with = "spots")]
    pub seats: Vec<Spot>,
    #[serde(default, skip_serializing_if = "Option::is_none", deserialize_with = "wire::maybe")]
    pub end: Option<HandEnd>,
}

/// One seat's own side of the table. Never to be given to anybody else.
#[derive(Clone, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Mine {
    pub seat: usize,
    /// Also after folding.
    #[serde(deserialize_with = "wire::cards")]
    pub cards: Vec<Card>,
    /// Only on my turn.
    #[serde(skip_serializing_if = "Option::is_none", deserialize_with = "wire::maybe")]
    pub legal: Option<Legal>,
    /// The hand held so far.
    pub words: String,
}

/// `hand_no`: `Game::hand_no` (a hand doesn't know its number).
pub fn table(hand: &Hand, hand_no: u32, shown: &Shown) -> TableView {
    let seats = (0..SEATS)
        .map(|i| {
            let s = hand.seat(i).copied().unwrap_or_default();
            let open = shown.open[i];
            let cards = hand.hole(i).map_or(Vec::new(), |hole| {
                (hole.into_iter().zip([Shown::FIRST, Shown::SECOND]))
                    .filter(|(_, bit)| open & bit != 0)
                    .map(|(card, _)| card)
                    .collect()
            });
            Spot {
                stack: s.stack,
                bet: s.street_bet,
                folded: s.folded,
                all_in: s.all_in,
                out: !s.in_hand,
                cards,
                last: s.last,
            }
        })
        .collect();
    let end = hand.outcome().map(|o| {
        let best = |i: usize| o.best[i].filter(|_| o.showdown);
        HandEnd {
            returned: o.returned,
            pots: o.pots.iter().map(|p| Taken { amount: p.amount, winners: p.winners.clone() }).collect(),
            won: o.won.to_vec(),
            words: (0..SEATS).map(|i| best(i).map_or(String::new(), |b| b.words())).collect(),
            five: (0..SEATS).map(|i| best(i).map_or(Vec::new(), |b| b.five.to_vec())).collect(),
        }
    });
    TableView {
        hand: hand_no,
        step: hand.step(),
        street: hand.street(),
        button: hand.button(),
        blinds: hand.blinds(),
        level: BLINDS.iter().position(|b| *b == hand.blinds()).unwrap_or(0),
        board: hand.board().to_vec(),
        pots: hand.pots().iter().map(|p| p.amount).collect(),
        bet: hand.bet(),
        turn: hand.turn(),
        seats,
        end,
    }
}

pub fn mine(hand: &Hand, seat: usize) -> Mine {
    let cards: Vec<Card> = hand.hole(seat).map_or(Vec::new(), |hole| hole.to_vec());
    let words = if cards.is_empty() {
        String::new()
    } else {
        words_so_far(&[cards.as_slice(), hand.board()].concat())
    };
    Mine { seat, cards, legal: (hand.turn() == Some(seat)).then(|| hand.legal(seat)), words }
}

/// Always `SEATS`: one this version can't read looks empty.
fn spots<'de, D: Deserializer<'de>>(d: D) -> Result<Vec<Spot>, D::Error> {
    let all = Vec::<serde_json::Value>::deserialize(d)?;
    let empty = || Spot { out: true, ..Spot::default() };
    let mut seats: Vec<Spot> =
        all.into_iter().map(|v| serde_json::from_value(v).unwrap_or_else(|_| empty())).collect();
    seats.resize_with(SEATS, empty);
    Ok(seats)
}

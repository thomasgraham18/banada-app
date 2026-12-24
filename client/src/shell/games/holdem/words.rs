//! What the Hold'em table says, worked out from what the view gives and
//! nothing else: who sits where, what each seat did, the hands by name, how a
//! hand ended and what each move costs.

use banada_core::holdem::{
    best, words_so_far, Card, Legal, Move, Street, TableView, BLINDS, HANDS_A_LEVEL, SEATS,
};

use super::super::thousands;

/// The hands, best first.
pub const HANDS: [&str; 9] = [
    "Straight flush",
    "Four of a kind",
    "Full house",
    "Flush",
    "Straight",
    "Three of a kind",
    "Two pair",
    "Pair",
    "High card",
];

/// The other seats from left to right, in the order they play: the one after
/// the player first. Watching (`me` is none): from the first chair.
pub fn seat_order(me: Option<usize>, taken: [bool; SEATS]) -> Vec<usize> {
    let from = me.map_or(0, |m| m + 1);
    (0..SEATS)
        .map(|k| (from + k) % SEATS)
        .filter(|&i| taken[i] && me != Some(i))
        .collect()
}

/// Which place in `HANDS` a hand's words belong to.
pub fn category(words: &str) -> Option<usize> {
    // "Straight flush" stands before "Straight".
    HANDS.iter().position(|h| words.starts_with(h))
}

/// A hand as it is said in a sentence: "kings and nines", "a pair of nines".
pub fn phrase(words: &str) -> String {
    let (kind, rest) = words.split_once(", ").unwrap_or((words, ""));
    match kind {
        "Two pair" => rest.to_owned(),
        "Three of a kind" => format!("three {rest}"),
        "Four of a kind" => format!("four {rest}"),
        "Full house" => format!("a full house, {rest}"),
        "Flush" => format!("a flush in {rest}"),
        "Straight" => format!("a straight, {rest}"),
        "Straight flush" => format!("a straight flush, {rest}"),
        "High card" => format!("{rest} high"),
        _ => match words.strip_prefix("Pair of ") {
            Some(rank) => format!("a pair of {rank}"),
            None => words.to_owned(),
        },
    }
}

/// The player's hand is made by the shared cards alone, so everyone has it.
pub fn on_the_table(words: &str, mine: &[Card], board: &[Card]) -> bool {
    if board.is_empty() || words.is_empty() {
        return false;
    }
    // A flush's words don't say how high it is: the ranks themselves decide.
    if words.starts_with("Flush") {
        return board.len() == 5 && best(board).rank == best(&[mine, board].concat()).rank;
    }
    words_so_far(board) == words
}

/// The raise that opened the betting on this street, if any has been seen:
/// the lowest one.
pub fn lowest_raise(view: &TableView) -> Option<u32> {
    view.seats
        .iter()
        .filter_map(|s| match s.last {
            Some(Move::Raise { to }) => Some(to),
            _ => None,
        })
        .min()
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tone {
    /// Chips put in.
    Chips,
    /// Nothing to remark.
    Quiet,
    /// It is thinking.
    Turn,
    Plain,
    Won,
}

/// What a seat did, in words. `opened`: the amount of the bet that opened this
/// street. `after_me`: the order of play reaches the player's seat first.
pub fn doing(
    view: &TableView,
    seat: usize,
    me: Option<usize>,
    opened: Option<u32>,
) -> (String, Tone) {
    let Some(spot) = view.seats.get(seat) else {
        return (String::new(), Tone::Quiet);
    };
    let quiet = |w: &str| (w.to_owned(), Tone::Quiet);
    if let Some(end) = &view.end {
        let won = end.won.get(seat).is_some_and(|&n| n > 0);
        let hand = end
            .words
            .get(seat)
            .filter(|w| !w.is_empty() && !spot.cards.is_empty());
        return match hand {
            _ if spot.out && spot.stack == 0 => quiet("out"),
            _ if spot.out => quiet("in the next hand"),
            _ if spot.folded => quiet("folded"),
            Some(w) => (phrase(w), if won { Tone::Won } else { Tone::Plain }),
            None if won => ("wins the pot".to_owned(), Tone::Won),
            None => quiet(""),
        };
    }
    match spot.last {
        _ if spot.out && spot.stack == 0 => quiet("out"),
        _ if spot.out => quiet("in the next hand"),
        _ if spot.folded => quiet("folded"),
        _ if spot.all_in => ("all in".to_owned(), Tone::Chips),
        _ if view.turn == Some(seat) => ("thinking...".to_owned(), Tone::Turn),
        Some(Move::Fold) => quiet("folded"),
        Some(Move::Check) => quiet("checked"),
        Some(Move::Call) => (format!("called {}", thousands(spot.bet)), Tone::Quiet),
        Some(Move::Raise { to })
            if view.street != Street::Preflop && opened.is_none_or(|o| o == to) =>
        {
            (format!("bet {}", thousands(to)), Tone::Chips)
        }
        Some(Move::Raise { to }) => (format!("raised to {}", thousands(to)), Tone::Chips),
        // The blinds, put in before anyone's turn.
        None if spot.bet > 0 => (format!("blind {}", thousands(spot.bet)), Tone::Chips),
        None => match (me, view.turn) {
            (Some(me), Some(turn)) => {
                // Who comes first, going round from whoever is on turn.
                let far = |i: usize| (i + SEATS - turn) % SEATS;
                quiet(if far(me) <= far(seat) {
                    "plays after you"
                } else {
                    "plays before you"
                })
            }
            _ => quiet(""),
        },
    }
}

/// The pot's label and amount, and what is in any side pot.
pub fn pot(view: &TableView) -> (String, u32) {
    let main = view.pots.first().copied().unwrap_or(0);
    let sides: Vec<String> = view.pots.iter().skip(1).map(|&n| thousands(n)).collect();
    match sides.as_slice() {
        [] => ("The pot, winner takes it".to_owned(), main),
        [one] => (format!("Main pot · side pot {one}"), main),
        [most @ .., last] => (
            format!("Main pot · side pots {} and {last}", most.join(", ")),
            main,
        ),
    }
}

/// How a hand ended.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct Ending {
    /// The headline: who won what.
    pub title: String,
    /// Under the shared cards.
    pub under: String,
    /// Under the headline: with which hand, or who took which.
    pub sentence: String,
    /// The player took some of it.
    pub mine: bool,
    /// The five that made the winning hand.
    pub five: Vec<Card>,
}

/// "you", "Bolt", "you and Bolt".
fn who(seats: &[usize], me: Option<usize>, name: &dyn Fn(usize) -> String) -> String {
    let mut all: Vec<String> = seats
        .iter()
        .map(|&i| {
            if me == Some(i) {
                "you".to_owned()
            } else {
                name(i)
            }
        })
        .collect();
    let last = all.pop().unwrap_or_default();
    if all.is_empty() {
        last
    } else {
        format!("{} and {last}", all.join(", "))
    }
}

fn capital(words: &str) -> String {
    let mut all = words.chars();
    all.next()
        .map_or_else(String::new, |c| c.to_uppercase().chain(all).collect())
}

pub fn ending(
    view: &TableView,
    me: Option<usize>,
    name: &dyn Fn(usize) -> String,
) -> Option<Ending> {
    let end = view.end.as_ref()?;
    let main = end.pots.first()?;
    let amount = thousands(main.amount);
    let mine = me.is_some_and(|m| end.won.get(m).is_some_and(|&n| n > 0));
    let lead = me
        .filter(|m| main.winners.contains(m))
        .or_else(|| main.winners.first().copied())?;
    let winners = who(&main.winners, me, name);
    let you = main.winners == me.into_iter().collect::<Vec<_>>();
    let split = main.winners.len() > 1;
    let hand = end.words.get(lead).filter(|w| !w.is_empty());
    let verb = match () {
        _ if split => "split the pot",
        _ if you => "win",
        _ => "wins",
    };
    let title = match () {
        _ if split => format!("The pot of {amount} is shared"),
        _ => format!("{} {verb} {amount}", capital(&winners)),
    };
    let five = end.five.get(lead).cloned().unwrap_or_default();
    let under = match () {
        _ if five.is_empty() => "Nobody had to show a card.".to_owned(),
        _ if you => "The five lit cards are your winning hand.".to_owned(),
        _ if me == Some(lead) => "The five lit cards are your hand.".to_owned(),
        _ => format!("The five lit cards are {}'s winning hand.", name(lead)),
    };
    // With side pots: who took which.
    let sentence = if end.pots.len() > 1 {
        let each: Vec<String> = end
            .pots
            .iter()
            .enumerate()
            .map(|(i, p)| {
                format!(
                    "{} {}: {}.",
                    if i == 0 { "Main pot" } else { "Side pot" },
                    thousands(p.amount),
                    who(&p.winners, me, name)
                )
            })
            .collect();
        each.join(" ")
    } else {
        match hand {
            None => format!(
                "Everyone else folded, so the pot is {}.",
                if you {
                    "yours".to_owned()
                } else {
                    format!("{winners}'s")
                }
            ),
            Some(w) if split => format!(
                "{} have {} alike, so the pot is shared.",
                capital(&winners),
                phrase(w)
            ),
            Some(w) => {
                let held = |i: usize| {
                    let spot = view.seats.get(i)?;
                    (spot.cards.len() == 2).then(|| {
                        best(&[spot.cards.as_slice(), view.board.as_slice()].concat()).rank
                    })
                };
                // The strongest of the hands that lost, as far as they lie open.
                let next = (0..SEATS)
                    .filter(|&i| i != lead && end.words.get(i).is_some_and(|w| !w.is_empty()))
                    .max_by_key(|&i| held(i));
                let owner = |i: usize| {
                    if me == Some(i) {
                        "your".to_owned()
                    } else {
                        format!("{}'s", name(i))
                    }
                };
                let bare = |p: &str| p.strip_prefix("a ").unwrap_or(p).to_owned();
                match next {
                    Some(other) => {
                        let (a, b) = (phrase(w), phrase(&end.words[other]));
                        let plural = !a.starts_with("a ") && !a.ends_with(" high");
                        let beats = if plural { "beat" } else { "beats" };
                        if a == b {
                            format!(
                                "{} {} {beats} {} on the next card.",
                                capital(&owner(lead)),
                                bare(&a),
                                owner(other)
                            )
                        } else {
                            format!(
                                "{} {} {beats} {} {}.",
                                capital(&owner(lead)),
                                bare(&a),
                                owner(other),
                                bare(&b)
                            )
                        }
                    }
                    None => format!("{} {verb} with {}.", capital(&winners), phrase(w)),
                }
            }
        }
    };
    Some(Ending {
        title,
        under,
        sentence,
        mine,
        five,
    })
}

/// The blinds in words, and what they are for.
pub fn blinds(view: &TableView) -> (String, String) {
    let (small, big) = view.blinds;
    let goes = if view.level + 1 < BLINDS.len() {
        format!("they go up every {HANDS_A_LEVEL} hands")
    } else {
        "they stay here".to_owned()
    };
    (
        format!("Blinds {} and {}", thousands(small), thousands(big)),
        format!("forced bets that start each pot, {goes}"),
    )
}

/// What "Next hand" says of the blinds to come.
pub fn next_blinds(view: &TableView) -> String {
    let next = ((view.hand / HANDS_A_LEVEL) as usize).min(BLINDS.len() - 1);
    let (small, big) = BLINDS[next];
    if next == view.level {
        format!(
            "blinds stay at {} and {}",
            thousands(view.blinds.0),
            thousands(view.blinds.1)
        )
    } else {
        format!(
            "blinds go up to {} and {}",
            thousands(small),
            thousands(big)
        )
    }
}

/// One move button: its accessible name, its face, its line, and whether the
/// rules allow it.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Button {
    pub name: String,
    pub face: String,
    pub line: String,
    pub can: bool,
}

/// Fold, Check or Call, and Raise. `legal` is what the rules allow now,
/// `stack` the chips left, `to` where the raise stands.
pub fn moves(legal: &Legal, stack: u32, to: u32) -> [Button; 3] {
    let button = |name: String, face: String, line: String, can: bool| Button {
        name,
        face,
        line,
        can,
    };
    let call = legal.call.unwrap_or(0);
    let fold = if legal.check {
        "checking is free"
    } else {
        "quit this hand"
    };
    let middle = match legal.call {
        Some(n) => {
            let line = if n >= stack {
                "all your chips, all in".to_owned()
            } else {
                format!("stay in, {} left", thousands(stack - n))
            };
            button(
                format!("Call {n}"),
                format!("Call {}", thousands(n)),
                line,
                true,
            )
        }
        None => button(
            "Check".to_owned(),
            "Check".to_owned(),
            "stay in for free".to_owned(),
            legal.check,
        ),
    };
    let raise = match legal.raise {
        Some((_, high)) if to >= high => button(
            "All in".to_owned(),
            "All in".to_owned(),
            format!("put in all your {}", thousands(stack)),
            true,
        ),
        Some(_) => button(
            format!("Raise {to}"),
            format!("Raise to {}", thousands(to)),
            "make them pay more".to_owned(),
            true,
        ),
        None => {
            let why = if legal.call.is_some() && call >= stack {
                "calling takes all you have"
            } else {
                "no raise to be made now"
            };
            button(
                "Raise".to_owned(),
                "Raise".to_owned(),
                why.to_owned(),
                false,
            )
        }
    };
    [
        button("Fold".to_owned(), "Fold".to_owned(), fold.to_owned(), true),
        middle,
        raise,
    ]
}

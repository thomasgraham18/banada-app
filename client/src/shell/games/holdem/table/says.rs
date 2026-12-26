//! The drawn table's words, in the drawing's wording: Mr. Walrus's lines, the
//! headline (`settle`), the tags on the seats, the keys and their tips. Amounts
//! come from the view; names are the caller's.

use banada_core::holdem::{Legal, Street, TableView, BLINDS, HANDS_A_LEVEL, SEATS, START};

use super::{
    raise::{Comes, Refusal},
    show::Tag,
};
use crate::shell::games::{holdem::words, thousands};

/// What Mr. Walrus explains once, the first time it happens. Each is a bit of
/// `Save::heard`, so their order stays.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum New {
    Blind,
    Blinds,
    Cards,
    Check,
    Price,
    Fold,
    Flop,
    Turn,
    River,
}

/// What Mr. Walrus says at the table.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Line {
    #[default]
    None,
    BlindsUp { bigger_chips: bool },
    /// The first time: what you pay as a blind (0: two others pay).
    Blinds(u32),
    /// The first time your cards come.
    Yours,
    /// `raiser`: who put the price up on this street, and whether it opened.
    /// `new`: the first time of its kind.
    YourMove { raiser: Option<(usize, bool)>, check: bool, owe: u32, new: bool },
    /// The first time you fold.
    FoldFine,
    /// You folded with this much in.
    Stays(u32),
    LetMeSee,
    CardsUp,
    Street(Street),
    /// The first time it comes.
    NewStreet(Street),
    WellPlayed,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tone {
    Win,
    Lose,
    Even,
    Up,
    AllIn,
    Calm,
}

/// Before a game, and after one.
pub const WELCOME: &str = "Pull up a chair.";
pub const WON_GAME: &str = "The table is yours.";
pub const LOST_GAME: &str = "Good game. Another?";
pub const THANKS: &str = "Heh heh.";
pub const NO_TIP: &str = "Not enough shells for that tip";

pub const TIP_PUCK: &str = "The dealer button. The two seats after it pay the blinds, and it moves on every hand.";
pub const TIP_BLINDS: &str = "Two seats pay these before the cards come, so there is always something to win.";
pub const TIP_HALF: &str = "Raise by half of what\u{2019}s in the pot.";
pub const TIP_POT: &str = "Raise by as much as the pot.";
pub const TIP_DOUBLE: &str = "Twice the raise you have now.";
pub const TIP_MAX: &str = "All your chips.";
pub const TIP_IN: &str = "Everything you have put in this hand. It goes to whoever wins it.";
pub const TIP_CHIPS: &str = "Your chips for this game. Your shells stay in your purse.";

fn capital(words: &str) -> String {
    let mut all = words.chars();
    all.next().map_or_else(String::new, |c| c.to_uppercase().chain(all).collect())
}

/// A name cut short where it can't stand whole.
pub fn clip(name: &str) -> String {
    if name.chars().count() > 11 {
        format!("{}\u{2026}", name.chars().take(9).collect::<String>().trim_end())
    } else {
        name.to_owned()
    }
}

pub fn line(line: &Line, name: &dyn Fn(usize) -> String) -> String {
    match *line {
        Line::None => String::new(),
        Line::BlindsUp { bigger_chips: true } => "Blinds go up. Bigger chips, too.".to_owned(),
        Line::BlindsUp { bigger_chips: false } => "Blinds go up.".to_owned(),
        Line::Blinds(0) => "Two seats start the pot. We take turns.".to_owned(),
        Line::Blinds(n) => format!("Your turn to start the pot: {}.", thousands(n)),
        Line::Yours => "These two are yours alone.".to_owned(),
        Line::FoldFine => "Folding is fine. Most hands aren\u{2019}t worth it.".to_owned(),
        Line::YourMove { check: true, new: true, .. } => "Nobody has bet. Checking is free.".to_owned(),
        Line::YourMove { new: true, owe, .. } => format!("{} to stay in. Not sure? Ask me.", thousands(owe)),
        Line::YourMove { check: true, .. } => "Your move. Checking is free.".to_owned(),
        Line::YourMove { raiser, owe, .. } => {
            let who = raiser.map_or_else(|| "Your move.".to_owned(), |(i, bet)| format!("{} {}.", name(i), if bet { "bet" } else { "raised" }));
            format!("{who} {} to stay in.", thousands(owe))
        }
        Line::Stays(n) => format!("Your {} stays in the pot.", thousands(n)),
        Line::LetMeSee => "Let me see...".to_owned(),
        Line::CardsUp => "No more bets. Cards up.".to_owned(),
        Line::Street(Street::Preflop) => String::new(),
        Line::Street(Street::Flop) => "The flop.".to_owned(),
        Line::Street(Street::Turn) => "The turn.".to_owned(),
        Line::Street(Street::River) => "The river.".to_owned(),
        Line::NewStreet(Street::Flop) => "These are for everyone. Best five cards win.".to_owned(),
        Line::NewStreet(Street::Turn) => "One more for everyone.".to_owned(),
        Line::NewStreet(_) => "The last card. Then we see who wins.".to_owned(),
        Line::WellPlayed => "Well played.".to_owned(),
    }
}

pub fn tag(tag: &Tag) -> (String, Tone) {
    let (words, tone) = match tag {
        Tag::Fold => ("Fold", Tone::Lose),
        Tag::Check => ("Check", Tone::Even),
        Tag::AllIn => ("All in", Tone::AllIn),
        Tag::Call => ("Call", Tone::Win),
        Tag::Raise => ("Raise", Tone::Up),
        Tag::Bet => ("Bet", Tone::Up),
        Tag::Hand { words, won } => return (capital(&kind(words)), if *won { Tone::Win } else { Tone::Lose }),
    };
    (words.to_owned(), tone)
}

/// "two pair", "flush"; a high card by its rank, "ace high".
fn kind(hand: &str) -> String {
    match words::category(hand).map(|i| words::HANDS[i]) {
        Some("High card") | None => words::phrase(hand),
        Some(kind) => kind.to_lowercase(),
    }
}

/// The hand in full inside a sentence: "pair of nines".
fn ranked(hand: &str) -> String {
    if hand.starts_with("High card") { words::phrase(hand) } else { hand.to_lowercase() }
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Head {
    pub title: String,
    pub sub: String,
    pub tone: Tone,
}

/// The names as one: "You and Bolt".
fn all_of(seats: &[usize], me: Option<usize>, name: &dyn Fn(usize) -> String) -> String {
    let all: Vec<String> = seats.iter().map(|&i| if me == Some(i) { "You".to_owned() } else { name(i) }).collect();
    all.join(" and ")
}

/// How the hand ended. `net`: what you have more than before it (`Show::net`;
/// unknown for a hand only met at its end).
pub fn headline(view: &TableView, me: Option<usize>, net: Option<i64>, name: &dyn Fn(usize) -> String) -> Option<Head> {
    let end = view.end.as_ref()?;
    let main = end.pots.first()?;
    let best = *main.winners.first()?;
    let live = |i: usize| view.seats.get(i).is_some_and(|s| !s.out && !s.folded);
    let words_of = |i: usize| end.words.get(i).map(String::as_str).filter(|w| !w.is_empty());
    let tops: Vec<usize> = end.pots.iter().flat_map(|p| p.winners.iter().copied()).collect();
    let mine = me.is_some_and(|m| tops.contains(&m));
    let inn = me.is_some_and(|m| view.seats.get(m).is_some_and(|s| !s.out));
    let folded = me.is_some_and(|m| view.seats.get(m).is_some_and(|s| s.folded));
    let short = |i: usize| if me == Some(i) { "your".to_owned() } else { format!("{}\u{2019}s", name(i)) };
    let alone = (0..SEATS).filter(|&i| live(i)).count() < 2;

    let mut sub = "Everyone else folded".to_owned();
    if let Some(won) = words_of(best).filter(|_| !alone) {
        // Who to measure the winner against: the best of the others if you
        // won, else you.
        let strength = |i: usize| {
            let spot = &view.seats[i];
            (spot.cards.len() == 2).then(|| banada_core::holdem::best(&[spot.cards.as_slice(), view.board.as_slice()].concat()).rank)
        };
        let rival = match me {
            Some(m) if main.winners.contains(&m) => (0..SEATS)
                .filter(|&i| live(i) && !main.winners.contains(&i))
                .max_by_key(|&i| strength(i)),
            Some(m) if inn && !folded => Some(m),
            _ => None,
        }
        .and_then(|i| Some((i, words_of(i)?)));
        sub = match rival {
            _ if main.winners.len() > 1 => "The pot is shared".to_owned(),
            Some((r, lost)) if kind(won) == kind(lost) && ranked(won) != ranked(lost) => {
                let whose = if me == Some(r) { "yours".to_owned() } else { short(r) };
                format!("{} higher {} beats {whose}", capital(&short(best)), kind(won))
            }
            Some((r, lost)) => {
                let beat = if kind(won) == "two pair" { "beat" } else { "beats" };
                let high = if kind(won) == kind(lost) { " on the higher cards" } else { "" };
                format!("{} {} {beat} {} {}{high}", capital(&short(best)), kind(won), short(r), kind(lost))
            }
            None => format!("{} {}", capital(&short(best)), ranked(won)),
        };
        if end.pots.len() > 1 && !mine && tops.iter().any(|&i| i != tops[0]) {
            let each: Vec<String> = end.pots.iter().enumerate().map(|(k, p)| format!("{} pot: {}", if k == 0 { "Main" } else { "Side" }, all_of(&p.winners, me, name))).collect();
            sub = each.join(". ");
        }
    }

    let amount = |n: i64| thousands(u32::try_from(n.unsigned_abs()).unwrap_or(u32::MAX));
    let (title, tone) = match net.filter(|_| inn) {
        Some(n) if n > 0 => (format!("You win {}", amount(n)), Tone::Win),
        Some(0) if mine => ("Even".to_owned(), Tone::Even),
        Some(n) if n < 0 && !folded => (format!("You lose {}", amount(n)), Tone::Lose),
        _ => {
            // Taken up half way: that you won is known, not how much.
            let one = main.winners.len() == 1 && me != Some(best);
            (format!("{} win{}", all_of(&main.winners, me, name), if one { "s" } else { "" }), if mine && inn { Tone::Win } else { Tone::Calm })
        }
    };
    Some(Head { title, sub, tone })
}

/// The pot's label and number, the side pots spelled out.
pub fn pot(number: u32, side: &[u32]) -> (&'static str, String) {
    if side.len() > 1 {
        ("Pots", side.iter().map(|&n| thousands(n)).collect::<Vec<_>>().join(" + "))
    } else {
        ("Pot", thousands(number))
    }
}

/// The blinds in the print, and when they rise.
pub fn blinds(view: &TableView) -> (String, String) {
    let (small, big) = view.blinds;
    let left = HANDS_A_LEVEL - view.hand.saturating_sub(1) % HANDS_A_LEVEL;
    let up = match () {
        _ if view.level + 1 >= BLINDS.len() => "As high as they go".to_owned(),
        _ if left > 1 => format!("Up in {left} hands"),
        _ => "Up next hand".to_owned(),
    };
    (format!("Blinds {} / {}", thousands(small), thousands(big)), up)
}

pub fn fold_tip(legal: &Legal, put_in: u32) -> String {
    match () {
        _ if legal.check => String::new(),
        _ if put_in > 0 => format!("Give up this hand. The {} you put in stays in the pot.", thousands(put_in)),
        _ => "Give up this hand.".to_owned(),
    }
}

/// The middle key. `legal` `None`: not your turn.
pub fn call_face(legal: Option<&Legal>, stack: u32) -> String {
    match legal {
        None => "Call".to_owned(),
        Some(Legal { check: true, .. }) => "Check".to_owned(),
        Some(l) => {
            let owe = l.call.unwrap_or(0);
            format!("{} {}", if owe >= stack { "All in" } else { "Call" }, thousands(owe))
        }
    }
}

pub fn call_tip(legal: &Legal) -> String {
    match legal.call {
        Some(n) if !legal.check => format!("Put in {} to stay in this hand.", thousands(n)),
        _ => "Stay in without paying.".to_owned(),
    }
}

/// The Raise key. `to`: `Raise::to`; `bet`: the view's.
pub fn raise_face(legal: Option<&Legal>, to: Option<u32>, bet: u32) -> String {
    match (legal.and_then(|l| l.raise), to) {
        (Some((_, high)), Some(to)) if to == high => format!("All in {}", thousands(to)),
        (Some(_), Some(to)) => format!("{} {}", if bet > 0 { "Raise to" } else { "Bet" }, thousands(to)),
        _ => "Raise".to_owned(),
    }
}

/// `own`: your bet already made.
pub fn raise_tip(to: u32, own: u32) -> String {
    format!("Put in {}. Everyone else has to match it or fold.", thousands(to.saturating_sub(own)))
}

pub fn refusal(why: Refusal) -> String {
    match why {
        Refusal::PickUp => "Pick up a chip first".to_owned(),
        Refusal::CallOrFold => "You can only call or fold now".to_owned(),
        Refusal::AllIn => "That\u{2019}s all your chips".to_owned(),
    }
}

/// Under your ring while chips are laid in it: what is missing, or what they
/// make. `bet`: the table's.
pub fn comes(what: Comes, bet: u32) -> Option<String> {
    let raise = if bet > 0 { "raise" } else { "bet" };
    match what {
        Comes::Nothing => None,
        Comes::MoreToCall(n) => Some(format!("{} more to call", thousands(n))),
        Comes::Call => Some("That\u{2019}s a call".to_owned()),
        Comes::MoreToRaise(n) => Some(format!("{} more to {raise}", thousands(n))),
        Comes::Raise => Some(format!("That\u{2019}s a {raise}")),
    }
}

pub fn ordinal(n: u32) -> &'static str {
    ["1st", "2nd", "3rd", "4th", "5th", "6th"].get((n as usize).wrapping_sub(1)).copied().unwrap_or("")
}

/// Under a seat's name.
pub fn under(chips: u32, away: bool, out: Option<u32>) -> String {
    match out {
        Some(0) => "out".to_owned(),
        Some(place) => format!("out, {}", ordinal(place)),
        None => format!("{}{}", if away { "Away, " } else { "" }, thousands(chips)),
    }
}

/// The end of a game. `prize`: the shells in words, if any are paid.
pub fn game_end(place: u32, prize: Option<&str>) -> Head {
    let sub = prize.map_or_else(String::new, |p| format!("{p} shells"));
    if place == 1 {
        return Head { title: "You win the game".to_owned(), sub, tone: Tone::Win };
    }
    Head { title: format!("You finish {}", ordinal(place)), sub, tone: if prize.is_some() { Tone::Even } else { Tone::Calm } }
}

/// What everyone starts with, for the rules' page.
pub fn start() -> String {
    format!("Everyone starts with {} chips, never shells. Last one with chips wins.", thousands(START))
}

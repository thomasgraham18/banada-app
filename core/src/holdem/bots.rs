//! The buddies at the table: how each temper plays, its tell, and the eight
//! regulars. A buddy gets what a player gets (`TableView`, its own `Mine`) and
//! the caller's dice, so it can't see more and the same dice play the same way.
//! Whole numbers only; shares are in thousandths.

use serde::{Deserialize, Serialize};

use super::{
    best,
    equity::{draw, equity, top_share},
    Card, Legal, Mine, Move, Rng, TableView, Who,
};
use crate::buddy::{digest, Buddy, Glow, Species, Temper};

/// How one temper plays.
struct Ways {
    /// Percent of starting hands it puts chips in with.
    enters: u32,
    /// Strength it bets at (500: its fair share).
    raise_at: u32,
    /// Strength it raises a bet at.
    raise_over: u32,
    /// Added to what it wants before it calls.
    margin: i32,
    /// Percent of chances it bets with nothing.
    bluffs: u32,
    /// Percent of its range it still plays against a raise.
    stays: u32,
    /// Its usual bet, percent of the pot.
    size: u32,
    /// A moment for its tell comes one time in this many.
    tell_in: u32,
    /// How often it really is strong when it puts chips in: the tell shows
    /// less on the commoner side, so that it stays true 7 times in 10.
    strong: u32,
}

/// Sleepy, Nosy, Brave, Chatty, Gremlin (`Temper::ALL`'s order). Gremlin's
/// `raise_at` and `margin` are rolled anew for every hand.
#[rustfmt::skip]
const WAYS: [Ways; 5] = [
    Ways { enters: 18, raise_at: 720, raise_over: 800, margin: 60, bluffs: 1, stays: 60, size: 70, tell_in: 3, strong: 905 },
    Ways { enters: 60, raise_at: 850, raise_over: 910, margin: -120, bluffs: 2, stays: 95, size: 50, tell_in: 3, strong: 740 },
    Ways { enters: 35, raise_at: 560, raise_over: 620, margin: -20, bluffs: 18, stays: 65, size: 80, tell_in: 3, strong: 815 },
    Ways { enters: 50, raise_at: 640, raise_over: 700, margin: -40, bluffs: 8, stays: 65, size: 60, tell_in: 2, strong: 855 },
    Ways { enters: 40, raise_at: 700, raise_over: 760, margin: 0, bluffs: 15, stays: 60, size: 60, tell_in: 3, strong: 830 },
];

/// By skill 0 to 3: how far its judgement is off, either way.
const NOISE: [u32; 4] = [180, 110, 60, 25];
/// ...the percent of the pot odds it goes by...
const ODDS: [i32; 4] = [30, 60, 85, 100];
/// ...how much it takes a bet to mean a good hand (a pot-sized one adds this
/// to what it wants before calling)...
const RESPECT: [i32; 4] = [0, 150, 320, 480];
/// ...the percent of its temper's bluffs it still tries...
const RESTRAINT: [u32; 4] = [100, 85, 65, 50];
/// ...and the percent of folds it calls instead.
const MISTAKES: [u32; 4] = [12, 7, 3, 1];

/// A little movement a buddy sometimes makes as it puts chips in.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Gesture {
    Tap,
    Scratch,
    Yawn,
    Wiggle,
    Peek,
    Sigh,
}

impl Gesture {
    pub const ALL: [Gesture; 6] =
        [Gesture::Tap, Gesture::Scratch, Gesture::Yawn, Gesture::Wiggle, Gesture::Peek, Gesture::Sigh];
}

/// Who is deciding.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Style {
    pub temper: Temper,
    /// 0 to 3.
    pub skill: u8,
    /// Its one gesture, and whether it means strong. Never told.
    tell: (Gesture, bool),
}

impl Style {
    /// `key`: who it is, for its tell.
    pub fn new(temper: Temper, skill: u8, key: &str) -> Style {
        let d = digest("banada-holdem-tell", key);
        let gesture = Gesture::ALL[usize::from(d[0]) % Gesture::ALL.len()];
        Style { temper, skill: skill.min(3), tell: (gesture, d[1] & 1 == 1) }
    }

    pub fn of(who: &Who) -> Style {
        Style::new(who.temper, who.skill, &who.key)
    }

    #[cfg(test)]
    pub(super) fn tell(&self) -> (Gesture, bool) {
        self.tell
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Thought {
    pub play: Move,
    pub tell: Option<Gesture>,
}

/// A thought, and what was behind it.
pub(super) struct Reasoned {
    pub thought: Thought,
    /// What the cards are really worth (500: its fair share).
    #[cfg_attr(not(test), allow(dead_code))]
    pub strength: u32,
    /// Chips went in as a bluff.
    #[cfg_attr(not(test), allow(dead_code))]
    pub bluff: bool,
}

/// The move for the seat whose turn it is. Always one `legal` allows.
pub fn decide(view: &TableView, mine: &Mine, style: &Style, dice: &mut Rng) -> Thought {
    think(view, mine, style, dice).thought
}

/// Put equity on one scale however many are in: the fair share is 500.
fn even(equity: u32, fair: u32) -> u32 {
    if equity <= fair {
        equity * 500 / fair
    } else {
        500 + (equity - fair) * 500 / (1000 - fair)
    }
}

/// `value` off by up to `by` either way, kept in 0 to 1000.
fn blur(value: u32, by: u32, dice: &mut Rng) -> u32 {
    (value + dice.below(2 * by + 1)).saturating_sub(by).min(1000)
}

/// The move `legal` allows: the one asked for, else check, else fold.
pub(super) fn checked(legal: Legal, mv: Move) -> Move {
    let fine = match mv {
        Move::Fold => !legal.check,
        Move::Check => legal.check,
        Move::Call => legal.call.is_some(),
        Move::Raise { to } => legal.raise.is_some_and(|(low, high)| (low..=high).contains(&to)),
    };
    match mv {
        _ if fine => mv,
        _ if legal.check => Move::Check,
        _ => Move::Fold,
    }
}

pub(super) fn think(view: &TableView, mine: &Mine, style: &Style, dice: &mut Rng) -> Reasoned {
    let legal = mine.legal.unwrap_or_default();
    let Ok(hole) = <[Card; 2]>::try_from(mine.cards.as_slice()) else {
        let thought = Thought { play: checked(legal, Move::Fold), tell: None };
        return Reasoned { thought, strength: 0, bluff: false };
    };
    let ways = &WAYS[style.temper as usize];
    let skill = usize::from(style.skill.min(3));
    let gremlin = style.temper == Temper::Gremlin;

    // Dice that stay the same for the whole of this seat's hand.
    let seed = u64::from(view.hand) << 24
        | (mine.seat as u64) << 16
        | u64::from(hole[0].0) << 8
        | u64::from(hole[1].0);
    let mut hand = Rng::new(seed);
    let (raise_at, raise_over, margin, slow) = if gremlin {
        let at = 500 + hand.below(401);
        (at, at + 60, hand.below(81) as i32 - 40, hand.below(4) == 0)
    } else {
        (ways.raise_at, ways.raise_over, ways.margin, false)
    };

    let opponents = (view.seats.iter().enumerate())
        .filter(|(i, s)| *i != mine.seat && !s.out && !s.folded)
        .count()
        .clamp(1, 3);
    let bluffs = ways.bluffs * RESTRAINT[skill];
    let pot: u32 = view.pots.iter().sum();
    let to_call = legal.call.unwrap_or(0);
    let pair = hole[0].rank() == hole[1].rank();
    let can_raise = legal.raise.is_some();
    // A bluff only where it is cheap to try.
    let cheap = to_call <= pot / 2;

    let mut bluff = false;
    let mut raising = false;
    let strength;
    let calls;
    if view.board.is_empty() {
        let top = top_share(hole[0], hole[1]);
        strength = 1000 - top;
        let seen = blur(top, NOISE[skill], dice);
        let raised = view.bet > view.blinds.1;
        let raise_top = (1000 - raise_at.min(1000)) / 3;
        let raise_top = if raised { raise_top / 2 } else { raise_top };
        if can_raise && seen < raise_top && !slow {
            raising = true;
        } else if can_raise && !raised && dice.below(10_000) < bluffs {
            (raising, bluff) = (true, seen >= ways.enters * 10);
        }
        let mut range = (ways.enters * 10) as i32;
        if raised {
            range = range * ways.stays as i32 / 100 - margin / 2;
            // A big raise asks for better cards, of those who count.
            if to_call > 6 * view.blinds.1 {
                range -= range * ODDS[skill] / 200;
            }
        }
        calls = (seen as i32) < range || (pair && style.temper == Temper::Nosy);
    } else {
        let worth = equity(hole, &view.board, opponents, dice);
        let fair = 1000 / (opponents as u32 + 1);
        strength = even(worth, fair);
        let seen = blur(worth, NOISE[skill], dice);
        let seen_strength = even(seen, fair);
        let at = if to_call > 0 {
            // The bigger the bet, the more it takes to raise it.
            raise_over + 200 * to_call / (pot + to_call)
        } else {
            raise_at
        };
        let drawing = draw(hole, &view.board);
        if can_raise && seen_strength >= at && !slow {
            raising = true;
        } else if can_raise && cheap && dice.below(10_000) < bluffs {
            (raising, bluff) = (true, strength < 500);
        } else if can_raise && cheap && drawing && style.temper == Temper::Brave {
            raising = dice.below(2) == 0;
            bluff = raising && strength < 500;
        }
        let odds = (to_call * 1000 / (pot + to_call).max(1)) as i32;
        let need = (fair as i32 * (100 - ODDS[skill]) + odds * ODDS[skill]) / 100 + margin;
        // Whoever bets seldom holds just anything.
        let need = need + 2 * odds * RESPECT[skill] / 1000;
        let need = need + if drawing { -100 } else { 0 };
        // Nosy hardly folds a pair of its own.
        let own_pair = best(&[hole.as_slice(), &view.board].concat()).rank.category()
            > best(&view.board).rank.category();
        let keeps = style.temper == Temper::Nosy && own_pair && dice.below(20) != 0;
        calls = keeps || seen as i32 >= need;
    }

    let play = match legal.raise {
        Some((low, high)) if raising => {
            let percent = if gremlin {
                // Tiny, sudden and huge, or nothing special.
                [0, 200, ways.size][dice.below(3) as usize]
            } else {
                ways.size
            };
            let extra = u64::from(pot + to_call) * u64::from(percent) / 100;
            let to = u64::from(view.bet) + extra;
            Move::Raise { to: u32::try_from(to).unwrap_or(high).clamp(low, high) }
        }
        _ if legal.check => Move::Check,
        _ if calls || dice.below(100) < MISTAKES[skill] => Move::Call,
        _ => Move::Fold,
    };
    let play = checked(legal, play);
    bluff &= matches!(play, Move::Raise { .. });

    let mut tell = None;
    if matches!(play, Move::Call | Move::Raise { .. }) && dice.below(ways.tell_in) == 0 {
        let (gesture, means_strong) = style.tell;
        let honest = dice.below(10) < 7;
        let strong = strength > 500;
        let (this, other) = if strong {
            (ways.strong, 1000 - ways.strong)
        } else {
            (1000 - ways.strong, ways.strong)
        };
        if (strong == means_strong) == honest && dice.below(this) < other {
            tell = Some(gesture);
        }
    }
    Reasoned { thought: Thought { play, tell }, strength, bluff }
}

/// Someone made up, to fill a seat.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Regular {
    pub key: &'static str,
    pub name: &'static str,
    pub species: Species,
    pub glow: Glow,
    pub accent: Glow,
    pub temper: Temper,
    pub skill: u8,
}

impl Regular {
    /// Its looks, to draw it by.
    pub fn buddy(&self) -> Buddy {
        let Regular { species, glow, accent, temper, .. } = *self;
        Buddy { species, glow, accent, temper, aura: None }
    }

    pub fn who(&self) -> Who {
        Who { key: self.key.to_owned(), real: false, temper: self.temper, skill: self.skill }
    }
}

macro_rules! regular {
    ($n:literal, $name:literal, $species:ident, $glow:ident, $accent:ident, $temper:ident, $skill:literal) => {
        Regular {
            key: concat!("regular:", $n),
            name: $name,
            species: Species::$species,
            glow: Glow::$glow,
            accent: Glow::$accent,
            temper: Temper::$temper,
            skill: $skill,
        }
    };
}

pub const REGULARS: [Regular; 8] = [
    regular!(0, "Mittens", Seal, Cyan, Amber, Sleepy, 2),
    regular!(1, "Waffles", Bear, Amber, Violet, Nosy, 1),
    regular!(2, "Pickle", Fox, Mint, Amber, Brave, 2),
    regular!(3, "Biscuit", Penguin, Violet, Cyan, Chatty, 1),
    regular!(4, "Gizmo", Crab, Mint, Violet, Gremlin, 1),
    regular!(5, "Pudding", Otter, Amber, Cyan, Nosy, 0),
    regular!(6, "Juniper", Owl, Violet, Mint, Sleepy, 3),
    regular!(7, "Rocket", Puffin, Cyan, Mint, Brave, 3),
];

/// The player's buddy's answer to "What would you do?".
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Advice {
    pub play: Move,
    pub line: &'static str,
}

/// What a buddy of this temper would do with the player's cards, and how it
/// says so. Once a game, which the caller sees to.
pub fn advice(view: &TableView, mine: &Mine, style: &Style, dice: &mut Rng) -> Advice {
    let play = decide(view, mine, style, dice).play;
    // Fold, check, call, raise.
    let lines: [&str; 4] = match style.temper {
        Temper::Sleepy => [
            "Let it go. We can nap till the next one.",
            "Check. It costs nothing, not even getting up.",
            "Call, I suppose. Wake me if it wins.",
            "Raise. I'm awake for this one.",
        ],
        Temper::Nosy => [
            "Fold, though I'd love to know what they've got.",
            "Check, and let's watch what they do.",
            "Call! I have to see those cards.",
            "Raise, and watch their faces closely.",
        ],
        Temper::Brave => [
            "Fold. Even I pick my fights.",
            "Check. Let them come to us.",
            "Call. We're not scared of that.",
            "Raise! Go on, make them think.",
        ],
        Temper::Chatty => [
            "Fold, and I'll tell you a story while we wait!",
            "Check! More time to chat!",
            "Call! I want to see how this turns out!",
            "Raise! Oh, this is exciting!",
        ],
        Temper::Gremlin => [
            "Fold. Or don't. No, fold.",
            "Check. Looking innocent is free.",
            "Call. What's the worst that could happen?",
            "Raise. Because it's funny.",
        ],
    };
    let line = lines[match play {
        Move::Fold => 0,
        Move::Check => 1,
        Move::Call => 2,
        Move::Raise { .. } => 3,
    }];
    Advice { play, line }
}

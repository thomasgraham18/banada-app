//! The Walrus's Cut, the property game round the frozen lake: claim spots, build
//! igloos and lodges, and catch Mr. Walrus short-changing you. Play money
//! only ("pebbles"), never shells.
//!
//! These are only the rules (`rooms::Rules`): the shared friends' table seats
//! people, times turns and lets buddies play. Nothing here is secret from a
//! seat except the deck's order and which payment the Walrus will fiddle.

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::{
    gamenight_result::NightGame,
    pot::Pot,
    rooms::{BotStyle, Dice, Rules, Told},
};

mod bot;
#[cfg(test)]
mod tests;

/// Spaces round the lake; the Hearth is 0.
pub const SPACES: usize = 24;
pub const SPOTS: usize = 16;
pub const MAX_PLAYERS: usize = 6;
pub const START_CASH: i32 = 250;
pub const SEAT_EXTRA: i32 = 15;
pub const WARMUP: i32 = 40;
pub const WARMUP_LAST: i32 = 60;
pub const HOT_SPRING: i32 = 20;
pub const SLED_FARE: i32 = 20;
pub const SUPPER: i32 = 20;
pub const MAYOR: i32 = 100;
pub const SOCK_START: i32 = 30;
/// Under this many pebbles is nearly broke.
const SKINT: i32 = 30;
/// Every cheat and every HEY! is this much.
pub const PEBBLE: i32 = 10;
/// Events kept for the screen.
const EVENTS: usize = 16;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum Space {
    Hearth,
    /// An index into `SPOT_LIST`.
    Spot(usize),
    FishingHole,
    IceBlock,
    ThinIce,
    Stall,
    HotSpring,
}

pub const SLIDE_TO: usize = 21;

pub const BOARD: [Space; SPACES] = {
    use Space::*;
    [
        Hearth, Spot(0), Spot(1), FishingHole, Spot(2), Spot(3), IceBlock, Spot(4), Spot(5), ThinIce, Spot(6), Spot(7), Stall, Spot(8), Spot(9), IceBlock, Spot(10), Spot(11), IceBlock, Spot(12),
        Spot(13), HotSpring, Spot(14), Spot(15),
    ]
};

/// Each spot's name and price.
pub const SPOT_LIST: [(&str, i32); SPOTS] = [
    ("Driftwood Dock", 60),
    ("Net Menders' Nook", 60),
    ("Puffin Perch", 70),
    ("Kelp Cellar", 70),
    ("Smokehouse Lane", 80),
    ("Lantern Steps", 80),
    ("Sled Shed", 90),
    ("Whalebone Arch", 90),
    ("Snowman Square", 100),
    ("Cocoa Corner", 100),
    ("Bell Tower", 110),
    ("Skaters' Bend", 110),
    ("Aurora Lookout", 120),
    ("Star Chart Hill", 120),
    ("Grandfather Pine", 140),
    ("Chimney Rise", 140),
];

/// Where a spot sits on the board.
pub fn space_of(spot: usize) -> usize {
    BOARD.iter().position(|s| *s == Space::Spot(spot)).unwrap_or(0)
}

/// The Legend cards: who thaws, and what they say.
pub const CARDS: [(&str, &str); 12] = [
    ("The First Fisherman", "\"The nets are full tonight.\" You collect 40p. Everyone else collects 20p."),
    ("The Lantern Keeper", "\"Lodges need shovelling.\" Every buddy pays the bank 20p per lodge."),
    ("The Kind Giant", "\"Nobody goes cold on my watch.\" The buddy with the lowest total collects 60p."),
    ("The Snow Queen's Tax Man", "\"Deep pockets, I see.\" The buddy with the most cash pays every other buddy 15p."),
    ("The Master Builder", "\"Hold my mittens.\" Put a free igloo on one of your bare spots. None? Collect 30p."),
    ("The Sled Dog Who Knew the Way", "Move to any spot nobody owns; you may buy it. None left? Go to the Hearth and collect your warm-up."),
    ("The Sleeping Mammoth", "\"It rolled over.\" Every buddy pays the bank 10p per built spot."),
    ("The Old Landlady", "\"Rent day, dears.\" Collect 10p from the bank for every spot you own."),
    ("The Snowball Champion", "\"Bullseye.\" Every other buddy pays you 15p."),
    ("Grandpa Tusk", "Mr. Walrus's father thaws out. \"Empty that sock, boy.\" You get half the Sock."),
    ("The Storyteller", "\"And the richest shared with the newest...\" The buddy with the highest total pays you 30p. If that is you, collect 20p."),
    ("The Skater on the Lake", "\"Keep up!\" Roll one die and move again."),
];

pub const fn rounds_for(players: usize) -> u32 {
    match players {
        0..=2 => 16,
        3 => 14,
        4 => 12,
        5 => 10,
        _ => 8,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct Spot {
    pub owner: Option<usize>,
    /// 0 bare, 1 igloo, 2 lodge.
    pub level: u8,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Player {
    pub cash: i32,
    pub pos: usize,
    /// Times this seat caught the Walrus.
    pub caught: u32,
    /// Bank payments so far, and which one of the current four he fiddles.
    payments: u32,
    fiddle: u32,
    /// Lodge rent paid to each seat, and whether this one was ever nearly
    /// broke: what Mr. Walrus rules on afterwards.
    #[serde(default)]
    lodge_stays: [u32; 6],
    #[serde(default)]
    skint: bool,
}

/// What a bank receipt was for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum For {
    WarmUp,
    FishingHole,
    HotSpring,
    Supper,
    Card,
    Spot,
    Building,
}

impl For {
    /// Whether the seat pays the bank (else the bank pays the seat).
    pub fn pays(self) -> bool {
        matches!(self, For::Spot | For::Building)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Receipt {
    pub id: u32,
    pub seat: usize,
    pub what: For,
    /// What it should have been.
    pub right: i32,
    /// What the Walrus counted out (or asked for).
    pub counted: i32,
    /// Somebody already shouted about it.
    pub closed: bool,
    /// Rolls since it was written.
    age: u8,
}

/// Something that happened, for the screen to tell.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "is", rename_all = "snake_case")]
pub enum Event {
    Rolled { seat: usize, dice: [u8; 2] },
    Moved { seat: usize, to: usize },
    Rent { from: usize, to: usize, spot: usize, amount: i32 },
    Gave { from: usize, to: usize, amount: i32 },
    Bank { seat: usize, what: For, amount: i32 },
    Fee { seat: usize, amount: i32 },
    Bought { seat: usize, spot: usize },
    BoughtOut { seat: usize, from: usize, spot: usize },
    Built { seat: usize, spot: usize, level: u8 },
    Card { seat: usize, card: usize },
    Hey { by: usize, seat: usize, caught: bool },
    Round { n: u32 },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Phase {
    Roll,
    /// Choose which die to move by.
    Pick,
    Buy { spot: usize },
    BuyOut { spot: usize },
    Stall,
    /// The Master Builder: which bare spot gets the free igloo.
    FreeIgloo,
    /// The Sled Dog: where to.
    SledDog,
    Build,
    Over,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "do", rename_all = "snake_case")]
pub enum Move {
    Roll,
    Pick { die: usize },
    Buy,
    BuyOut,
    /// Say no to a buy or buy-out, or end the turn without building.
    Skip,
    Supper,
    Kit { spot: usize },
    Sled { spot: usize },
    /// The spot for a Legend card that asks for one.
    Choose { spot: usize },
    Build { spot: usize },
    /// Shout at the Walrus about a receipt. Anyone, at any time.
    Hey { receipt: u32 },
}

/// One seat's line at the Thaw.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct Score {
    /// Pebbles in hand; a Tab already counted one and a half times.
    pub cash: i32,
    pub spots: i32,
    pub buildings: i32,
    pub mayor: i32,
    pub sock: i32,
}

impl Score {
    pub fn total(&self) -> i32 {
        self.cash + self.spots + self.buildings + self.mayor + self.sock
    }
}

/// The whole game.
#[derive(Serialize, Deserialize)]
pub struct Game {
    players: Vec<Player>,
    spots: [Spot; SPOTS],
    sock: i32,
    round: u32,
    rounds: u32,
    first: usize,
    turn: usize,
    phase: Phase,
    dice: [u8; 2],
    /// The die not moved by, for the Fishing Hole.
    unused: u8,
    /// Doubles: still to move this far once the card is done.
    pending: Option<u8>,
    deck: Vec<usize>,
    card: Option<usize>,
    receipts: Vec<Receipt>,
    next_receipt: u32,
    events: Vec<Event>,
    /// Events ever, so the screen knows which are new.
    seen: u32,
}

/// What a seat (or someone looking on) is shown: everything but the deck and
/// the Walrus's plans.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct View {
    pub players: Vec<Player>,
    pub spots: [Spot; SPOTS],
    pub sock: i32,
    pub round: u32,
    pub rounds: u32,
    pub turn: usize,
    pub phase: Phase,
    pub dice: [u8; 2],
    /// The last Legend to thaw this turn.
    pub card: Option<usize>,
    pub receipts: Vec<Receipt>,
    pub events: Vec<Event>,
    pub seen: u32,
    /// `Some` once the ice has broken.
    pub scores: Option<Vec<Score>>,
}

impl View {
    /// What a seat is worth now: pebbles, spots and what was built on them.
    pub fn total(&self, seat: usize) -> i32 {
        total(&self.players, &self.spots, seat)
    }

    pub fn owned(&self, seat: usize) -> usize {
        self.spots.iter().filter(|s| s.owner == Some(seat)).count()
    }

    pub fn rent(&self, spot: usize) -> i32 {
        rent(&self.spots, spot)
    }

    /// The bare spots `seat` could put an igloo on.
    pub fn bare(&self, seat: usize) -> Vec<usize> {
        (0..SPOTS).filter(|&i| self.spots[i] == Spot { owner: Some(seat), level: 0 }).collect()
    }

    pub fn unowned(&self) -> Vec<usize> {
        (0..SPOTS).filter(|&i| self.spots[i].owner.is_none()).collect()
    }

    /// Spots `seat` can afford to build on.
    pub fn buildable(&self, seat: usize) -> Vec<usize> {
        buildable(&self.players, &self.spots, seat)
    }

    /// The Stall's igloo kit: spots it fits and `seat` can pay for.
    pub fn kit_spots(&self, seat: usize) -> Vec<usize> {
        self.bare(seat).into_iter().filter(|&i| self.players[seat].cash >= kit_cost(i)).collect()
    }

    pub fn can_sled(&self, seat: usize) -> bool {
        self.players[seat].cash >= SLED_FARE && !self.unowned().is_empty()
    }

    /// Where die `die` would take the seat to move.
    pub fn landing(&self, die: usize) -> usize {
        (self.players[self.turn].pos + usize::from(self.dice[die % 2])) % SPACES
    }
}

pub fn cost(spot: usize, level: u8) -> i32 {
    let price = SPOT_LIST[spot].1;
    if level == 0 {
        price / 2
    } else {
        price
    }
}

pub fn kit_cost(spot: usize) -> i32 {
    cost(spot, 0) / 2
}

/// Rent here: a fifth of the price bare, three times that with an igloo, the
/// price with a lodge; half as much again for each neighbour of the same owner.
pub fn rent(spots: &[Spot; SPOTS], spot: usize) -> i32 {
    let s = spots[spot];
    let base = SPOT_LIST[spot].1 / 5;
    let rent = match s.level {
        0 => base,
        1 => 3 * base,
        _ => SPOT_LIST[spot].1,
    };
    let neighbours = [(spot + SPOTS - 1) % SPOTS, (spot + 1) % SPOTS].into_iter().filter(|&n| s.owner.is_some() && spots[n].owner == s.owner).count() as i32;
    rent * (2 + neighbours) / 2
}

fn built_value(spot: usize, level: u8) -> i32 {
    (0..level).map(|l| cost(spot, l)).sum()
}

fn total(players: &[Player], spots: &[Spot; SPOTS], seat: usize) -> i32 {
    players[seat].cash + (0..SPOTS).filter(|&i| spots[i].owner == Some(seat)).map(|i| SPOT_LIST[i].1 + built_value(i, spots[i].level)).sum::<i32>()
}

fn buildable(players: &[Player], spots: &[Spot; SPOTS], seat: usize) -> Vec<usize> {
    let cash = players[seat].cash;
    (0..SPOTS).filter(|&i| spots[i].owner == Some(seat) && spots[i].level < 2 && cash >= cost(i, spots[i].level)).collect()
}

/// The longest run of neighbouring spots each seat holds.
fn longest_run(spots: &[Spot; SPOTS], seat: usize) -> usize {
    let mine = |i: usize| spots[i % SPOTS].owner == Some(seat);
    if (0..SPOTS).all(mine) {
        return SPOTS;
    }
    // Twice round, so a run across the Hearth counts whole.
    let (mut best, mut run) = (0, 0);
    for i in 0..2 * SPOTS {
        run = if mine(i) { run + 1 } else { 0 };
        best = best.max(run);
    }
    best.min(SPOTS)
}

impl Game {
    fn say(&mut self, e: Event) {
        self.events.push(e);
        self.seen += 1;
        if self.events.len() > EVENTS {
            self.events.remove(0);
        }
    }

    fn view_of(&self) -> View {
        // The bank count is the Walrus's secret.
        let mut players = self.players.clone();
        for p in &mut players {
            (p.payments, p.fiddle) = (0, 0);
        }
        View {
            players,
            spots: self.spots,
            sock: self.sock,
            round: self.round,
            rounds: self.rounds,
            turn: self.turn,
            phase: self.phase,
            dice: self.dice,
            card: self.card,
            receipts: self.receipts.clone(),
            events: self.events.clone(),
            seen: self.seen,
            scores: (self.phase == Phase::Over).then(|| self.scores()),
        }
    }

    /// Money to or from the bank, through the Walrus's flippers: now and then
    /// he is a pebble off. Returns what moved.
    fn bank(&mut self, seat: usize, what: For, right: i32, dice: &mut Dice) -> i32 {
        let p = &mut self.players[seat];
        if p.payments.is_multiple_of(4) {
            p.fiddle = dice(4);
        }
        // One in each block of four, unless it is small or the buddy is skint.
        let cheat = p.payments % 4 == p.fiddle && right >= 2 * PEBBLE && p.cash >= 50 && (!what.pays() || p.cash >= right + PEBBLE);
        p.payments += 1;
        let off = if cheat { PEBBLE } else { 0 };
        let counted = if what.pays() { right + off } else { right - off };
        p.cash += if what.pays() { -counted } else { counted };
        self.sock += off;
        self.next_receipt += 1;
        self.receipts.push(Receipt { id: self.next_receipt, seat, what, right, counted, closed: false, age: 0 });
        self.say(Event::Bank { seat, what, amount: counted });
        counted
    }

    /// A card's fee: no receipt, he never fiddles these.
    fn fee(&mut self, seat: usize, amount: i32) {
        if amount > 0 {
            self.players[seat].cash -= amount;
            self.say(Event::Fee { seat, amount });
        }
    }

    fn give(&mut self, from: usize, to: usize, amount: i32) {
        self.players[from].cash -= amount;
        self.players[to].cash += amount;
        self.say(Event::Gave { from, to, amount });
    }

    fn lowest_total(&self, seat: usize) -> bool {
        let mine = total(&self.players, &self.spots, seat);
        (0..self.players.len()).all(|s| total(&self.players, &self.spots, s) >= mine)
    }

    fn warm_up(&mut self, seat: usize, dice: &mut Dice) {
        let amount = if self.lowest_total(seat) { WARMUP_LAST } else { WARMUP };
        self.bank(seat, For::WarmUp, amount, dice);
    }

    fn hey(&mut self, by: usize, id: u32) -> bool {
        let Some(r) = self.receipts.iter_mut().find(|r| r.id == id && !r.closed) else { return false };
        r.closed = true;
        let (seat, off) = (r.seat, (r.right - r.counted).abs());
        let caught = off > 0;
        if caught {
            // The pebble comes back out of the Sock, and the shouter gets one
            // too for keeping him honest.
            self.sock = (self.sock - off).max(0);
            self.players[seat].cash += off;
            self.players[by].cash += PEBBLE;
            self.players[by].caught += 1;
        } else {
            self.players[by].cash -= PEBBLE;
            self.sock += PEBBLE;
        }
        self.say(Event::Hey { by, seat, caught });
        true
    }

    fn start_roll(&mut self, dice: &mut Dice) {
        // A receipt can be shouted about until the roll after next.
        for r in &mut self.receipts {
            r.age += 1;
        }
        self.receipts.retain(|r| r.age < 2);
        self.card = None;
        for p in &mut self.players {
            p.skint |= p.cash < SKINT;
        }
        self.dice = [dice(6) as u8 + 1, dice(6) as u8 + 1];
        self.say(Event::Rolled { seat: self.turn, dice: self.dice });
        self.phase = Phase::Pick;
        // Doubles: a legend thaws first, then there is only one way to move.
        if self.dice[0] == self.dice[1] {
            self.pending = Some(self.dice[0]);
            self.unused = self.dice[0];
            self.thaw(dice);
        }
    }

    fn walk(&mut self, steps: u8, dice: &mut Dice) {
        let seat = self.turn;
        let from = self.players[seat].pos;
        let to = (from + usize::from(steps)) % SPACES;
        self.players[seat].pos = to;
        self.say(Event::Moved { seat, to });
        // Passing or landing on the Hearth.
        if from + usize::from(steps) >= SPACES {
            self.warm_up(seat, dice);
        }
        self.land(dice);
    }

    fn land(&mut self, dice: &mut Dice) {
        let seat = self.turn;
        match BOARD[self.players[seat].pos] {
            Space::Hearth => self.resolved(dice),
            Space::Spot(spot) => self.visit(spot, dice),
            Space::FishingHole => {
                self.bank(seat, For::FishingHole, 10 * i32::from(self.unused), dice);
                self.resolved(dice);
            }
            Space::HotSpring => {
                self.bank(seat, For::HotSpring, HOT_SPRING, dice);
                self.resolved(dice);
            }
            Space::ThinIce => {
                self.players[seat].pos = SLIDE_TO;
                self.say(Event::Moved { seat, to: SLIDE_TO });
                self.land(dice);
            }
            Space::IceBlock => self.thaw(dice),
            Space::Stall => self.phase = Phase::Stall,
        }
    }

    fn visit(&mut self, spot: usize, dice: &mut Dice) {
        let seat = self.turn;
        let price = SPOT_LIST[spot].1;
        match self.spots[spot].owner {
            None if self.players[seat].cash >= price => self.phase = Phase::Buy { spot },
            None => self.resolved(dice),
            Some(owner) if owner == seat => self.resolved(dice),
            Some(owner) => {
                let amount = rent(&self.spots, spot);
                self.players[seat].cash -= amount;
                self.players[owner].cash += amount;
                self.say(Event::Rent { from: seat, to: owner, spot, amount });
                if self.spots[spot].level == 2 {
                    self.players[seat].lodge_stays[owner] += 1;
                }
                if self.spots[spot].level == 0 && self.players[seat].cash >= 2 * price {
                    self.phase = Phase::BuyOut { spot };
                } else {
                    self.resolved(dice);
                }
            }
        }
    }

    /// A legend thaws.
    fn thaw(&mut self, dice: &mut Dice) {
        if self.deck.is_empty() {
            self.deck = shuffled(CARDS.len(), dice);
        }
        let card = self.deck.pop().unwrap_or(0);
        self.card = Some(card);
        let seat = self.turn;
        self.say(Event::Card { seat, card });
        let n = self.players.len();
        let others: Vec<usize> = (0..n).filter(|&s| s != seat).collect();
        match card {
            0 => {
                self.bank(seat, For::Card, 40, dice);
                for &s in &others {
                    self.bank(s, For::Card, 20, dice);
                }
            }
            1 | 6 => {
                for s in 0..n {
                    let count = self.spots.iter().filter(|p| p.owner == Some(s) && if card == 1 { p.level == 2 } else { p.level > 0 }).count() as i32;
                    self.fee(s, count * if card == 1 { 20 } else { 10 });
                }
            }
            2 => {
                let low = (0..n).map(|i| (seat + i) % n).min_by_key(|&s| total(&self.players, &self.spots, s)).unwrap_or(seat);
                self.bank(low, For::Card, 60, dice);
            }
            3 => {
                // Ties: the first from whoever's turn it is.
                let rich = (0..n).rev().map(|i| (seat + i) % n).max_by_key(|&s| self.players[s].cash).unwrap_or(seat);
                for s in (0..n).filter(|&s| s != rich) {
                    self.give(rich, s, 15);
                }
            }
            4 => {
                if (0..SPOTS).any(|i| self.spots[i] == Spot { owner: Some(seat), level: 0 }) {
                    self.phase = Phase::FreeIgloo;
                    return;
                }
                self.bank(seat, For::Card, 30, dice);
            }
            5 => {
                if self.spots.iter().any(|s| s.owner.is_none()) {
                    self.phase = Phase::SledDog;
                    return;
                }
                self.players[seat].pos = 0;
                self.say(Event::Moved { seat, to: 0 });
                self.warm_up(seat, dice);
            }
            7 => {
                let owned = self.spots.iter().filter(|p| p.owner == Some(seat)).count() as i32;
                if owned > 0 {
                    self.bank(seat, For::Card, 10 * owned, dice);
                }
            }
            8 => {
                for &s in &others {
                    self.give(s, seat, 15);
                }
            }
            9 => {
                // Straight out of the Sock, past the Walrus's flippers.
                let half = self.sock / 2;
                self.sock -= half;
                self.players[seat].cash += half;
                self.say(Event::Bank { seat, what: For::Card, amount: half });
            }
            10 => {
                let high = (0..n).rev().map(|i| (seat + i) % n).max_by_key(|&s| total(&self.players, &self.spots, s)).unwrap_or(seat);
                if high == seat {
                    self.bank(seat, For::Card, 20, dice);
                } else {
                    self.give(high, seat, 30);
                }
            }
            _ => {
                let die = dice(6) as u8 + 1;
                // On doubles the move still to come follows this one.
                self.unused = die;
                self.walk(die, dice);
                return;
            }
        }
        self.resolved(dice);
    }

    /// What a space or card asked is done: move on doubles, else build.
    fn resolved(&mut self, dice: &mut Dice) {
        if let Some(steps) = self.pending.take() {
            self.unused = steps;
            self.walk(steps, dice);
        } else if buildable(&self.players, &self.spots, self.turn).is_empty() {
            self.end_turn();
        } else {
            self.phase = Phase::Build;
        }
    }

    fn end_turn(&mut self) {
        self.pending = None;
        self.turn = (self.turn + 1) % self.players.len();
        self.phase = Phase::Roll;
        if self.turn == self.first {
            if self.round >= self.rounds {
                self.phase = Phase::Over;
            } else {
                self.round += 1;
                self.say(Event::Round { n: self.round });
            }
        }
    }

    fn scores(&self) -> Vec<Score> {
        let n = self.players.len();
        let runs: Vec<usize> = (0..n).map(|s| longest_run(&self.spots, s)).collect();
        let best_run = runs.iter().copied().max().unwrap_or(0);
        let mayor = best_run >= 2 && runs.iter().filter(|&&r| r == best_run).count() == 1;
        let catches = self.players.iter().map(|p| p.caught).max().unwrap_or(0);
        let catchers = self.players.iter().filter(|p| p.caught == catches).count() as i32;
        (0..n)
            .map(|s| {
                let p = &self.players[s];
                let mine = (0..SPOTS).filter(|&i| self.spots[i].owner == Some(s));
                Score {
                    cash: if p.cash < 0 { -((-p.cash * 3 + 1) / 2) } else { p.cash },
                    spots: mine.clone().map(|i| SPOT_LIST[i].1).sum(),
                    buildings: mine.map(|i| built_value(i, self.spots[i].level)).sum(),
                    mayor: if mayor && runs[s] == best_run { MAYOR } else { 0 },
                    sock: if catches > 0 && p.caught == catches { self.sock / catchers } else { 0 },
                }
            })
            .collect()
    }

    /// Where a seat stands: highest total; then more spots; then later in
    /// the order.
    fn rank(&self, seat: usize) -> (i32, usize, usize) {
        let n = self.players.len();
        let owned = self.spots.iter().filter(|p| p.owner == Some(seat)).count();
        (self.scores()[seat].total(), owned, (seat + n - self.first) % n)
    }

    fn act(&mut self, m: Move, dice: &mut Dice) -> bool {
        let seat = self.turn;
        let cash = self.players[seat].cash;
        match (self.phase, m) {
            (Phase::Roll, Move::Roll) => self.start_roll(dice),
            (Phase::Pick, Move::Pick { die }) if die < 2 => {
                self.unused = self.dice[1 - die];
                self.walk(self.dice[die], dice);
            }
            (Phase::Buy { spot }, Move::Buy) => {
                let price = SPOT_LIST[spot].1;
                self.spots[spot] = Spot { owner: Some(seat), level: 0 };
                self.say(Event::Bought { seat, spot });
                self.bank(seat, For::Spot, price, dice);
                self.resolved(dice);
            }
            (Phase::BuyOut { spot }, Move::BuyOut) => {
                let Some(from) = self.spots[spot].owner else { return false };
                let price = 2 * SPOT_LIST[spot].1;
                self.players[seat].cash -= price;
                self.players[from].cash += price;
                self.spots[spot].owner = Some(seat);
                self.say(Event::BoughtOut { seat, from, spot });
                self.resolved(dice);
            }
            (Phase::Buy { .. } | Phase::BuyOut { .. } | Phase::Stall, Move::Skip) => self.resolved(dice),
            (Phase::Stall, Move::Supper) => {
                self.bank(seat, For::Supper, SUPPER, dice);
                self.resolved(dice);
            }
            (Phase::Stall, Move::Kit { spot }) if spot < SPOTS && self.spots[spot] == (Spot { owner: Some(seat), level: 0 }) && cash >= kit_cost(spot) => {
                self.spots[spot].level = 1;
                self.say(Event::Built { seat, spot, level: 1 });
                self.bank(seat, For::Building, kit_cost(spot), dice);
                self.resolved(dice);
            }
            (Phase::Stall, Move::Sled { spot }) if spot < SPOTS && self.spots[spot].owner.is_none() && cash >= SLED_FARE => {
                self.fee(seat, SLED_FARE);
                self.players[seat].pos = space_of(spot);
                self.say(Event::Moved { seat, to: space_of(spot) });
                self.visit(spot, dice);
            }
            (Phase::SledDog, Move::Choose { spot }) if spot < SPOTS && self.spots[spot].owner.is_none() => {
                self.players[seat].pos = space_of(spot);
                self.say(Event::Moved { seat, to: space_of(spot) });
                self.visit(spot, dice);
            }
            (Phase::FreeIgloo, Move::Choose { spot }) if spot < SPOTS && self.spots[spot] == (Spot { owner: Some(seat), level: 0 }) => {
                self.spots[spot].level = 1;
                self.say(Event::Built { seat, spot, level: 1 });
                self.resolved(dice);
            }
            (Phase::Build, Move::Build { spot }) if buildable(&self.players, &self.spots, seat).contains(&spot) => {
                let level = self.spots[spot].level;
                self.spots[spot].level = level + 1;
                self.say(Event::Built { seat, spot, level: level + 1 });
                self.bank(seat, For::Building, cost(spot, level), dice);
                self.end_turn();
            }
            (Phase::Build, Move::Skip) => self.end_turn(),
            _ => return false,
        }
        true
    }
}

fn shuffled(n: usize, dice: &mut Dice) -> Vec<usize> {
    let mut all: Vec<usize> = (0..n).collect();
    for i in (1..n).rev() {
        all.swap(i, dice(i as u32 + 1) as usize);
    }
    all
}

impl Rules for Game {
    const GAME: NightGame = NightGame::Board;
    const NAME: &'static str = "The Walrus's Cut";
    const MIN_SEATS: usize = 2;
    const MAX_SEATS: usize = MAX_PLAYERS;
    const TURN_SECS: Option<u32> = Some(25);
    const POT: Pot = Pot::May;
    const WATCHABLE: bool = true;
    const SOLO_BUDDIES: usize = 3;
    const FILL_SEATS: usize = 4;

    type Move = Move;
    type View = View;

    fn new(seats: usize, _options: &Value, _now: u64, dice: &mut Dice) -> Game {
        let n = seats.clamp(Self::MIN_SEATS, Self::MAX_SEATS);
        let first = dice(n as u32) as usize;
        let players = (0..n)
            // Later in the order, a few more pebbles.
            .map(|s| Player { cash: START_CASH + SEAT_EXTRA * ((s + n - first) % n) as i32, pos: 0, caught: 0, payments: 0, fiddle: 0, lodge_stays: [0; 6], skint: false })
            .collect();
        // Starter spots, dealt in snake order so the rent starts early.
        let each = match n {
            2 => 4,
            3 => 3,
            _ => 2,
        };
        let mut spots = [Spot::default(); SPOTS];
        let deal = shuffled(SPOTS, dice);
        for (i, &spot) in deal.iter().take(each * n).enumerate() {
            let (pass, at) = (i / n, i % n);
            let order = if pass % 2 == 0 { at } else { n - 1 - at };
            spots[spot].owner = Some((first + order) % n);
        }
        Game {
            players,
            spots,
            sock: SOCK_START,
            round: 1,
            rounds: rounds_for(n),
            first,
            turn: first,
            phase: Phase::Roll,
            dice: [1, 1],
            unused: 1,
            pending: None,
            deck: shuffled(CARDS.len(), dice),
            card: None,
            receipts: Vec::new(),
            next_receipt: 0,
            events: Vec::new(),
            seen: 0,
        }
    }

    fn turn(&self) -> Vec<usize> {
        if self.phase == Phase::Over {
            Vec::new()
        } else {
            vec![self.turn]
        }
    }

    fn play(&mut self, seat: usize, m: Move, _now: u64, dice: &mut Dice) -> bool {
        if self.phase == Phase::Over || seat >= self.players.len() {
            return false;
        }
        match m {
            Move::Hey { receipt } => self.hey(seat, receipt),
            _ if seat == self.turn => self.act(m, dice),
            _ => false,
        }
    }

    fn view(&self, _seat: Option<usize>) -> View {
        self.view_of()
    }

    fn winners(&self) -> Option<Vec<usize>> {
        if self.phase != Phase::Over {
            return None;
        }
        (0..self.players.len()).max_by_key(|&s| self.rank(s)).map(|s| vec![s])
    }

    /// Richest first at the Thaw, ties broken as for the winner.
    fn places(&self, seats: usize) -> Vec<Vec<usize>> {
        let mut order: Vec<usize> = (0..seats.min(self.players.len())).collect();
        order.sort_by_key(|&s| std::cmp::Reverse(self.rank(s)));
        order.into_iter().map(|s| vec![s]).collect()
    }

    /// A game cut short within three rounds pays nothing and isn't told.
    fn counts(&self) -> bool {
        self.phase == Phase::Over || self.round > 3
    }

    /// The same lodge again and again, else a win from nearly nothing, else
    /// somebody who ended with no ground.
    fn moment(&self) -> Option<Told> {
        let winner = *self.winners()?.first()?;
        let seats = 0..self.players.len();
        let stays = seats.clone().flat_map(|s| seats.clone().map(move |o| (self.players[s].lodge_stays[o], s, o))).max_by_key(|x| x.0);
        if let Some((n @ 3.., about, by)) = stays {
            return Some(Told { word: "lodge_again", about, by: Some(by), n });
        }
        if self.players[winner].skint {
            return Some(Told { word: "comeback", about: winner, by: None, n: 1 });
        }
        let about = seats.filter(|&s| self.spots.iter().all(|p| p.owner != Some(s))).min_by_key(|&s| self.rank(s))?;
        Some(Told { word: "no_ground", about, by: None, n: 1 })
    }

    fn bot(&self, seat: usize, style: BotStyle, dice: &mut Dice) -> Move {
        bot::choose(&self.view_of(), seat, style, dice)
    }
}

//! What lies on the table, step by step: the rules decide at once, the table
//! shows it in the drawing's order and times (`hand`, `round`, `play`,
//! `streetEnds`, `gather`, `finish`). A new view is turned into a queue of
//! steps from what was planned before to what it says, so a view that skipped
//! ahead loses nothing. Chips only ever move between a stack, a bet, the pot
//! and the air, so their sum never changes within a hand. Time is egui's, in
//! seconds, and passed in.

use std::collections::VecDeque;

use banada_core::holdem::{Card, Mine, Street, TableView, BLINDS, HANDS_A_LEVEL, SEATS};

use super::says::{Line, New};
use crate::shell::games::full_table::Count;

mod plan;

/// How much of each wait is left when hurried.
const HURRY: f64 = 0.16;
/// Time to read what is explained.
const READ: f64 = 1.5;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum What {
    /// The table is cleared for another hand: nothing still flying counts.
    NewHand,
    /// `to_ring`: from the seat's stack to its bet. Else back from your ring.
    Fly { seat: usize, amount: u32, to_ring: bool },
    /// The bets leave for the pot, by seat.
    Gather { amounts: [u32; SEATS] },
    /// A bet nobody matched goes back, from the bet or from the pot.
    Return { seat: usize, amount: u32, from_pot: bool },
    /// A card leaves the shoe. `seat` none: a shared one.
    Card { seat: Option<usize>, index: usize },
    /// A seat's cards turn face up.
    Turn { seat: usize },
    Fold(usize),
    /// A check.
    Knock(usize),
    Pay { seat: usize, amount: u32, pot: usize },
    /// All you won, counted up.
    Win(Win),
    Headline,
    /// The heart, before cards come with every hand open.
    Beat,
}

/// Something that starts at `at` and takes `secs` (0: at once).
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Event {
    pub at: f64,
    pub secs: f64,
    pub what: What,
}

/// What a hand brought you: `amount` out of the pots, which is `net` more than
/// you had before it. `top`: what counts as a big bet here, for how much is made
/// of it (`count::tier`).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Win {
    pub seat: usize,
    pub amount: u32,
    pub net: u32,
    pub top: u32,
}

/// How far the end of a hand has come. In order.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug, Default)]
pub enum Stage {
    #[default]
    Play,
    /// "Let me see...".
    Look,
    /// The winning cards are lit and the pots leave.
    Pay,
    /// The headline stands.
    Said,
}

/// The word on a seat.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Tag {
    Fold,
    Check,
    AllIn,
    Call,
    Raise,
    Bet,
    /// The hand's words, as the view gives them.
    Hand { words: String, won: bool },
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Dest {
    Bet(usize),
    Pot,
    Stack(usize),
}

#[derive(Clone, Copy, Debug)]
struct Air {
    lands: f64,
    to: Dest,
    amount: u32,
    /// Your winnings, being counted.
    win: bool,
}

#[derive(Clone, PartialEq, Debug)]
enum Do {
    Wait(f64),
    /// The breath before the bets go.
    Breath,
    Blind { seat: usize, amount: u32 },
    Deal(usize),
    Fold(usize),
    Act { seat: usize, amount: u32, tag: Tag, rest: bool },
    Gather { back: Option<(usize, u32)> },
    /// The pot's number runs up: step `k` of ten, from `from` by `sum`.
    Count { from: u32, sum: u32, k: u32, side: Vec<u32> },
    /// The rest after counting.
    Settled { side: Vec<u32> },
    Back { seat: usize, amount: u32 },
    Runout,
    Open { seat: usize, cards: Vec<Card> },
    Look,
    /// Your cards are there.
    Yours,
    /// Time to read, if something was explained.
    Read,
    Street(Street),
    Board(Card, f64),
    Beat,
    Finish { lit: Vec<Card>, tags: Vec<(usize, Tag)>, well: bool },
    Pay { pot: usize, shares: Vec<(usize, u32)>, me: Option<usize> },
    Win(Win),
    Said,
}

#[derive(Default)]
pub struct Show {
    /// Something has been seen, or the table is to be dealt from empty.
    started: bool,
    seen: Option<TableView>,
    plan: plan::Plan,
    queue: VecDeque<Do>,
    air: Vec<Air>,
    /// When the next step may be taken.
    due: f64,
    now: f64,
    hurried: bool,
    events: Vec<Event>,
    me: Option<usize>,
    mine: Vec<Card>,
    dealt: [u8; SEATS],
    folded: [bool; SEATS],
    open: [Vec<Card>; SEATS],
    board: Vec<Card>,
    bet: [u32; SEATS],
    pot: u32,
    number: u32,
    side: Vec<u32>,
    stack: [u32; SEATS],
    /// Put in this hand, and what each began it with (`None`: not seen).
    put: [u32; SEATS],
    start: [Option<u32>; SEATS],
    tags: [Option<Tag>; SEATS],
    raiser: Option<(usize, bool)>,
    stage: Stage,
    lit: Vec<Card>,
    runout: bool,
    /// Your win, until the next hand; and the most its count may take, where
    /// the site's clock runs on.
    win: Option<Win>,
    pub within: Option<f64>,
    /// Your chips lying in the ring when you pressed a move.
    sending: u32,
    line: Line,
    /// What he has explained already, a bit each (`says::New`).
    pub heard: u16,
    /// "Ask Mr. Walrus" is there to be pressed.
    pub asks: bool,
    /// Something new is being said.
    reading: bool,
    /// The decision `line` asks for: (hand, step).
    asked: Option<(u32, u32)>,
    /// Views it couldn't follow chip by chip and put down at once.
    #[cfg(test)]
    pub(super) snaps: u32,
}

impl Show {
    /// A table nothing lies on yet, so that the first deal is seen too. (The
    /// default shows what is there at once: a visit, a game taken up again.)
    pub fn unlaid() -> Show {
        Show { started: true, ..Show::default() }
    }

    /// The lesson's made-up hand, as `view` has it at once, with `lit` as its
    /// best five. `deal`: your cards and the others' are dealt now; `lay`: the
    /// shared ones are.
    pub fn teach(&mut self, view: &TableView, mine: &Mine, lit: &[Card], (deal, lay): (bool, bool), time: f64) {
        self.now = time;
        self.me = Some(mine.seat);
        self.snap(view, Some(mine));
        self.lit = lit.to_vec();
        // Nobody bet on this street before.
        for tag in self.tags.iter_mut().flatten().filter(|t| **t == Tag::Raise) {
            *tag = Tag::Bet;
        }
        if deal {
            self.dealt = Default::default();
            self.queue.push_back(Do::Wait(0.3));
            for _ in 0..2 {
                self.queue.extend((1..=SEATS).map(|k| (view.button + k) % SEATS).filter(|&i| !view.seats[i].out).map(Do::Deal));
            }
        }
        if lay {
            // Three, then one, then one.
            for (i, card) in std::mem::take(&mut self.board).into_iter().enumerate() {
                self.queue.push_back(Do::Wait(if i == 0 || i > 2 { 0.4 } else { 0.0 }));
                self.queue.push_back(Do::Board(card, 0.17));
            }
        }
    }

    /// Follow `view`, which must be one that is saved. True while the table is
    /// still busy showing it.
    pub fn advance(&mut self, view: &TableView, mine: Option<&Mine>, moves: bool, time: f64) -> bool {
        self.events.clear();
        self.now = time;
        self.me = mine.map(|m| m.seat);
        let cards_came = mine.is_some_and(|m| self.mine.is_empty() && !m.cards.is_empty());
        if !self.started {
            self.snap(view, mine);
        } else if self.seen.as_ref() != Some(view) {
            self.follow(view, mine);
        } else if cards_came {
            self.mine = mine.map_or_else(Vec::new, |m| m.cards.clone());
        }
        if moves {
            self.run(time);
        } else {
            // Every step at once, so the words come out the same.
            self.run(f64::INFINITY);
            self.events.clear();
            self.due = time;
        }
        let busy = self.busy();
        if !busy {
            self.ask(view, mine);
        }
        busy
    }

    /// Fold, check, call or raise was pressed with `laid` of your chips in the
    /// ring: they don't fly again when the view shows the move.
    pub fn sending(&mut self, laid: u32) {
        self.sending = laid;
    }

    /// Hurry the rest of this hand along.
    pub fn skip(&mut self, time: f64) {
        if !std::mem::replace(&mut self.hurried, true) && self.due > time {
            self.due = time + (self.due - time) * HURRY;
        }
    }

    /// What each seat began the hand with, where the caller knows (solo's
    /// save) and the view can't say: for a hand taken up half way.
    pub fn began_with(&mut self, stacks: &[u32]) {
        for (i, &n) in stacks.iter().enumerate().take(SEATS) {
            if self.start[i].is_none() && !self.plan.out[i] {
                self.start[i] = Some(n);
                self.put[i] = n.saturating_sub(self.plan.stack[i]);
            }
        }
    }

    pub fn busy(&self) -> bool {
        !self.queue.is_empty() || !self.air.is_empty() || self.now < self.due
    }

    /// When to look again; `None`: nothing will change by itself.
    pub fn next_at(&self) -> Option<f64> {
        let lands = self.air.iter().map(|a| a.lands).min_by(f64::total_cmp);
        let step = (!self.queue.is_empty() || self.now < self.due).then_some(self.due);
        lands.into_iter().chain(step).min_by(f64::total_cmp)
    }

    /// What began since the frame before.
    pub fn events(&self) -> &[Event] {
        &self.events
    }

    #[cfg(test)]
    pub(super) fn flying(&self) -> u32 {
        self.air.iter().map(|a| a.amount).sum()
    }

    pub fn hand(&self) -> u32 {
        self.seen.as_ref().map_or(0, |v| v.hand)
    }

    /// Hole cards lying at `seat`, also once folded (see `folded`).
    pub fn dealt(&self, seat: usize) -> usize {
        usize::from(self.dealt.get(seat).copied().unwrap_or(0))
    }

    pub fn folded(&self, seat: usize) -> bool {
        self.folded.get(seat).copied().unwrap_or(false)
    }

    /// The cards lying open at `seat`; empty: face down.
    pub fn open(&self, seat: usize) -> &[Card] {
        self.open.get(seat).map_or(&[], Vec::as_slice)
    }

    /// Your own two, as far as they are dealt.
    pub fn mine(&self) -> &[Card] {
        let n = self.me.map_or(0, |m| self.dealt(m));
        &self.mine[..n.min(self.mine.len())]
    }

    /// The shared cards laid.
    pub fn board(&self) -> &[Card] {
        &self.board
    }

    /// The bet lying before `seat`.
    pub fn bet(&self, seat: usize) -> u32 {
        self.bet.get(seat).copied().unwrap_or(0)
    }

    /// Chips that have arrived in the middle.
    pub fn pot(&self) -> u32 {
        self.pot
    }

    /// The pot's number as it runs up.
    pub fn number(&self) -> u32 {
        self.number
    }

    /// The main and side pots, when there is more than one to be named.
    pub fn side(&self) -> &[u32] {
        &self.side
    }

    /// The chips of `seat` that are its own now, your laid ones included.
    pub fn stack(&self, seat: usize) -> u32 {
        self.stack.get(seat).copied().unwrap_or(0)
    }

    /// What `seat` has put in this hand, and what it began it with.
    pub fn put_in(&self, seat: usize) -> u32 {
        self.put.get(seat).copied().unwrap_or(0)
    }

    pub fn start(&self, seat: usize) -> Option<u32> {
        self.start.get(seat).copied().flatten()
    }

    /// What you have more (or less) than before the hand, once it is paid.
    pub fn net(&self) -> Option<i64> {
        let me = self.me?;
        Some(i64::from(self.stack(me)) - i64::from(self.start(me)?))
    }

    /// Your win of this hand, from when it begins to be counted.
    pub fn win(&self) -> Option<Win> {
        self.win
    }

    /// Is it still being counted?
    pub fn winning(&self) -> bool {
        self.air.iter().any(|a| a.win)
    }

    /// The count's last hit comes at `at`: your winnings are yours then.
    pub fn win_lands(&mut self, at: f64) {
        self.air.iter_mut().filter(|a| a.win).for_each(|a| a.lands = at);
    }

    pub fn tag(&self, seat: usize) -> Option<&Tag> {
        self.tags.get(seat)?.as_ref()
    }

    pub fn stage(&self) -> Stage {
        self.stage
    }

    /// The five that took the main pot, from the end's `Pay` stage on.
    pub fn lit(&self) -> &[Card] {
        &self.lit
    }

    /// The rest of the board is coming with every hand open.
    pub fn runout(&self) -> bool {
        self.runout
    }

    pub fn hurried(&self) -> bool {
        self.hurried
    }

    /// Your laid chips on their way with a move not shown yet.
    pub fn sent(&self) -> u32 {
        self.sending
    }

    /// What Mr. Walrus says (`says::line`).
    pub fn line(&self) -> &Line {
        &self.line
    }

    /// Your turn is there and everything is on the table.
    fn ask(&mut self, view: &TableView, mine: Option<&Mine>) {
        let key = (view.hand, view.step);
        let Some((mine, legal)) = mine.and_then(|m| Some((m, m.legal?))) else { return };
        if view.turn != Some(mine.seat) || view.end.is_some() || self.asked == Some(key) {
            return;
        }
        self.asked = Some(key);
        let raiser = self.raiser.filter(|r| r.0 != mine.seat);
        let new = if legal.check { view.bet == 0 && self.first(New::Check) } else { self.asks && self.first(New::Price) };
        // The table waits for you anyway.
        self.reading = false;
        self.line = Line::YourMove { raiser, check: legal.check, owe: legal.call.unwrap_or(0), new };
    }

    /// Is this the first time you, in the hand, meet `what`? It is then
    /// explained, and never again.
    fn first(&mut self, what: New) -> bool {
        let bit = 1 << what as u16;
        let plays = self.me.is_some_and(|m| self.start[m].is_some() && !self.folded[m]);
        let new = plays && !self.runout && self.heard & bit == 0;
        if new {
            (self.heard, self.reading) = (self.heard | bit, true);
        }
        new
    }

    fn wait(&self, secs: f64) -> f64 {
        if self.hurried { secs * HURRY } else { secs }
    }

    fn event(&mut self, at: f64, secs: f64, what: What) {
        self.events.push(Event { at, secs, what });
    }

    fn fly(&mut self, at: f64, secs: f64, to: Dest, amount: u32, what: What) {
        if amount > 0 {
            self.air.push(Air { lands: at + secs, to, amount, win: false });
            self.event(at, secs, what);
        }
    }

    fn land(&mut self, air: Air) {
        match air.to {
            Dest::Bet(i) => self.bet[i] += air.amount,
            Dest::Pot => self.pot += air.amount,
            Dest::Stack(i) => self.stack[i] += air.amount,
        }
    }

    /// Take every step and land every flight whose time has come, in order.
    fn run(&mut self, time: f64) {
        loop {
            let land = (0..self.air.len()).min_by(|&a, &b| self.air[a].lands.total_cmp(&self.air[b].lands));
            if let Some(i) = land.filter(|&i| self.air[i].lands <= time) {
                if self.queue.is_empty() || self.air[i].lands <= self.due {
                    let air = self.air.remove(i);
                    self.land(air);
                    continue;
                }
            }
            if self.queue.is_empty() || self.due > time {
                break;
            }
            // Some steps take up chips that must have arrived, even hurried.
            let lands = |middle: bool| self.air.iter().filter(|a| !middle || !matches!(a.to, Dest::Stack(_))).map(|a| a.lands).max_by(f64::total_cmp);
            let needs = match self.queue.front() {
                Some(Do::Gather { .. } | Do::Count { .. } | Do::Back { .. } | Do::Pay { .. } | Do::Win(_)) => lands(true),
                Some(Do::Said) => lands(false),
                _ => None,
            };
            if let Some(at) = needs.filter(|&at| at > self.due) {
                self.due = at;
                continue;
            }
            let Some(step) = self.queue.pop_front() else { break };
            let at = self.due;
            self.due = at + self.take(step, at);
        }
    }

    /// Do one step at `at`. Returns how long until the next.
    fn take(&mut self, step: Do, at: f64) -> f64 {
        match step {
            Do::Wait(secs) => return self.wait(secs),
            Do::Breath => return self.wait(if self.hurried { 0.42 } else { 0.75 }),
            Do::Blind { seat, amount } => {
                self.stack[seat] = self.stack[seat].saturating_sub(amount);
                self.put[seat] += amount;
                self.fly(at, 0.42, Dest::Bet(seat), amount, What::Fly { seat, amount, to_ring: true });
            }
            Do::Deal(seat) => {
                let index = self.dealt(seat);
                self.dealt[seat] += 1;
                self.event(at, 0.4, What::Card { seat: Some(seat), index });
                return self.wait(if self.me == Some(seat) { 0.17 } else { 0.095 });
            }
            Do::Fold(seat) => {
                let new = self.me == Some(seat) && self.first(New::Fold);
                (self.folded[seat], self.reading) = (true, false);
                self.tags[seat] = Some(Tag::Fold);
                self.event(at, 0.38, What::Fold(seat));
                if self.me == Some(seat) {
                    self.line = match self.put[seat] {
                        _ if new => Line::FoldFine,
                        0 => Line::None,
                        put => Line::Stays(put),
                    };
                    let back = std::mem::take(&mut self.sending);
                    if back > 0 {
                        self.event(at, 0.38, What::Fly { seat, amount: back, to_ring: false });
                    }
                }
                return self.wait(0.16);
            }
            Do::Act { seat, amount, tag, rest } => {
                let mut ready = 0;
                if self.me == Some(seat) {
                    ready = std::mem::take(&mut self.sending);
                    self.line = Line::None;
                }
                let used = ready.min(amount);
                let secs = if self.hurried { 0.16 } else { 0.42 };
                self.stack[seat] = self.stack[seat].saturating_sub(amount);
                self.put[seat] += amount;
                // What lies in your ring is bet where it lies.
                self.bet[seat] += used;
                self.fly(at, secs, Dest::Bet(seat), amount - used, What::Fly { seat, amount: amount - used, to_ring: true });
                if ready > used {
                    self.event(at, 0.38, What::Fly { seat, amount: ready - used, to_ring: false });
                }
                if tag == Tag::Check {
                    self.event(at, 0.0, What::Knock(seat));
                }
                if matches!(tag, Tag::Raise | Tag::Bet) {
                    self.raiser = Some((seat, tag == Tag::Bet));
                }
                self.tags[seat] = Some(tag);
                let flight = if amount > used { secs } else { 0.0 };
                return flight + if rest { self.wait(0.16) } else { 0.0 };
            }
            Do::Gather { back } => {
                let mut secs: f64 = 0.0;
                if let Some((seat, amount)) = back {
                    self.bet[seat] = self.bet[seat].saturating_sub(amount);
                    self.put[seat] = self.put[seat].saturating_sub(amount);
                    self.fly(at, 0.42, Dest::Stack(seat), amount, What::Return { seat, amount, from_pot: false });
                    secs = 0.42;
                }
                let amounts = std::mem::take(&mut self.bet);
                let flight = if self.hurried { 0.46 } else { 0.85 };
                let sum = amounts.iter().sum();
                if sum > 0 {
                    self.side.clear();
                    self.fly(at, flight, Dest::Pot, sum, What::Gather { amounts });
                    secs = flight;
                }
                self.raiser = None;
                for tag in &mut self.tags {
                    if !matches!(tag, Some(Tag::AllIn | Tag::Fold)) {
                        *tag = None;
                    }
                }
                return secs;
            }
            Do::Count { from, sum, k, side } => {
                self.side = side;
                if self.hurried {
                    self.number = from + sum;
                } else {
                    self.number = from + (u64::from(sum) * u64::from(k) / 10) as u32;
                    return 0.038;
                }
            }
            Do::Settled { side } => {
                (self.side, self.number) = (side, self.pot);
                return if self.hurried { 0.0 } else { 0.38 };
            }
            Do::Back { seat, amount } => {
                self.pot = self.pot.saturating_sub(amount);
                self.number = self.pot;
                self.side.clear();
                self.put[seat] = self.put[seat].saturating_sub(amount);
                self.fly(at, 0.42, Dest::Stack(seat), amount, What::Return { seat, amount, from_pot: true });
                return 0.42;
            }
            Do::Runout => {
                (self.runout, self.hurried) = (true, false);
                self.line = Line::CardsUp;
            }
            Do::Open { seat, cards } => {
                self.open[seat] = cards;
                self.event(at, 0.26, What::Turn { seat });
            }
            Do::Look => {
                self.stage = Stage::Look;
                self.line = Line::LetMeSee;
            }
            Do::Street(street) => {
                let what = match street {
                    Street::Turn => New::Turn,
                    Street::River => New::River,
                    _ => New::Flop,
                };
                self.line = if self.first(what) { Line::NewStreet(street) } else { Line::Street(street) };
            }
            Do::Yours => {
                if self.first(New::Cards) {
                    self.line = Line::Yours;
                }
            }
            // Where the site's clock runs nobody is kept waiting.
            Do::Read => {
                if std::mem::take(&mut self.reading) && self.within.is_none() {
                    return self.wait(READ);
                }
            }
            Do::Board(card, secs) => {
                let index = self.board.len();
                self.board.push(card);
                self.event(at, 0.4, What::Card { seat: None, index });
                return self.wait(secs);
            }
            Do::Beat => self.event(at, 0.0, What::Beat),
            Do::Finish { lit, tags, well } => {
                (self.stage, self.lit, self.runout) = (Stage::Pay, lit, false);
                self.line = if well { Line::WellPlayed } else { Line::None };
                for (seat, tag) in tags {
                    self.tags[seat] = Some(tag);
                }
            }
            Do::Pay { pot, shares, me } => {
                for (seat, amount) in shares {
                    // Yours goes a moment before the others'.
                    let late = if me == Some(seat) { 0.0 } else { 0.06 };
                    self.pot = self.pot.saturating_sub(amount);
                    self.fly(at + late, 0.64, Dest::Stack(seat), amount, What::Pay { seat, amount, pot });
                }
                self.number = self.pot;
                self.side.clear();
                return 0.35;
            }
            Do::Win(win) => {
                self.win = Some(win);
                self.pot = self.pot.saturating_sub(win.amount);
                self.number = self.pot;
                self.side.clear();
                let count = Count::new(0, win.net.into(), &[win.amount.into()], win.top, at, true).within(self.within.unwrap_or(f64::INFINITY));
                self.air.push(Air { lands: count.lands, to: Dest::Stack(win.seat), amount: win.amount, win: true });
                self.event(at, count.lands - at, What::Win(win));
            }
            Do::Said => {
                self.stage = Stage::Said;
                self.event(at, 0.0, What::Headline);
            }
        }
        0.0
    }
}

/// "Blinds go up", at the first hand of a new level.
fn blinds_up(view: &TableView) -> Option<Line> {
    let up = view.hand > 1 && (view.hand - 1).is_multiple_of(HANDS_A_LEVEL) && ((view.hand - 1) / HANDS_A_LEVEL) < BLINDS.len() as u32;
    up.then_some(Line::BlindsUp { bigger_chips: view.blinds.1 == 100 })
}

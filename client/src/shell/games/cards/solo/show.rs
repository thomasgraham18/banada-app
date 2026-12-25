//! What has been laid on the table so far, and what comes next: the rules
//! decide a whole action at once, and the table shows it step by step, in the
//! drawing's order and times (`deal`, `act`, `next`, `finish`).
//!
//! It is pure: `next` says which step the saved table asks for, `apply` takes
//! it, `wait` how long to look at it. Fast-forwarding is taking every step at
//! once, so what is seen at the end is the same either way. Amounts are chips.

use banada_core::blackjack::{self as rules, Card, Outcome, Round, SideKind, Stake, Table};

use crate::shell::games::{cards::STANDS, full_table::HandAt};

/// A hand as it lies on the table.
#[derive(Clone, PartialEq, Debug)]
pub(in crate::shell::games) struct Hand {
    /// Its name for its pile, whatever place it moves to.
    pub key: u8,
    pub spot: usize,
    /// The cards laid, each with a number of its own.
    pub cards: Vec<(u32, Card)>,
    /// The chips of its pile.
    pub bet: u32,
    pub doubled: bool,
}

/// A side bet as it lies on the table.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(in crate::shell::games) struct SideChips {
    pub spot: usize,
    pub kind: SideKind,
    pub bet: u32,
    /// The chips of its pile.
    pub pile: u32,
    /// Settled by the first cards: what it pays may be said.
    pub settled: bool,
}

/// How far the show has come. In order.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug, Default)]
pub(in crate::shell::games) enum Stage {
    /// Dealing and playing.
    #[default]
    Play,
    /// His turn: "Let me see...".
    Walrus,
    /// A huge round: his hidden card is being lifted, slowly.
    Lift,
    /// His hidden card lies open.
    Open,
    /// The result is said.
    Result,
    /// He has paid and taken. A win that is counted is counting.
    Paid,
    /// The count's last hit: a counted win is told.
    Landed,
    /// The chips have left for the purse.
    Home,
    /// The purse counts up.
    Counted,
    /// The table is clear for the next bet.
    Cleared,
}

#[derive(Clone, PartialEq, Debug, Default)]
pub(in crate::shell::games) struct Show {
    pub started: bool,
    /// Left to right.
    pub hands: Vec<Hand>,
    /// His cards laid.
    pub dealer: usize,
    pub sides: Vec<SideChips>,
    /// Insurance handed to him, by spot.
    pub insured: [u32; 3],
    /// The chips that have left the purse for the table.
    pub taken: u64,
    /// The half chips of insurance among them (see `rules::Round::half`).
    pub taken_halves: u32,
    /// A side bet's win is being said.
    pub side_head: bool,
    /// He has looked at the corner of his hidden card.
    pub peeked: bool,
    pub stage: Stage,
    /// Wins are counted up, and told on the count's last hit. Solo's table;
    /// the hands of the day keep their own way.
    pub counted: bool,
    /// How the round went has been told.
    pub told: bool,
    /// His hidden card was turned slowly this round, and what he draws still
    /// is, until the player skips it.
    pub slow: bool,
    pub hush: bool,
    /// His last card lies face down; true while it is being lifted.
    pub down: Option<bool>,
    keys: u8,
    serial: u32,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(in crate::shell::games) enum Step {
    /// The bets move to where the hands are.
    Start,
    /// The next card of hand `hand` (left to right).
    Card(usize),
    /// His next card.
    Dealer,
    /// The first cards settle the side bets.
    Sides,
    SidesSaid,
    /// Showing an ace or a ten, he looks at his hidden card. The same every
    /// time, so it gives nothing away.
    Peek,
    /// Hand `.0` was split: a new one stands right of it.
    Split(usize),
    Double(usize),
    Insure(usize),
    Walrus,
    /// A card starts its slow turn: his hidden one, or one dealt in the hush.
    Lift,
    Open,
    /// The card dealt face down shows its face.
    Turned,
    Result,
    Pay,
    Landed,
    Home,
    Count,
    Clear,
}

/// A hand's stakes on the table, in chips.
pub(super) fn stake_of(round: &Round) -> u32 {
    match round.stake {
        Stake::Shells(n) => n,
        _ => 0,
    }
}

/// All the chips that went onto the table: bets, doubles, splits, side bets and
/// insurance.
pub(in crate::shell::games) fn chips_taken(table: &Table) -> u64 {
    table
        .rounds()
        .map(|r| {
            let stakes: u64 = r.hands.iter().map(|h| 1 + u64::from(h.doubled)).sum();
            u64::from(stake_of(r)) * stakes + u64::from(r.side_chips()) + u64::from(r.insured)
        })
        .sum()
}

/// The half chips insurance took on top of its whole ones.
pub(in crate::shell::games) fn halves_taken(table: &Table) -> u32 {
    table.rounds().filter(|r| r.insured > 0).map(rules::Round::insurance_halves).sum()
}

/// All the chips that come back, once the table is over.
pub(in crate::shell::games) fn chips_back(table: &Table) -> u64 {
    if !table.over() {
        return 0;
    }
    let shells = table.rounds().any(|r| matches!(r.stake, Stake::Shells(_)));
    let gain = if shells { table.gain().shells } else { 0 };
    (chips_taken(table) as i64 + gain).max(0) as u64
}

/// The chips that lie on a hand's pile once he has paid it.
pub(in crate::shell::games) fn home(round: &Round, hand: usize) -> u32 {
    let n = stake_of(round);
    let Some(h) = round.hands.get(hand) else { return 0 };
    let staked = n * (1 + u32::from(h.doubled));
    match h.outcome {
        Some(Outcome::Win) => 2 * staked,
        Some(Outcome::Push) => staked,
        Some(Outcome::EvenMoney) => 2 * n,
        Some(Outcome::Surrender) => n - n / 2,
        Some(Outcome::Blackjack) => n + n * 3 / 2,
        Some(Outcome::Lose | Outcome::Bust) | None => 0,
    }
}

/// A win's whole chips, which is what gets counted up: never past what is paid.
pub(in crate::shell::games) fn whole_chips(gain: rules::Gain) -> u64 {
    u64::try_from((2 * gain.shells + gain.halves).div_euclid(2)).unwrap_or(0)
}

/// What a paid pile of `pile` chips is really worth, where a half chip is in it.
pub(in crate::shell::games) fn exact_pile(round: &Round, hand: usize, pile: u32, unit: banada_core::shells::Shells) -> Option<banada_core::shells::Shells> {
    if !round.half || stake_of(round).is_multiple_of(2) || pile != home(round, hand) {
        return None;
    }
    let whole = match round.hands.get(hand)?.outcome {
        Some(Outcome::Blackjack) => pile,
        // Its pile is rounded up to a whole chip.
        Some(Outcome::Surrender) => pile - 1,
        _ => return None,
    };
    Some(rules::in_shells(whole.into(), unit) + rules::halves_paid(1, unit))
}

/// What insurance brings back.
pub(in crate::shell::games) fn insurance_home(round: &Round) -> u32 {
    if rules::natural(&round.dealer) { 3 * round.insured } else { 0 }
}

/// The place of the round that stands on `spot`.
pub(in crate::shell::games) fn round_at(table: &Table, spot: usize) -> Option<&Round> {
    table.rounds().enumerate().find(|(i, _)| table.spot(*i) == spot).map(|r| r.1)
}

/// What a side bet of this kind pays on `spot`, in times the bet (0: lost).
/// `over`: the hidden card may show in it.
pub(in crate::shell::games) fn side_pays(table: &Table, spot: usize, kind: SideKind, over: bool) -> u32 {
    let pays = round_at(table, spot).and_then(|r| r.sides.iter().find(|s| s.kind == kind)).map_or(0, |s| s.pays);
    match kind {
        SideKind::Bounty if !over => pays.min(rules::STAR_KINGS),
        // His hand isn't all there to be seen.
        SideKind::Bust if !over => 0,
        _ => pays,
    }
}

impl Show {
    /// A new hand at solo's table, whose wins are counted.
    pub fn counting() -> Show {
        Show { counted: true, ..Show::default() }
    }

    /// The table is clear: nothing of this hand is shown any more.
    pub fn cleared(table: &Table) -> Show {
        Show { started: true, taken: chips_taken(table), taken_halves: halves_taken(table), stage: Stage::Cleared, ..Show::default() }
    }

    /// His hidden card lies open.
    pub fn open(&self) -> bool {
        self.stage >= Stage::Open
    }

    /// Does his card `i` show its face?
    pub fn face_up(&self, i: usize) -> bool {
        (i != 1 || self.open()) && !(self.down.is_some() && i + 1 == self.dealer)
    }

    /// Every card of his lies there, face up.
    pub fn all_seen(&self, table: &Table) -> bool {
        self.open() && self.down.is_none() && table.round.as_ref().is_some_and(|r| self.dealer >= r.dealer.len())
    }

    /// Is this round's win one to be counted up?
    pub fn counts(&self, table: &Table) -> bool {
        self.counted && table.over() && table.rounds().any(|r| matches!(r.stake, Stake::Shells(_))) && whole_chips(table.gain()) > 0
    }

    /// Is he still turning his cards in the hush?
    pub fn hushed(&self) -> bool {
        self.hush && self.stage >= Stage::Walrus && self.stage < Stage::Result
    }

    /// Where hand `h` stands on the table.
    pub fn at(&self, h: usize) -> HandAt {
        let spots: Vec<usize> = self.hands.iter().map(|h| h.spot).collect();
        HandAt::of(&spots, h)
    }

    /// The hands of `spot`, as indices left to right.
    pub fn hands_at(&self, spot: usize) -> std::ops::Range<usize> {
        let from = self.hands.iter().take_while(|h| h.spot < spot).count();
        let n = self.hands[from..].iter().take_while(|h| h.spot == spot).count();
        from..from + n
    }

    fn hand(&mut self, spot: usize, bet: u32) -> Hand {
        self.keys = self.keys.wrapping_add(1);
        Hand { key: self.keys, spot, cards: Vec::new(), bet, doubled: false }
    }

    /// The step the table asks for, if what lies there isn't all of it.
    pub fn next(&self, table: &Table) -> Option<Step> {
        table.round.as_ref()?;
        if self.stage == Stage::Cleared {
            return None;
        }
        if !self.started {
            return Some(Step::Start);
        }
        if self.side_head {
            return Some(Step::SidesSaid);
        }
        if self.stage == Stage::Play {
            if let Some(step) = self.next_of_play(table) {
                return Some(step);
            }
        }
        if !table.over() {
            return None;
        }
        Some(match self.stage {
            Stage::Play => Step::Walrus,
            Stage::Walrus if self.hush => Step::Lift,
            Stage::Walrus | Stage::Lift => Step::Open,
            Stage::Open if self.down == Some(false) && self.hush => Step::Lift,
            Stage::Open if self.down.is_some() => Step::Turned,
            Stage::Open if self.dealer < table.round.as_ref().map_or(0, |r| r.dealer.len()) => Step::Dealer,
            Stage::Open => Step::Result,
            Stage::Result => Step::Pay,
            Stage::Paid if !self.told => Step::Landed,
            Stage::Paid | Stage::Landed => Step::Home,
            Stage::Home => Step::Count,
            Stage::Counted => Step::Clear,
            Stage::Cleared => return None,
        })
    }

    fn next_of_play(&self, table: &Table) -> Option<Step> {
        // The first two cards go round: one to each place, his open one, a
        // second to each, his hidden one.
        for pass in 0..2 {
            for (i, round) in table.rounds().enumerate() {
                let h = self.hands_at(table.spot(i)).start;
                if self.hands.get(h).is_some_and(|hand| hand.cards.len() <= pass) && round.hands[0].cards.len() > pass {
                    return Some(Step::Card(h));
                }
            }
            if self.dealer <= pass {
                return Some(Step::Dealer);
            }
        }
        if self.sides.iter().any(|s| !s.settled) {
            return Some(Step::Sides);
        }
        if let Some(spot) = (0..table.rounds().count()).map(|i| table.spot(i)).find(|s| self.insured[*s] == 0 && round_at(table, *s).is_some_and(|r| r.insured > 0)) {
            return Some(Step::Insure(spot));
        }
        let looks = table.round.as_ref().and_then(|r| r.dealer.first()).is_some_and(|&up| matches!(rules::total(&[up]).0, 10 | 11));
        if !self.peeked && looks && table.rounds().all(|r| !r.asks) {
            return Some(Step::Peek);
        }
        // Then place by place, in the order they are played.
        for (i, round) in table.rounds().enumerate() {
            let at = self.hands_at(table.spot(i));
            if at.len() < round.hands.len() {
                return Some(Step::Split(at.start + split_of(&self.hands[at.clone()], round)));
            }
            for (h, hand) in at.zip(&round.hands) {
                let shown = &self.hands[h];
                if hand.doubled && !shown.doubled {
                    return Some(Step::Double(h));
                }
                if shown.cards.len() < hand.cards.len() {
                    return Some(Step::Card(h));
                }
            }
        }
        None
    }

    /// The round and hand of the table that hand `h` shows.
    pub(in crate::shell::games) fn of<'a>(&self, table: &'a Table, h: usize) -> Option<(&'a Round, usize)> {
        let spot = self.hands.get(h)?.spot;
        Some((round_at(table, spot)?, h - self.hands_at(spot).start))
    }

    pub fn apply(&mut self, step: Step, table: &Table) {
        match step {
            Step::Start => {
                self.started = true;
                let mut spots: Vec<(usize, &Round)> = table.rounds().enumerate().map(|(i, r)| (table.spot(i), r)).collect();
                spots.sort_by_key(|s| s.0);
                for &(spot, round) in &spots {
                    // One hand a place as it is dealt; a table found further on
                    // has its split hands at once.
                    for _ in 0..round.hands.len() {
                        let hand = self.hand(spot, stake_of(round));
                        self.taken += u64::from(hand.bet);
                        self.hands.push(hand);
                    }
                    for side in &round.sides {
                        self.taken += u64::from(side.chips);
                        self.sides.push(SideChips { spot, kind: side.kind, bet: side.chips, pile: side.chips, settled: false });
                    }
                }
            }
            Step::Card(h) => {
                let card = self.of(table, h).and_then(|(r, i)| r.hands.get(i)?.cards.get(self.hands[h].cards.len()).copied());
                if let Some(card) = card {
                    self.serial += 1;
                    self.hands[h].cards.push((self.serial, card));
                }
            }
            Step::Dealer => {
                self.dealer += 1;
                if self.hush && self.stage == Stage::Open {
                    self.down = Some(false);
                }
            }
            Step::Peek => self.peeked = true,
            Step::Sides => {
                // What lost goes to him.
                // A Bust bet stays: he hasn't drawn yet.
                self.sides.retain(|s| s.kind == SideKind::Bust || side_pays(table, s.spot, s.kind, false) > 0);
                // What won is paid where it lies.
                for s in &mut self.sides {
                    s.settled = true;
                    let pays = side_pays(table, s.spot, s.kind, false);
                    if pays > 0 {
                        s.pile = s.bet * (pays + 1);
                    }
                }
                self.side_head = self.sides.iter().any(|s| s.kind != SideKind::Bust);
            }
            Step::SidesSaid => self.side_head = false,
            Step::Split(h) => {
                let Some(spot) = self.hands.get(h).map(|h| h.spot) else { return };
                let bet = round_at(table, spot).map_or(0, stake_of);
                let mut new = self.hand(spot, bet);
                if self.hands[h].cards.len() > 1 {
                    new.cards = self.hands[h].cards.split_off(1);
                }
                self.taken += u64::from(bet);
                self.hands.insert(h + 1, new);
            }
            Step::Double(h) => {
                let n = self.of(table, h).map_or(0, |(r, _)| stake_of(r));
                let hand = &mut self.hands[h];
                (hand.doubled, hand.bet) = (true, hand.bet + n);
                self.taken += u64::from(n);
            }
            Step::Insure(spot) => {
                let cost = round_at(table, spot).map_or(0, |r| r.insured);
                self.insured[spot] = cost;
                self.taken += u64::from(cost);
                self.taken_halves += round_at(table, spot).map_or(0, rules::Round::insurance_halves);
            }
            Step::Walrus => self.stage = Stage::Walrus,
            Step::Lift if self.stage == Stage::Walrus => self.stage = Stage::Lift,
            Step::Lift => self.down = Some(true),
            Step::Open => self.stage = Stage::Open,
            Step::Turned => self.down = None,
            Step::Result => (self.stage, self.told) = (Stage::Result, !self.counts(table)),
            Step::Landed => (self.stage, self.told) = (Stage::Landed, true),
            Step::Pay => {
                for h in 0..self.hands.len() {
                    if let Some((round, i)) = self.of(table, h) {
                        self.hands[h].bet = home(round, i);
                    }
                }
                for side in &mut self.sides {
                    // Only a lost Bust bet still lies here with nothing won.
                    let pays = side_pays(table, side.spot, side.kind, true);
                    side.pile = if pays > 0 { side.bet * (pays + 1) } else { 0 };
                }
                self.stage = Stage::Paid;
            }
            Step::Home => {
                self.hands.iter_mut().for_each(|h| h.bet = 0);
                self.sides.iter_mut().for_each(|s| s.pile = 0);
                self.insured = [0; 3];
                self.stage = Stage::Home;
            }
            Step::Count => self.stage = Stage::Counted,
            Step::Clear => *self = Show::cleared(table),
        }
    }

    /// Seconds to look at `step` before the next one.
    pub fn wait(&self, step: Step, table: &Table) -> f64 {
        let dealing = self.hands.iter().any(|h| h.cards.len() < 2) || self.dealer < 2;
        let last_of_deal = !dealing && self.next(table) == Some(Step::Sides);
        match step {
            Step::Start => 0.62,
            Step::Card(h) => {
                let cards = self.hands.get(h).map_or(0, |h| h.cards.len());
                let beat = match cards {
                    2 if dealing || self.hands_at(self.hands[h].spot).len() > 1 => 0.3,
                    1 => 0.3,
                    _ => 0.48,
                };
                beat + if last_of_deal { 0.35 } else { 0.0 }
            }
            Step::Dealer if self.down.is_some() => 0.65,
            Step::Dealer if self.open() => 0.75,
            Step::Dealer => 0.33 + if last_of_deal { 0.35 } else { 0.0 },
            Step::Sides if self.side_head => 1.7,
            Step::Sides => 0.45,
            Step::SidesSaid => 0.0,
            Step::Peek => 1.2,
            Step::Split(_) | Step::Insure(_) => 0.52,
            Step::Double(_) => 0.77,
            Step::Walrus if self.hush => 0.3,
            Step::Walrus => 0.35,
            // (The slow turn's own times are the screen's.)
            Step::Lift => 0.52,
            // The face comes down, then a rest.
            Step::Open if self.hush => 0.75,
            Step::Open => 0.65,
            Step::Turned => 0.6,
            Step::Result => 0.35,
            Step::Landed => STANDS,
            // The chips' flights, then a moment with what was paid.
            // It stays up so it can be read; a press moves on sooner.
            Step::Pay => STANDS - 0.35,
            Step::Home => 0.52,
            Step::Count => 0.3,
            Step::Clear => 0.0,
        }
    }

    /// Take every step at once, stopping before `until`.
    pub fn forward(&mut self, table: &Table, until: Option<Step>) {
        // (More than any table asks for.)
        for _ in 0..200 {
            match self.next(table) {
                Some(step) if Some(step) != until => self.apply(step, table),
                _ => return,
            }
        }
    }

    /// Does what lies here still belong to `table`? (A test state or a file
    /// may put another hand there.)
    pub fn fits(&self, table: &Table) -> bool {
        if self.stage == Stage::Cleared {
            return !table.playing();
        }
        if !self.started {
            return true;
        }
        if table.round.is_none() || self.stage >= Stage::Walrus && !table.over() {
            return false;
        }
        let spots: Vec<usize> = (0..table.rounds().count()).map(|i| table.spot(i)).collect();
        self.hands.iter().all(|h| spots.contains(&h.spot))
            && spots.iter().all(|&spot| {
                let Some(round) = round_at(table, spot) else { return false };
                let at = self.hands_at(spot);
                let cards: Vec<Card> = round.hands.iter().flat_map(|h| h.cards.iter().copied()).collect();
                !at.is_empty() && at.len() <= round.hands.len() && self.hands[at].iter().flat_map(|h| &h.cards).all(|c| cards.contains(&c.1))
            })
    }
}

/// Which of the shown hands of a place was split, going by the cards: the one
/// whose two cards begin two hands of the table, all before it as they are.
fn split_of(shown: &[Hand], round: &Round) -> usize {
    let cards = |h: &Hand| h.cards.iter().map(|c| c.1).collect::<Vec<_>>();
    let fits = |at: usize| {
        let pair = cards(&shown[at]);
        let (Some(one), Some(two)) = (round.hands.get(at), round.hands.get(at + 1)) else { return false };
        pair.len() >= 2
            && one.cards.first() == pair.first()
            && two.cards.first() == pair.get(1)
            && shown[..at].iter().zip(&round.hands).all(|(s, t)| cards(s) == t.cards)
    };
    (0..shown.len()).find(|&i| fits(i)).unwrap_or_else(|| shown.iter().rposition(|h| h.cards.len() >= 2).unwrap_or(0))
}

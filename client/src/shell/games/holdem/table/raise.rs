//! The chips laid in your ring on top of your own bet, exactly those you put
//! down, and what they come to (`setAdd`, `raiseTo`, `addChip`, `comesTo`).
//! Nothing here bets: only the Call and Raise keys do.

use banada_core::holdem::{Legal, Move, TableView};

use crate::shell::games::full_table::{poker::times, CHIPS};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Size {
    Half,
    Pot,
    Max,
}

/// Why a chip didn't go in, or a word about what went in (`says::refusal`).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Refusal {
    /// The ring was pressed with no chip in hand.
    PickUp,
    CallOrFold,
    AllIn,
}

/// What the chips you laid come to: what is still missing, or what they make.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Comes {
    Nothing,
    MoreToCall(u32),
    Call,
    MoreToRaise(u32),
    Raise,
}

#[derive(Default)]
pub struct Raise {
    /// Laid on top of your own bet; 0: nothing.
    add: u32,
    before: Vec<u32>,
    size: Option<Size>,
    /// The rack chip in your hand.
    held: Option<usize>,
    /// The decision it was built for: (hand, step), and what that table had.
    seen: (u32, u32),
    bet: u32,
    own: u32,
    pot: u32,
    big: u32,
}

impl Raise {
    /// Take the table's numbers, and forget everything at another decision.
    /// `own`: your bet already made.
    pub fn sync(&mut self, view: &TableView, own: u32) {
        if self.seen != (view.hand, view.step) {
            *self = Raise { seen: (view.hand, view.step), ..Raise::default() };
        }
        (self.bet, self.own, self.pot, self.big) = (view.bet, own, view.pots.iter().sum(), view.blinds.1);
    }

    /// What the five rack chips are worth.
    pub fn worth(&self) -> [u32; 5] {
        CHIPS.map(|c| c * times(self.big))
    }

    /// The raise it comes to: the smallest while what is laid isn't one yet.
    /// `None`: no raise can be made.
    pub fn to(&self, legal: &Legal) -> Option<u32> {
        let (low, high) = legal.raise?;
        Some((self.own + self.add).min(high).max(low))
    }

    /// Your chips that lie in the ring, not bet.
    pub fn laid(&self) -> u32 {
        self.add
    }

    /// How many of your chips `play` puts in.
    pub fn takes(&self, play: Move, legal: &Legal) -> u32 {
        match play {
            Move::Call => legal.call.unwrap_or(0),
            Move::Raise { to } => to.saturating_sub(self.own),
            _ => 0,
        }
    }

    pub fn comes(&self, legal: &Legal) -> Comes {
        let (n, owe) = (self.add, legal.call.unwrap_or(0));
        let least = legal.raise.map_or(u32::MAX, |r| r.0.saturating_sub(self.own));
        match () {
            _ if n == 0 => Comes::Nothing,
            _ if n < owe => Comes::MoreToCall(owe - n),
            _ if n == owe => Comes::Call,
            _ if n < least => Comes::MoreToRaise(least - n),
            _ => Comes::Raise,
        }
    }

    /// Which of Half, Pot and Max sized what is laid.
    pub fn lit(&self) -> Option<Size> {
        self.size.filter(|_| self.add > 0)
    }

    pub fn any(&self) -> bool {
        self.add > 0
    }

    pub fn can_undo(&self) -> bool {
        !self.before.is_empty()
    }

    pub fn held(&self) -> Option<usize> {
        self.held
    }

    /// Pick up rack chip `chip` (0 to 4).
    pub fn take(&mut self, chip: usize) {
        self.held = (chip < CHIPS.len()).then_some(chip);
    }

    pub fn put_down(&mut self) {
        self.held = None;
    }

    /// The ring was pressed: the chip in hand goes in.
    pub fn ring(&mut self, legal: &Legal) -> Option<Refusal> {
        match self.held {
            Some(chip) => self.add(legal, self.worth()[chip]),
            None => Some(Refusal::PickUp),
        }
    }

    /// Lay a chip worth `chip` in the ring.
    pub fn add(&mut self, legal: &Legal, chip: u32) -> Option<Refusal> {
        let Some((_, high)) = legal.raise else { return Some(Refusal::CallOrFold) };
        let all = high.saturating_sub(self.own);
        if self.add >= all {
            return Some(Refusal::AllIn);
        }
        self.set(self.add.saturating_add(chip).min(all));
        None
    }

    fn set(&mut self, add: u32) {
        self.before.push(self.add);
        (self.add, self.size) = (add, None);
    }

    /// What you put down last comes back first.
    pub fn undo(&mut self) {
        if let Some(add) = self.before.pop() {
            (self.add, self.size) = (add, None);
        }
    }

    pub fn clear(&mut self) {
        if self.add > 0 {
            self.set(0);
        }
    }

    /// Right click in the ring (`all` false) or the pile dragged off it.
    pub fn take_back(&mut self, all: bool) {
        match () {
            _ if self.add == 0 => {}
            _ if all || self.before.is_empty() => self.set(0),
            _ => self.undo(),
        }
    }

    /// A quick pick: to this much altogether, in fives. The lowest and the
    /// highest raise stand as they are, fives or not.
    fn raise_to(&mut self, legal: &Legal, to: f64) {
        let Some((low, high)) = legal.raise else { return };
        let fives = ((to / 5.0).round() * 5.0).max(0.0) as u32;
        let to = fives.min(high).max(low);
        let add = to.saturating_sub(self.own);
        if self.add != add {
            self.set(add);
        }
    }

    /// Twice what lies there now, or the smallest raise twice.
    pub fn double(&mut self, legal: &Legal) {
        if let Some((low, _)) = legal.raise {
            let now = if self.add > 0 { self.own + self.add } else { low };
            self.raise_to(legal, f64::from(now) * 2.0);
        }
    }

    pub fn half(&mut self, legal: &Legal) {
        let owe = legal.call.unwrap_or(0);
        self.size_to(legal, f64::from(self.bet) + f64::from(self.pot + owe) / 2.0, Size::Half);
    }

    pub fn pot(&mut self, legal: &Legal) {
        let owe = legal.call.unwrap_or(0);
        self.size_to(legal, f64::from(self.bet + self.pot + owe), Size::Pot);
    }

    pub fn max(&mut self, legal: &Legal) {
        if let Some((_, high)) = legal.raise {
            // All of it, also where that is no five.
            let all = high.saturating_sub(self.own);
            if self.add != all {
                self.set(all);
            }
            self.size = Some(Size::Max);
        }
    }

    fn size_to(&mut self, legal: &Legal, to: f64, size: Size) {
        if legal.raise.is_some() {
            self.raise_to(legal, to);
            self.size = Some(size);
        }
    }
}

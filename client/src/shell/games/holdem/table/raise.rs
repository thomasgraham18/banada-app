//! A raise being built: the chips laid in your ring, sized as the drawing does
//! (`setAdd`, `raiseTo`, `addChip`, `press`). Nothing here bets: only the
//! Raise key does, with what `to` says.

use banada_core::holdem::{Legal, TableView};

/// The rack. Ten times as much once the big blind is 100.
const CHIPS: [u32; 5] = [5, 10, 25, 50, 100];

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
    /// The chip was too small: what the smallest raise needs went in with it.
    Smallest { least: u32, bet: bool },
}

#[derive(Default)]
pub struct Raise {
    /// How far above the present bet it is built; 0: nothing laid.
    add: u32,
    before: Vec<u32>,
    size: Option<Size>,
    /// The rack chip in your hand.
    held: Option<usize>,
    /// The decision it was built for: (hand, step), and what that table had.
    seen: (u32, u32),
    bet: u32,
    pot: u32,
    big: u32,
}

impl Raise {
    /// Take the table's numbers, and forget everything at another decision.
    pub fn sync(&mut self, view: &TableView) {
        if self.seen != (view.hand, view.step) {
            *self = Raise { seen: (view.hand, view.step), ..Raise::default() };
        }
        (self.bet, self.pot, self.big) = (view.bet, view.pots.iter().sum(), view.blinds.1);
    }

    /// What the five rack chips are worth.
    pub fn worth(&self) -> [u32; 5] {
        let times = if self.big >= 100 { 10 } else { 1 };
        CHIPS.map(|c| c * times)
    }

    /// The raise it comes to: the smallest while nothing is laid. `None`: no
    /// raise can be made.
    pub fn to(&self, legal: &Legal) -> Option<u32> {
        let (low, high) = legal.raise?;
        Some(if self.add == 0 { low } else { (self.bet + self.add).min(high).max(low) })
    }

    /// Your chips that lie in the ring, not bet. `own`: your bet already made.
    pub fn laid(&self, legal: &Legal, own: u32) -> u32 {
        match self.to(legal) {
            Some(to) if self.add > 0 => to.saturating_sub(own),
            _ => 0,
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
        let Some((low, high)) = legal.raise else { return Some(Refusal::CallOrFold) };
        let now = if self.add > 0 { self.to(legal).unwrap_or(low) } else { self.bet };
        if now >= high {
            return Some(Refusal::AllIn);
        }
        let to = (now + chip).max(low).min(high);
        let note = (now + chip < low && low < high).then_some(Refusal::Smallest { least: low, bet: self.bet == 0 });
        self.set(to.saturating_sub(self.bet));
        note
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
        if self.add > 0 && self.to(legal) == Some(to) {
            return;
        }
        self.set(to.saturating_sub(self.bet));
    }

    /// Twice the raise there is now.
    pub fn double(&mut self, legal: &Legal) {
        if let Some(to) = self.to(legal) {
            self.raise_to(legal, f64::from(to) * 2.0);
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
            if !(self.add > 0 && self.to(legal) == Some(high)) {
                self.set(high.saturating_sub(self.bet));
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

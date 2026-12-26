//! From what was planned before to what a new view says, as steps. What each
//! seat put in is read off the fall of its stack.

use banada_core::holdem::{Card, Mine, Move, Street, TableView, SEATS, START};

use super::super::says::New;
use super::{blinds_up, Do, Show, Stage, Tag, What, Win};
use crate::shell::games::holdem::table::says::Line;

/// The table as it will be once the queue has run.
#[derive(Clone, Default)]
pub(super) struct Plan {
    /// Stacks with nothing of the end in them: no winnings, nothing returned.
    pub stack: [u32; SEATS],
    pub bet: [u32; SEATS],
    /// Chips in the middle.
    middle: u32,
    pub out: [bool; SEATS],
    folded: [bool; SEATS],
    checked: [bool; SEATS],
    open: [Vec<Card>; SEATS],
    board: usize,
    /// The bet to match on this street.
    level: u32,
    /// The street's bets have been taken in.
    closed: bool,
    ended: bool,
}

fn won(view: &TableView, seat: usize) -> u32 {
    view.end.as_ref().and_then(|e| e.won.get(seat).copied()).unwrap_or(0)
}

fn returned(view: &TableView) -> Option<(usize, u32)> {
    view.end.as_ref().and_then(|e| e.returned).filter(|r| r.0 < SEATS)
}

/// A seat's stack after its last bet, before anything came back.
fn before(view: &TableView, seat: usize) -> u32 {
    let back = returned(view).filter(|r| r.0 == seat).map_or(0, |r| r.1);
    view.seats[seat].stack.saturating_sub(won(view, seat) + back)
}

/// Everything put into the hand.
fn committed(view: &TableView) -> u32 {
    view.pots.iter().sum::<u32>() + returned(view).map_or(0, |r| r.1)
}

/// The seats in the hand, from the left of the button.
fn order(view: &TableView) -> Vec<usize> {
    (1..=SEATS).map(|k| (view.button + k) % SEATS).filter(|&i| !view.seats[i].out).collect()
}

fn live(view: &TableView, seat: usize) -> bool {
    !view.seats[seat].out && !view.seats[seat].folded
}

fn hand_tags(view: &TableView) -> Vec<(usize, Tag)> {
    let Some(end) = &view.end else { return Vec::new() };
    let tops: Vec<usize> = end.pots.iter().flat_map(|p| p.winners.iter().copied()).collect();
    (0..SEATS)
        .filter(|&i| live(view, i))
        .filter_map(|i| {
            let words = end.words.get(i).filter(|w| !w.is_empty())?;
            Some((i, Tag::Hand { words: words.clone(), won: tops.contains(&i) }))
        })
        .collect()
}

/// The five that made the main pot's winning hands.
fn lit(view: &TableView) -> Vec<Card> {
    let Some(end) = &view.end else { return Vec::new() };
    let winners = end.pots.first().map_or(&[][..], |p| &p.winners);
    winners.iter().filter_map(|&i| end.five.get(i)).flatten().copied().collect()
}

impl Show {
    /// Everything as `view` has it, at once.
    pub(super) fn snap(&mut self, view: &TableView, mine: Option<&Mine>) {
        if view.seats.len() != SEATS {
            return;
        }
        self.queue.clear();
        self.air.clear();
        (self.due, self.hurried) = (self.now, false);
        let same = self.seen.as_ref().is_some_and(|v| v.hand == view.hand);
        let ended = view.end.is_some();
        // A closed street's bets are in the middle already.
        let closed = view.turn.is_none();
        let bet: [u32; SEATS] = std::array::from_fn(|i| if closed || view.seats[i].out { 0 } else { view.seats[i].bet });
        let pot = if ended { 0 } else { view.pots.iter().sum::<u32>().saturating_sub(bet.iter().sum()) };
        let preflop = view.street == Street::Preflop && !ended;
        for (i, spot) in view.seats.iter().enumerate() {
            let start = if preflop && !spot.out { Some(spot.stack + spot.bet) } else { self.start[i].filter(|_| same) };
            self.start[i] = start;
            self.put[i] = start.map_or(0, |s| s.saturating_sub(before(view, i)).saturating_sub(returned(view).filter(|r| r.0 == i).map_or(0, |r| r.1)));
            self.dealt[i] = if spot.out { 0 } else { 2 };
            self.folded[i] = spot.folded;
            self.open[i] = spot.cards.clone();
            self.stack[i] = spot.stack;
            self.tags[i] = match spot.last {
                _ if spot.out => None,
                _ if spot.folded => Some(Tag::Fold),
                _ if spot.all_in => Some(Tag::AllIn),
                Some(Move::Check) => Some(Tag::Check),
                Some(Move::Call) if !closed => Some(Tag::Call),
                Some(Move::Raise { .. }) if !closed => Some(Tag::Raise),
                _ => None,
            };
        }
        for (i, tag) in hand_tags(view) {
            self.tags[i] = Some(tag);
        }
        (self.bet, self.pot, self.number) = (bet, pot, pot);
        self.side = if !ended && view.pots.len() > 1 && bet == [0; SEATS] { view.pots.clone() } else { Vec::new() };
        self.board = view.board.clone();
        self.mine = mine.map_or_else(Vec::new, |m| m.cards.clone());
        self.stage = if ended { Stage::Said } else { Stage::Play };
        self.lit = lit(view);
        (self.runout, self.raiser, self.sending, self.line, self.asked, self.win) = (false, None, 0, Line::None, None, None);
        self.plan = Plan {
            stack: std::array::from_fn(|i| before(view, i)),
            bet,
            middle: pot,
            out: std::array::from_fn(|i| view.seats[i].out),
            folded: self.folded,
            checked: std::array::from_fn(|i| self.tags[i] == Some(Tag::Check)),
            open: self.open.clone(),
            board: view.board.len(),
            level: view.bet,
            closed,
            ended,
        };
        (self.seen, self.started) = (Some(view.clone()), true);
    }

    /// The safety net: a view that doesn't add up is shown as it is.
    fn give_up(&mut self, view: &TableView, mine: Option<&Mine>) {
        #[cfg(test)]
        {
            self.snaps += 1;
        }
        self.snap(view, mine);
    }

    pub(super) fn follow(&mut self, view: &TableView, mine: Option<&Mine>) {
        if view.seats.len() != SEATS {
            return;
        }
        // An idle table starts now, not when it last moved.
        if self.queue.is_empty() {
            self.due = self.due.max(self.now);
        }
        match &self.seen {
            Some(last) if last.hand == view.hand && last.button == view.button => {
                if view.step < last.step || view.board.len() < self.plan.board || (self.plan.ended && view.end.is_none()) {
                    return self.give_up(view, mine);
                }
            }
            _ => {
                if !self.open_hand(view, mine) {
                    // A hand joined half way: nothing to follow it from.
                    return self.snap(view, mine);
                }
            }
        }
        if !self.step(view) {
            return self.give_up(view, mine);
        }
        self.seen = Some(view.clone());
    }

    /// Clear the table, post the blinds and deal. False if what the seats
    /// began with can't be known.
    fn open_hand(&mut self, view: &TableView, mine: Option<&Mine>) -> bool {
        let fresh = view.street == Street::Preflop && view.end.is_none();
        let last = self.seen.as_ref().filter(|v| v.end.is_some() && v.hand + 1 == view.hand);
        let mut start = [0; SEATS];
        for (i, spot) in view.seats.iter().enumerate() {
            start[i] = match () {
                _ if spot.out => before(view, i),
                _ if fresh => spot.stack + spot.bet,
                _ => match last.map(|v| v.seats[i].stack) {
                    Some(n) if n > 0 => n,
                    _ => return false,
                },
            };
        }
        let order = order(view);
        let fell: Option<Vec<u32>> = order.iter().map(|&i| start[i].checked_sub(before(view, i))).collect();
        if fell.map(|f| f.iter().sum::<u32>()) != Some(committed(view)) || order.len() < 2 {
            return false;
        }

        self.queue.clear();
        self.air.clear();
        self.due = self.now;
        (self.hurried, self.runout, self.reading, self.stage) = (false, false, false, Stage::Play);
        (self.dealt, self.folded, self.put, self.bet) = Default::default();
        (self.open, self.tags) = Default::default();
        (self.pot, self.number, self.raiser, self.sending, self.asked, self.win) = (0, 0, None, 0, None, None);
        self.board.clear();
        self.side.clear();
        self.lit.clear();
        self.mine = mine.map_or_else(Vec::new, |m| m.cards.clone());
        self.stack = start;
        self.start = std::array::from_fn(|i| (!view.seats[i].out).then_some(start[i]));
        self.plan = Plan { stack: start, out: std::array::from_fn(|i| view.seats[i].out), level: view.blinds.1, ..Plan::default() };
        self.event(self.now, 0.0, What::NewHand);

        // Heads-up, the button posts the small blind.
        let small = if order.len() == 2 { view.button } else { order[0] };
        let at = order.iter().position(|&i| i == small).unwrap_or(0);
        let big = order[(at + 1) % order.len()];
        self.line = blinds_up(view).unwrap_or_else(|| match self.me.filter(|&m| !view.seats[m].out) {
            Some(m) => {
                let owed = if m == small { view.blinds.0 } else if m == big { view.blinds.1 } else { 0 };
                let what = if owed > 0 { New::Blind } else { New::Blinds };
                if self.first(what) { Line::Blinds(owed.min(start[m])) } else { Line::None }
            }
            None => Line::None,
        });
        for (k, (seat, blind)) in [(small, view.blinds.0), (big, view.blinds.1)].into_iter().enumerate() {
            let amount = blind.min(start[seat] - before(view, seat));
            self.plan.stack[seat] -= amount;
            self.plan.bet[seat] += amount;
            self.queue.push_back(Do::Blind { seat, amount });
            // The second while the first still flies.
            self.queue.push_back(Do::Wait(if k == 0 { 0.16 } else { 0.42 + 0.22 }));
        }
        for _ in 0..2 {
            self.queue.extend(order.iter().map(|&i| Do::Deal(i)));
        }
        // Read while they were dealt.
        self.reading = false;
        self.queue.extend([Do::Yours, Do::Read, Do::Wait(0.3)]);
        true
    }

    /// The steps from the plan to `view`, within one hand. False: the chips
    /// don't add up.
    fn step(&mut self, view: &TableView) -> bool {
        for i in 0..SEATS {
            // A seat not in the hand (also one taken since) just is what it is.
            if view.seats[i].out {
                (self.plan.out[i], self.plan.stack[i], self.stack[i]) = (true, before(view, i), view.seats[i].stack);
            }
        }
        if self.plan.ended {
            // Only a winner who shows cards afterwards is news.
            self.open_cards(view);
            return true;
        }
        let order = order(view);
        let mut put = [0; SEATS];
        for &i in &order {
            let Some(n) = self.plan.stack[i].checked_sub(before(view, i)) else { return false };
            put[i] = n;
        }
        if self.plan.middle + self.plan.bet.iter().sum::<u32>() + put.iter().sum::<u32>() != committed(view) {
            return false;
        }
        let grew = view.board.len() > self.plan.board;
        // What lies before the seats now was put in after the new cards.
        let new: [u32; SEATS] = std::array::from_fn(|i| if grew { put[i].min(view.seats[i].bet) } else { 0 });
        let old: [u32; SEATS] = std::array::from_fn(|i| put[i] - new[i]);
        for &i in &order {
            if view.seats[i].folded && !self.plan.folded[i] && new[i] == 0 {
                self.fold(i);
            }
        }
        self.acts(view, &order, &old, !grew);

        let mut back = returned(view);
        let close = grew || view.end.is_some() || view.turn.is_none();
        let fresh = new.iter().all(|&n| n == 0);
        if close && (!self.plan.closed || self.plan.bet != [0; SEATS]) {
            // The unmatched part goes back from the bet, if it still lies there.
            let here = back.filter(|&(i, n)| (!grew || fresh) && self.plan.bet[i] >= n);
            if here.is_some() {
                back = None;
            }
            self.gather(here, if fresh { &view.pots } else { &[] }, view.end.is_some());
        }

        let players = order.iter().filter(|&&i| live(view, i)).count();
        let able = order.iter().filter(|&&i| live(view, i) && before(view, i) > 0).count();
        let shown = order.iter().all(|&i| !live(view, i) || !view.seats[i].cards.is_empty());
        let runout = players >= 2 && able <= 1 && fresh && shown && self.plan.board < 5 && (view.turn.is_none() || view.end.is_some());
        if runout && order.iter().any(|&i| view.seats[i].cards != self.plan.open[i]) {
            self.queue.push_back(Do::Runout);
            self.open_cards(view);
            self.queue.push_back(Do::Wait(1.0));
        }

        if grew {
            self.lay_board(view, runout);
            (self.plan.level, self.plan.closed, self.plan.checked) = (0, false, [false; SEATS]);
            for &i in &order {
                if view.seats[i].folded && !self.plan.folded[i] {
                    self.fold(i);
                }
            }
            self.acts(view, &order, &new, true);
            if view.turn.is_none() || view.end.is_some() {
                if self.plan.bet == [0; SEATS] {
                    self.plan.closed = true;
                } else {
                    let here = back.filter(|&(i, n)| self.plan.bet[i] >= n);
                    if here.is_some() {
                        back = None;
                    }
                    self.gather(here, &[], view.end.is_some());
                }
            }
        }

        if view.end.is_some() {
            self.finish(view, back);
        } else if !runout {
            self.open_cards(view);
        }
        true
    }

    fn fold(&mut self, seat: usize) {
        self.plan.folded[seat] = true;
        self.queue.push_back(Do::Fold(seat));
    }

    /// Who put chips in or checked, one after another. `said`: the view's
    /// last moves are still of the street these belong to.
    fn acts(&mut self, view: &TableView, order: &[usize], put: &[u32; SEATS], said: bool) {
        for &seat in order {
            let spot = &view.seats[seat];
            let amount = put[seat];
            let last = spot.last.filter(|_| said);
            let checks = last == Some(Move::Check) && !self.plan.checked[seat];
            if amount == 0 && !checks {
                continue;
            }
            let total = self.plan.bet[seat] + amount;
            let tag = match () {
                _ if amount == 0 => Tag::Check,
                _ if self.plan.stack[seat] == amount => Tag::AllIn,
                _ if total > self.plan.level => if self.plan.level == 0 { Tag::Bet } else { Tag::Raise },
                _ => Tag::Call,
            };
            self.plan.level = self.plan.level.max(total);
            self.plan.bet[seat] = total;
            self.plan.stack[seat] -= amount;
            self.plan.checked[seat] = tag == Tag::Check;
            self.queue.push_back(Do::Act { seat, amount, tag, rest: view.turn.is_some() });
        }
    }

    /// The street is over: the bets go in. `pots`: how the view splits the
    /// middle then, if it can say.
    fn gather(&mut self, back: Option<(usize, u32)>, pots: &[u32], ended: bool) {
        if let Some((seat, n)) = back {
            self.plan.bet[seat] -= n;
        }
        let sum: u32 = self.plan.bet.iter().sum();
        let from = self.plan.middle;
        self.queue.push_back(Do::Breath);
        self.queue.push_back(Do::Gather { back });
        self.plan.middle += sum;
        self.plan.bet = [0; SEATS];
        self.plan.closed = true;
        if sum > 0 {
            let side = if pots.len() > 1 && !ended { pots.to_vec() } else { Vec::new() };
            self.queue.extend((1..=10).map(|k| Do::Count { from, sum, k, side: side.clone() }));
            self.queue.push_back(Do::Settled { side });
        }
    }

    /// Cards that lie open in the view and not yet on the table.
    fn open_cards(&mut self, view: &TableView) {
        for (seat, spot) in view.seats.iter().enumerate() {
            if !spot.cards.is_empty() && spot.cards != self.plan.open[seat] {
                self.plan.open[seat] = spot.cards.clone();
                self.queue.push_back(Do::Open { seat, cards: spot.cards.clone() });
            }
        }
    }

    /// The new shared cards: the flop together, then one at a time.
    fn lay_board(&mut self, view: &TableView, runout: bool) {
        let open = self.plan.open.iter().any(|c| !c.is_empty());
        let mut first = true;
        while self.plan.board < view.board.len() {
            let have = self.plan.board;
            let (street, end) = match have {
                0..=2 => (Street::Flop, 3),
                3 => (Street::Turn, 4),
                _ => (Street::River, 5),
            };
            let cards = &view.board[have..end.min(view.board.len())];
            // Each street of a runout gets its own breath.
            if !std::mem::replace(&mut first, false) {
                self.queue.push_back(Do::Breath);
            }
            self.queue.push_back(Do::Street(street));
            if runout {
                self.queue.push_back(Do::Beat);
            }
            self.queue.push_back(Do::Wait(0.26));
            let secs = if cards.len() > 1 { 0.17 } else { 0.2 };
            self.queue.extend(cards.iter().map(|&c| Do::Board(c, secs)));
            self.queue.extend([Do::Read, Do::Wait(if open { 1.1 } else { 0.48 })]);
            self.plan.board += cards.len();
        }
    }

    /// Hands up, what came back, the pots one by one, the headline.
    fn finish(&mut self, view: &TableView, back: Option<(usize, u32)>) {
        let Some(end) = &view.end else { return };
        if let Some((seat, amount)) = back {
            self.plan.middle = self.plan.middle.saturating_sub(amount);
            self.queue.push_back(Do::Back { seat, amount });
        }
        let alone = (0..SEATS).filter(|&i| live(view, i)).count() < 2;
        let unseen = (0..SEATS).any(|i| !view.seats[i].cards.is_empty() && view.seats[i].cards != self.plan.open[i]);
        if !alone && unseen {
            self.queue.push_back(Do::Look);
            self.open_cards(view);
            self.queue.push_back(Do::Wait(0.9));
        } else {
            self.open_cards(view);
        }
        let mine = self.me.filter(|&m| !view.seats[m].out);
        let up = mine.is_some_and(|m| self.start[m].is_some_and(|s| view.seats[m].stack > s));
        self.queue.push_back(Do::Finish { lit: lit(view), tags: hand_tags(view), well: up && !alone });
        self.queue.push_back(Do::Wait(if alone { 0.1 } else { 0.5 }));
        // Your win is counted up, all of it at once; a pot that only gives you
        // back what you put in is not.
        let net = mine.and_then(|m| view.seats[m].stack.checked_sub(self.start[m]?)).filter(|&n| n > 0);
        let counted = mine.zip(net).map(|(seat, net)| {
            let top = self.start[seat].unwrap_or(START).max(START) * 2 / 5;
            Win { seat, amount: won(view, seat), net, top }
        });
        self.queue.extend(counted.map(Do::Win));
        for (pot, taken) in end.pots.iter().enumerate() {
            let n = taken.winners.len() as u32;
            // As core shares it: the odd chips from the first winner on.
            let mut shares: Vec<_> = (0u32..).zip(&taken.winners).map(|(at, &seat)| (seat, taken.amount / n + u32::from(at < taken.amount % n))).collect();
            shares.retain(|s| counted.is_none_or(|w| w.seat != s.0));
            if !shares.is_empty() {
                self.queue.push_back(Do::Pay { pot, shares, me: self.me });
            }
        }
        self.queue.push_back(Do::Said);
        (self.plan.middle, self.plan.ended) = (0, true);
    }
}

//! One hand, from the blinds to the pots. It never deals a street by itself:
//! the driver calls `next_street`, so the site can pace a runout and no undealt
//! card is ever outside the deck.

use serde::{Deserialize, Serialize};

use super::{
    best,
    pots::{self, from_left, Pot},
    Best, Card, Deck, Secret, SEATS,
};

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Move {
    Fold,
    Check,
    Call,
    /// `to`: my total on this street. Also the first bet of a street.
    Raise { to: u32 },
}

/// What the seat to act may do, besides folding. All empty for everyone else.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
pub struct Legal {
    pub check: bool,
    /// The chips a call takes (the whole stack, if that is less than the bet).
    pub call: Option<u32>,
    /// The smallest and largest `Raise { to }`.
    pub raise: Option<(u32, u32)>,
}

/// Why a move was not taken. Nothing changed.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Refused {
    NotYourTurn,
    NotAllowed,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Street {
    Preflop,
    Flop,
    Turn,
    River,
}

/// What everyone may see of a seat. Its cards are elsewhere.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Seat {
    pub stack: u32,
    /// Put in on this street.
    pub street_bet: u32,
    /// Put in during this hand.
    pub committed: u32,
    pub in_hand: bool,
    pub folded: bool,
    pub all_in: bool,
    /// The last move on this street (a fold stays).
    pub last: Option<Move>,
    /// The bet when it last acted on this street.
    acted_at: Option<u32>,
}

impl Seat {
    /// Dealt in and not folded.
    pub fn live(&self) -> bool {
        self.in_hand && !self.folded
    }

    fn has_chips(&self) -> bool {
        self.live() && self.stack > 0
    }

    fn pay(&mut self, chips: u32) {
        let chips = chips.min(self.stack);
        self.stack -= chips;
        self.street_bet += chips;
        self.committed += chips;
        self.all_in = self.stack == 0;
    }
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct PotResult {
    pub amount: u32,
    pub eligible: [bool; SEATS],
    /// The first one left of the button first.
    pub winners: Vec<usize>,
}

/// How a hand ended.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Outcome {
    /// The uncalled bet given back: seat and chips. It isn't won.
    pub returned: Option<(usize, u32)>,
    /// The main pot first.
    pub pots: Vec<PotResult>,
    pub won: [u32; SEATS],
    pub stacks: [u32; SEATS],
    /// Two or more hands were still in at the end.
    pub showdown: bool,
    /// The hands shown down; empty when everyone else folded.
    pub best: [Option<Best>; SEATS],
}

/// A hand can't be sent anywhere: it holds the deck and everyone's cards.
///
/// ```
/// fn sendable<T: serde::Serialize>() {}
/// sendable::<banada_core::holdem::Card>();
/// ```
///
/// ```compile_fail,E0277
/// fn sendable<T: serde::Serialize>() {}
/// sendable::<banada_core::holdem::Hand>();
/// ```
#[derive(Clone)]
pub struct Hand {
    seats: [Seat; SEATS],
    holes: Secret<[Option<[Card; 2]>; SEATS]>,
    deck: Deck,
    board: Vec<Card>,
    button: usize,
    small: usize,
    big: usize,
    blinds: (u32, u32),
    /// The street total to match.
    bet: u32,
    /// The least a raise adds.
    last_raise: u32,
    street: Street,
    turn: Option<usize>,
    step: u32,
    /// The board's size when betting stopped for good with two or more in.
    closed: Option<usize>,
    outcome: Option<Outcome>,
}

impl Hand {
    /// Post the blinds and deal everyone with chips two cards. `None` unless
    /// the button and at least one other seat have chips.
    pub fn deal(
        stacks: &[u32; SEATS],
        button: usize,
        blinds: (u32, u32),
        mut deck: Deck,
    ) -> Option<Hand> {
        let players = stacks.iter().filter(|&&s| s > 0).count();
        if players < 2 || stacks.get(button).is_none_or(|&s| s == 0) {
            return None;
        }
        let mut seats = [Seat::default(); SEATS];
        for (seat, &stack) in seats.iter_mut().zip(stacks) {
            (seat.stack, seat.in_hand) = (stack, stack > 0);
        }
        let next = |from| from_left(from).find(|&i| stacks[i] > 0);
        // Heads-up, the button posts the small blind.
        let small = if players == 2 { button } else { next(button)? };
        let big = next(small)?;

        let mut holes = [None; SEATS];
        let mut first = [Card(0); SEATS];
        for round in 0..2 {
            for i in from_left(button).filter(|&i| stacks[i] > 0) {
                let card = deck.draw()?;
                if round == 0 {
                    first[i] = card;
                } else {
                    holes[i] = Some([first[i], card]);
                }
            }
        }

        seats[small].pay(blinds.0);
        seats[big].pay(blinds.1);
        let mut hand = Hand {
            seats,
            holes: Secret::new(holes),
            deck,
            board: Vec::with_capacity(5),
            button,
            small,
            big,
            blinds,
            // The full big blind, even if that seat had less to post.
            bet: blinds.1,
            last_raise: blinds.1,
            street: Street::Preflop,
            turn: None,
            step: 0,
            closed: None,
            outcome: None,
        };
        hand.turn = hand.next_to_act(big);
        hand.note_closed();
        Some(hand)
    }

    pub fn seat(&self, seat: usize) -> Option<&Seat> {
        self.seats.get(seat)
    }

    pub fn button(&self) -> usize {
        self.button
    }

    pub fn small_blind(&self) -> usize {
        self.small
    }

    pub fn big_blind(&self) -> usize {
        self.big
    }

    /// (small, big).
    pub fn blinds(&self) -> (u32, u32) {
        self.blinds
    }

    pub fn street(&self) -> Street {
        self.street
    }

    pub fn board(&self) -> &[Card] {
        &self.board
    }

    pub fn bet(&self) -> u32 {
        self.bet
    }

    /// Whose move it is.
    pub fn turn(&self) -> Option<usize> {
        self.turn
    }

    /// Up by one with every move taken.
    pub fn step(&self) -> u32 {
        self.step
    }

    /// A seat's two cards. Only the hold'em views may hand them on.
    pub(super) fn hole(&self, seat: usize) -> Option<[Card; 2]> {
        self.holes.reveal().get(seat).copied().flatten()
    }

    /// Seats still in the hand.
    pub fn live(&self) -> usize {
        self.seats.iter().filter(|s| s.live()).count()
    }

    /// A street is done and the next is to be dealt: call `next_street`.
    pub fn waiting_for_street(&self) -> bool {
        self.turn.is_none() && self.live() >= 2 && self.street != Street::River
    }

    /// Nothing more happens but `finish`.
    pub fn is_over(&self) -> bool {
        self.turn.is_none() && (self.live() < 2 || self.street == Street::River)
    }

    /// No more betting is possible and two or more hands are in: they are
    /// turned face up, then the remaining streets are dealt.
    pub fn no_more_betting(&self) -> bool {
        self.turn.is_none()
            && self.live() >= 2
            && self.seats.iter().filter(|s| s.has_chips()).count() <= 1
    }

    /// The pots as they stand: a side pot only where someone is all-in.
    pub fn pots(&self) -> Vec<Pot> {
        if let Some(outcome) = &self.outcome {
            return outcome
                .pots
                .iter()
                .map(|p| Pot { amount: p.amount, eligible: p.eligible })
                .collect();
        }
        let top = self.seats.iter().map(|s| s.committed).max().unwrap_or(0);
        let levels = std::array::from_fn(|i| {
            let s = &self.seats[i];
            s.live().then_some(if s.all_in { s.committed } else { top })
        });
        pots::build(&self.committed(), &levels)
    }

    fn committed(&self) -> [u32; SEATS] {
        std::array::from_fn(|i| self.seats[i].committed)
    }

    fn others_have_chips(&self, seat: usize) -> bool {
        self.seats.iter().enumerate().any(|(i, s)| i != seat && s.has_chips())
    }

    /// The street total `seat` has to reach. With nobody else able to bet,
    /// only what was really put in against it.
    fn to_match(&self, seat: usize) -> u32 {
        if self.others_have_chips(seat) {
            return self.bet;
        }
        let others = self.seats.iter().enumerate().filter(|(i, s)| *i != seat && s.live());
        others.map(|(_, s)| s.street_bet).max().unwrap_or(0).min(self.bet)
    }

    fn needs_to_act(&self, seat: usize) -> bool {
        let s = &self.seats[seat];
        s.has_chips()
            && self.live() >= 2
            && (s.street_bet < self.to_match(seat)
                || (s.acted_at.is_none() && self.others_have_chips(seat)))
    }

    fn next_to_act(&self, after: usize) -> Option<usize> {
        from_left(after).find(|&i| self.needs_to_act(i))
    }

    pub fn legal(&self, seat: usize) -> Legal {
        if self.turn != Some(seat) {
            return Legal::default();
        }
        let Some(s) = self.seats.get(seat) else { return Legal::default() };
        let call = self.to_match(seat).saturating_sub(s.street_bet).min(s.stack);
        let all = s.street_bet + s.stack;
        // Having acted, only a bet grown by a full raise since reopens it.
        let open = s.acted_at.is_none_or(|at| self.bet - at >= self.last_raise);
        let raise = (open && all > self.bet && self.others_have_chips(seat))
            .then(|| ((self.bet + self.last_raise).min(all), all));
        Legal { check: call == 0, call: (call > 0).then_some(call), raise }
    }

    pub fn play(&mut self, seat: usize, mv: Move) -> Result<(), Refused> {
        if self.turn != Some(seat) || seat >= SEATS {
            return Err(Refused::NotYourTurn);
        }
        let legal = self.legal(seat);
        match mv {
            Move::Fold => self.seats[seat].folded = true,
            Move::Check if legal.check => {}
            Move::Call => {
                let chips = legal.call.ok_or(Refused::NotAllowed)?;
                self.seats[seat].pay(chips);
            }
            Move::Raise { to } => {
                let fits = legal.raise.is_some_and(|(low, high)| (low..=high).contains(&to));
                if !fits {
                    return Err(Refused::NotAllowed);
                }
                // A short all-in lifts the bet, not the least raise.
                self.last_raise = self.last_raise.max(to - self.bet);
                self.bet = to;
                let chips = to - self.seats[seat].street_bet;
                self.seats[seat].pay(chips);
            }
            Move::Check => return Err(Refused::NotAllowed),
        }
        self.seats[seat].acted_at = Some(self.bet);
        self.seats[seat].last = Some(mv);
        self.step += 1;
        self.turn = self.next_to_act(seat);
        self.note_closed();
        Ok(())
    }

    /// Deal the flop, the turn or the river. `false` if none is due.
    pub fn next_street(&mut self) -> bool {
        if !self.waiting_for_street() {
            return false;
        }
        let (street, cards) = match self.street {
            Street::Preflop => (Street::Flop, 3),
            Street::Flop => (Street::Turn, 1),
            _ => (Street::River, 1),
        };
        self.board.extend((0..cards).filter_map(|_| self.deck.draw()));
        self.street = street;
        self.bet = 0;
        self.last_raise = self.blinds.1;
        for seat in &mut self.seats {
            seat.street_bet = 0;
            seat.acted_at = None;
            if !seat.folded {
                seat.last = None;
            }
        }
        self.turn = self.next_to_act(self.button);
        true
    }

    fn note_closed(&mut self) {
        if self.closed.is_none() && self.no_more_betting() {
            self.closed = Some(self.board.len());
        }
    }

    /// How many board cards were out when no more betting was possible and two
    /// or more hands were in; `None` if that never happened.
    pub fn closed_at(&self) -> Option<usize> {
        self.closed
    }

    /// Give back the uncalled bet and share the pots. `None` while the hand
    /// goes on; asked again, the same answer and nothing more is paid.
    pub fn finish(&mut self) -> Option<Outcome> {
        if self.outcome.is_some() || !self.is_over() {
            return self.outcome.clone();
        }
        let live: [bool; SEATS] = std::array::from_fn(|i| self.seats[i].live());
        let returned = pots::uncalled(&self.committed(), &live);
        if let Some((seat, chips)) = returned {
            let s = &mut self.seats[seat];
            s.stack += chips;
            s.committed -= chips;
            s.all_in = false;
        }
        let showdown = self.live() >= 2;
        let best: [Option<Best>; SEATS] = std::array::from_fn(|i| {
            let [a, b] = self.hole(i).filter(|_| showdown && live[i])?;
            let mut cards = [a; 7];
            cards[1] = b;
            let n = 2 + self.board.len().min(5);
            cards[2..n].copy_from_slice(&self.board[..n - 2]);
            Some(best(&cards[..n]))
        });
        let levels = std::array::from_fn(|i| live[i].then_some(self.seats[i].committed));
        let mut won = [0; SEATS];
        let results = pots::build(&self.committed(), &levels)
            .into_iter()
            .map(|Pot { amount, eligible }| {
                // With one hand left there is no rank, and it alone is eligible.
                let rank = |i: usize| best[i].map(|b| b.rank);
                let top = (0..SEATS).filter(|&i| eligible[i]).filter_map(rank).max();
                let winners: Vec<usize> =
                    from_left(self.button).filter(|&i| eligible[i] && rank(i) == top).collect();
                pots::split(amount, &winners, &mut won);
                PotResult { amount, eligible, winners }
            })
            .collect();
        for (seat, chips) in self.seats.iter_mut().zip(won) {
            seat.stack += chips;
        }
        self.outcome = Some(Outcome {
            returned,
            pots: results,
            won,
            stacks: std::array::from_fn(|i| self.seats[i].stack),
            showdown,
            best,
        });
        self.outcome.clone()
    }

    /// How it ended, once `finish` has been called.
    pub fn outcome(&self) -> Option<&Outcome> {
        self.outcome.as_ref()
    }

    /// Put chosen cards in the seats and on top of the deck.
    #[cfg(test)]
    pub(super) fn rig(&mut self, holes: &[(usize, [Card; 2])], board: &[Card]) {
        for &(seat, cards) in holes {
            self.holes.reveal_mut()[seat] = Some(cards);
        }
        self.deck = Deck::stacked(board);
    }
}

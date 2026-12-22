//! A sit-and-go: the seats, the button, the blinds and who finished where.

use super::{
    pots::from_left, Deck, Hand, Move, Refused, BLINDS, HANDS_A_LEVEL, LATE_HANDS, SEATS, START,
};
use crate::buddy::Temper;

/// Who sits in a seat.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Who {
    pub key: String,
    /// A friend playing, not a buddy or a made-up regular.
    pub real: bool,
    pub temper: Temper,
    /// 0 to 3.
    pub skill: u8,
}

/// One seat's end of a game.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Finish {
    pub seat: usize,
    pub who: Who,
    /// 1 won. Every place from 1 to the number of entrants is given once.
    pub place: u32,
    /// Dealt at least one hand (a very late seat may not have been).
    pub dealt: bool,
    /// The seats this one knocked out.
    pub knocked: Vec<usize>,
}

/// The game is told what to do: `next_hand`, moves, `next_street` on its hand,
/// then `settle`. Chips move between seats only at `settle`, so until then
/// `stacks` are those the hand started with. Like `Hand`, never serialised.
pub struct Game {
    /// A seat once used stays used.
    seats: [Option<Who>; SEATS],
    stacks: [u32; SEATS],
    button: usize,
    hand_no: u32,
    /// The next hand keeps the button where it is: the first one, or one
    /// restored.
    keep_button: bool,
    /// The hand in play, or the last one.
    hand: Option<Hand>,
    settled: bool,
    dealt: [bool; SEATS],
    /// Busted seats, the first out first.
    out: Vec<usize>,
    /// (by, busted).
    knockouts: Vec<(usize, usize)>,
    ended: bool,
}

impl Game {
    /// At least two seats. The first hand's button is `button`, or the next
    /// seat taken.
    pub fn new(seats: [Option<Who>; SEATS], button: usize) -> Option<Game> {
        if seats.iter().flatten().count() < 2 || button >= SEATS {
            return None;
        }
        let stacks = std::array::from_fn(|i| if seats[i].is_some() { START } else { 0 });
        Some(Game {
            seats,
            stacks,
            button,
            hand_no: 0,
            keep_button: true,
            hand: None,
            settled: true,
            dealt: [false; SEATS],
            out: Vec::new(),
            knockouts: Vec::new(),
            ended: false,
        })
    }

    /// A saved game (solo), at the start of a hand: `stacks` as that hand
    /// started, `button` and `hand_no` as they were while it was in play, and
    /// `out` the busted seats, the first out first. The next `next_hand` deals
    /// that hand again; then its moves are replayed. Between hands, keep the
    /// last hand's numbers until the next one is dealt. Who knocked whom out
    /// before is not kept, and every seat counts as dealt in. `None` if the
    /// numbers don't fit together.
    pub fn restore(
        seats: [Option<Who>; SEATS],
        stacks: [u32; SEATS],
        button: usize,
        hand_no: u32,
        out: &[usize],
    ) -> Option<Game> {
        let mut game = Game::new(seats, button)?;
        let fits = (0..SEATS).all(|i| {
            let gone = out.iter().filter(|&&o| o == i).count();
            match game.seats[i] {
                Some(_) => gone == usize::from(stacks[i] == 0),
                None => gone == 0 && stacks[i] == 0,
            }
        });
        let playing = stacks.iter().filter(|&&s| s > 0).count();
        if !fits || playing < 2 || out.iter().any(|&o| o >= SEATS) {
            return None;
        }
        game.stacks = stacks;
        game.hand_no = hand_no.saturating_sub(1);
        game.out = out.to_vec();
        if hand_no > 1 {
            game.dealt = std::array::from_fn(|i| game.seats[i].is_some());
        }
        Some(game)
    }

    pub fn who(&self, seat: usize) -> Option<&Who> {
        self.seats.get(seat)?.as_ref()
    }

    pub fn entrants(&self) -> u32 {
        self.seats.iter().flatten().count() as u32
    }

    pub fn stacks(&self) -> &[u32; SEATS] {
        &self.stacks
    }

    pub fn button(&self) -> usize {
        self.button
    }

    /// 0 before the first hand.
    pub fn hand_no(&self) -> u32 {
        self.hand_no
    }

    /// The blind level (from 0) of the hand in play, or of the first.
    pub fn level(&self) -> usize {
        level_of(self.hand_no)
    }

    pub fn blinds(&self) -> (u32, u32) {
        BLINDS[self.level()]
    }

    pub fn hand(&self) -> Option<&Hand> {
        self.hand.as_ref()
    }

    /// Busted seats, the first out first.
    pub fn out(&self) -> &[usize] {
        &self.out
    }

    /// (by, busted), in order.
    pub fn knockouts(&self) -> &[(usize, usize)] {
        &self.knockouts
    }

    fn with_chips(&self) -> usize {
        self.stacks.iter().filter(|&&s| s > 0).count()
    }

    pub fn over(&self) -> bool {
        self.ended || (self.hand_no > 0 && self.settled && self.with_chips() < 2)
    }

    /// Deal the next hand. `false` if the game is over or the last hand isn't
    /// settled.
    pub fn next_hand(&mut self, deck: Deck) -> bool {
        if self.over() || !self.settled {
            return false;
        }
        // The button moves to the next seat with chips; the first hand may
        // keep the one it was given.
        let held = self.keep_button && self.stacks[self.button] > 0;
        let button = if held {
            Some(self.button)
        } else {
            from_left(self.button).find(|&i| self.stacks[i] > 0)
        };
        let Some(button) = button else { return false };
        let blinds = BLINDS[level_of(self.hand_no + 1)];
        let Some(hand) = Hand::deal(&self.stacks, button, blinds, deck) else { return false };
        self.hand = Some(hand);
        self.button = button;
        self.keep_button = false;
        self.hand_no += 1;
        self.settled = false;
        for (dealt, &stack) in self.dealt.iter_mut().zip(&self.stacks) {
            *dealt |= stack > 0;
        }
        true
    }

    /// The hand in play, to move in and deal from.
    pub fn hand_mut(&mut self) -> Option<&mut Hand> {
        self.hand.as_mut().filter(|_| !self.settled)
    }

    pub fn play(&mut self, seat: usize, mv: Move) -> Result<(), Refused> {
        self.hand_mut().ok_or(Refused::NotYourTurn)?.play(seat, mv)
    }

    /// Once the hand is over: finish it, take its stacks and note who busted.
    /// `false` if there was nothing to do.
    pub fn settle(&mut self) -> bool {
        let button = self.button;
        let Some(hand) = self.hand.as_mut().filter(|_| !self.settled) else { return false };
        let Some(outcome) = hand.finish() else { return false };
        let start = self.stacks;
        let mut busted = Vec::new();
        for i in 0..SEATS {
            // A seat taken during the hand wasn't in it.
            if hand.seat(i).is_some_and(|s| s.in_hand) {
                self.stacks[i] = outcome.stacks[i];
                if outcome.stacks[i] == 0 {
                    busted.push(i);
                }
            }
        }
        // Busting together: the smaller stack is out first, then the one
        // farther from the button's left.
        busted.sort_by_key(|&i| (start[i], std::cmp::Reverse(distance(button, i))));
        for seat in busted {
            let last = outcome.pots.iter().rev().find(|p| p.eligible[seat]);
            if let Some(&by) = last.and_then(|p| p.winners.first()) {
                self.knockouts.push((by, seat));
            }
            self.out.push(seat);
        }
        self.settled = true;
        true
    }

    /// A newcomer takes a seat nobody has used, from the next hand. `None`:
    /// too late, no such seat, or that friend already had one.
    pub fn late_seat(&mut self, who: Who) -> Option<usize> {
        if self.over() || self.hand_no > LATE_HANDS || self.taken(&who, None) {
            return None;
        }
        let seat = self.seats.iter().position(Option::is_none)?;
        self.seats[seat] = Some(who);
        self.stacks[seat] = START;
        Some(seat)
    }

    /// Somebody else in a used seat; the stack stays.
    pub fn swap(&mut self, seat: usize, who: Who) -> bool {
        if self.who(seat).is_none() || self.taken(&who, Some(seat)) {
            return false;
        }
        self.seats[seat] = Some(who);
        true
    }

    /// One entry each: is this friend in another seat already?
    fn taken(&self, who: &Who, except: Option<usize>) -> bool {
        who.real
            && self.seats.iter().enumerate().any(|(i, s)| {
                Some(i) != except && s.as_ref().is_some_and(|s| s.real && s.key == who.key)
            })
    }

    /// End the game now; places go by stack. A hand not yet over is called
    /// off: everyone keeps what they started it with.
    pub fn end_by_stack(&mut self) {
        if self.over() {
            return;
        }
        self.settle();
        if !self.settled {
            self.hand = None;
            self.settled = true;
        }
        self.ended = true;
    }

    /// Everyone's place, best first, once the game is over.
    pub fn result(&self) -> Option<Vec<Finish>> {
        if !self.over() {
            return None;
        }
        let mut order: Vec<usize> =
            (0..SEATS).filter(|&i| self.seats[i].is_some() && !self.out.contains(&i)).collect();
        // Equal stacks: nearest left of the button places higher.
        order.sort_by_key(|&i| (std::cmp::Reverse(self.stacks[i]), distance(self.button, i)));
        order.extend(self.out.iter().rev());
        let finish = |(place, seat): (u32, usize)| {
            let knocked = self.knockouts.iter().filter(|k| k.0 == seat).map(|k| k.1).collect();
            let who = self.seats[seat].clone()?;
            Some(Finish { seat, who, place, dealt: self.dealt[seat], knocked })
        };
        Some((1..).zip(order).filter_map(finish).collect())
    }
}

fn level_of(hand_no: u32) -> usize {
    ((hand_no.saturating_sub(1) / HANDS_A_LEVEL) as usize).min(BLINDS.len() - 1)
}

/// Seats clockwise from the button's left neighbour (0) to the button (5).
fn distance(button: usize, seat: usize) -> usize {
    (seat + SEATS - button - 1) % SEATS
}

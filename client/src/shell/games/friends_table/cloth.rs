//! The cards as they lie on the table so far, and when the next one comes.

use super::*;
use crate::shell::games::cards::solo::{LAY, LAY_DRAWN, LIFT_DRAWN};

/// A card from the shoe to its place, and the next one to a seat.
pub(super) const BEAT: f64 = 0.17;
/// The Walrus's two in the deal.
const WALRUS_DEALT: f64 = 0.23;
/// Before his hidden card turns, after it, and between the cards he draws.
const TURN: f64 = 0.35;
const TURNED: f64 = 0.65;
const DRAWS: f64 = 0.75;
/// From his arm going out to the first card.
const REACHES: f64 = 0.62;

/// Where a card goes: a seat's hand, or the Walrus's (`None`), and which.
pub(super) type Place = (Option<(usize, usize)>, usize);

/// What his card `i` does, for the screen to move and sound.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum Turning {
    /// It turns over in the usual way.
    Over(usize),
    /// In the hush it is lifted, for so many seconds, and laid down.
    Lift(usize, f64),
    Lay(usize),
}

/// His turn taken slowly, as solo takes it.
#[derive(Clone, Copy)]
struct Hush {
    /// How long his hidden card is lifted.
    long: f64,
    /// Since when a card is being lifted.
    lifting: Option<f64>,
    /// Nothing moves before this.
    rest: f64,
}

/// Solo's rests: before the back lifts, after the face came down, and before a
/// card dealt face down is turned and after it.
const HUSHED: f64 = 0.3;
const OPENED: f64 = 0.45;
const DEALT_DOWN: f64 = 0.65;
const TURNED_DRAWN: f64 = 0.4;

/// How long the slow turn takes: a first lift of `long`, and `draws` cards
/// after it.
pub(super) fn slow_secs(long: f64, draws: usize) -> f64 {
    HUSHED + long + LAY + OPENED + draws as f64 * (DEALT_DOWN + LIFT_DRAWN + LAY_DRAWN + TURNED_DRAWN)
}

#[derive(Default)]
pub(super) struct Cloth {
    pub hands: [Vec<Vec<Card>>; SEATS],
    /// Each laid card's own number: it stays with the card through a split.
    pub ids: [Vec<Vec<u32>>; SEATS],
    pub walrus: usize,
    /// The Walrus's second card lies open.
    pub open: bool,
    /// The round these are.
    pub round: u64,
    /// The card on its way, or the last one that was.
    newest: Option<Place>,
    /// When the last card was laid, and the last of the player's.
    pub at: f64,
    pub mine_at: f64,
    pub looked: bool,
    laid: u32,
    /// The hidden card was the last thing that happened.
    flipped: bool,
    hush: Option<Hush>,
    /// A card he drew in the hush lies face down: not one of `walrus` yet.
    pub down: bool,
    /// What his card just did, until the screen has taken it.
    pub turning: Option<Turning>,
    /// Whether this round's turn is slow has been asked.
    pub decided: bool,
}

/// How many of the Walrus's cards belong on the table: a back stands for the
/// one the site hasn't shown.
fn walrus_cards(answer: &Answer) -> usize {
    match answer.walrus.len() {
        0 => 0,
        n if answer.over => n,
        n => n.max(2),
    }
}

impl Cloth {
    /// Take away what no longer belongs there.
    pub fn reconcile(&mut self, answer: &Answer) {
        let dealt = matches!(answer.phase, Phase::Asking | Phase::Picking);
        if dealt && self.round != answer.round {
            (self.hands, self.ids, self.walrus, self.open, self.newest, self.round) = (Default::default(), Default::default(), 0, false, None, answer.round);
            (self.flipped, self.decided) = (false, false);
        }
        if !answer.over {
            (self.hush, self.down) = (None, false);
        }
        for ((laid, ids), chair) in self.hands.iter_mut().zip(&mut self.ids).zip(&answer.seats) {
            // A split: one card of the pair to each side.
            while laid.len() < chair.hands.len() {
                let pair = (0..laid.len()).find(|&i| laid[i].len() >= 2 && chair.hands.get(i + 1).and_then(|h| h.cards.first()) == laid[i].get(1));
                let Some(i) = pair else { break };
                let second = laid[i].split_off(1);
                laid.insert(i + 1, second);
                let second = ids[i].split_off(1);
                ids.insert(i + 1, second);
            }
            laid.resize(chair.hands.len(), Vec::new());
            ids.resize(chair.hands.len(), Vec::new());
            for ((cards, ids), hand) in laid.iter_mut().zip(ids).zip(&chair.hands) {
                let same = cards.iter().zip(&hand.cards).take_while(|(a, b)| a == b).count();
                cards.truncate(same);
                ids.truncate(same);
            }
        }
        self.walrus = self.walrus.min(walrus_cards(answer));
        self.open &= answer.over;
    }

    /// An empty cloth for `round`. `lay`: its cards are to come one by one
    /// even if nothing was seen before.
    pub fn cleared(&self, round: u64, lay: bool) -> Cloth {
        Cloth { looked: self.looked || lay, round, at: self.at, laid: self.laid, ..Cloth::default() }
    }

    /// The next card to lay, or `Some(None)` to turn the Walrus's over.
    pub fn next(&self, answer: &Answer) -> Option<Option<Place>> {
        let walrus = walrus_cards(answer);
        // The deal goes around, right to left, then the Walrus.
        for k in 0..2 {
            for (seat, chair) in answer.seats.iter().enumerate().rev() {
                if chair.hands.len() == 1 && self.hands[seat].first().is_some_and(|c| c.len() == k) && chair.hands[0].cards.len() > k {
                    return Some(Some((Some((seat, 0)), k)));
                }
            }
            if self.walrus == k && walrus > k {
                return Some(Some((None, k)));
            }
        }
        for (seat, chair) in answer.seats.iter().enumerate().rev() {
            for (h, hand) in chair.hands.iter().enumerate() {
                let n = self.hands[seat].get(h).map_or(0, Vec::len);
                if n < hand.cards.len() {
                    return Some(Some((Some((seat, h)), n)));
                }
            }
        }
        if answer.over && !self.open && walrus > 0 {
            return Some(None);
        }
        (self.walrus < walrus).then_some(Some((None, self.walrus)))
    }

    pub fn put(&mut self, answer: &Answer, next: Option<Place>) {
        match next {
            None => self.open = true,
            Some((None, _)) => self.walrus += 1,
            Some((Some((seat, hand)), i)) => {
                if let Some(card) = answer.seats.get(seat).and_then(|c| c.hands.get(hand)).and_then(|h| h.cards.get(i)) {
                    self.hands[seat][hand].push(*card);
                    self.laid += 1;
                    self.ids[seat][hand].push(self.laid);
                }
            }
        }
        self.flipped = next.is_none();
        self.newest = next;
    }

    fn all(&mut self, answer: &Answer) {
        while let Some(next) = self.next(answer) {
            self.put(answer, next);
        }
        self.newest = None;
    }

    /// How long after the last card this one comes.
    fn wait(&self, answer: &Answer, next: Option<Place>) -> f64 {
        match next {
            None => TURN,
            Some(_) if self.flipped => TURNED,
            Some((None, i)) if i >= 2 || answer.over => DRAWS,
            Some((None, _)) => WALRUS_DEALT,
            Some(_) => BEAT,
        }
    }

    /// Lay the next card when its time has come.
    pub fn lay(&mut self, ui: &egui::Ui, answer: &Answer, moves: bool, time: f64) {
        let round = self.round;
        self.reconcile(answer);
        if !std::mem::replace(&mut self.looked, true) || !moves {
            // What was there before, or no movement wanted: all at once.
            self.all(answer);
            return;
        }
        if round != self.round {
            // He reaches for the shoe first.
            self.at = time + REACHES - BEAT;
        }
        if self.hush.is_some() {
            self.lay_slowly(answer, time);
            ui.ctx().request_repaint();
        } else if let Some(next) = self.next(answer) {
            if time - self.at >= self.wait(answer, next) {
                self.put(answer, next);
                self.at = time;
                if next.is_none() {
                    self.turning = Some(Turning::Over(1));
                }
                if next.and_then(|p| p.0).is_some_and(|(seat, _)| answer.me == Some(seat)) {
                    self.mine_at = time;
                }
            }
            ui.ctx().request_repaint();
        }
    }

    /// From here his hidden card is lifted for `long` seconds, and what he
    /// draws is dealt face down.
    pub fn hush(&mut self, long: f64) {
        self.hush = Some(Hush { long, lifting: None, rest: 0.0 });
    }

    pub fn hushed(&self) -> bool {
        self.hush.is_some()
    }

    fn lay_slowly(&mut self, answer: &Answer, time: f64) {
        let Some(mut hush) = self.hush.filter(|h| time >= h.rest) else { return };
        match (self.next(answer), hush.lifting) {
            (None, _) => {
                self.hush = None;
                return;
            }
            (Some(None), None) if time - self.at >= HUSHED => {
                hush.lifting = Some(time);
                self.turning = Some(Turning::Lift(1, hush.long));
            }
            (Some(None), Some(since)) if time - since >= hush.long => {
                self.put(answer, None);
                (hush.lifting, hush.rest, self.at) = (None, time + LAY + OPENED, time);
                self.turning = Some(Turning::Lay(1));
            }
            // (The players' own cards all lie there before he turns.)
            (Some(Some((None, _))), None) if !self.down => (self.down, self.at) = (true, time),
            (Some(Some((None, i))), None) if time - self.at >= DEALT_DOWN => {
                hush.lifting = Some(time);
                self.turning = Some(Turning::Lift(i, LIFT_DRAWN));
            }
            (Some(Some(next @ (None, i))), Some(since)) if time - since >= LIFT_DRAWN => {
                self.put(answer, Some(next));
                (self.down, hush.lifting, hush.rest, self.at) = (false, None, time + LAY_DRAWN + TURNED_DRAWN, time);
                self.turning = Some(Turning::Lay(i));
            }
            _ => {}
        }
        self.hush = Some(hush);
    }

    /// The player won't wait: the card that was turning lies open, and the
    /// rest come in the usual way. Returns which card that was.
    pub fn rush(&mut self, answer: &Answer, time: f64) -> Option<usize> {
        self.hush.take()?;
        let card = match () {
            () if !self.open => Some((None, 1)),
            () if self.down => Some((Some((None, self.walrus)), self.walrus)),
            () => None,
        };
        (self.down, self.turning) = (false, None);
        card.map(|(next, i)| {
            self.put(answer, next);
            self.at = time;
            i
        })
    }

    pub fn busy(&self, answer: &Answer) -> bool {
        self.hush.is_some() || self.next(answer).is_some()
    }

    /// Does the whole of this seat lie there?
    pub fn lies(&self, answer: &Answer, seat: usize) -> bool {
        answer.seats.get(seat).is_some_and(|c| c.hands.len() == self.hands[seat].len() && c.hands.iter().zip(&self.hands[seat]).all(|(h, c)| h.cards.len() == c.len()))
    }
}

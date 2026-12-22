//! Whiteout: match the colour or the number and empty your hand before the
//! storm arrives. Two to six players. Hands and the draw pile are hidden.
//!
//! "Brrr!" on the last card is shouted by itself: the screen says it for
//! anyone holding one card.

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::{
    buddy::Temper,
    gamenight_result::NightGame,
    pot::Pot,
    rooms::{BotStyle, Dice, Rules, Told},
};

/// Glacier, Aurora, Lantern, Dusk.
pub const COLOURS: u8 = 4;
/// Steps on the storm track. There, the hand ends.
pub const STORM_END: u8 = 10;
const DEAL: usize = 7;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Face {
    Number(u8),
    Slip,
    Windshift,
    Snowball,
    Sky,
    Blizzard,
    SledSwap,
    WalrusSays,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Card {
    /// `None`: no colour, plays on anything.
    pub colour: Option<u8>,
    pub face: Face,
}

impl Card {
    pub fn points(self) -> u32 {
        match self.face {
            Face::Number(n) => u32::from(n),
            Face::Slip | Face::Windshift | Face::Snowball => 10,
            _ => 20,
        }
    }

    /// May it go on `top`, with `colour` the colour to match?
    pub fn fits(self, top: Card, colour: u8) -> bool {
        match self.colour {
            None => true,
            Some(c) => c == colour || self.face == top.face,
        }
    }
}

pub fn deck() -> Vec<Card> {
    let mut deck = Vec::new();
    for c in 0..COLOURS {
        let colour = Some(c);
        for _ in 0..2 {
            deck.extend((1..=8).map(|n| Card {
                colour,
                face: Face::Number(n),
            }));
            deck.extend(
                [Face::Slip, Face::Windshift, Face::Snowball].map(|face| Card { colour, face }),
            );
        }
    }
    for (face, n) in [
        (Face::Sky, 4),
        (Face::Blizzard, 4),
        (Face::SledSwap, 2),
        (Face::WalrusSays, 2),
    ] {
        deck.extend(std::iter::repeat_n(Card { colour: None, face }, n));
    }
    deck
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "do", rename_all = "snake_case")]
pub enum Move {
    Play {
        card: Card,
        /// The colour picked, for a card with none.
        #[serde(default)]
        colour: Option<u8>,
        /// Who to swap hands with (Sled Swap).
        #[serde(default)]
        with: Option<usize>,
    },
    Draw,
    /// Keep the card just drawn.
    Keep,
}

/// What happened last, for everyone.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Event {
    pub seat: usize,
    /// `None`: they drew.
    pub card: Option<Card>,
    pub with: Option<usize>,
}

#[derive(Serialize, Deserialize)]
pub struct Whiteout {
    hands: Vec<Vec<Card>>,
    pile: Vec<Card>,
    /// Played cards, the top one last.
    played: Vec<Card>,
    colour: u8,
    turn: usize,
    backwards: bool,
    storm: u8,
    /// The card the seat to move has just drawn and may still play.
    drawn: Option<Card>,
    /// The colour each seat last had to draw on.
    failed: Vec<Option<u8>>,
    last: Option<Event>,
    turns: u32,
    /// Draws in a row that found no card anywhere.
    stuck: usize,
    over: bool,
    /// A game against buddies on this PC: their tells may be shown.
    #[serde(default)]
    solo: bool,
}

/// What a seat's hidden hand lets slip, for the screen to act out by temper.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Tell {
    /// Holds no card of the current colour (a sleepy one nods off).
    pub bare: bool,
    /// Holds a Slip or Snowball for a next player who is nearly out (nosy).
    pub aim: bool,
    /// Holds a draw card it can play (brave).
    pub ready: bool,
    /// The colour it holds most (chatty).
    pub wants: Option<u8>,
    /// Holds a Blizzard, or is bluffing (gremlin).
    pub grin: bool,
}

/// One seat's view. No other hand and no card of the draw pile is in it.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct View {
    pub hand: Vec<Card>,
    /// Cards held, by seat.
    pub counts: Vec<usize>,
    pub top: Option<Card>,
    pub colour: u8,
    pub turn: usize,
    pub backwards: bool,
    pub storm: u8,
    pub pile: usize,
    /// Only shown to the seat that drew it.
    pub drawn: Option<Card>,
    pub failed: Vec<Option<u8>>,
    pub last: Option<Event>,
    /// Points left in each hand, once it is over.
    pub points: Vec<u32>,
    /// By seat, the viewer's own left blank. Empty unless the game is solo:
    /// these come from hidden hands.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub tells: Vec<Tell>,
}

impl View {
    /// May the seat looking play `card` now (on its turn)?
    pub fn may_play(&self, card: Card) -> bool {
        self.top.is_some_and(|top| card.fits(top, self.colour))
            && self.drawn.is_none_or(|d| d == card)
    }
}

impl Whiteout {
    fn next(&self, from: usize) -> usize {
        let n = self.hands.len();
        (from + if self.backwards { n - 1 } else { 1 }) % n
    }

    /// Give `seat` up to `n` cards, shuffling the played ones back if needed.
    fn give(&mut self, seat: usize, n: usize, dice: &mut Dice) -> usize {
        for given in 0..n {
            if self.pile.is_empty() {
                let keep = self.played.len().saturating_sub(1);
                self.pile.extend(self.played.drain(..keep));
            }
            if self.pile.is_empty() {
                return given;
            }
            let card = self
                .pile
                .swap_remove(dice(self.pile.len() as u32) as usize % self.pile.len());
            self.hands[seat].push(card);
        }
        n
    }

    fn pass_to(&mut self, seat: usize) {
        self.turn = seat;
        self.drawn = None;
        self.turns += 1;
    }

    fn tell(&self, seat: usize) -> Tell {
        let (hand, next) = (&self.hands[seat], self.next(seat));
        let Some(&top) = self.played.last() else {
            return Tell::default();
        };
        let fits = |f: fn(Face) -> bool| {
            hand.iter()
                .any(|c| f(c.face) && c.fits(top, self.colour))
        };
        let mut count = [0usize; COLOURS as usize];
        for c in hand.iter().filter_map(|c| c.colour) {
            count[usize::from(c)] += 1;
        }
        // The same from frame to frame: now and then a grin means nothing.
        let fake = (self.turns as usize * 7 + seat * 5).is_multiple_of(12);
        Tell {
            bare: !hand.iter().any(|c| c.colour == Some(self.colour)),
            aim: self.hands[next].len() <= 3
                && fits(|f| matches!(f, Face::Slip | Face::Snowball)),
            ready: fits(|f| matches!(f, Face::Snowball | Face::Blizzard)),
            wants: (0..COLOURS)
                .filter(|&c| count[usize::from(c)] > 0)
                .max_by_key(|&c| count[usize::from(c)]),
            grin: fake || hand.iter().any(|c| c.face == Face::Blizzard),
        }
    }

    fn points(&self) -> Vec<u32> {
        self.hands
            .iter()
            .map(|h| h.iter().map(|c| c.points()).sum())
            .collect()
    }

    fn put(
        &mut self,
        seat: usize,
        card: Card,
        colour: Option<u8>,
        with: Option<usize>,
        dice: &mut Dice,
    ) -> bool {
        let Some(at) = self.hands[seat].iter().position(|&c| c == card) else {
            return false;
        };
        let Some(&top) = self.played.last() else {
            return false;
        };
        if !card.fits(top, self.colour) || self.drawn.is_some_and(|d| d != card) {
            return false;
        }
        let Some(new_colour) = card.colour.or(colour.filter(|&c| c < COLOURS)) else {
            return false;
        };
        let goes_out = self.hands[seat].len() == 1;
        let swap = (card.face == Face::SledSwap && !goes_out).then_some(with);
        if swap.is_some_and(|w| w.is_none_or(|w| w == seat || w >= self.hands.len())) {
            return false;
        }
        self.hands[seat].remove(at);
        self.played.push(card);
        self.colour = new_colour;
        self.stuck = 0;
        self.last = Some(Event {
            seat,
            card: Some(card),
            with: swap.flatten(),
        });

        let mut after = self.next(seat);
        match card.face {
            Face::Slip => after = self.next(after),
            Face::Windshift if self.hands.len() == 2 => after = seat,
            Face::Windshift => {
                self.backwards = !self.backwards;
                after = self.next(seat);
            }
            Face::Snowball | Face::Blizzard => {
                self.give(after, if card.face == Face::Snowball { 2 } else { 4 }, dice);
                after = self.next(after);
                self.storm = (self.storm + 1).min(STORM_END);
            }
            Face::WalrusSays => {
                let mut other = self.next(seat);
                while other != seat {
                    self.give(other, 1, dice);
                    other = self.next(other);
                }
            }
            Face::SledSwap => {
                if let Some(Some(w)) = swap {
                    self.hands.swap(seat, w);
                }
            }
            Face::Number(_) | Face::Sky => {}
        }
        self.pass_to(after);
        self.over = goes_out || self.storm >= STORM_END;
        true
    }
}

/// The colour held most, leaving out one card being played.
fn favourite(hand: &[Card], dice: &mut Dice) -> u8 {
    let mut count = [0u32; COLOURS as usize];
    for c in hand.iter().filter_map(|c| c.colour) {
        count[usize::from(c)] += 1;
    }
    let most = count.into_iter().max().unwrap_or(0);
    let best: Vec<u8> = (0..COLOURS)
        .filter(|&c| count[usize::from(c)] == most)
        .collect();
    best[dice(best.len() as u32) as usize % best.len()]
}

/// A buddy's move, from what its seat is shown and nothing else.
pub fn choose(view: &View, me: usize, style: BotStyle, dice: &mut Dice) -> Move {
    let legal: Vec<Card> = view
        .hand
        .iter()
        .copied()
        .filter(|&c| view.may_play(c))
        .collect();
    if legal.is_empty() {
        return if view.drawn.is_some() {
            Move::Keep
        } else {
            Move::Draw
        };
    }
    let seats = view.counts.len().max(2);
    let step = if view.backwards { seats - 1 } else { 1 };
    let next = (me + step) % seats;
    let next_cards = view.counts.get(next).copied().unwrap_or(DEAL);
    let skill = style.skill.min(3);
    let fewest_other = (0..view.counts.len())
        .filter(|&s| s != me)
        .min_by_key(|&s| view.counts[s])
        .unwrap_or(next);

    let score = |card: Card| -> i32 {
        let same = view
            .hand
            .iter()
            .filter(|c| c.colour.is_some() && c.colour == card.colour)
            .count() as i32;
        let attack = matches!(card.face, Face::Slip | Face::Snowball | Face::Blizzard);
        let snow = matches!(card.face, Face::Snowball | Face::Blizzard);
        let mut s = card.points() as i32;
        match style.temper {
            Temper::Sleepy => s = if card.colour.is_none() { -100 } else { 0 },
            Temper::Nosy => {
                if matches!(card.face, Face::Slip | Face::Snowball) {
                    s += if next_cards <= 3 { 60 } else { -25 };
                }
            }
            Temper::Brave => {
                if !matches!(card.face, Face::Number(_)) {
                    s += 60;
                }
            }
            Temper::Chatty => s += same * 3 - if card.colour.is_none() { 30 } else { 0 },
            Temper::Gremlin => {
                if matches!(card.face, Face::Blizzard | Face::SledSwap) {
                    let strike = if card.face == Face::Blizzard {
                        next_cards <= 2
                    } else {
                        view.counts[fewest_other] <= 2
                    };
                    s = if strike { 120 } else { -80 };
                }
            }
        }
        // Good sense that comes with age.
        if skill >= 2 {
            if attack && next_cards <= 2 {
                s += 80;
            }
            if card.face == Face::SledSwap && view.counts[fewest_other] + 1 >= view.hand.len() {
                s -= 150;
            }
        }
        if skill >= 3 && snow && view.storm + 1 >= STORM_END {
            // Bringing the storm is good only for who holds the fewest.
            let ahead = view
                .counts
                .iter()
                .enumerate()
                .all(|(i, &n)| i == me || n + 1 > view.hand.len());
            s += if ahead { 200 } else { -200 };
        }
        s
    };
    let pick = |n: usize, dice: &mut Dice| dice(n as u32) as usize % n;
    let card = if skill == 0 && style.temper != Temper::Sleepy && dice(2) == 0 {
        legal[pick(legal.len(), dice)]
    } else {
        // The first of the best, so a sleepy one plays from the left.
        legal
            .iter()
            .copied()
            .fold((i32::MIN, legal[0]), |best, c| {
                let s = score(c);
                if s > best.0 {
                    (s, c)
                } else {
                    best
                }
            })
            .1
    };
    let colour = card.colour.is_none().then(|| {
        let shut = view.failed.get(next).copied().flatten();
        match shut {
            Some(c) if style.temper == Temper::Gremlin && skill >= 1 => c,
            _ if skill == 0 => dice(u32::from(COLOURS)) as u8 % COLOURS,
            _ => favourite(&view.hand, dice),
        }
    });
    let with = (card.face == Face::SledSwap).then_some(fewest_other);
    Move::Play { card, colour, with }
}

impl Rules for Whiteout {
    const GAME: NightGame = NightGame::Cards;
    const NAME: &'static str = "Whiteout";
    const MIN_SEATS: usize = 2;
    const MAX_SEATS: usize = 6;
    const SOLO_BUDDIES: usize = 3;
    const TURN_SECS: Option<u32> = Some(15);
    const POT: Pot = Pot::May;

    type Move = Move;
    type View = View;

    fn new(seats: usize, options: &Value, _now: u64, dice: &mut Dice) -> Self {
        let seats = seats.clamp(Self::MIN_SEATS, Self::MAX_SEATS);
        let mut game = Whiteout {
            hands: vec![Vec::new(); seats],
            pile: deck(),
            played: Vec::new(),
            colour: 0,
            turn: dice(seats as u32) as usize % seats,
            backwards: false,
            storm: 0,
            drawn: None,
            failed: vec![None; seats],
            last: None,
            turns: 0,
            stuck: 0,
            over: false,
            solo: options.get("solo").and_then(Value::as_bool) == Some(true),
        };
        for seat in 0..seats {
            game.give(seat, DEAL, dice);
        }
        // The first card is a number.
        let numbers: Vec<usize> = (0..game.pile.len())
            .filter(|&i| matches!(game.pile[i].face, Face::Number(_)))
            .collect();
        let first = game
            .pile
            .swap_remove(numbers[dice(numbers.len() as u32) as usize % numbers.len()]);
        game.colour = first.colour.unwrap_or(0);
        game.played.push(first);
        game
    }

    fn turn(&self) -> Vec<usize> {
        if self.over {
            Vec::new()
        } else {
            vec![self.turn]
        }
    }

    fn play(&mut self, seat: usize, m: Move, _now: u64, dice: &mut Dice) -> bool {
        if self.over || seat != self.turn {
            return false;
        }
        match m {
            Move::Play { card, colour, with } => self.put(seat, card, colour, with, dice),
            Move::Keep => {
                if self.drawn.is_none() {
                    return false;
                }
                self.pass_to(self.next(seat));
                true
            }
            Move::Draw => {
                if self.drawn.is_some() {
                    return false;
                }
                self.failed[seat] = Some(self.colour);
                self.last = Some(Event {
                    seat,
                    card: None,
                    with: None,
                });
                if self.give(seat, 1, dice) == 0 {
                    // Every card is in a hand: if nobody can move on, it ends.
                    self.stuck += 1;
                    self.over = self.stuck >= self.hands.len();
                    self.pass_to(self.next(seat));
                    return true;
                }
                let card = self.hands[seat].last().copied();
                let top = self.played.last().copied();
                match card.filter(|c| top.is_some_and(|t| c.fits(t, self.colour))) {
                    Some(c) => self.drawn = Some(c),
                    None => self.pass_to(self.next(seat)),
                }
                true
            }
        }
    }

    fn view(&self, seat: Option<usize>) -> View {
        View {
            hand: seat
                .and_then(|s| self.hands.get(s))
                .cloned()
                .unwrap_or_default(),
            counts: self.hands.iter().map(Vec::len).collect(),
            top: self.played.last().copied(),
            colour: self.colour,
            turn: self.turn,
            backwards: self.backwards,
            storm: self.storm,
            pile: self.pile.len(),
            drawn: self.drawn.filter(|_| seat == Some(self.turn)),
            failed: self.failed.clone(),
            last: self.last,
            points: if self.over { self.points() } else { Vec::new() },
            tells: if self.solo && !self.over {
                (0..self.hands.len())
                    .map(|s| {
                        if Some(s) == seat {
                            Tell::default()
                        } else {
                            self.tell(s)
                        }
                    })
                    .collect()
            } else {
                Vec::new()
            },
        }
    }

    /// The friend draws one card (none, if they already had) and the turn ends.
    fn timed_out(&mut self, seat: usize, now: u64, dice: &mut Dice) -> bool {
        if self.over || seat != self.turn {
            return false;
        }
        if self.drawn.is_none() {
            self.play(seat, Move::Draw, now, dice);
        }
        // A card that could be played is kept.
        if self.drawn.is_some() {
            self.play(seat, Move::Keep, now, dice);
        }
        true
    }

    /// An empty hand first, then the fewest points held.
    fn places(&self, _: usize) -> Vec<Vec<usize>> {
        let points = self.points();
        let held = |s: usize| (!self.hands[s].is_empty(), points[s]);
        let mut order: Vec<usize> = (0..self.hands.len()).collect();
        order.sort_by_key(|&s| held(s));
        order.chunk_by(|&a, &b| held(a) == held(b)).map(<[usize]>::to_vec).collect()
    }

    fn winners(&self) -> Option<Vec<usize>> {
        if !self.over {
            return None;
        }
        if let Some(out) = self.hands.iter().position(Vec::is_empty) {
            return Some(vec![out]);
        }
        let points = self.points();
        let low = points.iter().copied().min().unwrap_or(0);
        let best: Vec<usize> = (0..points.len()).filter(|&s| points[s] == low).collect();
        // Everyone level is a draw.
        Some(if best.len() == points.len() {
            Vec::new()
        } else {
            best
        })
    }

    fn counts(&self) -> bool {
        self.turns as usize >= 2 * self.hands.len()
    }

    fn moment(&self) -> Option<Told> {
        let winners = self.winners()?;
        let by = *winners.first()?;
        let about =
            (0..self.hands.len()).find(|&s| self.hands[s].len() == 1 && !winners.contains(&s))?;
        Some(Told {
            word: "one_card_left",
            about,
            by: Some(by),
            n: 1,
        })
    }

    fn bot(&self, seat: usize, style: BotStyle, dice: &mut Dice) -> Move {
        choose(&self.view(Some(seat)), seat, style, dice)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn roller(mut n: u32) -> impl FnMut(u32) -> u32 {
        move |m: u32| {
            n = n.wrapping_mul(1103515245).wrapping_add(12345);
            (n >> 16) % m.max(1)
        }
    }

    fn num(colour: u8, n: u8) -> Card {
        Card {
            colour: Some(colour),
            face: Face::Number(n),
        }
    }

    fn wild(face: Face) -> Card {
        Card { colour: None, face }
    }

    /// Seat 0 to move on a Glacier 1, with these hands.
    fn set(hands: &[&[Card]]) -> Whiteout {
        let mut g = Whiteout::new(hands.len(), &Value::Null, 0, &mut roller(1));
        g.hands = hands.iter().map(|h| h.to_vec()).collect();
        g.played = vec![num(0, 1)];
        (g.colour, g.turn) = (0, 0);
        g
    }

    fn play(g: &mut Whiteout, card: Card, colour: Option<u8>, with: Option<usize>) -> bool {
        g.play(g.turn, Move::Play { card, colour, with }, 0, &mut roller(2))
    }

    #[test]
    fn the_deck_and_the_deal() {
        assert_eq!(deck().len(), 100);
        let g = Whiteout::new(6, &Value::Null, 0, &mut roller(3));
        assert!(g.hands.iter().all(|h| h.len() == 7));
        assert!(matches!(g.played[0].face, Face::Number(_)));
        assert_eq!(g.pile.len(), 100 - 6 * 7 - 1);
    }

    #[test]
    fn matching_and_out_of_turn() {
        let mut g = set(&[&[num(1, 5), num(1, 1), num(0, 5)], &[num(2, 2), num(2, 3)]]);
        assert!(!play(&mut g, num(1, 5), None, None));
        assert!(!play(&mut g, num(3, 3), None, None));
        assert!(!g.play(1, Move::Draw, 0, &mut roller(1)));
        assert!(play(&mut g, num(1, 1), None, None));
        assert_eq!((g.colour, g.turn), (1, 1));
    }

    #[test]
    fn snow_draws_skips_and_moves_the_storm() {
        let ball = Card {
            colour: Some(0),
            face: Face::Snowball,
        };
        let other = &[num(1, 2), num(1, 3)][..];
        let mut g = set(&[&[ball, wild(Face::Blizzard), num(0, 2)], other, other]);
        assert!(play(&mut g, ball, None, None));
        assert_eq!((g.hands[1].len(), g.turn, g.storm), (4, 2, 1));
        g.turn = 0;
        assert!(
            !play(&mut g, wild(Face::Blizzard), None, None),
            "a colour is needed"
        );
        assert!(play(&mut g, wild(Face::Blizzard), Some(2), None));
        assert_eq!((g.hands[1].len(), g.colour, g.storm), (8, 2, 2));
    }

    #[test]
    fn the_storm_ends_the_hand_for_the_fewest_points() {
        let mut g = set(&[
            &[wild(Face::Blizzard), wild(Face::Sky)],
            &[num(1, 2)],
            &[num(1, 3)],
        ]);
        g.storm = STORM_END - 1;
        g.turns = 20;
        assert!(play(&mut g, wild(Face::Blizzard), Some(0), None));
        assert_eq!(g.winners(), Some(vec![2]));
        assert!(g.turn().is_empty() && g.counts());
    }

    #[test]
    fn swap_windshift_walrus_and_going_out() {
        let swap = wild(Face::SledSwap);
        let mut g = set(&[
            &[swap, num(0, 2), num(0, 3)],
            &[num(1, 2)],
            &[num(2, 2), num(2, 3)],
        ]);
        assert!(!play(&mut g, swap, Some(1), Some(0)));
        assert!(play(&mut g, swap, Some(1), Some(1)));
        assert_eq!((g.hands[0].len(), g.hands[1].len()), (1, 2));

        let shift = Card {
            colour: Some(0),
            face: Face::Windshift,
        };
        let mut g = set(&[&[shift, num(0, 2)], &[num(1, 2)]]);
        assert!(play(&mut g, shift, None, None));
        assert_eq!(g.turn, 0);

        let walrus = wild(Face::WalrusSays);
        let mut g = set(&[&[walrus], &[num(1, 2)], &[num(2, 2)]]);
        assert!(play(&mut g, walrus, Some(0), None));
        assert_eq!((g.hands[1].len(), g.hands[2].len()), (2, 2));
        assert_eq!(g.winners(), Some(vec![0]));
        assert!(!g.counts(), "over in one turn");
    }

    #[test]
    fn a_drawn_card_may_be_played_or_kept() {
        let mut g = set(&[&[num(1, 5), num(0, 7)], &[num(2, 2)]]);
        g.pile = vec![num(0, 4)];
        assert!(!g.play(0, Move::Keep, 0, &mut roller(1)));
        assert!(g.play(0, Move::Draw, 0, &mut roller(1)));
        assert_eq!(g.view(Some(0)).drawn, Some(num(0, 4)));
        assert_eq!(g.view(Some(1)).drawn, None);
        assert!(!play(&mut g, num(0, 7), None, None), "only the drawn card");
        assert!(g.play(0, Move::Keep, 0, &mut roller(1)));
        assert_eq!(g.turn, 1);
    }

    #[test]
    fn the_moment_is_a_loser_on_one_card() {
        let mut g = set(&[&[num(0, 2)], &[num(1, 2)]]);
        assert!(play(&mut g, num(0, 2), None, None));
        let told = g.moment().unwrap();
        assert_eq!(
            (told.word, told.about, told.by),
            ("one_card_left", 1, Some(0))
        );
    }

    /// Nothing another seat holds, nor the pile's order, changes what a seat is sent.
    #[test]
    fn views_hide_other_hands_and_the_pile() {
        let mut g = Whiteout::new(4, &Value::Null, 0, &mut roller(5));
        let seen = |g: &Whiteout, s: Option<usize>| serde_json::to_string(&g.view(s)).unwrap();
        for seat in [Some(0), Some(1), Some(2), Some(3), None] {
            let before = seen(&g, seat);
            let mut secret = vec![wild(Face::WalrusSays); g.pile.len()];
            std::mem::swap(&mut g.pile, &mut secret);
            let hands = g.hands.clone();
            for (i, hand) in g.hands.iter_mut().enumerate() {
                if Some(i) != seat {
                    hand.fill(wild(Face::Blizzard));
                }
            }
            assert_eq!(seen(&g, seat), before, "{seat:?}");
            (g.hands, g.pile) = (hands, secret);
        }
        assert!(g.view(None).hand.is_empty());
    }

    #[test]
    fn a_turn_run_out_draws_one_and_passes() {
        for card in [num(0, 4), num(2, 4)] {
            let mut g = set(&[&[num(0, 7)], &[num(2, 2)]]);
            g.pile = vec![card];
            assert!(!g.timed_out(1, 0, &mut roller(1)));
            assert!(g.timed_out(0, 0, &mut roller(1)));
            assert_eq!((g.hands[0].len(), g.turn, g.drawn), (2, 1, None));
        }
        let mut g = set(&[&[num(0, 7)], &[num(2, 2)]]);
        g.pile = vec![num(0, 4), num(0, 5)];
        assert!(g.play(0, Move::Draw, 0, &mut roller(1)));
        assert!(g.timed_out(0, 0, &mut roller(1)));
        assert_eq!((g.hands[0].len(), g.turn), (2, 1), "no second card");
    }

    #[test]
    fn tells_are_for_solo_games_only() {
        for options in [Value::Null, serde_json::json!({ "solo": false })] {
            let g = Whiteout::new(3, &options, 0, &mut roller(4));
            for seat in [Some(0), Some(1), None] {
                assert!(g.view(seat).tells.is_empty());
                let sent = serde_json::to_string(&g.view(seat)).unwrap();
                assert!(!sent.contains("tells"));
            }
        }
        let options = serde_json::json!({ "solo": true });
        let mut g = Whiteout::new(3, &options, 0, &mut roller(4));
        g.hands[1] = vec![wild(Face::Blizzard)];
        let tells = g.view(Some(0)).tells;
        assert_eq!(tells.len(), 3);
        assert_eq!(tells[0], Tell::default(), "not your own");
        assert!(tells[1].bare && tells[1].ready && tells[1].grin);
    }

    #[test]
    fn buddies_finish_games_with_legal_moves_and_no_card_is_lost() {
        let mut dice = roller(11);
        for temper in [
            Temper::Sleepy,
            Temper::Nosy,
            Temper::Brave,
            Temper::Chatty,
            Temper::Gremlin,
        ] {
            for skill in 0..4 {
                for seats in 2..=6 {
                    let mut g = Whiteout::new(seats, &Value::Null, 0, &mut dice);
                    let mut moves = 0;
                    while g.winners().is_none() {
                        let seat = g.turn;
                        let m = g.bot(seat, BotStyle { temper, skill }, &mut dice);
                        assert!(g.play(seat, m, 0, &mut dice), "{m:?}");
                        let held: usize = g.hands.iter().map(Vec::len).sum();
                        assert_eq!(held + g.pile.len() + g.played.len(), 100);
                        moves += 1;
                        assert!(moves < 5000, "{temper:?} {skill} {seats}");
                    }
                    let (places, winners) = (g.places(seats), g.winners().unwrap());
                    assert_eq!(places.iter().map(Vec::len).sum::<usize>(), seats);
                    assert!(places[0] == winners || winners.is_empty() && places.len() == 1, "{places:?} {winners:?}");
                }
            }
        }
    }
}

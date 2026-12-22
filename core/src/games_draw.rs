//! Snow Doodle: one friend draws in the snow, the others type guesses.
//! Friends only. The word and the three choices are the drawer's alone until
//! the turn ends. It runs on its own clock (`next_due`).

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::{
    gamenight_result::NightGame,
    rooms::{BotStyle, Dice, Rules, Told},
};

const WORDS: &str = include_str!("games_draw_words.txt");

pub const PICK_MS: u64 = 10_000;
pub const DRAW_MS: u64 = 70_000;
pub const SHOW_MS: u64 = 4_000;
/// No mark this long into a turn: the Walrus says so, then it is skipped.
pub const NUDGE_MS: u64 = 20_000;
pub const IDLE_MS: u64 = 40_000;
/// Time left when a letter is shown.
const HINTS: [u64; 2] = [35_000, 15_000];

/// The canvas, in the units points are kept in.
pub const WIDTH: u16 = 800;
pub const HEIGHT: u16 = 600;
/// What one drawing may hold. Each look at the table carries all of it, so
/// this keeps an answer to a few tens of KB.
pub const MAX_POINTS: usize = 5000;
pub const MAX_LINES: usize = 400;
/// What one post may carry, to stay under `rooms::MAX_ASK_BYTES`.
pub const POST_POINTS: usize = 1000;
pub const POST_LINES: usize = 40;
pub const COLOURS: u8 = 8;
/// The "colour" of the eraser.
pub const ERASER: u8 = COLOURS;
pub const SIZES: u8 = 3;
pub const GUESS_CHARS: usize = 40;
const FEED: usize = 12;

/// One stroke, or a piece of one: pieces with the same `i` are joined.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Line {
    /// The drawer's number for it, going up.
    pub i: u16,
    /// 0 to 7, or `ERASER`.
    pub c: u8,
    /// Thin, medium or thick.
    pub w: u8,
    /// Points, four characters each (`push_point`).
    pub p: String,
}

const DIGITS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

fn digit(c: u8) -> Option<u16> {
    DIGITS.iter().position(|&d| d == c).map(|d| d as u16)
}

pub fn push_point(p: &mut String, x: u16, y: u16) {
    for v in [x.min(WIDTH), y.min(HEIGHT)] {
        p.push(DIGITS[usize::from(v >> 6)] as char);
        p.push(DIGITS[usize::from(v & 63)] as char);
    }
}

/// The points of a line; what can't be read is left out.
pub fn points(p: &str) -> impl Iterator<Item = (u16, u16)> + '_ {
    p.as_bytes().as_chunks::<4>().0.iter().filter_map(|c| Some((digit(c[0])? * 64 + digit(c[1])?, digit(c[2])? * 64 + digit(c[3])?)))
}

fn sound(l: &Line) -> bool {
    l.c <= ERASER && l.w < SIZES && !l.p.is_empty() && l.p.len().is_multiple_of(4) && l.p.bytes().all(|b| digit(b).is_some())
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Phase {
    #[default]
    Pick,
    Draw,
    Show,
    Done,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct Said {
    seat: usize,
    text: String,
    got: bool,
    /// Too near the word for the other guessers to read.
    hidden: bool,
    close: bool,
}

#[derive(Serialize, Deserialize)]
pub struct Draw {
    order: Vec<usize>,
    rounds: usize,
    /// Turns begun before this one.
    at: usize,
    phase: Phase,
    ends: u64,
    /// When anything last changed, and how often it has.
    last: u64,
    seq: u32,
    choices: Vec<u16>,
    used: Vec<u16>,
    word: u16,
    shown: Vec<u8>,
    lines: Vec<Line>,
    /// A mark was made this turn.
    inked: bool,
    /// The drawer left.
    void: bool,
    said: Vec<Said>,
    /// This turn's points by seat, added to the scores when it ends well.
    gains: Vec<u32>,
    scores: Vec<u32>,
    drew: Vec<bool>,
    gone: Vec<bool>,
    /// The first drawer nobody guessed.
    missed: Option<usize>,
}

/// What one seat sees.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct View {
    pub phase: Phase,
    pub drawer: usize,
    /// Which turn this is, from 0: sent back with a move.
    pub turn: u32,
    pub round: usize,
    pub rounds: usize,
    /// Goes up with every change; `left_ms` was right then.
    pub seq: u32,
    pub left_ms: u64,
    /// The drawer's, while picking.
    pub choices: Vec<String>,
    /// The drawer's while drawing; everyone's once the turn ends.
    pub word: String,
    /// The word as blanks and hints.
    pub mask: String,
    pub lines: Vec<Line>,
    pub feed: Vec<Feed>,
    /// Who has it.
    pub got: Vec<bool>,
    /// This turn's points, once it has ended.
    pub gains: Vec<u32>,
    pub scores: Vec<u32>,
    pub gone: Vec<bool>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Feed {
    pub seat: usize,
    /// Empty for a right guess.
    pub text: String,
    pub got: bool,
    /// Only ever set for the one who guessed.
    pub close: bool,
    /// Holds or nears the word: no buddy may say it out loud.
    pub hush: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum Move {
    Pick { turn: u32, choice: u8 },
    Guess { turn: u32, text: String },
    Ink { turn: u32, lines: Vec<Line> },
    /// Take away line `i`.
    Undo { turn: u32, i: u16 },
    /// Take away every line up to `i`.
    Clear { turn: u32, i: u16 },
}

fn word(n: u16) -> &'static str {
    WORDS.lines().nth(usize::from(n)).unwrap_or_default().trim()
}

/// A guess or a word as compared: no capitals, spaces, hyphens or final "s".
fn plain(s: &str) -> String {
    let s: String = s.chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).collect();
    s.trim_end_matches('s').to_owned()
}

/// Letters to add, drop or change to turn `a` into `b`.
fn apart(a: &str, b: &str) -> usize {
    let b: Vec<char> = b.chars().collect();
    let mut row: Vec<usize> = (0..=b.len()).collect();
    for (i, x) in a.chars().enumerate() {
        let mut diagonal = std::mem::replace(&mut row[0], i + 1);
        for (j, y) in b.iter().enumerate() {
            let next = (diagonal + usize::from(x != *y)).min(row[j] + 1).min(row[j + 1] + 1);
            diagonal = std::mem::replace(&mut row[j + 1], next);
        }
    }
    row[b.len()]
}

impl Draw {
    fn drawer(&self) -> usize {
        self.order[self.at % self.order.len()]
    }

    fn here(&self) -> usize {
        self.gone.iter().filter(|g| !**g).count()
    }

    fn guessers(&self) -> impl Iterator<Item = usize> + '_ {
        (0..self.gone.len()).filter(|&s| !self.gone[s] && s != self.drawer() && self.gains[s] == 0)
    }

    fn letters(&self) -> usize {
        word(self.word).chars().filter(|c| c.is_alphanumeric()).count()
    }

    fn points(&self) -> usize {
        self.lines.iter().map(|l| l.p.len() / 4).sum()
    }

    fn changed(&mut self, now: u64) {
        self.seq += 1;
        self.last = now;
    }

    /// Set up turn `at`, or the first after it whose drawer is still here.
    fn begin(&mut self, mut at: usize, now: u64, dice: &mut Dice) {
        let all = self.order.len() * self.rounds;
        while at < all && self.gone[self.order[at % self.order.len()]] {
            at += 1;
        }
        self.lines.clear();
        self.said.clear();
        self.shown.clear();
        self.gains.fill(0);
        (self.inked, self.void) = (false, false);
        if at >= all || self.here() < 2 {
            self.phase = Phase::Done;
            return;
        }
        self.at = at;
        let mut free: Vec<u16> = (0..WORDS.lines().count() as u16).filter(|w| !self.used.contains(w)).collect();
        self.choices = (0..3).map(|_| free.swap_remove(dice(free.len() as u32) as usize % free.len())).collect();
        self.phase = Phase::Pick;
        self.ends = now + PICK_MS;
    }

    fn pick(&mut self, choice: usize, now: u64) {
        self.word = self.choices[choice];
        self.used.push(self.word);
        self.choices.clear();
        self.phase = Phase::Draw;
        self.ends = now + DRAW_MS;
    }

    /// The turn is over; `scored` unless it was skipped or given up.
    fn finish(&mut self, scored: bool, now: u64) {
        if scored {
            let got = self.gains.iter().filter(|g| **g > 0).count() as u32;
            let drawer = self.drawer();
            self.gains[drawer] = 20 * got;
            for (score, gain) in self.scores.iter_mut().zip(&self.gains) {
                *score += gain;
            }
            if got == 0 && self.inked {
                self.missed.get_or_insert(drawer);
            }
        } else {
            self.gains.fill(0);
        }
        self.phase = Phase::Show;
        self.ends = now + SHOW_MS;
    }

    fn guess(&mut self, seat: usize, text: &str, now: u64) -> bool {
        let text: String = text.trim().chars().filter(|c| !c.is_control()).take(GUESS_CHARS).collect();
        let (said, right) = (plain(&text), plain(word(self.word)));
        if said.is_empty() {
            return false;
        }
        let got = said == right;
        let off = apart(&said, &right);
        let close = !got && off <= 2 && off < right.chars().count().saturating_sub(1);
        let hidden = close || said.contains(&right);
        if got {
            let left = self.ends.saturating_sub(now).min(DRAW_MS);
            let speed = (60 * left + DRAW_MS * 5 / 2) / (DRAW_MS * 5) * 5;
            let first = self.gains.iter().all(|g| *g == 0);
            self.gains[seat] = 40 + speed as u32 + if first { 10 } else { 0 };
        }
        self.said.push(Said { seat, text: if got { String::new() } else { text }, got, hidden, close });
        if self.said.len() > FEED * 3 {
            self.said.remove(0);
        }
        if self.guessers().next().is_none() {
            self.finish(true, now);
        }
        true
    }

    fn ink(&mut self, new: Vec<Line>) -> bool {
        let added: usize = new.iter().map(|l| l.p.len() / 4).sum();
        if new.is_empty() || new.len() > POST_LINES || added > POST_POINTS || !new.iter().all(sound) || self.points() + added > MAX_POINTS || self.lines.len() + new.len() > MAX_LINES {
            return false;
        }
        for line in new {
            match self.lines.last_mut().filter(|l| l.i == line.i && l.c == line.c && l.w == line.w) {
                Some(last) => last.p.push_str(&line.p),
                None => self.lines.push(line),
            }
        }
        self.inked = true;
        let drawer = self.drawer();
        self.drew[drawer] = true;
        true
    }

    fn mask(&self) -> String {
        word(self.word).chars().enumerate().map(|(i, c)| if !c.is_alphanumeric() || self.shown.contains(&(i as u8)) { c } else { '_' }).collect()
    }
}

impl Rules for Draw {
    const GAME: NightGame = NightGame::Draw;
    const NAME: &'static str = "Snow Doodle";
    const MIN_SEATS: usize = 2;
    const MAX_SEATS: usize = 8;
    /// Buddies never play or guess.
    const SOLO_BUDDIES: usize = 0;
    const FILL_SEATS: usize = 0;
    const TURN_SECS: Option<u32> = None;

    type Move = Move;
    type View = View;

    fn new(seats: usize, _options: &Value, now: u64, dice: &mut Dice) -> Self {
        let mut order: Vec<usize> = (0..seats).collect();
        for i in (1..seats).rev() {
            order.swap(i, dice(i as u32 + 1) as usize % (i + 1));
        }
        let mut game = Draw {
            order,
            rounds: if seats <= 4 { 3 } else { 2 },
            at: 0,
            phase: Phase::Pick,
            ends: 0,
            last: now,
            seq: 0,
            choices: Vec::new(),
            used: Vec::new(),
            word: 0,
            shown: Vec::new(),
            lines: Vec::new(),
            inked: false,
            void: false,
            said: Vec::new(),
            gains: vec![0; seats],
            scores: vec![0; seats],
            drew: vec![false; seats],
            gone: vec![false; seats],
            missed: None,
        };
        game.begin(0, now, dice);
        game
    }

    /// Leaving takes the seat out; the friend's buddy never plays it.
    fn gives_up(&self) -> bool {
        true
    }

    fn turn(&self) -> Vec<usize> {
        match self.phase {
            _ if self.void => Vec::new(),
            Phase::Pick => vec![self.drawer()],
            Phase::Draw => self.guessers().collect(),
            Phase::Show | Phase::Done => Vec::new(),
        }
    }

    fn play(&mut self, seat: usize, m: Move, now: u64, _dice: &mut Dice) -> bool {
        if self.void || self.gone.get(seat) != Some(&false) {
            return false;
        }
        let drawer = seat == self.drawer();
        let now_turn = self.at as u32;
        let done = match (self.phase, m) {
            (Phase::Pick, Move::Pick { turn, choice }) if drawer && turn == now_turn && usize::from(choice) < self.choices.len() => {
                self.pick(usize::from(choice), now);
                true
            }
            // Past the bell, the clock has the word.
            (Phase::Draw, m) if now < self.ends => match m {
                Move::Guess { turn, text } if turn == now_turn && !drawer && self.gains[seat] == 0 => self.guess(seat, &text, now),
                Move::Ink { turn, lines } if turn == now_turn && drawer => self.ink(lines),
                Move::Undo { turn, i } if turn == now_turn && drawer => {
                    let had = self.lines.len();
                    self.lines.retain(|l| l.i != i);
                    had != self.lines.len()
                }
                Move::Clear { turn, i } if turn == now_turn && drawer => {
                    let had = self.lines.len();
                    self.lines.retain(|l| l.i > i);
                    had != self.lines.len()
                }
                _ => false,
            },
            _ => false,
        };
        if done {
            self.changed(now);
        }
        done
    }

    fn view(&self, seat: Option<usize>) -> View {
        let drawer = self.drawer();
        let mine = seat == Some(drawer);
        let ended = matches!(self.phase, Phase::Show | Phase::Done);
        let begun = self.phase != Phase::Pick;
        // A turn given up before a word was picked has none to tell.
        let mut feed: Vec<Feed> = self
            .said
            .iter()
            .filter(|s| !s.hidden || mine || ended || seat == Some(s.seat))
            .map(|s| Feed { seat: s.seat, text: s.text.clone(), got: s.got, close: s.close && seat == Some(s.seat), hush: s.hidden })
            .collect();
        feed.drain(..feed.len().saturating_sub(FEED));
        View {
            phase: self.phase,
            drawer,
            turn: self.at as u32,
            round: self.at / self.order.len() + 1,
            rounds: self.rounds,
            seq: self.seq,
            left_ms: self.ends.saturating_sub(self.last),
            choices: if mine && self.phase == Phase::Pick { self.choices.iter().map(|&w| word(w).to_owned()).collect() } else { Vec::new() },
            word: if begun && (mine || ended) { word(self.word).to_owned() } else { String::new() },
            mask: if begun { self.mask() } else { String::new() },
            lines: self.lines.clone(),
            feed,
            got: self.gains.iter().enumerate().map(|(s, g)| *g > 0 && s != drawer).collect(),
            gains: if ended { self.gains.clone() } else { Vec::new() },
            scores: self.scores.clone(),
            gone: self.gone.clone(),
        }
    }

    fn winners(&self) -> Option<Vec<usize>> {
        if self.phase != Phase::Done {
            return None;
        }
        let here = |s: &usize| !self.gone[*s];
        let best = (0..self.scores.len()).filter(here).map(|s| self.scores[s]).max().unwrap_or(0);
        Some((0..self.scores.len()).filter(here).filter(|&s| best > 0 && self.scores[s] == best).collect())
    }

    /// Three or more, and everyone drew; two play for fun.
    fn counts(&self) -> bool {
        self.gone.len() >= 3 && self.here() >= 2 && self.drew.iter().all(|d| *d)
    }

    fn moment(&self) -> Option<Told> {
        Some(Told { word: "nobody_got_it", about: self.missed?, by: None, n: 1 })
    }

    /// Never asked: a buddy's seat is never waited on.
    fn bot(&self, _seat: usize, _style: BotStyle, _dice: &mut Dice) -> Move {
        Move::Guess { turn: u32::MAX, text: String::new() }
    }

    fn quit(&mut self, seat: usize) {
        if self.gone.get(seat) != Some(&false) || self.phase == Phase::Done {
            return;
        }
        let drawing = seat == self.drawer();
        self.gone[seat] = true;
        self.seq += 1;
        if self.here() < 2 {
            self.phase = Phase::Done;
        } else if drawing && matches!(self.phase, Phase::Pick | Phase::Draw) {
            // No time here: the clock ends the turn at once.
            (self.void, self.ends) = (true, 0);
        } else if self.phase == Phase::Draw && self.guessers().next().is_none() {
            self.ends = 0;
        }
    }

    fn next_due(&self) -> Option<u64> {
        match self.phase {
            Phase::Done => None,
            Phase::Pick | Phase::Show => Some(self.ends),
            Phase::Draw => {
                let idle = (!self.inked).then(|| self.ends.saturating_sub(DRAW_MS - IDLE_MS));
                let hint = HINTS.get(self.shown.len()).filter(|_| self.letters() > 4).map(|h| self.ends.saturating_sub(*h));
                idle.into_iter().chain(hint).chain([self.ends]).min()
            }
        }
    }

    fn tick(&mut self, now: u64, dice: &mut Dice) {
        if self.next_due().is_none_or(|t| now < t) {
            return;
        }
        match self.phase {
            Phase::Pick if self.void => self.begin(self.at + 1, now, dice),
            Phase::Pick => self.pick(0, now),
            Phase::Draw if self.void => {
                self.void = false;
                self.finish(false, now);
            }
            Phase::Draw if now >= self.ends => self.finish(true, now),
            Phase::Draw if !self.inked && now >= self.ends.saturating_sub(DRAW_MS - IDLE_MS) => self.finish(false, now),
            Phase::Draw => {
                let hidden: Vec<usize> = word(self.word).chars().enumerate().filter(|(i, c)| c.is_alphanumeric() && !self.shown.contains(&(*i as u8))).map(|(i, _)| i).collect();
                self.shown.push(hidden[dice(hidden.len() as u32) as usize % hidden.len()] as u8);
            }
            Phase::Show => self.begin(self.at + 1, now, dice),
            Phase::Done => {}
        }
        self.changed(now);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        buddy::Temper,
        rooms::{kind, parse_ask, Ask, Room},
    };

    fn game(seats: usize) -> Draw {
        Draw::new(seats, &Value::Null, 0, &mut |_| 0)
    }

    fn line(i: u16, n: usize) -> Line {
        let mut p = String::new();
        (0..n).for_each(|k| push_point(&mut p, k as u16 % WIDTH, 5));
        Line { i, c: 1, w: 1, p }
    }

    fn play(g: &mut Draw, seat: usize, m: Move, now: u64) -> bool {
        g.play(seat, m, now, &mut |_| 0)
    }

    fn run(g: &mut Draw) -> u64 {
        let now = g.next_due().unwrap();
        g.tick(now, &mut |_| 0);
        now
    }

    /// Picks the first word at time 0 and returns (drawer, a guesser, word).
    fn drawing(g: &mut Draw) -> (usize, usize, String) {
        let (d, turn) = (g.drawer(), g.at as u32);
        assert!(play(g, d, Move::Pick { turn, choice: 0 }, 0));
        let other = g.guessers().next().unwrap();
        (d, other, word(g.word).to_owned())
    }

    /// A guess in the first turn.
    fn guess(text: &str) -> Move {
        guess_in(0, text)
    }

    fn guess_in(turn: u32, text: &str) -> Move {
        Move::Guess { turn, text: text.to_owned() }
    }

    #[test]
    fn only_the_drawer_sees_the_choices_and_the_word() {
        let mut g = game(3);
        let d = g.drawer();
        let choices = g.view(Some(d)).choices;
        assert_eq!(choices.len(), 3);
        let others: Vec<Option<usize>> = (0..3).filter(|&s| s != d).map(Some).chain([None]).collect();
        let hidden = |g: &Draw, from: &[String]| {
            for &seat in &others {
                let sent = serde_json::to_string(&g.view(seat)).unwrap();
                assert!(from.iter().all(|w| !sent.contains(w.as_str())), "{sent}");
            }
        };
        hidden(&g, &choices);
        let (_, other, w) = drawing(&mut g);
        assert_eq!(g.view(Some(d)).word, w);
        hidden(&g, &choices);
        // Right, plural and near guesses stay private.
        let turn_word = format!("is it {w}");
        let third = g.guessers().find(|&s| s != other).unwrap();
        assert!(play(&mut g, third, guess(&turn_word), 1));
        assert!(play(&mut g, third, guess(&format!("{w}x")), 1));
        assert!(play(&mut g, other, guess(&w.to_uppercase()), 1));
        let sent = serde_json::to_string(&g.view(Some(third))).unwrap();
        assert!(g.view(Some(third)).feed.iter().any(|f| f.close));
        assert!(!g.view(Some(other)).feed.iter().any(|f| f.close || f.text.contains(&w)), "{sent}");
        assert!(!serde_json::to_string(&g.view(Some(other))).unwrap().contains(&w));
        assert!(!serde_json::to_string(&g.view(None)).unwrap().contains(&w));
        run(&mut g);
        run(&mut g);
        assert_eq!(g.phase, Phase::Show);
        assert_eq!(g.view(None).word, w);
    }

    #[test]
    fn matching_and_scores() {
        assert_eq!(plain("Polar-Bears "), "polarbear");
        assert_eq!(apart("walrus", "walrs"), 1);
        let mut g = game(3);
        let (d, a, w) = drawing(&mut g);
        assert!(!play(&mut g, d, guess(&w), 1), "the drawer can't guess");
        assert!(g.turn().len() == 2 && !g.turn().contains(&d));
        assert!(play(&mut g, a, guess(&format!(" {w}s")), 35_000));
        assert!(!play(&mut g, a, guess(&w), 35_000), "once");
        let b = g.guessers().next().unwrap();
        assert!(play(&mut g, b, guess(&w), 70_000 - 1));
        assert_eq!(g.phase, Phase::Show);
        assert_eq!((g.scores[a], g.scores[b], g.scores[d]), (40 + 30 + 10, 40, 40));
    }

    #[test]
    fn the_clock_picks_hints_skips_and_ends_the_game() {
        let mut g = game(3);
        run(&mut g);
        assert_eq!((g.phase, g.ends), (Phase::Draw, PICK_MS + DRAW_MS));
        // Nothing drawn: skipped after 40 s (after any hint before it).
        let mut now = run(&mut g);
        while g.phase == Phase::Draw {
            now = run(&mut g);
        }
        assert_eq!(now, PICK_MS + IDLE_MS);
        let mut turns = 1;
        while g.winners().is_none() {
            if g.phase == Phase::Pick {
                turns += 1;
                let (d, ..) = drawing(&mut g);
                let turn = g.at as u32;
                assert!(play(&mut g, d, Move::Ink { turn, lines: vec![line(0, 3)] }, 0));
            }
            run(&mut g);
        }
        assert_eq!(turns, 9);
        assert!(g.counts());
        assert_eq!(g.moment().unwrap().word, "nobody_got_it");
        assert_eq!(g.used.len(), 9);
        assert_eq!(g.used.iter().collect::<std::collections::BTreeSet<_>>().len(), 9);
    }

    #[test]
    fn hints_show_two_letters_of_long_words_only() {
        let mut g = game(3);
        let (d, ..) = drawing(&mut g);
        g.word = WORDS.lines().position(|w| w == "polar bear").unwrap() as u16;
        assert!(play(&mut g, d, Move::Ink { turn: 0, lines: vec![line(0, 2)] }, 0));
        assert_eq!(g.view(None).mask, "_____ ____");
        assert_eq!((run(&mut g), run(&mut g)), (DRAW_MS - 35_000, DRAW_MS - 15_000));
        assert_eq!(g.view(None).mask.matches('_').count(), 7);
        g.word = WORDS.lines().position(|w| w == "yeti").unwrap() as u16;
        g.shown.clear();
        assert_eq!(g.next_due(), Some(g.ends));
    }

    #[test]
    fn strokes_join_undo_clear_and_fit_a_post() {
        let mut g = game(3);
        let (d, a, _) = drawing(&mut g);
        let ink = |lines| Move::Ink { turn: 0, lines };
        assert!(!play(&mut g, a, ink(vec![line(0, 2)]), 0));
        assert!(play(&mut g, d, ink(vec![line(0, 2)]), 0));
        assert!(play(&mut g, d, ink(vec![line(0, 2), line(1, 1)]), 0));
        assert_eq!(points(&g.lines[0].p).count(), 4);
        assert!(play(&mut g, d, Move::Undo { turn: 0, i: 1 }, 0));
        assert_eq!(g.lines.len(), 1);
        assert!(play(&mut g, d, Move::Clear { turn: 0, i: 0 }, 0));
        assert!(g.lines.is_empty());
        assert!(!play(&mut g, d, ink(vec![line(2, POST_POINTS + 1)]), 0));
        let most: Vec<Line> = (0..POST_LINES as u16).map(|i| line(u16::MAX - i, POST_POINTS / POST_LINES)).collect();
        let ask = Ask::Play { room: u64::MAX, m: serde_json::to_value(ink(most.clone())).unwrap() };
        assert!(parse_ask(&serde_json::to_vec(&ask).unwrap()).is_some());
        assert!(play(&mut g, d, ink(most), 0));
        for _ in 0..4 {
            play(&mut g, d, ink(vec![line(1, POST_POINTS)]), 0);
        }
        assert!(g.points() <= MAX_POINTS);
        assert!(serde_json::to_vec(&g.view(None)).unwrap().len() < 32 * 1024);
    }

    #[test]
    fn leaving_ends_the_turn_and_then_the_game() {
        let mut g = game(3);
        let (d, a, w) = drawing(&mut g);
        assert!(play(&mut g, a, guess(&w), 1));
        g.quit(d);
        assert!(g.turn().is_empty());
        run(&mut g);
        assert_eq!((g.phase, g.scores.iter().sum::<u32>()), (Phase::Show, 0));
        run(&mut g);
        assert!(g.drawer() != d && !g.turn().contains(&d));
        let next = g.drawer();
        g.quit(next);
        assert!(g.winners().is_some() && !g.counts());
    }

    #[test]
    fn two_friends_play_a_room_to_the_end() {
        let mut room = Room::open(1, kind(NightGame::Draw).unwrap(), "a", Vec::new(), Value::Null, 0);
        assert!(room.sit("b", 0));
        let pal = ("c".to_owned(), BotStyle { temper: Temper::Chatty, skill: 0 });
        assert!(room.start("a", &[pal], 6, 0, &mut |_| 0));
        assert_eq!(room.seats().len(), 2, "buddies never sit");
        let see = |room: &Room, key: &str, now| serde_json::from_value::<View>(room.shown(key, now).view.unwrap()).unwrap();
        let (mut now, mut turns) = (0, 0);
        while !room.over() {
            let v = see(&room, "a", now);
            let (drawer, other) = if v.drawer == 0 { ("a", "b") } else { ("b", "a") };
            assert_eq!(v.phase, Phase::Pick);
            let choices = see(&room, drawer, now).choices;
            assert_eq!((choices.len(), see(&room, other, now).choices.len()), (3, 0));
            let send = |room: &mut Room, key, m: Move, now| room.play(key, &serde_json::to_value(m).unwrap(), now, &mut |_| 0);
            let turn = v.turn;
            assert!(send(&mut room, drawer, Move::Pick { turn, choice: 1 }, now));
            // A turn has no limit of the room's: nobody is moved for.
            assert_eq!(room.shown(other, now).left_ms, None);
            assert!(send(&mut room, drawer, Move::Ink { turn, lines: vec![line(0, 3)] }, now + 1000));
            let word = see(&room, drawer, now).word;
            assert_eq!((&word, see(&room, other, now).word.as_str()), (&choices[1], ""));
            assert!(send(&mut room, other, guess_in(turn, &format!("a {word}")), now + 2000));
            assert!(see(&room, other, now).feed.last().unwrap().hush, "a guess holding the word");
            assert!(send(&mut room, other, guess_in(turn, &word), now + 3000));
            let end = see(&room, other, now);
            assert_eq!((end.phase, &end.word), (Phase::Show, &word));
            assert_eq!(end.got.iter().filter(|g| **g).count(), 1);
            turns += 1;
            now = room.next_due().unwrap();
            assert!(room.tick(now, &mut |_| 0));
        }
        assert_eq!(turns, 6, "three rounds, each drawing once");
        assert_eq!(room.shown("b", now).winners.len(), 2, "even scores share the place");
        assert_eq!((room.won("a"), room.take_finished()), (None, None), "two play for fun");
        assert_eq!(see(&room, "a", now).phase, Phase::Done);
    }
}

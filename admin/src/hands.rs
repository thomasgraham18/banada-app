//! The site's book of Igloo 21's hands of the day
//! (`usage\hands-of-the-day.json`, never served): the shoes, who played what,
//! and the crown. Only the site server writes it, under the lineup's lock
//! (`buddies::Lineup`), which also decides who is a friend.
//!
//! A run is kept as its moves alone and played again from the day's shoes
//! whenever it is looked at (`replay`), so there is one truth, and every move
//! went through the rules (`banada_core::blackjack`). Only today, the day
//! before and the crown are kept.
//!
//! Days are this PC's local days and never go backwards. A run begun before
//! midnight may be finished for an hour after it; the day closes then, or as
//! soon as nobody is in the middle of it.

use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
};

use banada_core::{
    blackjack::{self as rules, Stake, Table},
    hands::{allowed, Answer, Ask, Move, Play, Played, Row, Seat, HANDS, MIN_BET, START_CHIPS},
};
use serde::{Deserialize, Serialize};

/// How long after midnight a run may still be finished.
pub const GRACE_SECS: u64 = 60 * 60;
/// How long a crown lasts when no later day hands one out.
pub const CROWN_DAYS: u32 = 7;
/// Runs kept for one day. (Also keeps the answer, with two boards, bounded.)
pub const PLAYERS_A_DAY: usize = 64;
const DAY_SECS: u64 = 86_400;

/// `now` (seconds since 1970, UTC) as this PC's clock shows it, counted the
/// same way. UTC where Windows can't say.
pub fn local_secs(now: u64) -> u64 {
    let utc_day = now / DAY_SECS;
    let (y, m, d, hour, minute) = mccp_core::time::local(now);
    // A time zone is less than a day away.
    let day = match (y, m, d).cmp(&mccp_core::time::civil(utc_day)) {
        std::cmp::Ordering::Less => utc_day.saturating_sub(1),
        std::cmp::Ordering::Equal => utc_day,
        std::cmp::Ordering::Greater => utc_day + 1,
    };
    day * DAY_SECS + hour * 3600 + minute * 60 + now % 60
}

/// One friend's day, by their key on this site.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
struct Run {
    /// The plays of each hand begun, the deal (and its bet) first.
    hands: Vec<Vec<Play>>,
    /// Their app has the shells for finishing.
    got: bool,
}

impl Run {
    fn step(&self) -> u32 {
        self.hands.iter().map(Vec::len).sum::<usize>() as u32
    }
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
struct Shoes {
    player: u64,
    walrus: u64,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
struct Day {
    /// Days since 1970, local.
    number: u32,
    /// Nothing more is played, and the crown has been decided.
    closed: bool,
    /// One pair for each hand.
    shoes: Vec<Shoes>,
    runs: BTreeMap<String, Run>,
}

/// A run as it stands.
struct Sat {
    seat: Seat,
    past: Vec<Played>,
    finished: bool,
}

/// Make one play, if the rules let it. `Some(None)`: the deal.
fn apply(seat: &mut Seat, play: Play) -> Option<Option<Move>> {
    if !allowed(seat, play) {
        return None;
    }
    if let Play::Deal(bet) = play {
        // The shoes are shuffled already, so no seed is asked for.
        rules::deal(seat, Stake::Shells(bet), || 1).ok()?;
        return Some(None);
    }
    let hand = seat.table.round.as_ref()?.active().unwrap_or(0);
    let had = seat.table.round.as_ref()?.hands.get(hand)?.cards.len();
    match play {
        Play::Deal(_) => {}
        Play::Hit => rules::hit(seat),
        Play::Stand => rules::stand(seat),
        Play::Double => rules::double(seat),
        Play::Split => rules::split(seat),
        Play::Insure => rules::insure(seat),
        Play::Decline => rules::decline(seat),
        Play::EvenMoney => rules::even_money(seat),
        Play::Surrender => rules::surrender(seat),
    }
    let hands = &seat.table.round.as_ref()?.hands;
    let cards = match play {
        Play::Split => hands.iter().skip(hand).take(2).filter_map(|h| h.cards.get(1).copied()).collect(),
        _ => hands.get(hand)?.cards.get(had..).unwrap_or_default().to_vec(),
    };
    Some(Some(Move { play, hand, cards, total: hands.get(hand)?.total() }))
}

impl Day {
    fn new(number: u32, dice: fn() -> u64) -> Day {
        let shoes = (0..HANDS).map(|_| Shoes { player: dice(), walrus: dice() }).collect();
        Day { number, closed: false, shoes, runs: BTreeMap::new() }
    }

    fn replay(&self, run: &Run) -> Sat {
        let mut seat = Seat { chips: START_CHIPS, ..Seat::default() };
        let mut past = Vec::new();
        for (plays, shoes) in run.hands.iter().zip(&self.shoes) {
            (seat.table, seat.walrus) = (Table::shuffled(shoes.player), Table::shuffled(shoes.walrus));
            let moves: Vec<Move> = plays.iter().map_while(|play| apply(&mut seat, *play)).flatten().collect();
            if let Some(round) = seat.table.round.clone().filter(|r| r.over()) {
                let gain = round.gain().shells;
                past.push(Played { round, moves, gain });
            }
        }
        let finished = !seat.table.playing() && !run.hands.is_empty() && (past.len() >= HANDS || seat.chips < MIN_BET);
        Sat { seat, past, finished }
    }

    /// The finished runs of those who are friends, best first.
    fn board(&self, friends: &BTreeMap<String, String>) -> Vec<Row> {
        let mut rows: Vec<Row> = self
            .runs
            .iter()
            .filter_map(|(key, run)| {
                let key = friends.get(key)?.clone();
                let sat = self.replay(run);
                sat.finished.then_some(Row { key, chips: sat.seat.chips, hands: sat.past })
            })
            .collect();
        rows.sort_by(|a, b| b.chips.cmp(&a.chips).then_with(|| a.key.cmp(&b.key)));
        rows
    }
}

/// Who wears the crown (by their key on this site), and for which day.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
struct Crown {
    day: u32,
    keys: Vec<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Book {
    /// The present day.
    day: u32,
    today: Option<Day>,
    /// The last day before it that there was.
    before: Option<Day>,
    crown: Option<Crown>,
}

fn file(dir: &Path) -> PathBuf {
    dir.join("hands-of-the-day.json")
}

impl Book {
    /// What was kept. A damaged file is set aside: the day starts over.
    pub fn open(dir: &Path) -> Book {
        let Ok(bytes) = fs::read(file(dir)) else { return Book::default() };
        serde_json::from_slice(&bytes).unwrap_or_else(|_| {
            drop(fs::rename(file(dir), dir.join("hands-of-the-day.damaged.json")));
            Book::default()
        })
    }

    pub fn save(&self, dir: &Path) -> std::io::Result<()> {
        fs::create_dir_all(dir)?;
        let tmp = file(dir).with_extension("tmp");
        fs::write(&tmp, serde_json::to_vec_pretty(self).map_err(std::io::Error::other)?)?;
        fs::rename(&tmp, file(dir))
    }

    /// Move on to the local time `local` (`local_secs`): start the new day,
    /// close the old one and hand out its crown. `dice` shuffles.
    pub fn tidy(&mut self, local: u64, is_friend: impl Fn(&str) -> bool, dice: fn() -> u64) {
        let now = (local / DAY_SECS) as u32;
        if now > self.day {
            self.day = now;
            if let Some(last) = self.today.take() {
                // Should the one before it still be open, it closes first.
                self.close(&is_friend);
                self.before = Some(last);
            }
        }
        let midnight = u64::from(self.day) * DAY_SECS;
        let due = self.before.as_ref().is_some_and(|d| {
            d.number + 1 < self.day
                || local >= midnight + GRACE_SECS
                || !d.runs.iter().any(|(key, run)| is_friend(key) && !d.replay(run).finished)
        });
        if due {
            self.close(&is_friend);
        }
        if self.today.is_none() {
            self.today = Some(Day::new(self.day, dice));
        }
        if self.crown.as_ref().is_some_and(|c| self.day.saturating_sub(c.day) > CROWN_DAYS) {
            self.crown = None;
        }
    }

    /// Close the day before, once.
    fn close(&mut self, is_friend: &impl Fn(&str) -> bool) {
        let Some(day) = self.before.as_mut().filter(|d| !d.closed) else { return };
        day.closed = true;
        let scores: Vec<(&String, u32)> = day
            .runs
            .iter()
            .filter(|(key, _)| is_friend(key))
            .filter_map(|(key, run)| {
                let sat = day.replay(run);
                sat.finished.then_some((key, sat.seat.chips))
            })
            .collect();
        // One alone has nobody to beat: the crown stays where it is.
        if scores.len() < 2 {
            return;
        }
        let best = scores.iter().map(|(_, chips)| *chips).max().unwrap_or(0);
        let keys = scores.iter().filter(|(_, chips)| *chips == best).map(|(key, _)| (*key).clone()).collect();
        self.crown = Some(Crown { day: day.number, keys });
    }

    /// The day `key`'s app is at: today, unless their run of the day before
    /// still goes on, or they finished it, ask about it and are owed shells.
    fn day_of(&self, key: &str, asked: u32) -> Option<&Day> {
        let unfinished_business = |d: &&Day| {
            d.runs.get(key).is_some_and(|run| {
                let finished = d.replay(run).finished;
                !finished && !d.closed || finished && !run.got && asked == d.number
            })
        };
        self.before.as_ref().filter(unfinished_business).or(self.today.as_ref())
    }

    fn day_mut(&mut self, number: u32) -> Option<&mut Day> {
        [&mut self.today, &mut self.before].into_iter().flatten().find(|d| d.number == number)
    }

    /// What `key`'s app asks: perhaps one play, perhaps "I have the shells".
    /// Returns the day the answer is about. (After `tidy`.)
    pub fn ask(&mut self, key: &str, ask: &Ask) -> u32 {
        let number = self.day_of(key, ask.day).map_or(self.day, |d| d.number);
        if let Some(play) = ask.play.filter(|_| ask.day == number) {
            self.play(key, number, ask.step, play);
        }
        if ask.got {
            if let Some(day) = self.day_mut(ask.day) {
                if day.runs.get(key).is_some_and(|run| day.replay(run).finished) {
                    if let Some(run) = day.runs.get_mut(key) {
                        run.got = true;
                    }
                }
            }
        }
        number
    }

    /// Nothing happens unless `step` is where the run is and the rules let it.
    fn play(&mut self, key: &str, number: u32, step: u32, play: Play) {
        let Some(day) = self.day_mut(number).filter(|d| !d.closed) else { return };
        if !day.runs.contains_key(key) && day.runs.len() >= PLAYERS_A_DAY {
            return;
        }
        let mut run = day.runs.get(key).cloned().unwrap_or_default();
        let mut sat = day.replay(&run);
        if run.step() != step || sat.finished {
            return;
        }
        match play {
            Play::Deal(_) => {
                let Some(shoes) = day.shoes.get(run.hands.len()) else { return };
                if sat.seat.table.playing() {
                    return;
                }
                (sat.seat.table, sat.seat.walrus) = (Table::shuffled(shoes.player), Table::shuffled(shoes.walrus));
                run.hands.push(Vec::new());
            }
            _ if !sat.seat.table.playing() => return,
            _ => {}
        }
        if apply(&mut sat.seat, play).is_none() {
            return;
        }
        if let Some(plays) = run.hands.last_mut() {
            plays.push(play);
            day.runs.insert(key.to_owned(), run);
        }
    }

    /// How things stand for `key` on the day `number`. `friends`: everyone
    /// who may be named, from their key on this site to the one apps know.
    pub fn answer(&self, key: &str, number: u32, local: u64, friends: &BTreeMap<String, String>) -> Answer {
        let midnight = (u64::from(self.day) + 1) * DAY_SECS;
        let mut answer = Answer {
            day: number,
            left: midnight.saturating_sub(local).min(DAY_SECS) as u32,
            chips: START_CHIPS,
            crowned: self.crowned().iter().filter_map(|k| friends.get(k).cloned()).collect(),
            ..Answer::default()
        };
        let days = [&self.today, &self.before];
        let Some(day) = days.into_iter().flatten().find(|d| d.number == number) else { return answer };
        let run = day.runs.get(key).cloned().unwrap_or_default();
        let Sat { seat, past, finished } = day.replay(&run);
        answer.step = run.step();
        answer.chips = seat.chips;
        answer.hand = run.hands.len() as u32;
        answer.round = seat.table.round.map(|mut round| {
            // The hidden card stays here until the round is over.
            if !round.over() {
                round.dealer.truncate(1);
            }
            round
        });
        answer.past = past;
        answer.finished = finished;
        answer.reward = finished && !run.got;
        answer.played = day.runs.iter().filter(|(_, r)| day.replay(r).finished).filter_map(|(k, _)| friends.get(k).cloned()).collect();
        answer.played.sort();
        if finished {
            answer.board = day.board(friends);
        }
        if let Some(last) = days.into_iter().flatten().find(|d| d.number + 1 == number) {
            if last.closed || last.runs.get(key).is_some_and(|r| last.replay(r).finished) {
                answer.yesterday = last.board(friends);
            }
        }
        answer
    }

    /// Who wears the crown, by their keys on this site. (After `tidy`.)
    pub fn crowned(&self) -> &[String] {
        self.crown.as_ref().map_or(&[], |c| c.keys.as_slice())
    }

    /// A PC's buddy moved into an account (`Lineup::move_in`): its runs and
    /// crown go along, unless the account has a run of its own that day.
    pub fn rename(&mut self, old: &str, new: &str) -> bool {
        let mut changed = false;
        for day in [&mut self.today, &mut self.before].into_iter().flatten() {
            if let Some(run) = day.runs.remove(old) {
                day.runs.entry(new.to_owned()).or_insert(run);
                changed = true;
            }
        }
        if let Some(crown) = &mut self.crown {
            if let Some(at) = crown.keys.iter().position(|k| k == old) {
                if crown.keys.iter().any(|k| k == new) {
                    crown.keys.remove(at);
                } else {
                    new.clone_into(&mut crown.keys[at]);
                }
                changed = true;
            }
        }
        changed
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Local midnight of some day.
    const MIDNIGHT: u64 = 20_000 * DAY_SECS;
    const NOON: u64 = MIDNIGHT + 12 * 3600;
    const DAY: u32 = 20_000;

    fn dice() -> u64 {
        static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
        NEXT.fetch_add(0x9e37_79b9, std::sync::atomic::Ordering::Relaxed)
    }

    fn all(_: &str) -> bool {
        true
    }

    fn friends() -> BTreeMap<String, String> {
        ["a", "b", "c"].map(|k| (k.to_owned(), format!("key-{k}"))).into()
    }

    fn book(local: u64) -> Book {
        let mut book = Book::default();
        book.tidy(local, all, dice);
        book
    }

    /// `key`'s app asks at `local`, having heard the newest answer.
    fn ask(book: &mut Book, key: &str, local: u64, play: Option<Play>, got: bool) -> Answer {
        book.tidy(local, all, dice);
        let number = book.ask(key, &Ask::default());
        let heard = book.answer(key, number, local, &friends());
        let number = book.ask(key, &Ask { day: heard.day, step: heard.step, play, got });
        book.tidy(local, all, dice);
        book.answer(key, number, local, &friends())
    }

    fn look(book: &mut Book, key: &str, local: u64) -> Answer {
        ask(book, key, local, None, false)
    }

    /// One play on, the simplest there is.
    fn step(book: &mut Book, key: &str, local: u64, bet: u32) -> Answer {
        let now = look(book, key, local);
        let bet = bet.min(now.chips / 10 * 10);
        let play = [Play::Decline, Play::Stand, Play::Deal(bet)].into_iter().find(|p| now.can(*p)).unwrap();
        ask(book, key, local, Some(play), false)
    }

    fn finish(book: &mut Book, key: &str, local: u64, bet: u32) -> Answer {
        loop {
            let answer = step(book, key, local, bet);
            if answer.finished {
                return answer;
            }
        }
    }

    /// Put `key`'s day down as finished with these many chips' worth of luck:
    /// ten hands of `bet`, stood on. Returns the score.
    fn play_out(book: &mut Book, key: &str, bet: u32) -> u32 {
        finish(book, key, NOON, bet).chips
    }

    #[test]
    fn a_whole_run_and_its_shells() {
        let mut book = book(NOON);
        let start = look(&mut book, "a", NOON);
        assert_eq!((start.day, start.step, start.chips, start.hand, start.left), (DAY, 0, START_CHIPS, 0, 12 * 3600));
        assert!(start.round.is_none() && start.can(Play::Deal(10)) && !start.can(Play::Deal(505)));
        loop {
            let answer = step(&mut book, "a", NOON, 10);
            let round = answer.round.as_ref().unwrap();
            assert_eq!(round.dealer.len() == 1, !round.over(), "the hidden card");
            assert_eq!(answer.past.len(), answer.hand as usize - usize::from(!round.over()));
            if answer.finished {
                assert_eq!((answer.hand, answer.past.len(), answer.reward), (10, 10, true));
                assert_eq!(i64::from(answer.chips) - 1000, answer.past.iter().map(|p| p.gain).sum::<i64>());
                assert_eq!(answer.board, [Row { key: "key-a".into(), chips: answer.chips, hands: answer.past.clone() }]);
                assert_eq!(answer.played, ["key-a"]);
                break;
            }
            assert!(answer.board.is_empty() && answer.played.is_empty() && !answer.reward);
        }
        // No more hands, and the shells once.
        let done = look(&mut book, "a", NOON);
        assert!(!done.can(Play::Deal(10)));
        let after = ask(&mut book, "a", NOON, Some(Play::Deal(10)), false);
        assert_eq!((after.step, after.hand), (done.step, 10));
        assert!(!ask(&mut book, "a", NOON, None, true).reward);
        assert!(!look(&mut book, "a", NOON).reward);
    }

    #[test]
    fn a_play_needs_the_right_day_and_step_and_a_bet_that_fits() {
        let mut book = book(NOON);
        let deal = |day, step, bet| Ask { day, step, play: Some(Play::Deal(bet)), got: false };
        for bad in [deal(DAY - 1, 0, 10), deal(DAY, 1, 10), deal(DAY, 0, 0), deal(DAY, 0, 9), deal(DAY, 0, 15), deal(DAY, 0, 510), deal(DAY, 0, 1010)] {
            assert_eq!(book.ask("a", &bad), DAY);
            assert_eq!(book.answer("a", DAY, NOON, &friends()).step, 0, "{bad:?}");
        }
        // Moves with nothing on the table.
        for play in [Play::Hit, Play::Stand, Play::Double, Play::Split, Play::Insure, Play::Decline, Play::EvenMoney, Play::Surrender] {
            book.ask("a", &Ask { day: DAY, step: 0, play: Some(play), got: false });
        }
        assert!(book.today.as_ref().unwrap().runs.is_empty(), "nothing of it is kept");
        book.ask("a", &deal(DAY, 0, 500));
        let dealt = book.answer("a", DAY, NOON, &friends());
        assert_eq!((dealt.step, dealt.hand), (1, 1));
        // Asked again (a lost answer): nothing happens twice.
        book.ask("a", &deal(DAY, 0, 500));
        assert_eq!(book.answer("a", DAY, NOON, &friends()), dealt);
    }

    #[test]
    fn everyone_gets_the_same_cards_however_they_play() {
        let mut book = book(NOON);
        let a = finish(&mut book, "a", NOON, 10);
        // `b` hits to 17 where `a` stood, and bets differently.
        let b = loop {
            let now = look(&mut book, "b", NOON);
            let low = now.round.as_ref().and_then(|r| r.active().map(|i| r.hands[i].total() < 17));
            let play = [Play::Decline, if low == Some(true) { Play::Hit } else { Play::Stand }, Play::Deal(50)].into_iter().find(|p| now.can(*p)).unwrap();
            let answer = ask(&mut book, "b", NOON, Some(play), false);
            if answer.finished {
                break answer;
            }
        };
        assert!(b.past.iter().any(|p| p.moves.iter().any(|m| m.play == Play::Hit && m.cards.len() == 1 && m.total > 0)));
        for (one, two) in a.past.iter().zip(&b.past) {
            let (one, two) = (&one.round, &two.round);
            assert_eq!(one.hands[0].cards[..2], two.hands[0].cards[..2]);
            let shared = one.dealer.len().min(two.dealer.len());
            assert_eq!(one.dealer[..shared], two.dealer[..shared]);
        }
        // Every card drawn is the shoe's next, whoever draws it.
        let shoes = book.today.as_ref().unwrap().shoes.clone();
        for (played, shoes) in b.past.iter().zip(&shoes) {
            let mut shoe = Table::shuffled(shoes.player);
            let drawn = &played.round.hands[0].cards;
            assert!(drawn.iter().all(|c| *c == shoe.draw()));
        }
        assert_eq!(b.board.len(), 2);
        assert_eq!(b.played, ["key-a", "key-b"]);
    }

    #[test]
    fn out_of_chips_ends_the_run() {
        let mut book = book(NOON);
        // Shoes that beat a stand, over and over.
        let lost = |player: u64| {
            let mut seat = Seat { chips: 500, table: Table::shuffled(player), walrus: Table::shuffled(player + 1) };
            apply(&mut seat, Play::Deal(500)).unwrap();
            apply(&mut seat, Play::Stand);
            !seat.table.playing() && seat.chips == 0
        };
        let player = (1..).find(|s| lost(*s)).unwrap();
        book.today.as_mut().unwrap().shoes = vec![Shoes { player, walrus: player + 1 }; HANDS];
        let answer = finish(&mut book, "a", NOON, 500);
        assert_eq!((answer.chips, answer.hand, answer.finished, answer.reward), (0, 2, true, true));
        assert_eq!(answer.board[0].hands.len(), 2);
        assert!(!answer.can(Play::Deal(10)));
    }

    #[test]
    fn the_hour_after_midnight_and_a_clock_set_back() {
        let tomorrow = MIDNIGHT + DAY_SECS;
        let mut book = book(NOON);
        finish(&mut book, "a", NOON, 10);
        step(&mut book, "b", tomorrow - 1, 10);
        // `b` is in the middle of it: the day stays open for them.
        let b = look(&mut book, "b", tomorrow + 10);
        assert_eq!((b.day, b.hand, b.left), (DAY, 1, DAY_SECS as u32 - 10));
        let a = look(&mut book, "a", tomorrow + 10);
        assert_eq!((a.day, a.hand, a.step), (DAY + 1, 0, 0));
        assert_eq!(a.yesterday.len(), 1, "they finished it, so they may look");
        let c = look(&mut book, "c", tomorrow + 10);
        assert!(c.day == DAY + 1 && c.yesterday.is_empty(), "not closed, and never played");
        assert!(book.crowned().is_empty());
        step(&mut book, "b", tomorrow + 30 * 60, 10);
        assert_eq!(look(&mut book, "b", tomorrow + GRACE_SECS - 1).day, DAY);
        // Too late now.
        let b = look(&mut book, "b", tomorrow + GRACE_SECS);
        assert_eq!((b.day, b.hand), (DAY + 1, 0));
        assert_eq!(b.yesterday.len(), 1, "only the finished are on the board");
        assert!(book.before.as_ref().unwrap().closed);
        // The clock goes back a day: it is still the new one.
        step(&mut book, "c", tomorrow + 2 * 3600, 10);
        let back = look(&mut book, "c", NOON);
        assert_eq!((back.day, back.hand, back.left), (DAY + 1, 1, DAY_SECS as u32));
        assert!(look(&mut book, "b", NOON).hand == 0);
    }

    #[test]
    fn a_run_finished_after_midnight_closes_the_day() {
        let tomorrow = MIDNIGHT + DAY_SECS;
        let mut book = book(NOON);
        let a = play_out(&mut book, "a", 10);
        step(&mut book, "b", NOON, 500);
        let b = finish(&mut book, "b", tomorrow + 60, 500);
        assert_eq!((b.day, b.reward), (DAY, true));
        assert_eq!(b.board.len(), 2);
        assert!(book.before.as_ref().unwrap().closed);
        let best = if a > b.chips { "key-a" } else if a < b.chips { "key-b" } else { "both" };
        assert!(best == "both" || b.crowned == [best]);
        // Asked about that day, they can still fetch its shells; then it's today.
        let number = book.ask("b", &Ask { day: DAY, step: b.step, play: None, got: false });
        assert!(number == DAY && book.answer("b", number, tomorrow + 120, &friends()).reward);
        let number = book.ask("b", &Ask { day: DAY, step: b.step, play: None, got: true });
        assert!(number == DAY && !book.answer("b", number, tomorrow + 120, &friends()).reward);
        assert_eq!(book.ask("b", &Ask { day: DAY, step: b.step, play: None, got: false }), DAY + 1);
    }

    /// A finished day with these players and bets; then the next day.
    fn day_of(book: &mut Book, day: u64, players: &[&str], scores: &[u32]) {
        let noon = NOON + day * DAY_SECS;
        book.tidy(noon, all, dice);
        // Scores without luck: surrender every hand of a shoe that allows it,
        // so the first bet sets the score.
        let player = (1..)
            .find(|s| {
                let mut seat = Seat { chips: 1000, table: Table::shuffled(*s), walrus: Table::shuffled(*s + 1) };
                apply(&mut seat, Play::Deal(10)).unwrap();
                apply(&mut seat, Play::Surrender).is_some()
            })
            .unwrap();
        let today = book.today.as_mut().unwrap();
        today.shoes = vec![Shoes { player, walrus: player + 1 }; HANDS];
        for (key, score) in players.iter().zip(scores) {
            let hands = (0..HANDS).map(|i| vec![Play::Deal(if i == 0 { *score } else { 10 }), Play::Surrender]).collect();
            today.runs.insert((*key).to_owned(), Run { hands, got: false });
        }
    }

    #[test]
    fn the_crown() {
        let morning = |day: u64| MIDNIGHT + day * DAY_SECS + 2 * 3600;
        let mut book = Book::default();
        // The smaller bet loses less.
        day_of(&mut book, 0, &["a", "b"], &[20, 10]);
        book.tidy(morning(1), all, dice);
        assert_eq!(book.crowned(), ["b"]);
        // One alone: it stays where it is.
        day_of(&mut book, 1, &["a"], &[10]);
        book.tidy(morning(2), all, dice);
        assert_eq!(book.crowned(), ["b"]);
        // Two equal best.
        day_of(&mut book, 2, &["a", "b", "c"], &[10, 20, 10]);
        book.tidy(morning(3), all, dice);
        assert_eq!(book.crowned(), ["a", "c"]);
        // For a week at most, with nobody playing.
        book.tidy(morning(2 + u64::from(CROWN_DAYS)), all, dice);
        assert_eq!(book.crowned(), ["a", "c"]);
        book.tidy(morning(3 + u64::from(CROWN_DAYS)), all, dice);
        assert!(book.crowned().is_empty());
        // Someone who is no longer a friend counts for nothing.
        day_of(&mut book, 20, &["a", "b"], &[10, 20]);
        book.tidy(morning(21), |k| k != "a", dice);
        assert!(book.crowned().is_empty(), "one friend alone");
    }

    #[test]
    fn it_survives_a_restart_a_damaged_file_and_a_move() {
        let dir = std::env::temp_dir().join(format!("banada-hands-book-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let mut book = book(NOON);
        step(&mut book, "pc", NOON, 10);
        let before = book.answer("pc", DAY, NOON, &friends());
        book.save(&dir).unwrap();
        let mut book = Book::open(&dir);
        assert_eq!(book.answer("pc", DAY, NOON, &friends()), before);
        assert!(book.rename("pc", "account") && !book.rename("pc", "account"));
        assert_eq!(book.answer("account", DAY, NOON, &friends()).step, before.step);
        // The account's own run wins.
        step(&mut book, "other", NOON, 500);
        assert!(book.rename("other", "account"));
        assert_eq!(book.answer("account", DAY, NOON, &friends()).round, before.round);
        book.crown = Some(Crown { day: DAY, keys: vec!["pc".into(), "account".into()] });
        assert!(book.rename("pc", "account"));
        assert_eq!(book.crowned(), ["account"]);
        fs::write(file(&dir), b"{nonsense").unwrap();
        assert_eq!(Book::open(&dir), Book::default());
        assert!(dir.join("hands-of-the-day.damaged.json").exists());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_local_clock_is_within_a_day_of_utc() {
        let now = 1_800_000_123;
        let local = local_secs(now);
        assert!(local.abs_diff(now) < DAY_SECS && local % 60 == now % 60);
        #[cfg(not(windows))]
        assert_eq!(local, now);
    }
}

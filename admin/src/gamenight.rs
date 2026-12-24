//! Game Night and the prizes of the shared table: the one book of finished
//! games. It has no clock and no randomness of its own, is kept inside
//! `rooms`, and is written to `usage\gamenight.json` with it.
//! Everyone in here is by the site's own keys.

use std::collections::{BTreeMap, BTreeSet};

use banada_core::{
    gamenight::*,
    gamenight_result::{Finished, NightGame},
};
use serde::{Deserialize, Serialize};

use crate::talk::{Snapshot, Talk};

/// Dues not collected by then are dropped.
const DUE_DAYS: u64 = 60;
const DAY: u64 = 24 * 3600;
const POTS_KEPT: usize = 500;

/// Who may sit at each game.
pub type Fits = fn(NightGame) -> Option<(usize, usize)>;

#[derive(Serialize, Deserialize)]
struct Night {
    at: u64,
    caller: String,
    guests: Vec<Guest>,
    game: Option<NightGame>,
    /// When the vote closed.
    locked: u64,
    /// The bot's post that announced it.
    #[serde(default)]
    message: Option<String>,
    /// Igloo 21's rounds counted.
    #[serde(default)]
    rounds: Vec<u64>,
}

impl Night {
    fn guest(&mut self, key: &str) -> &mut Guest {
        let at = self.guests.iter().position(|g| g.key == key).unwrap_or_else(|| {
            self.guests.push(Guest { key: key.to_owned(), ..Guest::default() });
            self.guests.len() - 1
        });
        &mut self.guests[at]
    }

    fn seated(&self) -> impl Iterator<Item = &Guest> {
        self.guests.iter().filter(|g| g.seated)
    }
}

#[derive(Serialize, Deserialize)]
struct Owed {
    key: String,
    due: Due,
    /// The PC it was first shown to: only that one is shown it again.
    pc: Option<String>,
    at: u64,
}

/// What to say in Discord.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Post {
    Called { at: u64, caller: String },
    /// The announcement changes: a new hour, or `None` for called off.
    Changed { at: Option<u64>, was: u64, caller: String, message: Option<String> },
    Won { game: NightGame, winners: Vec<String>, table: Vec<String> },
}

#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Book {
    night: Option<Night>,
    crown: Vec<String>,
    won: BTreeMap<String, u32>,
    /// Games won by friend, for all time: what trophies and boards count from.
    wins: BTreeMap<String, BTreeMap<NightGame, u32>>,
    owed: Vec<Owed>,
    next: u64,
    /// Paid games by friend: the site's day and how many.
    paid: BTreeMap<String, (u64, u8)>,
    /// The site's day a night was last held on.
    held: Option<u64>,
    /// Trophies, table talk and away news.
    talk: Talk,
    /// The latest pot rooms whose result is counted, so none counts twice.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pots: Vec<u64>,
    /// Nights called or moved by friend: the site's day and how many. Each
    /// one is a post in Discord.
    called: BTreeMap<String, (u64, u8)>,
    #[serde(skip)]
    posts: Vec<Post>,
}

impl Book {
    fn due(&mut self, key: &str, night: bool, won: bool, pay: u32, now: u64) {
        // Apps remember the ids they were paid. Counting on from the clock
        // (`now` in seconds, so ids are milliseconds) keeps a book that was
        // started again above every id already handed out.
        self.next = self.next.max(now.saturating_mul(1000)) + 1;
        self.owed.push(Owed { key: key.to_owned(), due: Due { id: self.next, night, won, pay }, pc: None, at: now });
    }

    /// May `key` call or move a night again today? Counts it if so.
    fn may_call(&mut self, key: &str, today: u64) -> bool {
        let count = self.called.entry(key.to_owned()).or_default();
        if count.0 != today {
            *count = (today, 0);
        }
        count.1 = count.1.saturating_add(1);
        count.1 <= CALLS_A_DAY
    }

    /// `key` asks. `day`: the site's day of an hour. `false`: nothing changed.
    pub fn ask(&mut self, key: &str, ask: NightAsk, now: u64, day: fn(u64) -> u64) -> bool {
        let fine = |at: u64| at >= now + NOTICE_SECS && at <= now + AHEAD_DAYS * DAY;
        if let NightAsk::Got { dues } = &ask {
            let before = self.owed.len();
            self.owed.retain(|o| o.key != key || !dues.contains(&o.due.id));
            return before != self.owed.len();
        }
        if let NightAsk::Call { at } = ask {
            if self.night.is_some() || !fine(at) || self.held == Some(day(at)) || !self.may_call(key, day(now)) {
                return false;
            }
            let mut night = Night { at, caller: key.to_owned(), guests: Vec::new(), game: None, locked: 0, message: None, rounds: Vec::new() };
            night.guest(key).rsvp = Some(Rsvp::In);
            self.night = Some(night);
            self.posts.push(Post::Called { at, caller: key.to_owned() });
            return true;
        }
        // A move is a second call: neither onto a day already played.
        if let NightAsk::Move { at } = ask {
            let allowed = self.night.as_ref().is_some_and(|n| now < n.at && n.caller == key && at != n.at);
            if !allowed || !fine(at) || self.held == Some(day(at)) || !self.may_call(key, day(now)) {
                return false;
            }
        }
        let Some(night) = &mut self.night else { return false };
        let early = now < night.at;
        match ask {
            NightAsk::Move { at } => {
                let was = std::mem::replace(&mut night.at, at);
                self.posts.push(Post::Changed { at: Some(at), was, caller: key.to_owned(), message: night.message.clone() });
            }
            NightAsk::CallOff if early && night.caller == key => {
                self.posts.push(Post::Changed { at: None, was: night.at, caller: key.to_owned(), message: night.message.clone() });
                self.night = None;
            }
            NightAsk::Rsvp { answer } if early => night.guest(key).rsvp = Some(answer),
            NightAsk::Vote { mut games } if night.game.is_none() => {
                // One tick a game, however often it was sent.
                games.sort();
                games.dedup();
                night.guest(key).votes = games;
            }
            NightAsk::Seat if !early => night.guest(key).seated = true,
            _ => return false,
        }
        true
    }

    /// Close the vote: the most ticked game that fits those seated; a tie goes
    /// to the caller's tick, else to `dice`.
    fn choose(night: &Night, fits: Fits, dice: &mut dyn FnMut(u32) -> u32) -> NightGame {
        let seated = night.seated().count();
        let fit = |g: NightGame| fits(g).is_some_and(|(min, max)| (min..=max).contains(&seated));
        let mut votes: BTreeMap<u8, (NightGame, u32)> = BTreeMap::new();
        for game in night.seated().flat_map(|g| g.votes.iter().copied()).filter(|&g| fit(g)) {
            votes.entry(game as u8).or_insert((game, 0)).1 += 1;
        }
        let most = votes.values().map(|v| v.1).max();
        let best: Vec<NightGame> = votes.values().filter(|v| Some(v.1) == most).map(|v| v.0).collect();
        let callers = night.guests.iter().find(|g| g.key == night.caller);
        best.iter()
            .copied()
            .find(|g| callers.is_some_and(|c| c.votes.contains(g)))
            .or_else(|| best.get(dice(best.len().max(1) as u32) as usize).copied())
            // Nobody voted: poker seats two to six, Igloo 21 five.
            .unwrap_or(NightGame::Holdem)
    }

    /// What is due by `now`. `true` if something changed.
    pub fn tick(&mut self, now: u64, fits: Fits, day: fn(u64) -> u64, dice: &mut dyn FnMut(u32) -> u32) -> bool {
        let before = self.owed.len();
        self.owed.retain(|o| now < o.at + DUE_DAYS * DAY);
        let changed = before != self.owed.len();
        let Some(night) = &mut self.night else { return changed };
        if now < night.at {
            return changed;
        }
        let seated = night.seated().count();
        if night.game.is_none() {
            let invited = night.guests.iter().filter(|g| g.rsvp == Some(Rsvp::In));
            let all_in = invited.clone().count() >= 2 && invited.clone().all(|g| g.seated);
            if seated >= 2 && (all_in || now >= night.at + VOTE_SECS) {
                night.game = Some(Self::choose(night, fits, dice));
                night.locked = now;
                self.held = Some(day(night.at));
                return true;
            }
            if now >= night.at + DOORS_SECS && seated < 2 {
                self.night = None;
                return true;
            }
        }
        if now >= night.at + NIGHT_SECS {
            self.night = None;
            return true;
        }
        changed
    }

    /// The night is won (or drawn, with no `winners`): pay and move the crown.
    fn end(&mut self, players: &[String], winners: Vec<String>, now: u64) {
        let Some(night) = self.night.take() else { return };
        let Some(game) = night.game else { return };
        let share = PAY_WON / winners.len().max(1) as u32;
        for key in players {
            let won = winners.contains(key);
            self.due(key, true, won, PAY_CAME + if won { share } else { 0 }, now);
        }
        if winners.is_empty() {
            return;
        }
        for key in &winners {
            *self.won.entry(key.clone()).or_default() += 1;
        }
        self.crown = winners.clone();
        self.posts.push(Post::Won { game, winners, table: players.to_vec() });
    }

    /// Room `id`'s pot game, counted once however often a restart tells it.
    pub fn report_pot(&mut self, id: u64, done: &Finished, now: u64, day: fn(u64) -> u64) {
        if self.pots.contains(&id) {
            return;
        }
        self.pots.push(id);
        self.pots.drain(..self.pots.len().saturating_sub(POTS_KEPT));
        self.report(done, true, now, day);
    }

    /// A finished friends' game. `room`: one of the shared table's, which pays
    /// by itself (Hold'em and Igloo 21 have their own prizes).
    /// A pot game has paid already: no due, and it is no night's game.
    pub fn report(&mut self, done: &Finished, room: bool, now: u64, day: fn(u64) -> u64) {
        self.talk.report(done, &self.wins, now, day);
        for key in &done.winners {
            *self.wins.entry(key.clone()).or_default().entry(done.game).or_default() += 1;
        }
        if done.pot {
            return;
        }
        if room {
            let today = day(now);
            let share = PAY_GAME_WON / done.winners.len().max(1) as u32;
            for key in &done.players {
                let count = self.paid.entry(key.clone()).or_default();
                if count.0 != today {
                    *count = (today, 0);
                }
                if count.1 >= PAID_GAMES {
                    continue;
                }
                count.1 += 1;
                let won = done.winners.contains(key);
                self.due(key, false, won, PAY_PLAYED + if won { share } else { 0 }, now);
            }
        }
        let Some(night) = &self.night else { return };
        // Igloo 21 is scored by its rounds, not by a report.
        if night.game != Some(done.game) || done.game == NightGame::Igloo21 || done.started < night.locked {
            return;
        }
        if done.players.iter().filter(|p| night.seated().any(|g| g.key == **p)).count() < 2 {
            return;
        }
        self.end(&done.players, done.winners.clone(), now);
    }

    /// One friend's Igloo 21 round, in half bets: +2 for a win.
    pub fn round(&mut self, round: u64, key: &str, halves: i32, now: u64) {
        let Some(night) = &mut self.night else { return };
        if night.game != Some(NightGame::Igloo21) || !night.seated().any(|g| g.key == key) {
            return;
        }
        if !night.rounds.contains(&round) {
            // A new round starts: the last one is complete.
            if self.decide_rounds(now) {
                return;
            }
            let Some(night) = &mut self.night else { return };
            night.rounds.push(round);
        }
        let Some(night) = &mut self.night else { return };
        let guest = night.guest(key);
        guest.score = guest.score.saturating_add(halves);
        guest.rounds += 1;
    }

    /// Rounds just dealt, a friend's line each. One counts only if two of
    /// those seated played it: nobody wins a night alone.
    pub fn rounds(&mut self, batch: &[(u64, String, i32)], now: u64) {
        for (round, key, halves) in batch {
            let Some(night) = &self.night else { return };
            let others = batch.iter().any(|(r, k, _)| r == round && k != key && night.seated().any(|g| g.key == *k));
            if others {
                self.round(*round, key, *halves, now);
            }
        }
    }

    /// Settle Igloo 21 once enough rounds are in. Only between rounds: each
    /// round's scores arrive together.
    pub fn decide_rounds(&mut self, now: u64) -> bool {
        let Some(night) = &self.night else { return false };
        let played = night.rounds.len() as u32;
        if night.game != Some(NightGame::Igloo21) || played < ROUNDS {
            return false;
        }
        let may: Vec<&Guest> = night.seated().filter(|g| g.rounds >= ROUNDS_TO_WIN).collect();
        let best = may.iter().map(|g| g.score).max();
        let winners: Vec<String> = may.iter().filter(|g| Some(g.score) == best).map(|g| g.key.clone()).collect();
        if winners.len() != 1 && played < ROUNDS + TIE_ROUNDS {
            return false;
        }
        let players: Vec<String> = night.seated().filter(|g| g.rounds > 0).map(|g| g.key.clone()).collect();
        self.end(&players, winners, now);
        true
    }

    /// `key`'s friends moved to an account: the old PC's key is renamed.
    pub fn rename(&mut self, from: &str, to: &str) {
        let swap = |k: &mut String| {
            if k == from {
                to.clone_into(k);
            }
        };
        self.crown.iter_mut().for_each(swap);
        self.owed.iter_mut().for_each(|o| swap(&mut o.key));
        for (game, n) in self.wins.remove(from).unwrap_or_default() {
            *self.wins.entry(to.to_owned()).or_default().entry(game).or_default() += n;
        }
        if let Some(night) = &mut self.night {
            swap(&mut night.caller);
            // One friend, one chair.
            if night.guests.iter().any(|g| g.key == to) {
                night.guests.retain(|g| g.key != from);
            } else {
                night.guests.iter_mut().for_each(|g| swap(&mut g.key));
            }
        }
        for days in [&mut self.paid, &mut self.called] {
            if let Some(old) = days.remove(from) {
                let new = days.entry(to.to_owned()).or_default();
                *new = (*new).max(old);
            }
        }
        if let Some(n) = self.won.remove(from) {
            *self.won.entry(to.to_owned()).or_default() += n;
        }
        self.talk.rename(from, to);
    }

    pub(crate) fn talk_mut(&mut self) -> &mut Talk {
        &mut self.talk
    }

    /// A copy for the lineup and the board (`sitting` is the rooms' to fill).
    pub(crate) fn talk_view(&self) -> Snapshot {
        Snapshot { talk: self.talk.clone(), wins: self.wins.clone(), nights: self.won.clone(), sitting: BTreeMap::new() }
    }

    /// What `key`, on `pc`, is shown; `public` turns a site key into the one
    /// apps know.
    pub fn state(&mut self, key: &str, pc: &str, now: u64, public: impl Fn(&str) -> String) -> (NightState, bool) {
        let mut stamped = false;
        let dues = self
            .owed
            .iter_mut()
            .filter(|o| o.key == key && o.pc.as_deref().is_none_or(|p| p == pc))
            .map(|o| {
                stamped |= o.pc.is_none();
                o.pc = Some(pc.to_owned());
                o.due.clone()
            })
            .collect();
        let night = self.night.as_ref().map(|n| NightView {
            at: n.at,
            caller: public(&n.caller),
            phase: match () {
                _ if n.game.is_some() => Phase::Playing,
                _ if now >= n.at => Phase::Doors,
                _ => Phase::Planned,
            },
            guests: n.guests.iter().map(|g| Guest { key: public(&g.key), ..g.clone() }).collect(),
            game: n.game.and_then(|g| serde_json::to_value(g).ok()?.as_str().map(str::to_owned)),
            round: n.rounds.len() as u32,
        });
        let state = NightState {
            night,
            crown: self.crown.iter().map(|k| public(k)).collect(),
            won: self.won.get(key).copied().unwrap_or(0),
            dues,
            you: public(key),
            now,
        };
        (state, stamped)
    }

    pub fn take_posts(&mut self) -> Vec<Post> {
        std::mem::take(&mut self.posts)
    }

    /// The bot's id for the announcement.
    pub fn announced(&mut self, at: u64, message: String) {
        if let Some(night) = self.night.as_mut().filter(|n| n.at == at) {
            night.message = Some(message);
        }
    }

    /// Everyone the book holds by name (for the posts).
    pub fn keys(&self) -> BTreeSet<String> {
        self.crown.iter().cloned().collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn day(secs: u64) -> u64 {
        secs / DAY
    }

    fn fits(game: NightGame) -> Option<(usize, usize)> {
        match game {
            NightGame::Holdem => Some((2, 6)),
            NightGame::Igloo21 => Some((2, 5)),
            NightGame::Chess => Some((2, 2)),
            _ => None,
        }
    }

    const AT: u64 = 10 * DAY;

    fn doors(votes: [NightGame; 3]) -> Book {
        let mut book = Book::default();
        assert!(book.ask("a", NightAsk::Call { at: AT }, AT - 3600, day));
        for (key, vote) in ["a", "b", "c"].into_iter().zip(votes) {
            book.ask(key, NightAsk::Rsvp { answer: Rsvp::In }, AT - 100, day);
            book.ask(key, NightAsk::Vote { games: vec![vote] }, AT - 100, day);
            assert!(book.ask(key, NightAsk::Seat, AT, day));
        }
        assert!(book.tick(AT, fits, day, &mut |_| 0));
        book
    }

    fn done(game: NightGame, winners: &[&str]) -> Finished {
        Finished { game, started: AT + 10, ended: AT + 500, players: ["a", "b", "c"].map(String::from).to_vec(), winners: winners.iter().map(|w| (*w).to_owned()).collect(), moment: None, pot: false }
    }

    fn state(book: &mut Book, key: &str) -> NightState {
        book.state(key, "pc", AT + 600, |k| k.to_owned()).0
    }

    #[test]
    fn the_vote_fits_the_table_and_the_win_moves_the_crown() {
        use NightGame::{Chess, Holdem};
        // Chess has more ticks but doesn't seat three.
        let mut book = doors([Chess, Chess, Holdem]);
        assert_eq!(state(&mut book, "a").night.unwrap().chosen(), Some(Holdem));
        book.report(&done(Holdem, &["b"]), false, AT + 500, day);
        let b = state(&mut book, "b");
        assert_eq!((b.night, b.crown, b.won, b.dues[0].pay), (None, vec!["b".to_owned()], 1, 35));
        assert_eq!(state(&mut book, "a").dues[0].pay, 10);
        assert!(matches!(book.take_posts().last(), Some(Post::Won { .. })));
        // One night a day.
        assert!(!book.ask("a", NightAsk::Call { at: AT + 3600 }, AT + 700, day));
        // Paid once: shown to the same PC until "got".
        let id = state(&mut book, "b").dues[0].id;
        assert!(book.state("b", "other", AT, |k| k.to_owned()).0.dues.is_empty());
        assert!(book.ask("b", NightAsk::Got { dues: vec![id] }, AT, day));
        assert!(state(&mut book, "b").dues.is_empty());
    }

    #[test]
    fn no_second_paid_night_and_nobody_wins_alone() {
        use NightGame::{Holdem, Igloo21};
        let mut book = doors([Holdem; 3]);
        book.report(&done(Holdem, &["b"]), false, AT + 500, day);
        // Tomorrow's can't be moved back onto the day just played.
        assert!(book.ask("a", NightAsk::Call { at: AT + DAY }, AT + 700, day));
        assert!(!book.ask("a", NightAsk::Move { at: AT + 2000 }, AT + 700, day));
        // Nor can one friend keep posting all day.
        let moves = (1..10).filter(|i| book.ask("a", NightAsk::Move { at: AT + DAY + i * 60 }, AT + 700, day)).count();
        assert_eq!(moves, usize::from(CALLS_A_DAY) - 1);
        // Rounds only one of those seated played don't count.
        let mut book = doors([Igloo21; 3]);
        let alone: Vec<_> = (1..=10).map(|r| (r, "a".to_owned(), 2)).collect();
        book.rounds(&alone, AT);
        assert!(!book.decide_rounds(AT));
    }

    #[test]
    fn igloo_21_is_ten_rounds() {
        use NightGame::Igloo21;
        let mut book = doors([Igloo21; 3]);
        for round in 1..=10 {
            book.round(round, "a", 2, AT);
            book.round(round, "b", if round == 1 { 3 } else { 2 }, AT);
        }
        assert!(book.decide_rounds(AT));
        assert_eq!(state(&mut book, "a").crown, ["b"]);
    }

    #[test]
    fn a_book_started_again_hands_out_no_id_twice() {
        let ids = |now| {
            let mut book = Book::default();
            book.report(&done(NightGame::Chess, &["a"]), true, now, day);
            state(&mut book, "a").dues.iter().map(|d| d.id).collect::<Vec<_>>()
        };
        let (old, new) = (ids(AT), ids(AT + 1));
        assert!(new.iter().min() > old.iter().max(), "{old:?} then {new:?}");
    }

    #[test]
    fn room_games_pay_two_a_day_and_an_empty_night_is_off() {
        let mut book = Book::default();
        for _ in 0..3 {
            book.report(&done(NightGame::Chess, &["a"]), true, AT, day);
        }
        let dues = state(&mut book, "a").dues;
        assert_eq!(dues.iter().map(|d| d.pay).collect::<Vec<_>>(), [15, 15]);
        book.ask("a", NightAsk::Call { at: AT }, AT - 3600, day);
        assert!(book.tick(AT + DOORS_SECS, fits, day, &mut |_| 0));
        assert!(state(&mut book, "a").night.is_none());
    }
}

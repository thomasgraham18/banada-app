//! Trophies, boards, table talk and "while you were away": what the site
//! makes of the finished games (`banada_core::talk`). `Talk` is a part of
//! Game Night's `Book`, saved with it, and like it has no clock or randomness
//! of its own. Everyone in here is by the site's own keys.

use std::collections::{BTreeMap, BTreeSet};

use banada_core::{
    gamenight_result::{Finished, NightGame},
    talk::*,
};
use serde::{Deserialize, Serialize};

use crate::{accounts::People, buddies::Lineup, inbox::Refused, rooms};

/// Table talk and away news are kept this long.
const KEPT_SECS: u64 = 7 * 24 * 3600;
const MOST_LINES: usize = 20;
const MOST_AWAY: usize = 20;
/// No ruling names a friend in this many of their first games at a table.
const QUIET_GAMES: u32 = 5;
/// A run of wins this long over one friend is told.
const STREAK_AT: u32 = 3;
/// What "won at every game" takes: every game that reports its winners.
const EVERY: [NightGame; 8] = [
    NightGame::Holdem,
    NightGame::Chess,
    NightGame::Board,
    NightGame::FourInARow,
    NightGame::Fleet,
    NightGame::Dice,
    NightGame::Cards,
    NightGame::Draw,
];

/// The book's wins for all time, by friend.
pub(crate) type Wins = BTreeMap<String, BTreeMap<NightGame, u32>>;
/// The site's day of an hour.
type Day = fn(u64) -> u64;

#[derive(Debug, Clone, Serialize, Deserialize)]
struct Holder {
    key: String,
    since: u64,
}

/// The last winner of a two-player game between two friends, and their run.
#[derive(Debug, Clone, Serialize, Deserialize)]
struct Run {
    game: NightGame,
    winner: String,
    loser: String,
    n: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct News {
    id: u64,
    game: NightGame,
    by: String,
    won: bool,
    at: u64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Talk {
    holders: BTreeMap<NightGame, Holder>,
    /// Wins by month (`month_of`): this one and the last.
    months: BTreeMap<u32, BTreeMap<NightGame, BTreeMap<String, u32>>>,
    /// Who each friend has beaten, at anything.
    beaten: BTreeMap<String, BTreeSet<String>>,
    runs: Vec<Run>,
    /// Table talk, oldest first, by site keys.
    lines: Vec<Line>,
    /// Away news by who it is for.
    away: BTreeMap<String, Vec<News>>,
    /// Away news taken today: sender, whose buddy, game, day.
    sent: BTreeSet<(String, String, NightGame, u64)>,
    next: u64,
    /// Friends' table games each friend has finished.
    played: BTreeMap<String, u32>,
}

/// A month's number, from a day since 1970: years times twelve, plus the month.
fn month_of(day: u64) -> u32 {
    // The civil calendar from a day number (Howard Hinnant's algorithm).
    let z = day + 719_468;
    let era = z / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + u64::from(month <= 2);
    (year * 12 + month - 1) as u32
}

impl Talk {
    /// A finished friends' game. `wins`: the book's, from before this one.
    pub(crate) fn report(&mut self, done: &Finished, wins: &Wins, now: u64, day: Day) {
        let game = done.game;
        let played = |key: &String| done.players.contains(key);
        let winners: Vec<&String> = done.winners.iter().filter(|w| played(w)).collect();
        for key in done.players.iter().collect::<BTreeSet<_>>() {
            let n = self.played.entry(key.clone()).or_default();
            *n = n.saturating_add(1);
        }
        let month = month_of(day(now));
        self.months.retain(|&m, _| m + 1 >= month);
        for &winner in &winners {
            *self.months.entry(month).or_default().entry(game).or_default().entry(winner.clone()).or_default() += 1;
            let losers = done.players.iter().filter(|p| !done.winners.contains(p));
            self.beaten.entry(winner.clone()).or_default().extend(losers.cloned());
        }
        if let Some(m) = &done.moment {
            let word = !m.word.is_empty() && m.word.len() <= 32;
            if word && played(&m.about) && m.by.as_ref().is_none_or(played) {
                self.line(game, &m.word, &m.about, m.by.as_deref(), m.n, now);
            }
        }
        for &winner in &winners {
            if wins.get(winner).and_then(|g| g.get(&game)).is_none_or(|&n| n == 0) {
                self.line(game, FIRST_WIN, winner, None, 1, now);
            }
        }
        self.run(done, now);
        let (&[winner], Some(least)) = (winners.as_slice(), trophy_players(game)) else { return };
        if done.players.iter().collect::<BTreeSet<_>>().len() < least {
            return;
        }
        match self.holders.get(&game) {
            Some(held) if held.key == *winner => {}
            held => {
                if let Some(Holder { key, since }) = held.cloned() {
                    let days = day(now).saturating_sub(day(since)) as u32;
                    self.line(game, DETHRONED, &key, Some(winner), days, now);
                }
                self.holders.insert(game, Holder { key: winner.clone(), since: now });
            }
        }
    }

    /// Three in a row over the same friend at a two-player game. A draw ends it.
    fn run(&mut self, done: &Finished, now: u64) {
        let [a, b] = done.players.as_slice() else { return };
        if trophy_players(done.game) != Some(2) {
            return;
        }
        let between = |r: &Run| r.game == done.game && ((r.winner == *a && r.loser == *b) || (r.winner == *b && r.loser == *a));
        let at = self.runs.iter().position(between);
        let before = at.map(|i| self.runs.swap_remove(i));
        let [winner] = done.winners.as_slice() else { return };
        let loser = if winner == a { b } else if winner == b { a } else { return };
        let n = before.filter(|r| r.winner == *winner).map_or(0, |r| r.n).saturating_add(1);
        if n == STREAK_AT {
            self.line(done.game, STREAK, loser, Some(winner), n, now);
        }
        self.runs.push(Run { game: done.game, winner: winner.clone(), loser: loser.clone(), n });
    }

    fn line(&mut self, game: NightGame, word: &str, about: &str, by: Option<&str>, n: u32, now: u64) {
        // Someone new is left alone: no ruling names them yet.
        if [Some(about), by].into_iter().flatten().any(|key| self.played.get(key).is_none_or(|&n| n <= QUIET_GAMES)) {
            return;
        }
        self.next += 1;
        let (game, word, about) = (game_id(game), word.to_owned(), about.to_owned());
        self.lines.push(Line { id: self.next, game, word, about, by: by.map(str::to_owned), n, at: now });
        self.lines.retain(|l| now < l.at + KEPT_SECS);
        let over = self.lines.len().saturating_sub(MOST_LINES);
        self.lines.drain(..over);
    }

    /// `sender` played `post.buddy_of`'s buddy (there, a site key) alone.
    /// `false`: not taken.
    pub(crate) fn away(&mut self, sender: &str, post: &AwayPost, now: u64, day: Day, is_friend: impl Fn(&str) -> bool) -> bool {
        let to = post.buddy_of.as_str();
        let Some(game) = night_game(&post.game) else { return false };
        if to == sender || !is_friend(to) {
            return false;
        }
        let today = day(now);
        self.sent.retain(|s| s.3 == today);
        if !self.sent.insert((sender.to_owned(), to.to_owned(), game, today)) {
            return false;
        }
        for list in self.away.values_mut() {
            list.retain(|n| now < n.at + KEPT_SECS);
        }
        self.away.retain(|_, list| !list.is_empty());
        self.next += 1;
        let list = self.away.entry(to.to_owned()).or_default();
        list.push(News { id: self.next, game, by: sender.to_owned(), won: post.won, at: now });
        let over = list.len().saturating_sub(MOST_AWAY);
        list.drain(..over);
        true
    }

    /// `from`'s friends moved to an account.
    pub(crate) fn rename(&mut self, from: &str, to: &str) {
        if from == to {
            return;
        }
        let swap = |k: &mut String| {
            if k == from {
                to.clone_into(k);
            }
        };
        self.holders.values_mut().for_each(|h| swap(&mut h.key));
        for wins in self.months.values_mut().flat_map(BTreeMap::values_mut) {
            if let Some(n) = wins.remove(from) {
                *wins.entry(to.to_owned()).or_default() += n;
            }
        }
        if let Some(beaten) = self.beaten.remove(from) {
            self.beaten.entry(to.to_owned()).or_default().extend(beaten);
        }
        for beaten in self.beaten.values_mut() {
            if beaten.remove(from) {
                beaten.insert(to.to_owned());
            }
        }
        for run in &mut self.runs {
            swap(&mut run.winner);
            swap(&mut run.loser);
        }
        for line in &mut self.lines {
            swap(&mut line.about);
            line.by.iter_mut().for_each(swap);
        }
        if let Some(n) = self.played.remove(from) {
            let had = self.played.entry(to.to_owned()).or_default();
            *had = had.saturating_add(n);
        }
        if let Some(news) = self.away.remove(from) {
            self.away.entry(to.to_owned()).or_default().extend(news);
        }
        self.away.values_mut().flatten().for_each(|n| swap(&mut n.by));
        self.sent = std::mem::take(&mut self.sent)
            .into_iter()
            .map(|(mut sender, mut whose, game, day)| {
                swap(&mut sender);
                swap(&mut whose);
                (sender, whose, game, day)
            })
            .collect();
    }
}

/// What the lineup and the board are told of the book: a copy, so that the
/// rooms' lock and theirs are never held together.
#[derive(Debug, Clone, Default)]
pub struct Snapshot {
    pub(crate) talk: Talk,
    pub(crate) wins: Wins,
    /// Game nights won.
    pub(crate) nights: BTreeMap<String, u32>,
    /// The game at whose room each friend sits.
    pub(crate) sitting: BTreeMap<String, NightGame>,
}

impl Snapshot {
    pub(crate) fn room_of(&self, key: &str) -> Option<String> {
        self.sitting.get(key).copied().map(game_id)
    }

    /// What `key` holds: the moving trophies (newest first), the Tusk, the
    /// Night Crown, then the kept ones. `friends`: everyone in the lineup.
    pub(crate) fn holds<'a>(&self, key: &str, tusk: bool, night_crown: bool, friends: impl Iterator<Item = &'a String>) -> Vec<String> {
        let mut moving: Vec<(u64, NightGame)> =
            self.talk.holders.iter().filter(|(_, h)| h.key == key).map(|(&g, h)| (h.since, g)).collect();
        moving.sort_by(|a, b| b.cmp(a));
        let mut holds: Vec<String> = moving.into_iter().map(|(_, g)| game_id(g)).collect();
        holds.extend(tusk.then(|| TUSK.to_owned()));
        holds.extend(night_crown.then(|| NIGHT_CROWN.to_owned()));
        let wins = self.wins.get(key);
        for (&game, &n) in wins.into_iter().flatten() {
            holds.extend(kept_words(game, n));
        }
        let beaten = self.talk.beaten.get(key);
        let mut others = friends.filter(|f| *f != key).peekable();
        if others.peek().is_some() && others.all(|f| beaten.is_some_and(|b| b.contains(f))) {
            holds.push(EVERY_FRIEND.to_owned());
        }
        if EVERY.iter().all(|g| wins.and_then(|w| w.get(g)).is_some_and(|&n| n > 0)) {
            holds.push(EVERY_GAME.to_owned());
        }
        if self.nights.get(key).is_some_and(|&n| n >= 3) {
            holds.push(THREE_NIGHTS.to_owned());
        }
        holds
    }

    /// The table talk, by public keys. `public`: a friend's, `None` for one
    /// who isn't in the lineup or keeps their games to themselves.
    pub(crate) fn lines(&self, now: u64, public: impl Fn(&str) -> Option<String>) -> Vec<Line> {
        let shown = |l: &Line| {
            let by = match &l.by {
                Some(by) => Some(public(by)?),
                None => None,
            };
            Some(Line { about: public(&l.about)?, by, ..l.clone() })
        };
        self.talk.lines.iter().filter(|l| now < l.at + KEPT_SECS).filter_map(shown).collect()
    }

    /// `key`'s "while you were away". `public` as in `lines`, but for anyone
    /// in the lineup: it is news for `key` alone.
    pub(crate) fn away(&self, key: &str, now: u64, public: impl Fn(&str) -> Option<String>) -> Vec<Away> {
        let shown = |n: &News| {
            Some(Away { id: format!("away-{}", n.id), game: game_id(n.game), by: public(&n.by)?, won: n.won, at: n.at })
        };
        let news = self.talk.away.get(key).into_iter().flatten();
        news.filter(|n| now < n.at + KEPT_SECS).filter_map(shown).collect()
    }

    /// The board asked for. `friends`: site key to public key.
    pub(crate) fn board(&self, game: Option<&str>, friends: &BTreeMap<String, String>, now: u64, day: Day) -> TalkAnswer {
        fn rows<'a>(friends: &BTreeMap<String, String>, wins: impl Iterator<Item = (&'a String, u32)>) -> Vec<Tally> {
            let mut all: BTreeMap<&String, u32> = BTreeMap::new();
            for (site, n) in wins {
                if let Some(public) = friends.get(site) {
                    *all.entry(public).or_default() += n;
                }
            }
            let mut rows: Vec<Tally> = all.into_iter().filter(|r| r.1 > 0).map(|(key, wins)| Tally { key: key.clone(), wins }).collect();
            rows.sort_by(|a, b| b.wins.cmp(&a.wins).then_with(|| a.key.cmp(&b.key)));
            rows
        }
        let month = self.talk.months.get(&month_of(day(now)));
        let mut answer = TalkAnswer::default();
        match game {
            Some(id) => {
                let Some(game) = night_game(id) else { return answer };
                let this = month.and_then(|m| m.get(&game)).into_iter().flatten();
                let ever = self.wins.iter().filter_map(|(k, g)| Some((k, *g.get(&game)?)));
                let holder = self.talk.holders.get(&game).and_then(|h| friends.get(&h.key)).cloned();
                answer.board = Some(GameBoard { game: id.to_owned(), month: rows(friends, this.map(|(k, &n)| (k, n))), all: rows(friends, ever), holder });
            }
            None => {
                let this = month.into_iter().flat_map(BTreeMap::values).flatten();
                let nights = self.nights.iter().map(|(k, &n)| (k, n));
                answer.all = Some(AllBoard { month: rows(friends, this.map(|(k, &n)| (k, n))), nights: rows(friends, nights) });
            }
        }
        answer
    }
}

impl Snapshot {
    /// Nothing of a game that is held back: no trophy, board, line or news.
    pub(crate) fn hide(&mut self, held: &BTreeSet<NightGame>) {
        let hidden: BTreeSet<String> = held.iter().map(|&g| game_id(g)).collect();
        self.talk.holders.retain(|g, _| !held.contains(g));
        for month in self.talk.months.values_mut() {
            month.retain(|g, _| !held.contains(g));
        }
        self.talk.lines.retain(|l| !hidden.contains(&l.game));
        for list in self.talk.away.values_mut() {
            list.retain(|n| !held.contains(&n.game));
        }
        for wins in self.wins.values_mut() {
            wins.retain(|g, _| !held.contains(g));
        }
    }
}

/// `POST /talk`: a board, or a friend's solo game against someone's buddy.
/// The sender is `key`, who the request is signed in as.
pub(crate) fn post(
    rooms: Option<&rooms::Live>,
    lineup: &Lineup,
    key: &str,
    pc: &str,
    body: &[u8],
    people: &People,
    now: u64,
) -> Result<String, Refused> {
    let ask = parse_ask(body).ok_or(Refused::Bad)?;
    let rooms = rooms.ok_or(Refused::Bad)?;
    let friends = lineup.table_friends(people);
    let answer = match ask {
        TalkAsk::Board { game } => rooms.talk_view().board(game.as_deref(), &friends, now, rooms::local_day),
        TalkAsk::Away(mut post) => {
            let whose = friends.iter().find(|(_, public)| **public == post.buddy_of);
            // Nothing from someone who appears offline: it would give them away.
            let took = match whose.filter(|_| !lineup.appears_offline(key, now)) {
                Some((site, _)) => {
                    post.buddy_of.clone_from(site);
                    rooms.book(|book, _| {
                        if key != pc {
                            book.rename(pc, key);
                        }
                        book.talk_mut().away(key, &post, now, rooms::local_day, |k| friends.contains_key(k))
                    })
                }
                None => false,
            };
            TalkAnswer { took, ..TalkAnswer::default() }
        }
    };
    serde_json::to_string(&answer).map_err(|_| Refused::Bad)
}

#[cfg(test)]
mod tests;

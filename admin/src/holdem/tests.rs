use std::{
    cell::{Cell, RefCell},
    collections::{BTreeSet, VecDeque},
    fs,
    path::PathBuf,
};

use banada_core::{
    blackjack::Card,
    buddy::Temper,
    hands::Word,
    holdem::{Answer, Ask, Due, Emote, Kind, Mark, Move, Phase, Rng},
};
use serde_json::Value;

use super::{ledger::*, *};

thread_local! {
    static RIGGED: RefCell<VecDeque<u64>> = RefCell::default();
    static NEXT: Cell<u64> = const { Cell::new(1) };
    static BROKEN: Cell<bool> = const { Cell::new(false) };
}

/// What `rig` left, else dice from a counter.
fn dice() -> Option<u64> {
    if BROKEN.get() {
        return None;
    }
    RIGGED.with(|r| r.borrow_mut().pop_front()).or_else(|| {
        NEXT.set(NEXT.get() + 1);
        Some(Rng::new(NEXT.get()).next_u64())
    })
}

const T: u64 = 1_800_000_000_000;
const CHIPS: Kind = Kind::Chips;
const DAY_MS: u64 = 86_400_000;

fn utc(secs: u64) -> u64 {
    secs
}

/// A card by name: rank then suit (s snow, f fish, m moon, t star).
fn c(name: &str) -> u8 {
    let (rank, suit) = name.split_at(name.len() - 1);
    let rank = ["A", "2", "3", "4", "5", "6", "7", "8", "9", "10", "J", "Q", "K"].iter().position(|r| *r == rank).unwrap();
    (["s", "f", "m", "t"].iter().position(|s| *s == suit).unwrap() * 13 + rank) as u8
}

/// The words that make the shuffle deal `top` first.
fn shuffle_to(top: &[u8]) -> VecDeque<u64> {
    let mut order = top.to_vec();
    order.extend((0..52).filter(|x| !top.contains(x)));
    let mut cards: Vec<u8> = (0..52).collect();
    (1..52)
        .rev()
        .map(|i| {
            let j = cards.iter().position(|x| *x == order[51 - i]).unwrap();
            cards.swap(i, j);
            j as u64
        })
        .collect()
}

/// The order a deck is drawn in: two rounds from the left of the button, then
/// the board.
fn order(taken: &[usize], button: usize, holes: &[(usize, &str, &str)], board: &[&str]) -> Vec<u8> {
    let dealt: Vec<usize> = (1..=SEATS).map(|d| (button + d) % SEATS).filter(|i| taken.contains(i)).collect();
    let used: BTreeSet<u8> = holes.iter().flat_map(|h| [c(h.1), c(h.2)]).chain(board.iter().map(|b| c(b))).collect();
    let mut spare = (0..52).filter(|x| !used.contains(x));
    let mut hole = |seat: usize, round: usize| {
        holes.iter().find(|h| h.0 == seat).map_or_else(|| spare.next().unwrap(), |h| c([h.1, h.2][round]))
    };
    let mut top: Vec<u8> = Vec::new();
    for round in 0..2 {
        top.extend(dealt.iter().map(|&seat| hole(seat, round)));
    }
    top.extend(board.iter().map(|b| c(b)));
    top
}

/// The next deal, as `order` has it; `button` also for a first deal among
/// `taken`.
fn rig(taken: &[usize], button: usize, holes: &[(usize, &str, &str)], board: &[&str], first: bool) {
    let mut words = shuffle_to(&order(taken, button, holes, board));
    if first {
        words.push_back(taken.iter().position(|&s| s == button).unwrap() as u64);
    }
    RIGGED.with(|r| *r.borrow_mut() = words);
}

struct Dir(PathBuf);

impl Dir {
    fn new(name: &str) -> Dir {
        // A new one each time: Windows may still be removing the last.
        static MADE: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
        let n = MADE.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!("banada-holdem-{name}-{}-{n}", std::process::id()));
        drop(fs::remove_dir_all(&path));
        fs::create_dir_all(&path).unwrap();
        Dir(path)
    }
}

impl Drop for Dir {
    fn drop(&mut self) {
        drop(fs::remove_dir_all(&self.0));
    }
}

fn pal(key: &str) -> Pal {
    let n = usize::from(key.as_bytes()[0] - b'a');
    Pal { key: format!("key-{key}"), temper: Temper::ALL[n % 5], skill: (n % 4) as u8 }
}

fn friends(keys: &[&str]) -> Friends {
    keys.iter().map(|k| ((*k).to_owned(), pal(k))).collect()
}

/// The ticket a friend sits with.
fn ticket(key: &str) -> u64 {
    u64::from(key.as_bytes()[0]) * 1000
}

struct Night {
    room: Room,
    now: u64,
    dir: Dir,
}

/// What the seat to act does, from the answer it got.
type Play = fn(&Answer) -> Move;

/// Check, else call.
fn call(a: &Answer) -> Move {
    let legal = a.mine.as_ref().unwrap().legal.unwrap();
    if legal.check { Move::Check } else { Move::Call }
}

/// All in, or call when that is all there is.
fn shove(a: &Answer) -> Move {
    let legal = a.mine.as_ref().unwrap().legal.unwrap();
    match legal.raise {
        Some((_, all)) => Move::Raise { to: all },
        None => call(a),
    }
}

fn fold(a: &Answer) -> Move {
    let legal = a.mine.as_ref().unwrap().legal.unwrap();
    if legal.check { Move::Check } else { Move::Fold }
}

impl Night {
    fn new(name: &str, keys: &[&str]) -> Night {
        NEXT.set(1);
        BROKEN.set(false);
        RIGGED.with(|r| r.borrow_mut().clear());
        let dir = Dir::new(name);
        let mut room = Room::new(&dir.0, T, dice, utc).unwrap();
        room.set_friends(friends(keys));
        Night { room, now: T, dir }
    }

    fn ask(&mut self, key: &str, ask: Ask) -> Answer {
        self.room.takeover(key, key);
        self.room.tick(self.now);
        self.room.heard(key, self.now);
        self.room.act(key, ask, self.now);
        self.room.tick(self.now);
        self.room.answer(key, self.now)
    }

    fn look(&mut self, key: &str) -> Answer {
        self.ask(key, Ask::Look)
    }

    fn sit(&mut self, key: &str, kind: Kind) -> Answer {
        let game = self.look(key).game;
        self.ask(key, Ask::Sit { game, ticket: ticket(key), kind, seat: None })
    }

    /// These sit in seats 0, 1, ... and the first presses Deal.
    fn begin(&mut self, keys: &[&str], kind: Kind) -> Answer {
        for key in keys {
            self.sit(key, kind);
        }
        let game = self.look(keys[0]).game;
        self.ask(keys[0], Ask::Deal { game })
    }

    fn mv(&mut self, key: &str, play: Move) -> Answer {
        let a = self.look(key);
        let t = a.table.as_ref().unwrap();
        self.ask(key, Ask::Move { game: a.game, hand: t.hand, step: t.step, play })
    }

    /// On to whatever happens next, with these asking.
    fn next(&mut self, here: &[&str]) {
        self.now = self.room.next_due().map_or(self.now + 1000, |d| d.max(self.now));
        for key in here {
            self.look(key);
        }
    }

    fn wait(&mut self, ms: u64, here: &[&str]) {
        let end = self.now + ms;
        while self.now < end {
            self.now = end.min(self.now + 5000);
            for key in here {
                self.look(key);
            }
        }
    }

    /// Whose turn it is, if a friend's.
    fn turn(&mut self) -> Option<String> {
        let a = self.room.answer("a", self.now);
        let chair = &a.chairs[a.table.as_ref().filter(|_| a.phase == Phase::Acting)?.turn?];
        chair.real.then(|| chair.key.trim_start_matches("key-").to_owned())
    }

    /// One thing: the friend whose turn it is plays, or time goes on.
    fn step(&mut self, here: &[&str], plays: &dyn Fn(&str) -> Play) {
        match self.turn().filter(|k| here.contains(&k.as_str())) {
            Some(key) => {
                let a = self.look(&key);
                self.mv(&key, plays(&key)(&a));
            }
            None => self.next(here),
        }
    }

    /// Play until `done`.
    fn until(&mut self, here: &[&str], plays: &dyn Fn(&str) -> Play, done: impl Fn(&Room) -> bool) {
        for _ in 0..20_000 {
            if done(&self.room) {
                return;
            }
            self.step(here, plays);
        }
        panic!("it never came to that");
    }

    /// To the end of the game.
    fn out(&mut self, here: &[&str], plays: &dyn Fn(&str) -> Play) {
        self.until(here, plays, |r| r.play.is_none());
    }

    fn owed(&mut self, key: &str) -> Vec<Due> {
        self.look(key).owed
    }

    fn game(&self) -> &Game {
        &self.room.play.as_ref().unwrap().game
    }
}

fn chair_of(a: &Answer, key: &str) -> Option<usize> {
    a.chairs.iter().position(|ch| ch.key == format!("key-{key}"))
}

/// Seat 0 takes hand one from seat 1 with aces, all in, button at seat 0.
fn aces_for_the_first(first: bool) {
    rig(&[0, 1], 0, &[(0, "As", "Af"), (1, "7m", "2t")], &["Ks", "9f", "5m", "3t", "8s"], first);
}

#[test]
fn two_seated_start_a_countdown_and_any_of_them_may_deal() {
    let mut night = Night::new("lobby", &["a", "b", "c"]);
    let one = night.sit("a", CHIPS);
    assert_eq!((one.phase, one.left_ms, one.kind, one.ticket), (Phase::Lobby, 0, Some(CHIPS), Some(ticket("a"))));
    let two = night.sit("b", CHIPS);
    assert_eq!((two.left_ms, chair_of(&two, "b")), (LOBBY_MS, Some(1)));
    // Not for a watcher, nor for another game.
    let game = two.game;
    assert_eq!(night.ask("c", Ask::Deal { game }).rev, two.rev);
    assert_eq!(night.ask("a", Ask::Deal { game: game + 1 }).rev, two.rev);
    night.wait(LOBBY_MS - 1, &["a", "b"]);
    assert_eq!(night.look("a").phase, Phase::Lobby);
    night.wait(1, &["a", "b"]);
    let dealt = night.look("a");
    assert_eq!((dealt.phase, dealt.table.as_ref().unwrap().hand, dealt.ticket), (Phase::Acting, 1, Some(ticket("a"))));
    assert_eq!(dealt.mine.unwrap().cards.len(), 2);
    let watcher = night.look("c");
    assert!(watcher.mine.is_none() && watcher.ticket.is_none() && watcher.table.is_some());

    let mut night = Night::new("lobby-deal", &["a", "b"]);
    let dealt = night.begin(&["a", "b"], Kind::Shells(25));
    assert_eq!((dealt.phase, dealt.kind), (Phase::Acting, Some(Kind::Shells(25))));
    // A stranger is told nothing.
    assert_eq!(night.room.answer("z", night.now), Answer { word: Word::NoCard, ..Answer::default() });
}

#[test]
fn a_sit_that_does_not_fit_changes_nothing() {
    let mut night = Night::new("sit", &["a", "b"]);
    let first = night.look("a");
    let game = first.game;
    let sit = |game, ticket, kind| Ask::Sit { game, ticket, kind, seat: None };
    for bad in [sit(game + 1, 5, CHIPS), sit(game, 0, CHIPS), sit(game, 5, Kind::Shells(30)), sit(game, 5, Kind::Shells(0))] {
        assert_eq!(night.ask("a", bad).rev, first.rev, "{bad:?}");
    }
    let sat = night.ask("a", Ask::Sit { game, ticket: 5, kind: Kind::Shells(50), seat: Some(3) });
    assert_eq!((chair_of(&sat, "a"), sat.ticket), (Some(3), Some(5)));
    // The same again, or another ticket: nothing.
    for again in [sit(game, 5, Kind::Shells(50)), sit(game, 6, Kind::Shells(50))] {
        let same = night.ask("a", again);
        assert_eq!((same.rev, same.ticket), (sat.rev, Some(5)));
    }
    // The first to sit chose what it is for; and a taken chair stays taken.
    assert_eq!(night.ask("b", sit(game, 9, CHIPS)).rev, sat.rev);
    assert_eq!(night.ask("b", sit(game, 9, Kind::Shells(25))).rev, sat.rev);
    assert_eq!(night.ask("b", Ask::Sit { game, ticket: 9, kind: Kind::Shells(50), seat: Some(3) }).rev, sat.rev);
    assert_eq!(night.ask("b", Ask::Sit { game, ticket: 9, kind: Kind::Shells(50), seat: Some(9) }).rev, sat.rev);
    // Leaving the lobby frees the seat and drops the ticket.
    let left = night.ask("a", Ask::Leave);
    assert_eq!((left.ticket, chair_of(&left, "a"), left.kind), (None, None, None));
    // So does going quiet, and then the next one chooses anew.
    night.sit("a", CHIPS);
    night.wait(AWAY_MS - 1, &[]);
    assert_eq!(night.look("b").kind, Some(CHIPS));
    night.wait(1, &[]);
    let gone = night.look("b");
    assert_eq!((gone.kind, chair_of(&gone, "a")), (None, None));
    assert!(night.look("a").ticket.is_none());
}

#[test]
fn buddies_fill_a_chips_game_to_four_and_never_a_shell_game() {
    for (keys, seats) in [(&["a", "b"][..], 2), (&["a", "b", "c"][..], 3), (&["a", "b", "c", "d", "e", "f"][..], 4)] {
        let mut night = Night::new(&format!("fill-{}", keys.len()), keys);
        let a = night.begin(&["a", "b"], CHIPS);
        assert_eq!(a.chairs.iter().filter(|ch| !ch.key.is_empty()).count(), seats);
        assert_eq!(a.chairs.iter().filter(|ch| ch.real).count(), 2);
        // Each of them once.
        let all: BTreeSet<&str> = a.chairs.iter().map(|ch| ch.key.as_str()).filter(|k| !k.is_empty()).collect();
        assert_eq!(all.len(), seats);
    }
    let mut night = Night::new("fill-shells", &["a", "b", "c", "d", "e"]);
    let a = night.begin(&["a", "b"], Kind::Shells(100));
    assert_eq!(a.chairs.iter().filter(|ch| !ch.key.is_empty()).count(), 2);
}

#[test]
fn a_late_friend_takes_a_new_seat_in_the_first_twelve_hands() {
    let keys = ["a", "b", "c", "d", "e", "f"];
    let here = &["a", "b"];
    let mut night = Night::new("late", &keys);
    night.begin(here, Kind::Shells(25));
    let c = night.look("c");
    assert!(c.late && c.mine.is_none());
    let game = c.game;
    // The wrong buy-in is ignored.
    assert_eq!(night.ask("c", Ask::Sit { game, ticket: 3, kind: CHIPS, seat: None }).rev, c.rev);
    let sat = night.sit("c", Kind::Shells(25));
    assert_eq!((chair_of(&sat, "c"), sat.ticket, sat.late), (Some(2), Some(ticket("c")), false));
    // Not in this hand: no cards until the next.
    assert!(sat.mine.is_none() && sat.table.as_ref().unwrap().seats[2].out);
    night.until(&["a", "b", "c"], &|_| fold, |r| r.play.as_ref().unwrap().game.hand_no() == 2);
    let dealt = night.look("c");
    assert_eq!((dealt.mine.unwrap().cards.len(), night.game().stacks()[2]), (2, 1000));
    // After hand twelve no more.
    night.until(&["a", "b", "c"], &|_| fold, |r| r.play.as_ref().unwrap().game.hand_no() == 12);
    assert!(night.look("d").late);
    night.until(&["a", "b", "c"], &|_| fold, |r| r.play.as_ref().unwrap().game.hand_no() == 13);
    let d = night.look("d");
    assert!(!d.late);
    assert_eq!(night.ask("d", Ask::Sit { game: d.game, ticket: 4, kind: Kind::Shells(25), seat: None }).ticket, None);
}

#[test]
fn a_busted_friend_cannot_sit_again_that_game() {
    let mut night = Night::new("again", &["a", "b", "c"]);
    aces_for_the_first(true);
    // Three in: `c` folds and `b` loses it all to `a`.
    rig(&[0, 1, 2], 0, &[(0, "As", "Af"), (1, "7m", "2t"), (2, "4s", "4f")], &["Ks", "9f", "5m", "3t", "8s"], true);
    night.begin(&["a", "b", "c"], CHIPS);
    let here = &["a", "b", "c"];
    let plays = |k: &str| -> Play { if k == "c" { fold } else { shove } };
    night.until(here, &plays, |r| r.play.as_ref().unwrap().game.stacks()[1] == 0);
    let b = night.look("b");
    assert!(!b.late && b.ticket == Some(ticket("b")), "still theirs until it is written down");
    assert_eq!(night.ask("b", Ask::Sit { game: b.game, ticket: 7, kind: CHIPS, seat: None }).ticket, Some(ticket("b")));
}

#[test]
fn a_friend_who_is_late_takes_their_buddys_place_at_the_table() {
    let mut night = Night::new("own-buddy", &["a", "b", "c"]);
    let dealt = night.begin(&["a", "b"], CHIPS);
    let buddy = chair_of(&dealt, "c").unwrap();
    assert!(!dealt.chairs[buddy].real && !dealt.late && night.look("c").late);
    let stack = night.game().stacks()[buddy];
    let sat = night.sit("c", CHIPS);
    let mine = chair_of(&sat, "c").unwrap();
    assert!(mine != buddy && sat.chairs[mine].real && sat.chairs[mine].you);
    // With no friend left over, somebody made up has the buddy's chips.
    assert!(sat.chairs[buddy].key.starts_with("regular:") && !sat.chairs[buddy].real);
    assert_eq!((night.game().stacks()[buddy], night.game().stacks()[mine]), (stack, 1000));
    assert!(sat.mine.is_none(), "the buddy's cards are not theirs");
}

#[test]
fn a_turn_nobody_takes_is_checked_or_folded() {
    let mut night = Night::new("timeout", &["a", "b"]);
    rig(&[0, 1], 0, &[], &[], true);
    let dealt = night.begin(&["a", "b"], Kind::Shells(25));
    // Four cards were just laid. Heads-up, the button (`a`) is first.
    assert_eq!((dealt.left_ms, dealt.table.as_ref().unwrap().turn), (TURN_MS + 4 * CARD_MS, Some(0)));
    night.wait(dealt.left_ms - 1, &["a", "b"]);
    assert_eq!(night.look("a").phase, Phase::Acting);
    night.wait(1, &["a", "b"]);
    // It was a call to make, so folded.
    let after = night.look("a");
    assert!(after.table.as_ref().unwrap().seats[0].folded);
    // The winner is there, so may choose.
    assert_eq!((after.phase, after.left_ms), (Phase::Choosing, CHOOSE_MS));
    night.wait(CHOOSE_MS, &["a", "b"]);
    let shown = night.look("a");
    assert_eq!((shown.phase, shown.left_ms), (Phase::Shown, AFTER_CHOICE_MS));
    assert!(shown.table.unwrap().seats.iter().all(|s| s.cards.is_empty()));
    night.wait(AFTER_CHOICE_MS, &["a", "b"]);
    assert_eq!(night.look("a").table.unwrap().hand, 2);
}

#[test]
fn a_friend_who_is_away_plays_by_default_and_may_come_back() {
    let mut night = Night::new("away", &["a", "b"]);
    rig(&[0, 1], 0, &[], &[], true);
    night.begin(&["a", "b"], Kind::Shells(25));
    // Leaving on their turn: the default, shortly.
    let left = night.ask("a", Ask::Leave);
    assert_eq!((left.left_ms, left.chairs[0].away, left.ticket), (AWAY_TURN_MS + 4 * CARD_MS, true, Some(ticket("a"))));
    // Back: the whole turn, counted from when it began.
    night.wait(500, &["b"]);
    let back = night.ask("a", Ask::Back);
    assert_eq!((back.left_ms, back.chairs[0].away), (TURN_MS + 4 * CARD_MS - 500, false));
    // Gone again, and looking doesn't undo a leave; a move does.
    night.ask("a", Ask::Leave);
    assert!(night.look("a").chairs[0].away);
    let played = night.mv("a", Move::Call);
    assert!(!played.chairs[0].away);
    night.mv("b", Move::Check);
    // Not heard from for 45 s: away, and the turns go quickly.
    night.wait(AWAY_MS, &["b"]);
    assert!(night.look("b").chairs[0].away);
    assert_eq!(night.room.sitting(), BTreeSet::from(["b".to_owned()]));
    night.until(&["b"], &|_| call, |r| r.play.as_ref().is_some_and(|p| p.game.hand().and_then(|h| h.turn()) == Some(0)) && matches!(r.stage, Stage::Acting { .. }));
    assert!(night.look("b").left_ms <= AWAY_TURN_MS + 6 * CARD_MS);
    let a = night.look("a");
    assert!(!a.chairs[0].away);
}

#[test]
fn repeated_and_stale_moves_change_nothing() {
    let mut night = Night::new("stale", &["a", "b"]);
    rig(&[0, 1], 0, &[], &[], true);
    let a = night.begin(&["a", "b"], Kind::Shells(25));
    let (game, step) = (a.game, a.table.as_ref().unwrap().step);
    let mv = |game, hand, step, play| Ask::Move { game, hand, step, play };
    for bad in [mv(game + 1, 1, step, Move::Call), mv(game, 2, step, Move::Call), mv(game, 1, step + 1, Move::Call), mv(game, 1, step, Move::Check), mv(game, 1, step, Move::Raise { to: 5000 })] {
        assert_eq!(night.ask("a", bad).rev, a.rev, "{bad:?}");
    }
    assert_eq!(night.ask("b", mv(game, 1, step, Move::Call)).rev, a.rev, "not their turn");
    let called = night.ask("a", mv(game, 1, step, Move::Call));
    assert_eq!(night.ask("a", mv(game, 1, step, Move::Call)).rev, called.rev);
    // Nothing to show while the hand goes on.
    assert_eq!(night.ask("a", Ask::Show { game, hand: 1, cards: 3 }).rev, called.rev);
}

#[test]
fn the_winner_of_a_folded_hand_may_show_once() {
    let mut night = Night::new("show", &["a", "b"]);
    rig(&[0, 1], 0, &[(1, "Qs", "Qf")], &[], true);
    night.begin(&["a", "b"], Kind::Shells(25));
    let a = night.mv("a", Move::Fold);
    assert_eq!(a.phase, Phase::Choosing);
    let game = a.game;
    assert_eq!(night.ask("a", Ask::Show { game, hand: 1, cards: 3 }).rev, a.rev, "the loser");
    let shown = night.ask("b", Ask::Show { game, hand: 1, cards: 2 });
    assert_eq!((shown.phase, shown.left_ms), (Phase::Shown, AFTER_CHOICE_MS));
    assert_eq!(night.look("a").table.unwrap().seats[1].cards, [Card(c("Qf"))]);
    assert_eq!(night.ask("b", Ask::Show { game, hand: 1, cards: 3 }).rev, shown.rev);
}

#[test]
fn all_in_turns_the_cards_up_before_the_board_comes() {
    let mut night = Night::new("runout", &["a", "b", "c"]);
    aces_for_the_first(true);
    night.begin(&["a", "b"], Kind::Shells(100));
    night.mv("a", Move::Raise { to: 1000 });
    let called = night.mv("b", Move::Call);
    let watcher = night.look("c");
    let t = watcher.table.as_ref().unwrap();
    assert_eq!((called.phase, called.left_ms, t.board.len()), (Phase::Dealing, RUNOUT_MS, 0));
    assert_eq!(t.seats[0].cards, [Card(c("As")), Card(c("Af"))]);
    assert_eq!(t.seats[1].cards.len(), 2);
    for board in [3, 4] {
        night.wait(RUNOUT_MS, &["a", "b"]);
        let now = night.look("c");
        assert_eq!((now.phase, now.table.unwrap().board.len()), (Phase::Dealing, board));
    }
    night.wait(RUNOUT_MS, &["a", "b"]);
    let end = night.look("c");
    assert_eq!((end.phase, end.left_ms, end.table.unwrap().end.unwrap().won[0]), (Phase::Shown, SHOWDOWN_MS, 2000));
    night.wait(SHOWDOWN_MS, &["a", "b"]);
    let done = night.look("a");
    assert_eq!((done.phase, done.ticket, done.table.is_none()), (Phase::Lobby, None, true));
    let last = done.last.unwrap();
    assert_eq!(last.places.iter().map(|p| (p.key.as_str(), p.place, p.pay)).collect::<Vec<_>>(), [("key-a", 1, 200), ("key-b", 2, 0)]);
    assert_eq!(done.owed.iter().map(|d| (d.ticket, d.stake, d.pay, d.place, d.of, d.real, d.knockouts)).collect::<Vec<_>>(), [(ticket("a"), 100, 200, 1, 2, 2, 1)]);
    assert_eq!(night.owed("b")[0].pay, 0);
    assert!(night.owed("c").is_empty());
    // Paid once: `Got` takes it away, and twice is no worse.
    night.ask("a", Ask::Got { ticket: ticket("a") });
    let rev = night.look("a").rev;
    assert!(night.ask("a", Ask::Got { ticket: ticket("a") }).owed.is_empty());
    assert_eq!(night.look("a").rev, rev);
    // It is on disk, and a damaged file is set aside.
    assert_eq!(Ledger::open(&night.dir.0).unwrap().dues.keys().collect::<Vec<_>>(), ["b"]);
    fs::write(night.dir.0.join("holdem.json"), "{ nonsense").unwrap();
    assert_eq!(Ledger::open(&night.dir.0).unwrap(), Ledger::default());
    // A second damaged one doesn't take the first one's place.
    fs::write(night.dir.0.join("holdem.json"), "{ more nonsense").unwrap();
    assert_eq!(Ledger::open(&night.dir.0).unwrap(), Ledger::default());
    let aside = fs::read_dir(&night.dir.0).unwrap().filter(|f| f.as_ref().unwrap().file_name().to_string_lossy().starts_with("holdem.damaged-"));
    let mut kept: Vec<String> = aside.map(|f| fs::read_to_string(f.unwrap().path()).unwrap()).collect();
    kept.sort();
    assert_eq!(kept, ["{ more nonsense", "{ nonsense"]);
}

#[test]
fn a_ledger_that_cannot_be_read_keeps_the_table_closed_and_is_left_alone() {
    let dir = Dir::new("locked");
    // Stands for a file another program holds: there, and not readable.
    let path = dir.0.join("holdem.json");
    fs::create_dir(&path).unwrap();
    let live = Live::open(&dir.0);
    let look = || live.ask("a", "a", friends(&["a"]), Ask::Look);
    assert!(look().is_none() && live.lineup() == Default::default());
    assert!(path.is_dir(), "not set aside");
    // Readable again: the next request opens the table.
    fs::remove_dir(&path).unwrap();
    fs::write(&path, r#"{"tusk":"a"}"#).unwrap();
    assert_eq!(look().and_then(|a| a.tusk), Some("key-a".to_owned()));
}

#[test]
fn a_table_nobody_is_at_ends_by_stack() {
    let mut night = Night::new("abandoned", &["a", "b"]);
    night.begin(&["a", "b"], Kind::Shells(50));
    // One of them there: it goes on.
    night.wait(AWAY_MS + ALONE_MS, &["a"]);
    assert!(night.room.play.is_some());
    let gone = night.now;
    night.wait(AWAY_MS + ALONE_MS - 5000, &[]);
    night.room.tick(night.now);
    assert!(night.room.play.is_some(), "not yet");
    // Nobody asks for a day: it all happens at its own time.
    night.now = gone + DAY_MS;
    let a = night.look("a");
    assert_eq!((a.phase, a.owed.len()), (Phase::Lobby, 1));
    assert!(a.owed[0].at * 1000 <= gone + AWAY_MS + ALONE_MS + 1000);
    assert_eq!(a.owed[0].pay + night.owed("b")[0].pay, 100);
}

#[test]
fn only_buddies_left_ends_the_game() {
    let mut ended_on_buddies = false;
    for seed in 0..40 {
        let mut night = Night::new(&format!("buddies-{seed}"), &["a", "b", "c", "d"]);
        NEXT.set(seed * 1000);
        night.begin(&["a", "b"], CHIPS);
        night.out(&["a", "b"], &|_| shove);
        let last = night.look("a").last.unwrap();
        if last.places[0].real {
            continue;
        }
        ended_on_buddies = true;
        // Both friends are placed below every buddy still in; the buddies got nothing.
        assert!(last.places.iter().filter(|p| !p.real).all(|p| p.pay == 0));
        assert!(night.room.tusk().is_none() && night.look("a").board.is_empty());
        break;
    }
    assert!(ended_on_buddies);
}

#[test]
fn busting_together_the_one_nearer_the_buttons_left_is_higher() {
    let mut night = Night::new("together", &["a", "b", "c"]);
    rig(&[0, 1, 2], 0, &[(0, "As", "Af"), (1, "7m", "2t"), (2, "7s", "2f")], &["Ks", "9f", "5m", "3t", "8s"], true);
    night.begin(&["a", "b", "c"], Kind::Shells(100));
    night.out(&["a", "b", "c"], &|_| shove);
    let last = night.look("a").last.unwrap();
    let places: Vec<(&str, u32)> = last.places.iter().map(|p| (p.key.as_str(), p.pay)).collect();
    assert_eq!(places, [("key-a", 300), ("key-b", 0), ("key-c", 0)]);
}

#[test]
fn chips_games_pay_twice_a_day() {
    let here = &["a", "b"];
    let mut night = Night::new("daily", here);
    let play = |night: &mut Night| {
        aces_for_the_first(true);
        night.begin(&["a", "b"], CHIPS);
        night.out(&["a", "b"], &|_| shove);
        let a = night.owed("a").pop().unwrap();
        let b = night.owed("b").pop().unwrap();
        (a.pay, b.pay)
    };
    // Two friends: 25 and 10, and 5 for the knockout.
    assert_eq!(play(&mut night), (30, 10));
    assert_eq!(play(&mut night), (30, 10));
    assert_eq!(play(&mut night), (0, 0));
    assert_eq!(night.look("a").board, [("key-a".to_owned(), 3)], "still counted");
    night.now += DAY_MS;
    night.look("a");
    night.look("b");
    assert_eq!(play(&mut night), (30, 10));
}

fn entrant(site: Option<&str>, dealt: bool) -> Entrant {
    let key = site.map_or_else(|| "regular:0".to_owned(), |s| format!("key-{s}"));
    Entrant { site: site.map(str::to_owned), key, ticket: site.map_or(0, ticket), dealt, knockouts: 0, marks: Vec::new() }
}

fn record(kind: Kind, local: u64, sites: &[Option<&str>]) -> Record {
    Record { game: 1, kind, at: local, local, entrants: sites.iter().map(|s| entrant(*s, true)).collect() }
}

#[test]
fn every_pay_table_adds_up() {
    for stake in [25, 50, 100] {
        for n in 2..=6usize {
            let pays = shell_pays(stake, n);
            assert_eq!(pays.iter().sum::<u32>(), stake * n as u32);
            assert!(pays.iter().skip(2).all(|&p| p == 0));
        }
    }
    let table: Vec<(u32, u32)> = [(25, 4), (25, 5), (25, 6), (50, 4), (50, 5), (50, 6), (100, 4), (100, 5), (100, 6)]
        .iter()
        .map(|&(s, n)| (shell_pays(s, n)[0], shell_pays(s, n)[1]))
        .collect();
    assert_eq!(table, [(65, 35), (82, 43), (98, 52), (130, 70), (163, 87), (195, 105), (260, 140), (325, 175), (390, 210)]);
    assert_eq!((shell_pays(100, 2), shell_pays(100, 3)), (vec![200, 0], vec![300, 0, 0]));
    assert_eq!((0..4).map(|p| prize(2, p)).collect::<Vec<_>>(), [25, 10, 0, 0]);
    for real in 3..=6 {
        assert_eq!((0..4).map(|p| prize(real, p)).collect::<Vec<_>>(), [40, 20, 10, 0]);
    }
    assert_eq!(prize(1, 0), 0);
}

#[test]
fn places_counts_wins_and_the_tusk_in_the_ledger() {
    let noon = 1_800_000_000;
    let mut ledger = Ledger::default();
    // Buddies hold places and their prize is nobody's.
    let mut three = record(CHIPS, noon, &[None, Some("a"), Some("b"), Some("c")]);
    three.entrants[1].knockouts = 2;
    let end = ledger.apply(&three);
    assert_eq!(end.places.iter().map(|p| p.pay).collect::<Vec<_>>(), [0, 30, 10, 0]);
    assert!(ledger.tusk.is_none() && ledger.wins.is_empty(), "a buddy won");
    // Two friends: a win for the board, no tusk.
    ledger.apply(&record(CHIPS, noon, &[Some("b"), Some("a")]));
    assert_eq!((ledger.tusk.as_deref(), ledger.wins.get("b")), (None, Some(&1)));
    // Three: the tusk. Someone never dealt in doesn't count, and is owed nothing.
    let mut late = record(Kind::Shells(25), noon, &[Some("c"), Some("a"), Some("b"), Some("d")]);
    late.entrants[3].dealt = false;
    let end = ledger.apply(&late);
    assert_eq!((ledger.tusk.as_deref(), end.places.len()), (Some("c"), 3));
    assert_eq!(end.places[0].pay, 75);
    assert!(!ledger.dues.contains_key("d"));
    // Shell games don't use up the paid ones.
    assert_eq!(ledger.paid.counts.get("a"), Some(&2));
    // A new month starts the wins over, and keeps the tusk.
    let next = noon + 40 * 86_400;
    ledger.apply(&record(CHIPS, next, &[Some("a"), Some("b")]));
    assert_eq!((ledger.wins.len(), ledger.wins.get("a"), ledger.tusk.as_deref()), (1, Some(&1), Some("c")));
    // A clock set back gives no new paid games.
    ledger.apply(&record(CHIPS, next, &[Some("a"), Some("b")]));
    let end = ledger.apply(&record(CHIPS, next - 86_400, &[Some("a"), Some("b")]));
    assert_eq!(end.places[0].pay, 0);
    // Old dues go, and only so many are kept.
    ledger.apply(&record(CHIPS, next + 61 * 86_400, &[Some("a"), Some("b")]));
    assert!(!ledger.dues.contains_key("c") && ledger.dues["a"].len() == 1);
    for _ in 0..250 {
        ledger.apply(&record(CHIPS, next + 61 * 86_400, &[Some("a"), Some("b")]));
    }
    assert_eq!(ledger.dues["a"].len(), OWED_KEPT);
}

#[test]
fn nothing_is_told_until_it_is_written_down() {
    let mut night = Night::new("settling", &["a", "b"]);
    // The file can't be written while something is in the temporary's way.
    let block = night.dir.0.join("holdem.tmp");
    fs::create_dir(&block).unwrap();
    aces_for_the_first(true);
    night.begin(&["a", "b"], Kind::Shells(100));
    let here = &["a", "b"];
    night.until(here, &|_| shove, |r| matches!(r.stage, Stage::Settling { .. }));
    for _ in 0..3 {
        let a = night.look("a");
        assert!(a.settling && a.owed.is_empty() && a.last.is_none());
        assert_eq!((a.ticket, a.phase, a.left_ms, a.late), (Some(ticket("a")), Phase::Shown, 0, false));
        assert!(a.tusk.is_none() && a.board.is_empty());
        night.wait(6000, here);
    }
    // No new game meanwhile.
    let a = night.look("a");
    night.ask("a", Ask::Leave);
    assert_eq!(night.ask("a", Ask::Sit { game: a.game, ticket: 1, kind: CHIPS, seat: None }).game, a.game);
    fs::remove_dir(&block).unwrap();
    night.wait(5000, here);
    let done = night.look("a");
    assert!(!done.settling && done.ticket.is_none() && done.game != a.game);
    assert_eq!(done.owed[0].pay, 200);
}

#[test]
fn signing_in_takes_the_pcs_seat_and_dues_to_the_account() {
    let mut night = Night::new("takeover", &["p", "b"]);
    night.begin(&["p", "b"], Kind::Shells(25));
    // The PC signs in: its card is now the account's.
    night.room.set_friends(friends(&["a", "b"]));
    night.room.takeover("a", "p");
    night.room.tick(night.now);
    night.room.heard("a", night.now);
    let a = night.room.answer("a", night.now);
    assert_eq!((a.ticket, chair_of(&a, "a"), a.chairs[0].you, a.chairs[0].away), (Some(ticket("p")), Some(0), true, false));
    assert!(a.mine.is_some());
    night.out(&["a", "b"], &|_| shove);
    assert_eq!(night.owed("a")[0].ticket, ticket("p"));

    // Dues owed to a PC, and its wins and counts, move too.
    let mut ledger = Ledger::default();
    ledger.apply(&record(CHIPS, 1_800_000_000, &[Some("p"), Some("b"), Some("c")]));
    ledger.apply(&record(CHIPS, 1_800_000_000, &[Some("a"), Some("b")]));
    assert!(ledger.rename("p", "a"));
    assert_eq!((ledger.dues["a"].len(), ledger.wins["a"], ledger.paid.counts["a"], ledger.tusk.as_deref()), (2, 2, 2, Some("a")));
    assert!(!ledger.rename("p", "a") && !ledger.dues.contains_key("p"));
}

#[test]
fn no_randomness_means_no_deal_until_there_is_some() {
    let mut night = Night::new("broken", &["a", "b"]);
    night.sit("a", CHIPS);
    let two = night.sit("b", CHIPS);
    BROKEN.set(true);
    let waiting = night.ask("a", Ask::Deal { game: two.game });
    assert_eq!((waiting.phase, waiting.left_ms, waiting.table.is_none()), (Phase::Lobby, DEAL_AGAIN_MS, true));
    night.wait(3000, &["a", "b"]);
    assert_eq!(night.look("a").phase, Phase::Lobby);
    BROKEN.set(false);
    night.wait(DEAL_AGAIN_MS, &["a", "b"]);
    assert_eq!(night.look("a").phase, Phase::Acting);
    // Between hands too: the last one stays on the table.
    let here = &["a", "b"];
    night.until(here, &|_| fold, |r| matches!(r.stage, Stage::Shown { .. }));
    BROKEN.set(true);
    night.wait(10_000, here);
    let same = night.look("a");
    assert_eq!((same.phase, same.table.unwrap().hand), (Phase::Shown, 1));
    BROKEN.set(false);
    night.wait(DEAL_AGAIN_MS, here);
    assert_eq!(night.look("a").table.unwrap().hand, 2);
}

#[test]
fn watchers_who_queued_have_seats_kept_in_the_next_lobby() {
    let keys = ["a", "b", "c", "d", "e", "f", "g", "h"];
    let mut night = Night::new("queue", &keys);
    aces_for_the_first(true);
    night.begin(&["a", "b"], Kind::Shells(25));
    assert!(night.ask("c", Ask::Queue { on: true }).queued);
    assert!(night.ask("d", Ask::Queue { on: true }).queued);
    assert!(!night.ask("d", Ask::Queue { on: false }).queued);
    night.out(&["a", "b"], &|_| shove);
    let c = night.look("c");
    assert!(c.queued && c.chairs[0].reserved && c.chairs[0].you && chair_of(&c, "c") == Some(0));
    // Others can't have it.
    let game = c.game;
    let a = night.ask("a", Ask::Sit { game, ticket: 1, kind: CHIPS, seat: Some(0) });
    assert_eq!(a.ticket, None);
    assert_eq!(chair_of(&night.sit("a", CHIPS), "a"), Some(1));
    let sat = night.sit("c", CHIPS);
    assert_eq!((chair_of(&sat, "c"), sat.queued, sat.chairs[0].reserved), (Some(0), false, false));

    // Kept for 45 s only.
    let mut night = Night::new("queue-lapse", &keys);
    aces_for_the_first(true);
    night.begin(&["a", "b"], Kind::Shells(25));
    night.ask("c", Ask::Queue { on: true });
    night.out(&["a", "b"], &|_| shove);
    night.wait(RESERVED_MS - 5000, &["c"]);
    assert!(night.look("c").queued);
    night.wait(5000, &["c"]);
    let c = night.look("c");
    assert!(!c.queued && chair_of(&c, "c").is_none());
}

#[test]
fn reactions_are_rate_limited_and_fade() {
    let mut night = Night::new("react", &["a", "b", "c"]);
    night.sit("a", CHIPS);
    let one = night.ask("a", Ask::React { what: Emote::Cheer });
    assert_eq!(one.chairs[0].reaction.unwrap().n, 1);
    assert_eq!(night.ask("a", Ask::React { what: Emote::Gasp }).rev, one.rev);
    assert_eq!(night.ask("c", Ask::React { what: Emote::Gasp }).rev, one.rev, "a watcher has no chair");
    night.wait(5000, &["a"]);
    assert!(night.look("a").chairs[0].reaction.is_none());
    assert_eq!(night.ask("a", Ask::React { what: Emote::Gasp }).chairs[0].reaction.unwrap().n, 2);
}

#[test]
fn feats_go_out_with_the_due() {
    // A straight flush.
    let mut night = Night::new("northern", &["a", "b"]);
    rig(&[0, 1], 0, &[(0, "9s", "8s"), (1, "7m", "2t")], &["7s", "6s", "5s", "Kf", "2f"], true);
    night.begin(&["a", "b"], Kind::Shells(25));
    night.out(&["a", "b"], &|_| shove);
    assert_eq!(night.owed("a")[0].marks, [Mark::NorthernLights]);
    assert!(night.owed("b")[0].marks.is_empty());
    // A bet on the river with nothing, and everyone folds.
    let mut night = Night::new("stone", &["a", "b"]);
    rig(&[0, 1], 0, &[(0, "As", "Kf"), (1, "9m", "8t")], &["2s", "4f", "6m", "Jt", "Qs"], true);
    night.begin(&["a", "b"], Kind::Shells(25));
    let here = &["a", "b"];
    night.until(here, &|_| call, |r| r.play.as_ref().unwrap().game.hand().unwrap().board().len() == 5);
    night.mv("b", Move::Raise { to: 20 });
    night.mv("a", Move::Fold);
    night.out(here, &|_| shove);
    assert_eq!(night.owed("b")[0].marks, [Mark::StoneFace]);
    assert!(night.owed("a")[0].marks.is_empty());
}

// --------------------------------------------------------- What may be seen

const KEYS_ALLOWED: &str = "word rev later phase left_ms game kind shells late chairs key you real away reaction what n tell reserved \
    table hand step street button blinds level board pots bet turn seats stack folded all_in out cards last raise to end returned \
    amount winners won words five mine seat legal check call ticket settling queued places place pay tusk owed stake of knockouts \
    marks at";

/// Every key in the answer, and every card in it.
fn walk(value: &Value, under: &str, keys: &mut BTreeSet<String>, cards: &mut Vec<u8>) {
    match value {
        Value::Object(map) => {
            for (key, value) in map {
                keys.insert(key.clone());
                walk(value, key, keys, cards);
            }
        }
        // The month's wins are a `board` too, of names and counts.
        Value::Array(list) => {
            let under = if list.iter().any(Value::is_string) { "" } else { under };
            list.iter().for_each(|v| walk(v, under, keys, cards));
        }
        Value::Number(n) if matches!(under, "board" | "cards" | "five") => cards.push(n.as_u64().unwrap() as u8),
        _ => {}
    }
}

/// The cards `viewer` may know now, by the rules.
fn may_know(room: &Room, viewer: &str) -> BTreeSet<u8> {
    let mut known = BTreeSet::new();
    let Some(play) = &room.play else { return known };
    let Some(hand) = play.game.hand() else { return known };
    known.extend(hand.board().iter().map(|c| c.0));
    let live = |i: usize| hand.seat(i).is_some_and(|s| s.live());
    let all_up = hand.live() >= 2 && (hand.is_over() || hand.no_more_betting());
    let alone = hand.live() == 1 && hand.is_over();
    for i in 0..SEATS {
        let cards = holdem::mine(hand, i).cards;
        if room.seats[i].as_ref().is_some_and(|s| s.site == viewer) || (all_up && live(i)) {
            known.extend(cards.iter().map(|c| c.0));
        } else if alone && live(i) {
            known.extend(cards.iter().zip([1, 2]).filter(|(_, bit)| play.chose[i] & bit != 0).map(|(c, _)| c.0));
        }
    }
    known
}

fn check_answer(room: &Room, viewer: &str, now: u64) -> Vec<u8> {
    let answer = room.answer(viewer, now);
    let bytes = serde_json::to_vec(&answer).unwrap();
    let (mut keys, mut cards) = (BTreeSet::new(), Vec::new());
    walk(&serde_json::from_slice(&bytes).unwrap(), "", &mut keys, &mut cards);
    for key in &keys {
        assert!(KEYS_ALLOWED.split_whitespace().any(|k| k == key), "{key}");
    }
    let known = may_know(room, viewer);
    assert!(cards.iter().all(|c| known.contains(c)), "{viewer} sees {cards:?}, knows {known:?}");
    let sitter = room.seats.iter().flatten().find(|s| s.site == viewer);
    assert_eq!(answer.ticket, sitter.map(|s| s.ticket));
    assert!(answer.owed.iter().all(|d| d.ticket == ticket(viewer)));
    bytes
}

const FOUR: [&str; 4] = ["a", "b", "c", "d"];
const THREE: [&str; 3] = ["a", "b", "c"];

/// What a friend does at step `k`: nothing to do with their cards.
fn scripted(a: &Answer, k: usize) -> Move {
    let legal = a.mine.as_ref().unwrap().legal.unwrap();
    let passive = if legal.check { Move::Check } else { Move::Call };
    match (k % 11, legal.raise) {
        (0 | 5, Some((low, _))) => Move::Raise { to: low },
        (3, Some((_, all))) => Move::Raise { to: all },
        (7, _) if !legal.check => Move::Fold,
        _ => passive,
    }
}

/// A shell game of three (a fourth watching) from its start: `steps` things
/// done, each hand dealt from `decks`.
fn replay(decks: &[Vec<u8>], steps: usize) -> (Night, usize) {
    let mut night = Night::new("leak-swap", &FOUR);
    let mut words = shuffle_to(&decks[0]);
    words.push_back(0);
    RIGGED.with(|r| *r.borrow_mut() = words);
    night.begin(&THREE, Kind::Shells(100));
    let mut dealt = 1;
    for k in 0..steps {
        if night.room.play.is_none() {
            return (night, k);
        }
        if matches!(night.room.stage, Stage::Shown { .. }) {
            RIGGED.with(|r| *r.borrow_mut() = shuffle_to(&decks[dealt]));
        }
        match night.turn() {
            Some(key) => {
                let a = night.look(&key);
                night.mv(&key, scripted(&a, k));
            }
            None => night.next(&FOUR),
        }
        dealt = night.room.play.as_ref().map_or(dealt, |p| p.game.hand_no() as usize);
    }
    (night, steps)
}

fn deck_of(seed: u64) -> Vec<u8> {
    let mut rng = Rng::new(seed);
    let mut deck: Vec<u8> = (0..52).collect();
    for i in (1..52).rev() {
        deck.swap(i, rng.below(i as u32 + 1) as usize);
    }
    deck
}

#[test]
fn no_answer_holds_a_card_its_asker_may_not_know() {
    let decks: Vec<Vec<u8>> = (0..400).map(deck_of).collect();
    let (mut whole, mut showdowns, mut runouts) = (false, 0, 0);
    for k in 0.. {
        let (night, done) = replay(&decks, k);
        if let Some(hand) = night.room.play.as_ref().and_then(|p| p.game.hand()) {
            showdowns += u32::from(hand.outcome().is_some_and(|o| o.showdown));
            runouts += u32::from(hand.no_more_betting() && !hand.is_over());
        }
        for viewer in FOUR {
            let bytes = check_answer(&night.room, viewer, night.now);
            // Swap every card this viewer may not know among themselves: the
            // answer is the same to the byte.
            let Some(number) = night.room.play.as_ref().map(|p| p.game.hand_no() as usize) else { continue };
            let known = may_know(&night.room, viewer);
            let deck = &decks[number - 1];
            let mut hidden: Vec<u8> = deck.iter().copied().filter(|c| !known.contains(c)).collect();
            hidden.rotate_left(7);
            let mut hidden = hidden.into_iter();
            let mut swapped = decks.clone();
            swapped[number - 1] = deck.iter().map(|c| if known.contains(c) { *c } else { hidden.next().unwrap() }).collect();
            assert_ne!(swapped[number - 1], decks[number - 1]);
            let (other, _) = replay(&swapped, k);
            assert_eq!(other.room.answer(viewer, other.now), night.room.answer(viewer, night.now), "step {k}, {viewer}");
            assert_eq!(serde_json::to_vec(&other.room.answer(viewer, other.now)).unwrap(), bytes, "step {k}, {viewer}");
        }
        if done < k || (night.room.play.is_none() && k > 0) {
            whole = true;
            break;
        }
    }
    assert!(whole && showdowns > 0 && runouts > 0, "{showdowns} {runouts}");
}

#[test]
fn nor_in_a_game_with_buddies() {
    for seed in 0..6 {
        let mut night = Night::new(&format!("leak-chips-{seed}"), &["a", "b", "c", "d"]);
        NEXT.set(seed * 977);
        night.begin(&["a", "b"], CHIPS);
        let mut k = 0;
        while night.room.play.is_some() {
            for viewer in ["a", "b"] {
                check_answer(&night.room, viewer, night.now);
            }
            // `c` and `d` have buddies playing: they watch with the rest.
            for viewer in ["c", "d"] {
                check_answer(&night.room, viewer, night.now);
            }
            match night.turn() {
                Some(key) => {
                    let a = night.look(&key);
                    night.mv(&key, scripted(&a, k));
                }
                None => night.next(&["a", "b"]),
            }
            k += 1;
            assert!(k < 20_000);
        }
    }
}

/// A chips game of two friends, buddies in the other two seats, from its
/// start: `steps` things done, each hand dealt from `decks`.
fn with_buddies(decks: &[Vec<u8>], steps: usize) -> Night {
    let mut night = Night::new("leak-buddies", &FOUR);
    RIGGED.with(|r| *r.borrow_mut() = shuffle_to(&decks[0]));
    night.begin(&["a", "b"], CHIPS);
    let mut dealt = 1;
    for k in 0..steps {
        if night.room.play.is_none() {
            break;
        }
        if matches!(night.room.stage, Stage::Shown { .. }) {
            RIGGED.with(|r| *r.borrow_mut() = shuffle_to(&decks[dealt]));
        }
        match night.turn() {
            Some(key) => {
                let a = night.look(&key);
                night.mv(&key, scripted(&a, k));
            }
            None => night.next(&["a", "b"]),
        }
        dealt = night.room.play.as_ref().map_or(dealt, |p| p.game.hand_no() as usize);
    }
    night
}

fn answers(night: &Night) -> Vec<String> {
    FOUR.iter().map(|viewer| serde_json::to_string(&night.room.answer(viewer, night.now)).unwrap()).collect()
}

/// `deck` with the cards at `places` moved one place around among themselves.
fn turned(deck: &[u8], places: &[usize]) -> Vec<u8> {
    let mut other = deck.to_vec();
    for (i, &at) in places.iter().enumerate() {
        other[at] = deck[places[(i + 1) % places.len()]];
    }
    other
}

#[test]
fn with_buddies_no_answer_depends_on_an_undealt_card() {
    for seed in 0..4u64 {
        let decks: Vec<Vec<u8>> = (0..40).map(|i| deck_of(seed * 100 + i)).collect();
        let mut swapped_board = 0;
        for k in 0..400 {
            let night = with_buddies(&decks, k);
            let Some((number, hand)) = night.room.play.as_ref().and_then(|p| Some((p.game.hand_no() as usize, p.game.hand()?))) else { break };
            if number > 3 {
                break;
            }
            let taken = (0..SEATS).filter(|&i| hand.seat(i).is_some_and(|s| s.in_hand)).count();
            // Past the hole cards: what is not on the board yet.
            let places: Vec<usize> = (2 * taken + hand.board().len()..52).collect();
            swapped_board += usize::from(hand.board().len() < 5);
            let mut other = decks.clone();
            other[number - 1] = turned(&decks[number - 1], &places);
            assert_eq!(answers(&with_buddies(&other, k)), answers(&night), "seed {seed}, step {k}");
        }
        assert!(swapped_board > 0);
    }
}

#[test]
fn until_a_buddy_moves_no_answer_depends_on_its_cards() {
    let (mut checked, mut thinking) = (0, 0);
    for seed in 0..24u64 {
        let decks: Vec<Vec<u8>> = vec![deck_of(seed + 500)];
        for k in 0..200 {
            let night = with_buddies(&decks, k);
            let Some(play) = night.room.play.as_ref().filter(|p| p.game.hand_no() == 1) else { break };
            let hand = play.game.hand().unwrap();
            // Two rounds from the left of the button.
            let button = play.game.button();
            let dealt: Vec<usize> = (1..=SEATS).map(|d| (button + d) % SEATS).filter(|&i| hand.seat(i).is_some_and(|s| s.in_hand)).collect();
            let places: Vec<usize> = (0..2 * dealt.len()).filter(|&p| night.room.seats[dealt[p % dealt.len()]].is_none()).collect();
            assert_eq!(places.len(), 4);
            let other = vec![turned(&decks[0], &places)];
            assert_eq!(answers(&with_buddies(&other, k)), answers(&night), "seed {seed}, step {k}");
            checked += 1;
            // Its turn now: the answers above held its thinking time. The
            // next thing done is its move.
            if hand.turn().is_some_and(|seat| night.room.seats[seat].is_none()) && matches!(night.room.stage, Stage::Acting { .. }) {
                assert!(night.room.answer("a", night.now).left_ms > 0);
                thinking += 1;
                break;
            }
        }
    }
    assert!(checked > 24 && thinking > 12, "{checked} {thinking}");
}

/// The dues are shared with the pot's ledger now: the file is as it was.
#[test]
fn a_ledger_written_before_reads_and_writes_the_same() {
    let written = r#"{
  "dues": {
    "a": [
      {
        "ticket": 97000,
        "game": 7,
        "kind": {
          "shells": 50
        },
        "stake": 50,
        "pay": 100,
        "place": 1,
        "of": 2,
        "real": 2,
        "knockouts": 1,
        "at": 1800000000
      }
    ]
  },
  "paid": {
    "day": 20833,
    "counts": {
      "a": 1
    }
  },
  "month": 202701,
  "wins": {
    "a": 2
  },
  "tusk": null
}"#;
    let dir = Dir::new("kept");
    fs::write(dir.0.join("holdem.json"), written).unwrap();
    let ledger = Ledger::open(&dir.0).unwrap();
    assert_eq!((ledger.dues["a"][0].pay, ledger.wins["a"]), (100, 2));
    ledger.save(&dir.0).unwrap();
    assert_eq!(fs::read_to_string(dir.0.join("holdem.json")).unwrap(), written);
}

//! What goes wrong on the way, one by one, and then all of it at random
//! against the site's real table.

use std::{
    cell::Cell,
    collections::{BTreeMap, BTreeSet},
    fs,
    path::PathBuf,
};

use banada_admin::holdem::{Friends, Pal, Room};
use banada_core::{
    buddy::Temper,
    holdem::{Ask, Move, Rng},
};

use super::*;
use crate::games::economy::{walrus, walrus_would_help};

const NOW: u64 = 1_800_000_000;
const SHELLS: Kind = Kind::Shells(50);

fn purse(shells: u32) -> IglooSave {
    IglooSave { shells, ..IglooSave::default() }
}

/// A purse with a seat at a 50-shell game bought (ticket 7).
fn seated() -> IglooSave {
    let mut save = purse(200);
    assert!(buy(&mut save, 7, 1, SHELLS, NOW));
    save
}

fn answer() -> Answer {
    Answer { word: Word::Ok, game: 1, ..Answer::default() }
}

fn due(ticket: u64, kind: Kind, pay: u32) -> Due {
    Due { ticket, game: 1, kind, stake: stake(kind), pay, place: 1, of: 2, real: 2, knockouts: 0, marks: vec![], at: NOW }
}

fn owed(due: Due) -> Answer {
    Answer { owed: vec![due], ..answer() }
}

fn with_ticket(ticket: u64) -> Answer {
    Answer { ticket: Some(ticket), ..answer() }
}

/// What the purse holds and what is the player's.
fn money(save: &IglooSave) -> (u32, u32) {
    (save.shells, save.total())
}

/// The same answer again changes nothing.
fn again(save: &mut IglooSave, answer: &Answer) {
    let before = save.clone();
    heard(save, answer, true, NOW);
    assert_eq!(*save, before);
}

#[test]
fn a_seat_leaves_the_purse_but_stays_the_players() {
    let mut save = seated();
    assert_eq!(money(&save), (150, 200));
    assert!(!buy(&mut save, 8, 1, SHELLS, NOW), "one at a time");
    assert_eq!(save.shown(), 150);
    undo(&mut save, 8);
    assert_eq!(money(&save), (150, 200), "not that one");
    undo(&mut save, 7);
    assert_eq!((money(&save), save.poker.hold), ((200, 200), None));
    assert!(!buy(&mut purse(24), 1, 1, Kind::Shells(25), NOW), "can't afford it");
    assert!(!buy(&mut purse(500), 1, 1, Kind::Shells(30), NOW), "no such buy-in");
    assert!(!buy(&mut purse(500), 0, 1, SHELLS, NOW), "no ticket");
    // A chips game costs nothing and still has its ticket.
    let mut save = purse(0);
    assert!(buy(&mut save, 3, 1, Kind::Chips, NOW));
    assert_eq!((money(&save), save.poker.hold.map(|h| h.shells)), ((0, 0), Some(0)));
}

#[test]
fn a_restart_or_a_game_that_never_starts_gives_it_back() {
    // The site started over, the lobby was left, or a late seat was refused:
    // the ticket is gone either way.
    for gone in [answer(), with_ticket(99), Answer { game: 5, phase: Phase::Acting, ..answer() }] {
        let mut save = seated();
        assert!(heard(&mut save, &gone, true, NOW).is_empty());
        assert_eq!((money(&save), save.poker.hold, &save.poker.returned), ((200, 200), None, &vec![(7, 50)]));
        again(&mut save, &gone);
    }
    // Not while the post may still be on its way, nor from an answer this
    // app can't read.
    for (quiet, sure) in [(answer(), false), (Answer { phase: Phase::Unknown, ..answer() }, true)] {
        let mut save = seated();
        heard(&mut save, &quiet, sure, NOW);
        assert_eq!(money(&save), (150, 200));
    }
}

#[test]
fn leaving_mid_game_keeps_the_hold_until_the_end() {
    let mut save = seated();
    let playing = Answer { phase: Phase::Acting, ..with_ticket(7) };
    heard(&mut save, &playing, true, NOW);
    again(&mut save, &playing);
    assert_eq!(money(&save), (150, 200));
    // Its seat played by itself and came second of four.
    let end = owed(Due { place: 2, of: 4, real: 4, ..due(7, SHELLS, 70) });
    assert_eq!(heard(&mut save, &end, true, NOW), [7]);
    assert_eq!((money(&save), save.poker.hold, &save.poker.done), ((220, 220), None, &vec![7]));
    again(&mut save, &end);
}

#[test]
fn a_due_waits_for_a_pc_that_was_off() {
    let mut save = seated();
    let end = owed(due(7, SHELLS, 100));
    // Weeks later, and not even a sure answer.
    assert_eq!(heard(&mut save, &end, false, NOW + 40 * 86_400), [7]);
    assert_eq!(money(&save), (250, 250));
    again(&mut save, &end);
}

#[test]
fn a_lost_post_comes_back_and_a_late_one_is_still_counted() {
    for (pay, after) in [(0, 150), (100, 250)] {
        let mut save = seated();
        heard(&mut save, &answer(), true, NOW);
        assert_eq!(money(&save), (200, 200));
        // It arrived after all, and the game was played.
        let playing = with_ticket(7);
        again(&mut save, &playing);
        let end = owed(due(7, SHELLS, pay));
        assert_eq!(heard(&mut save, &end, true, NOW), [7]);
        assert_eq!((money(&save), &save.poker.returned, &save.poker.done), ((after, after), &vec![], &vec![7]));
        again(&mut save, &end);
    }
    // The shells were spent meanwhile: never below nothing.
    let mut save = seated();
    heard(&mut save, &answer(), true, NOW);
    save.shells = 10;
    heard(&mut save, &owed(due(7, SHELLS, 0)), true, NOW);
    assert_eq!(money(&save), (0, 0));
}

#[test]
fn of_two_pcs_the_one_the_site_took_is_paid() {
    let (mut first, mut second) = (seated(), purse(200));
    assert!(buy(&mut second, 8, 1, SHELLS, NOW));
    let playing = with_ticket(7);
    heard(&mut first, &playing, true, NOW);
    heard(&mut second, &playing, true, NOW);
    assert_eq!((money(&first), money(&second)), ((150, 200), (200, 200)));
    let end = owed(due(7, SHELLS, 100));
    assert_eq!(heard(&mut first, &end, true, NOW), [7]);
    assert!(heard(&mut second, &end, true, NOW).is_empty(), "another PC's");
    assert_eq!((money(&first), money(&second)), ((250, 250), (200, 200)));
}

#[test]
fn a_crash_before_got_pays_once() {
    let mut save = seated();
    let end = owed(due(7, SHELLS, 100));
    heard(&mut save, &end, true, NOW);
    let mut kept: IglooSave = serde_json::from_slice(&serde_json::to_vec(&save).unwrap()).unwrap();
    assert_eq!(heard(&mut kept, &end, true, NOW), [7], "said again");
    assert_eq!(money(&kept), (250, 250));
}

#[test]
fn an_impossible_sum_is_not_paid() {
    let wrong = [
        due(7, SHELLS, 301),
        Due { stake: 25, ..due(7, SHELLS, 100) },
        due(7, Kind::Shells(100), 100),
        due(7, Kind::Chips, 40),
        Due { kind: Kind::Shells(30), ..due(7, SHELLS, 60) },
    ];
    for bad in wrong {
        let mut save = seated();
        assert_eq!(heard(&mut save, &owed(bad.clone()), true, NOW), [7], "{bad:?}");
        assert_eq!((money(&save), save.poker.finished), ((200, 200), false), "{bad:?}");
        again(&mut save, &owed(bad));
    }
    let mut save = purse(10);
    buy(&mut save, 3, 1, Kind::Chips, NOW);
    heard(&mut save, &owed(due(3, Kind::Chips, 66)), true, NOW);
    assert_eq!(money(&save), (10, 10));
}

#[test]
fn a_full_disk_on_the_site_keeps_the_hold() {
    let mut save = seated();
    let settling = Answer { phase: Phase::Shown, settling: true, ..with_ticket(7) };
    heard(&mut save, &settling, true, NOW);
    again(&mut save, &settling);
    assert_eq!(money(&save), (150, 200));
}

#[test]
fn a_day_of_silence_gives_it_back_and_the_game_is_still_counted() {
    let mut save = seated();
    assert_eq!(give_up(&mut save, NOW + SILENT_SECS - 1), 0);
    // Being heard from moves the day on.
    heard(&mut save, &with_ticket(7), true, NOW + 7200);
    assert_eq!(give_up(&mut save, NOW + SILENT_SECS), 0);
    assert_eq!(give_up(&mut save, NOW + 7200 + SILENT_SECS), 50);
    assert_eq!((money(&save), give_up(&mut save, NOW + 10 * SILENT_SECS)), ((200, 200), 0));
    assert_eq!(heard(&mut save, &owed(due(7, SHELLS, 100)), true, NOW), [7]);
    assert_eq!(money(&save), (250, 250));
    again(&mut save, &owed(due(7, SHELLS, 100)));
}

#[test]
fn signed_in_as_somebody_else_it_comes_back_and_is_put_right_later() {
    let mut save = seated();
    // The other account's table knows nothing of the ticket.
    heard(&mut save, &answer(), true, NOW);
    assert_eq!(money(&save), (200, 200));
    heard(&mut save, &owed(due(7, SHELLS, 0)), true, NOW);
    assert_eq!(money(&save), (150, 150));
    again(&mut save, &owed(due(7, SHELLS, 0)));
}

#[test]
fn the_buddy_wipe_keeps_what_is_owed_and_a_clean_one_only_what_was_paid() {
    let dir = std::env::temp_dir().join(format!("banada-holdem-wipe-{}", std::process::id()));
    for everything in [false, true] {
        let mut igloo = crate::games::save::Igloo::open(Some(dir.clone()), "me");
        igloo.update(|s| {
            *s = seated();
            s.poker.done = vec![1];
            s.poker.returned = vec![(2, 25)];
            s.poker.shark = true;
        });
        igloo.wipe(everything);
        let save = igloo.get();
        let poker = &save.poker;
        assert_eq!((&poker.done, poker.shark), (&vec![1], false));
        if everything {
            assert_eq!((poker.hold, poker.returned.len(), save.total()), (None, 0, 0));
        } else {
            assert_eq!((poker.hold.map(|h| h.ticket), &poker.returned, money(save)), (Some(7), &vec![(2, 25)], (150, 200)));
        }
    }
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn the_walrus_is_no_way_to_buy_in() {
    let mut save = purse(10);
    assert!(walrus(&mut save));
    assert_eq!(save.shells, WALRUS_TO);
    assert!(!can_buy(&save, Kind::Shells(25)) && can_buy(&save, Kind::Chips));
    save.shells = WALRUS_TO + 25;
    assert!(can_buy(&save, Kind::Shells(25)) && !can_buy(&save, SHELLS));
    // And while shells are held he keeps his.
    let mut save = purse(50);
    assert!(buy(&mut save, 7, 1, SHELLS, NOW));
    assert!(!walrus_would_help(&save));
    let mut save = purse(0);
    assert!(buy(&mut save, 7, 1, Kind::Chips, NOW));
    assert!(walrus_would_help(&save));
}

#[test]
fn feats_come_with_what_a_game_owes() {
    let mut save = seated();
    heard(&mut save, &owed(Due { real: 3, marks: vec![Mark::StoneFace, Mark::NorthernLights], ..due(7, SHELLS, 150) }), true, NOW);
    assert!(save.poker.finished && save.poker.shark && save.poker.stone_face && save.poker.northern);
    let mut save = seated();
    heard(&mut save, &owed(due(7, SHELLS, 100)), true, NOW);
    assert!(save.poker.finished && !save.poker.shark);
}

// ------------------------------------------------- Everything at random ---

thread_local! {
    static DICE: Cell<u64> = const { Cell::new(1) };
}

fn dice() -> Option<u64> {
    DICE.set(DICE.get() + 1);
    Some(Rng::new(DICE.get()).next_u64())
}

/// One PC of one friend.
struct Pc {
    friend: &'static str,
    save: IglooSave,
}

struct World {
    room: Room,
    dir: PathBuf,
    now: u64,
    pcs: Vec<Pc>,
    /// Posts that are still on their way: the friend and what they asked.
    late: Vec<(&'static str, Ask)>,
    /// The games the Walrus or a pot paid, and what the Walrus gave in all.
    games: BTreeSet<u64>,
    walrus: u64,
    seen: BTreeMap<&'static str, u32>,
    dice: Rng,
    tickets: u64,
}

const FRIENDS: [&str; 5] = ["ann", "bo", "cy", "dee", "eve"];
const EACH: u32 = 100_000;

fn friends() -> Friends {
    FRIENDS.iter().enumerate().map(|(i, k)| ((*k).to_owned(), Pal { key: format!("key-{k}"), temper: Temper::ALL[i % 5], skill: (i % 4) as u8 })).collect()
}

impl World {
    fn new(seed: u64) -> World {
        let dir = std::env::temp_dir().join(format!("banada-holdem-random-{seed}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        DICE.set(seed << 32);
        let now = NOW * 1000;
        let mut room = Room::new(&dir, now, dice, |s| s);
        room.set_friends(friends());
        // Ann and Bo have two PCs each.
        let pcs = ["ann", "bo", "cy", "dee", "eve", "ann", "bo"].iter().map(|&friend| Pc { friend, save: purse(EACH) }).collect();
        World { room, dir, now, pcs, late: Vec::new(), games: BTreeSet::new(), walrus: 0, seen: BTreeMap::new(), dice: Rng::new(seed), tickets: 1 }
    }

    fn roll(&mut self, n: u32) -> u32 {
        self.dice.below(n)
    }

    /// The site takes `ask` from `friend`, and answers.
    fn ask(&mut self, friend: &'static str, ask: Ask) -> Answer {
        self.room.takeover(friend, friend);
        self.room.tick(self.now);
        self.room.heard(friend, self.now);
        self.room.act(friend, ask, self.now);
        self.room.tick(self.now);
        let answer = self.room.answer(friend, self.now);
        if let Some(end) = answer.last.as_ref().filter(|e| self.games.insert(e.game)) {
            let paid: u64 = end.places.iter().filter(|p| p.real).map(|p| u64::from(p.pay)).sum();
            match end.kind {
                Some(Kind::Chips) => {
                    self.walrus += paid;
                    *self.seen.entry("chips").or_default() += 1;
                }
                Some(Kind::Shells(n)) => {
                    assert_eq!(paid, u64::from(n) * end.places.len() as u64, "a pot is shared out whole");
                    *self.seen.entry("shells").or_default() += 1;
                }
                None => panic!("a game with no kind"),
            }
        }
        answer
    }

    /// PC `i` hears `answer`; `crash`: it dies before saying `got`.
    fn hear(&mut self, i: usize, answer: &Answer, sure: bool, crash: bool) {
        let now = self.now / 1000;
        let got = heard(&mut self.pcs[i].save, answer, sure, now);
        let friend = self.pcs[i].friend;
        if !crash {
            for ticket in got {
                self.ask(friend, Ask::Got { ticket });
            }
        }
    }

    fn look(&mut self, i: usize, crash: bool) -> Answer {
        let friend = self.pcs[i].friend;
        let answer = self.ask(friend, Ask::Look);
        // A post still on its way makes an answer unsure.
        let sure = !self.late.iter().any(|l| l.0 == friend);
        self.hear(i, &answer, sure, crash);
        answer
    }

    fn sit(&mut self, i: usize) {
        let answer = self.look(i, false);
        if !(answer.phase == Phase::Lobby && !answer.settling || answer.late) {
            return;
        }
        let kind = answer.kind.unwrap_or_else(|| [Kind::Chips, Kind::Chips, Kind::Shells(25), SHELLS, Kind::Shells(100)][self.roll(5) as usize]);
        self.tickets += 1;
        let (ticket, now) = (self.tickets, self.now / 1000);
        if !buy(&mut self.pcs[i].save, ticket, answer.game, kind, now) {
            return;
        }
        let (friend, ask) = (self.pcs[i].friend, Ask::Sit { game: answer.game, ticket, kind, seat: None });
        match self.roll(10) {
            0 => *self.seen.entry("lost").or_default() += 1,
            1 => {
                *self.seen.entry("late").or_default() += 1;
                self.late.push((friend, ask));
            }
            _ => {
                let answer = self.ask(friend, ask);
                self.hear(i, &answer, true, false);
            }
        }
    }

    fn arrive(&mut self) {
        if self.late.is_empty() {
            return;
        }
        let i = self.roll(self.late.len() as u32) as usize;
        let (friend, ask) = self.late.remove(i);
        self.ask(friend, ask);
    }

    /// Whoever's turn it is plays, or time goes on.
    fn play(&mut self) {
        for friend in FRIENDS {
            let answer = self.room.answer(friend, self.now);
            let (Some(table), Some(mine)) = (&answer.table, &answer.mine) else { continue };
            let Some(legal) = mine.legal else { continue };
            let play = match self.roll(6) {
                0 => legal.raise.map(|r| Move::Raise { to: r.1 }),
                1 => legal.raise.map(|r| Move::Raise { to: r.0 }),
                2 if !legal.check => Some(Move::Fold),
                _ => None,
            };
            let play = play.unwrap_or(if legal.check { Move::Check } else { Move::Call });
            let ask = Ask::Move { game: answer.game, hand: table.hand, step: table.step, play };
            self.ask(friend, ask);
            return;
        }
        self.wait();
    }

    fn wait(&mut self) {
        self.now = self.room.next_due().map_or(self.now + 1000, |d| d.clamp(self.now + 1, self.now + 30_000));
        self.room.tick(self.now);
    }

    fn restart(&mut self) {
        self.now += 5000;
        self.room = Room::new(&self.dir, self.now, dice, |s| s);
        self.room.set_friends(friends());
        *self.seen.entry("restarts").or_default() += 1;
    }

    fn event(&mut self) {
        let i = self.roll(self.pcs.len() as u32) as usize;
        match self.roll(1000) {
            0..=379 => self.play(),
            380..=559 => self.wait(),
            560..=709 => self.sit(i),
            710..=849 => {
                let crash = self.roll(8) == 0;
                self.look(i, crash);
            }
            850..=919 => self.arrive(),
            920..=949 => {
                let friend = self.pcs[i].friend;
                let ask = if self.roll(2) == 0 { Ask::Leave } else { Ask::Back };
                self.ask(friend, ask);
            }
            950..=979 => {
                let friend = self.pcs[i].friend;
                let game = self.room.answer(friend, self.now).game;
                self.ask(friend, Ask::Deal { game });
            }
            980..=996 => {
                // Its PC heard nothing for a day.
                let now = self.now / 1000 + SILENT_SECS;
                if give_up(&mut self.pcs[i].save, now) > 0 {
                    *self.seen.entry("given back").or_default() += 1;
                }
            }
            _ => self.restart(),
        }
    }

    /// Everything on its way arrives, every game ends, every PC hears.
    fn settle(&mut self) {
        while !self.late.is_empty() {
            self.arrive();
        }
        for _ in 0..100_000 {
            let done = self.room.answer("ann", self.now).table.is_none() && self.pcs.iter().all(|p| p.save.poker.hold.is_none());
            if done {
                break;
            }
            // Keep everybody there, so the lobby's seats go and games end.
            for friend in FRIENDS {
                self.ask(friend, Ask::Leave);
            }
            self.wait();
            for i in 0..self.pcs.len() {
                self.look(i, false);
            }
        }
        for i in 0..self.pcs.len() {
            self.look(i, false);
        }
    }
}

#[test]
fn whatever_happens_shells_only_change_by_what_the_walrus_pays() {
    let mut seen: BTreeMap<&str, u32> = BTreeMap::new();
    let (mut given, mut events) = (0, 0);
    for seed in [3, 11, 29, 71] {
        let mut world = World::new(seed);
        for _ in 0..1500 {
            world.event();
            events += 1;
        }
        world.settle();
        assert!(world.pcs.iter().all(|p| p.save.poker.hold.is_none()), "seed {seed}: something is still held");
        let total: u64 = world.pcs.iter().map(|p| u64::from(p.save.total())).sum();
        assert_eq!(total, u64::from(EACH) * world.pcs.len() as u64 + world.walrus, "seed {seed}");
        given += world.walrus;
        for (what, n) in world.seen {
            *seen.entry(what).or_default() += n;
        }
        let _ = fs::remove_dir_all(&world.dir);
    }
    assert!(events >= 5000);
    // It did happen.
    println!("{seen:?}, the Walrus gave {given}");
    for what in ["chips", "shells", "lost", "late", "restarts", "given back"] {
        assert!(seen.get(what).is_some_and(|&n| n > 0), "{what}: {seen:?}");
    }
    assert!(given > 0);
}

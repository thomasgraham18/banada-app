//! Everything at random: PCs running the page's own `poll`, over its own
//! transport, against the site's real table. Questions reach the site late, out
//! of order or not at all; answers come back stale or are lost; purses are
//! small; ledgers and saves fail; PCs crash and sign in as somebody else.

use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::{Path, PathBuf},
    sync::{
        mpsc::{self, Receiver, Sender},
        Arc, Mutex,
    },
};

use banada_admin::holdem::{Friends as Pals, Pal, Room};
use banada_core::{
    buddy::Temper,
    holdem::{Move, Rng},
};

use super::*;
use crate::{
    games::{
        economy::{holdem::SILENT_SECS, pot},
        save::IglooSave,
    },
    services::holdem::{Problem, Service},
};

type Question = Result<Option<u64>, Ask>;
type Said = Result<Answer, Problem>;

/// The friends; `pc7` is a PC nobody has signed in on yet.
const FRIENDS: [&str; 7] = ["ann", "bo", "cy", "dee", "eve", "fay", "pc7"];
/// Each PC's install id and whom it starts as. Ann and Bo have two.
const PCS: [(&str, &str); 8] = [
    ("pc0", "ann"),
    ("pc1", "bo"),
    ("pc2", "cy"),
    ("pc3", "dee"),
    ("pc4", "eve"),
    ("pc5", "ann"),
    ("pc6", "bo"),
    ("pc7", "pc7"),
];

thread_local! {
    static DICE: std::cell::Cell<u64> = const { std::cell::Cell::new(1) };
}

fn dice() -> Option<u64> {
    DICE.set(DICE.get() + 1);
    Some(Rng::new(DICE.get()).next_u64())
}

fn pals() -> Pals {
    FRIENDS
        .iter()
        .enumerate()
        .map(|(i, k)| {
            (
                (*k).to_owned(),
                Pal {
                    key: format!("key-{k}"),
                    temper: Temper::ALL[i % 5],
                    skill: (i % 4) as u8,
                },
            )
        })
        .collect()
}

struct Pc {
    id: &'static str,
    account: &'static str,
    dir: PathBuf,
    side: FriendsSide,
    igloo: Igloo,
    /// Questions taken off its transport so far.
    seen: u64,
    /// Up at each crash: what was on its way is nobody's then.
    life: u32,
    /// Its saves fail.
    full: bool,
}

/// A question on its way, or its answer.
struct Wire {
    pc: usize,
    life: u32,
    number: u64,
    account: &'static str,
    question: Question,
    reply: Sender<Said>,
    answer: Option<Answer>,
}

struct World {
    room: Room,
    dir: PathBuf,
    now: u64,
    ctx: egui::Context,
    settings: SettingsStore,
    notes: Notifications,
    pcs: Vec<Pc>,
    up: Sender<(usize, Question, Sender<Said>)>,
    asked: Receiver<(usize, Question, Sender<Said>)>,
    wires: Vec<Wire>,
    /// Posts their PC has given up on that may still arrive.
    late: Vec<(usize, &'static str, Ask)>,
    games: BTreeSet<u64>,
    walrus: u64,
    /// What trophy seats and the day's limit left the shells away from the
    /// pots' own sums.
    skew: i64,
    count: BTreeMap<&'static str, u32>,
    dice: Rng,
}

fn transport(pc: usize, up: &Sender<(usize, Question, Sender<Said>)>) -> FriendsSide {
    let up = Mutex::new(up.clone());
    let service = Service::fake(Arc::new(move |question| {
        let (reply, answer) = mpsc::channel();
        let _ = up.lock().unwrap().send((pc, question, reply));
        answer.recv().unwrap_or(Err(Problem::Trouble))
    }));
    FriendsSide {
        service,
        ..FriendsSide::default()
    }
}

/// Make the folder unwritable by putting a file where it was, or back.
fn set_full(dir: &Path, full: bool) {
    let aside = dir.with_extension("aside");
    if full {
        fs::rename(dir, &aside).unwrap();
        fs::write(dir, "in the way").unwrap();
    } else {
        fs::remove_file(dir).unwrap();
        fs::rename(&aside, dir).unwrap();
    }
}

/// What is the player's, less what a lost seat still costs.
fn net(save: &IglooSave) -> i64 {
    i64::from(save.total().up_to_u32()) - i64::from(save.poker.owes.up_to_u32())
}

impl World {
    fn new(seed: u64) -> World {
        let dir = std::env::temp_dir().join(format!(
            "banada-holdem-random-{seed}-{}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        DICE.set(seed << 32);
        let now = 1_800_000_000_000;
        let mut room = Room::new(dir.join("site"), now, dice, |s| s).unwrap();
        room.set_friends(pals());
        let (up, asked) = mpsc::channel();
        let mut dice = Rng::new(seed);
        let pcs = PCS
            .iter()
            .enumerate()
            .map(|(i, &(id, account))| {
                let dir = dir.join(id);
                fs::create_dir_all(&dir).unwrap();
                let mut igloo = Igloo::open(Some(dir.clone()), id);
                igloo.update(|s| s.shells = (60 + dice.below(100)).into());
                Pc {
                    id,
                    account,
                    dir,
                    side: transport(i, &up),
                    igloo,
                    seen: 0,
                    life: 0,
                    full: false,
                }
            })
            .collect();
        let ctx = egui::Context::default();
        let settings = crate::shell::games::tests::settings();
        World {
            room,
            dir,
            now,
            ctx,
            settings,
            notes: Notifications::default(),
            pcs,
            up,
            asked,
            wires: Vec::new(),
            late: Vec::new(),
            games: BTreeSet::new(),
            walrus: 0,
            skew: 0,
            count: BTreeMap::new(),
            dice,
        }
    }

    fn roll(&mut self, n: u32) -> u32 {
        self.dice.below(n)
    }

    fn saw(&mut self, what: &'static str) {
        *self.count.entry(what).or_default() += 1;
    }

    fn total(&self) -> i64 {
        self.pcs.iter().map(|p| net(p.igloo.get())).sum()
    }

    /// The site takes `ask` from the PC `pc`, signed in as `account`.
    fn site(&mut self, account: &'static str, pc: &'static str, ask: Ask) -> Answer {
        self.room.takeover(account, pc);
        self.room.tick(self.now);
        self.room.heard(account, self.now);
        self.room.act(account, ask, self.now);
        self.room.tick(self.now);
        self.note_end();
        self.room.answer(account, self.now)
    }

    /// Count the game that ended last, once. The site remembers it only until
    /// the next one ends or it restarts, so this is asked after every step
    /// that can end a game: the Walrus's prizes are counted from here.
    fn note_end(&mut self) {
        let answer = self.room.answer(FRIENDS[0], self.now);
        if let Some(end) = answer.last.as_ref().filter(|e| self.games.insert(e.game)) {
            let paid: u64 = end
                .places
                .iter()
                .filter(|p| p.real)
                .map(|p| u64::from(p.pay))
                .sum();
            match end.kind {
                Some(Kind::Chips) => {
                    self.walrus += paid;
                    self.saw("chips");
                }
                Some(Kind::Shells(n)) => {
                    assert_eq!(
                        paid,
                        u64::from(n) * end.places.len() as u64,
                        "a pot is shared out whole"
                    );
                    self.saw("shells");
                }
                None => panic!("a game with no kind"),
            }
        }
    }

    /// Take what PC `i` has just sent off its transport.
    fn collect(&mut self, i: usize) {
        let new = self.pcs[i].side.service.sent() - self.pcs[i].seen;
        let mut sent: Vec<_> = (0..new).map(|_| self.asked.recv().unwrap()).collect();
        // Sent in one frame, the post is the first.
        sent.sort_by_key(|s| s.1.is_ok());
        for (pc, question, reply) in sent {
            assert_eq!(pc, i);
            self.pcs[i].seen += 1;
            let (life, number, account) = (self.pcs[i].life, self.pcs[i].seen, self.pcs[i].account);
            self.wires.push(Wire {
                pc,
                life,
                number,
                account,
                question,
                reply,
                answer: None,
            });
        }
    }

    /// One frame of PC `i`. Nothing but a game written down changes what is
    /// the player's.
    fn frame(&mut self, i: usize) {
        let before = self.pcs[i].igloo.get().clone();
        let pc = &mut self.pcs[i];
        pc.side.poll(&self.ctx, &mut pc.igloo, &mut self.notes);
        let after = pc.igloo.get().clone();
        self.account(i, &before, &after);
        self.collect(i);
    }

    fn account(&mut self, i: usize, before: &IglooSave, after: &IglooSave) {
        let owed = self.pcs[i]
            .side
            .service
            .answer()
            .map_or_else(Vec::new, |a| a.owed.clone());
        // What each settled seat should move, by the rules. A seat for the
        // trophy moves nothing, and a win stops at the day's limit.
        let (mut should, mut won, mut skew) = (0, 0, 0);
        for ticket in after
            .poker
            .done
            .iter()
            .filter(|t| !before.poker.done.contains(t))
        {
            let due = owed
                .iter()
                .find(|d| d.ticket == *ticket)
                .expect("settled by what was owed");
            let hold = before
                .poker
                .hold
                .filter(|h| h.ticket == *ticket)
                .map(|h| (h.unit, h.free));
            let back = before
                .poker
                .returned
                .iter()
                .find(|r| r.ticket == *ticket)
                .map(|r| (r.unit, r.free));
            let (unit, free) = hold.or(back).expect("a seat of this PC's");
            assert!(unit <= 1u32, "these villages bet one shell a chip");
            let due_to = i64::from(due.pay) - i64::from(due.stake);
            let moves = if due.stake == 0 {
                due_to
            } else if free {
                self.saw("trophy");
                0
            } else if due_to > 0 {
                let room = i64::from(pot::room_for(before, due.stake, unit).up_to_u32()) - won;
                if due_to > room {
                    self.saw("cut");
                }
                won += due_to.min(room);
                due_to.min(room)
            } else {
                due_to
            };
            should += moves;
            skew += moves - due_to;
        }
        assert_eq!(net(after), net(before) + should, "{before:?} {after:?}");
        self.skew += skew;
        if after.poker.owes > before.poker.owes {
            self.saw("owed");
        }
    }

    /// Frames until nothing of PC `i`'s waits for its disk.
    fn run(&mut self, i: usize) {
        loop {
            while !self.pcs[i].igloo.settled() {
                std::thread::yield_now();
            }
            self.frame(i);
            let pc = &mut self.pcs[i];
            if pc.side.pending.is_none() && (pc.side.tell.is_empty() || !pc.igloo.kept()) {
                break;
            }
        }
    }

    /// The site gets to the question on wire `w`.
    fn reach(&mut self, w: usize) {
        if self.wires[w].answer.is_some() {
            return;
        }
        let (pc, account, question) = (
            self.wires[w].pc,
            self.wires[w].account,
            self.wires[w].question,
        );
        let ask = question.err().unwrap_or(Ask::Look);
        let answer = self.site(account, self.pcs[pc].id, ask);
        self.wires[w].answer = Some(answer);
    }

    /// Wire `w` comes back to its PC: with the answer, or without one.
    fn back(&mut self, w: usize, lost: bool) {
        let wire = self.wires.remove(w);
        let said = match wire.answer {
            Some(answer) if !lost => Ok(answer),
            answer => {
                if let (None, Err(ask)) = (answer, wire.question) {
                    self.late.push((wire.pc, wire.account, ask));
                }
                Err(Problem::SiteOff)
            }
        };
        let _ = wire.reply.send(said);
        if wire.life != self.pcs[wire.pc].life {
            return;
        }
        while self.pcs[wire.pc].side.service.waiting_on(wire.number) {
            self.frame(wire.pc);
            std::thread::yield_now();
        }
        self.run(wire.pc);
    }

    fn open(&mut self, i: usize) {
        let pc = &mut self.pcs[i];
        pc.side.open = true;
        // As `show` does on coming back.
        if pc.side.left && pc.side.free() {
            pc.side.left = false;
            if pc
                .side
                .service
                .answer()
                .and_then(mine_of)
                .is_some_and(|(_, c)| c.away)
            {
                pc.side.service.send(Ask::Back);
            }
        }
        pc.side.service.retry();
        self.run(i);
    }

    fn close(&mut self, i: usize) {
        self.pcs[i].side.left();
        self.run(i);
    }

    fn sit(&mut self, i: usize) {
        if !self.pcs[i].side.open {
            self.open(i);
        }
        let Some(answer) = self.pcs[i].side.service.answer() else {
            return;
        };
        let open = answer.phase == Phase::Lobby && !answer.settling || answer.late;
        let (game, kind) = (answer.game, answer.kind);
        if !open {
            return;
        }
        let kind = kind.unwrap_or_else(|| {
            [
                Kind::Chips,
                Kind::Chips,
                Kind::Shells(25),
                Kind::Shells(50),
                Kind::Shells(100),
            ][self.roll(5) as usize]
        });
        let pc = &mut self.pcs[i];
        if !pc.side.free() {
            return;
        }
        let mut desk = Desk {
            igloo: &mut pc.igloo,
            settings: &mut self.settings,
            notes: &mut self.notes,
            moves: true,
            village: &mut Default::default(),
        };
        pc.side.sit(&mut desk, game, kind);
        let full = pc.full && pc.side.pending.is_some();
        self.run(i);
        if full {
            self.saw("seat not saved");
        }
    }

    fn crash(&mut self, i: usize) {
        if self.pcs[i].full {
            self.full(i);
        }
        let side = transport(i, &self.up);
        let pc = &mut self.pcs[i];
        pc.side = side;
        // Quitting waits for the saver; then the file is all there is.
        pc.igloo = Igloo::open(None, pc.id);
        pc.igloo = Igloo::open(Some(pc.dir.clone()), pc.id);
        (pc.seen, pc.life) = (0, pc.life + 1);
        self.saw("crash");
    }

    fn full(&mut self, i: usize) {
        let pc = &mut self.pcs[i];
        while !pc.igloo.settled() {
            std::thread::yield_now();
        }
        pc.full = !pc.full;
        set_full(&pc.dir, pc.full);
        if pc.full {
            self.saw("disk full");
        }
    }

    /// The site's ledger can't be written, or can again.
    fn ledger(&mut self) {
        let tmp = self.dir.join("site").join("holdem.tmp");
        if tmp.is_dir() {
            fs::remove_dir(tmp).unwrap();
        } else {
            fs::create_dir_all(tmp).unwrap();
            self.saw("ledger failed");
        }
    }

    fn sign_in(&mut self, i: usize, account: &'static str) {
        if self.pcs[i].account != account {
            self.pcs[i].account = account;
            self.saw("signed in as another");
        }
    }

    /// A day in which the site answers PC `i` nothing.
    fn silent(&mut self, i: usize) {
        if self.pcs[i].igloo.get().poker.hold.is_none() {
            return;
        }
        self.pcs[i]
            .igloo
            .update(|s| s.poker.hold.iter_mut().for_each(|h| h.since -= SILENT_SECS));
        let before = self.notes.newest_first().count();
        for _ in 0..8 {
            self.pcs[i].side.service.retry();
            self.open(i);
            while let Some(w) = self
                .wires
                .iter()
                .position(|w| w.pc == i && w.life == self.pcs[i].life)
            {
                self.back(w, true);
            }
        }
        if self.notes.newest_first().count() > before {
            self.saw("given back after a day");
        }
    }

    /// Whoever's turn it is plays, or time goes on.
    fn play(&mut self) {
        for friend in FRIENDS {
            let answer = self.room.answer(friend, self.now);
            let (Some(table), Some(mine)) = (&answer.table, &answer.mine) else {
                continue;
            };
            let Some(legal) = mine.legal else { continue };
            let play = match self.roll(6) {
                0 => legal.raise.map(|r| Move::Raise { to: r.1 }),
                1 => legal.raise.map(|r| Move::Raise { to: r.0 }),
                2 if !legal.check => Some(Move::Fold),
                _ => None,
            };
            let play = play.unwrap_or(if legal.check { Move::Check } else { Move::Call });
            let ask = Ask::Move {
                game: answer.game,
                hand: table.hand,
                step: table.step,
                play,
            };
            self.site(friend, friend, ask);
            return;
        }
        self.wait();
    }

    fn wait(&mut self) {
        self.now = self.room.next_due().map_or(self.now + 1000, |d| {
            d.clamp(self.now + 1, self.now + 10_000)
        });
        // An open page's held question keeps its friend there.
        for pc in self.pcs.iter().filter(|p| p.side.open) {
            self.room.heard(pc.account, self.now);
        }
        self.room.tick(self.now);
        self.note_end();
    }

    fn event(&mut self) {
        let i = self.roll(PCS.len() as u32) as usize;
        let wire = (!self.wires.is_empty()).then(|| self.roll(self.wires.len() as u32) as usize);
        match self.roll(2000) {
            0..=799 => self.play(),
            800..=949 => self.wait(),
            // The network: mostly in order, sometimes not, sometimes never.
            950..=1399 => {
                if !self.wires.is_empty() {
                    self.reach(0);
                    self.back(0, false);
                }
            }
            1400..=1499 => {
                if let Some(w) = wire {
                    self.reach(w);
                }
            }
            1500..=1599 => {
                // Any of them, ahead of those sent before it.
                if let Some(w) = wire {
                    self.reach(w);
                    let pc = self.wires[w].pc;
                    if self.wires.iter().any(|o| {
                        o.pc == pc && o.life == self.pcs[pc].life && o.number < self.wires[w].number
                    }) {
                        self.saw("out of order");
                    }
                    self.back(w, false);
                }
            }
            1600..=1639 => {
                if let Some(w) = wire {
                    self.saw("lost");
                    self.back(w, true);
                }
            }
            1640..=1669 => {
                if !self.late.is_empty() {
                    let at = self.roll(self.late.len() as u32) as usize;
                    let (pc, account, ask) = self.late.remove(at);
                    self.site(account, self.pcs[pc].id, ask);
                    self.saw("late");
                }
            }
            1670..=1839 => self.sit(i),
            1840..=1899 => self.open(i),
            1900..=1929 => self.close(i),
            1930..=1959 => {
                // Whoever is seated may press Deal.
                let i = self
                    .pcs
                    .iter()
                    .position(|p| {
                        p.side
                            .service
                            .answer()
                            .is_some_and(|a| a.table.is_none() && mine_of(a).is_some())
                    })
                    .unwrap_or(i);
                let game = self.room.answer(self.pcs[i].account, self.now).game;
                self.site(self.pcs[i].account, self.pcs[i].id, Ask::Deal { game });
            }
            1960..=1967 => self.crash(i),
            // A disk stays full only a little while.
            1968..=1979 => {
                let full = self.pcs.iter().position(|p| p.full);
                self.full(full.unwrap_or(i));
            }
            1980..=1983 => self.ledger(),
            1984..=1989 => {
                // `pc7` signs in; anybody may sign in as somebody else.
                let account = match self.roll(3) {
                    0 => FRIENDS[self.roll(6) as usize],
                    _ => PCS[i].1,
                };
                if i == 7 {
                    self.sign_in(i, "fay");
                } else {
                    self.sign_in(i, account);
                }
            }
            1990..=1997 => self.silent(i),
            _ => {
                self.now += 5000;
                self.room = Room::new(self.dir.join("site"), self.now, dice, |s| s).unwrap();
                self.room.set_friends(pals());
                self.saw("restart");
            }
        }
    }

    fn drain(&mut self) {
        while !self.wires.is_empty() {
            self.reach(0);
            self.back(0, false);
        }
    }

    /// Everything on its way arrives, every game ends, and every PC hears as
    /// everyone it has been.
    fn settle(&mut self) {
        if self.dir.join("site").join("holdem.tmp").is_dir() {
            self.ledger();
        }
        for i in 0..PCS.len() {
            if self.pcs[i].full {
                self.full(i);
            }
            self.close(i);
        }
        while let Some((pc, account, ask)) = self.late.pop() {
            self.site(account, self.pcs[pc].id, ask);
        }
        self.drain();
        for _ in 0..400 {
            let done = self.room.answer("ann", self.now).table.is_none()
                && self.pcs.iter().all(|p| p.igloo.get().poker.hold.is_none());
            if done {
                break;
            }
            // Nobody there, so the lobby's seats go and games end.
            for friend in FRIENDS {
                self.site(friend, friend, Ask::Leave);
            }
            self.wait();
            for i in 0..PCS.len() {
                self.open(i);
                self.drain();
                self.close(i);
                self.drain();
            }
        }
        for account in FRIENDS {
            for i in 0..PCS.len() {
                // Only its own PC takes over what `pc7` had.
                self.pcs[i].account = account;
                self.open(i);
                self.drain();
                self.close(i);
                self.drain();
            }
        }
    }
}

#[test]
fn whatever_happens_shells_only_change_by_what_the_walrus_pays() {
    let mut seen: BTreeMap<&str, u32> = BTreeMap::new();
    // 42: a game ended while time went by and was not counted before the site
    // forgot it. 113: a trophy seat. 593: a win past the day's limit.
    for seed in [3, 11, 29, 42, 71, 97, 113, 131, 173, 211, 593] {
        let mut world = World::new(seed);
        let start = world.total();
        for _ in 0..4000 {
            world.event();
        }
        world.settle();
        assert!(
            world.pcs.iter().all(|p| p.igloo.get().poker.hold.is_none()),
            "seed {seed}: something is still held"
        );
        // Exactly: the Walrus's prizes, and what the rules say a trophy seat
        // and the day's limit leave out.
        assert_eq!(
            world.total(),
            start + i64::try_from(world.walrus).unwrap() + world.skew,
            "seed {seed}"
        );
        for (what, n) in &world.count {
            *seen.entry(what).or_default() += n;
        }
        let _ = fs::remove_dir_all(&world.dir);
    }
    println!("{seen:?}");
    // A trophy seat and a win cut at the day's limit are too rare to count on:
    // a run unfolds differently from PC to PC. `account` checks them whenever
    // they happen, and `economy/pot/tests.rs` makes them happen.
    for what in [
        "chips",
        "shells",
        "lost",
        "late",
        "out of order",
        "restart",
        "crash",
        "disk full",
        "seat not saved",
        "ledger failed",
        "signed in as another",
        "given back after a day",
    ] {
        assert!(seen.get(what).is_some_and(|&n| n > 0), "{what}: {seen:?}");
    }
}

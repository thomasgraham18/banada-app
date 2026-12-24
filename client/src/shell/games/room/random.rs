//! Everything at random, as `holdem::friends::random` does for Hold'em: PCs
//! running the game room's own `poll`, over its own transport, against a small
//! made-up site that keeps the pots by the real one's rules (tickets shown
//! while unsettled, dues until `got`). Questions reach it late, out of order
//! or not at all; games are called off; its ledger fails; purses are small;
//! saves fail; PCs crash, sign out and sign in as somebody else.

use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::{Path, PathBuf},
    sync::{
        mpsc::{self, Receiver, Sender},
        Arc, Mutex,
    },
};

use banada_core::{
    hands::Word,
    pot::{pays, Buy, Due, PotState},
    rooms::SeatView,
};

use super::*;
use crate::{
    games::{
        economy::{self, pot::SILENT_SECS, Treat},
        save::IglooSave,
    },
    services::rooms::Problem,
};

const FRIENDS: [&str; 5] = ["ann", "bo", "cy", "dee", "eve"];
/// Whom each PC starts as. Ann and Bo have two.
const PCS: [&str; 7] = ["ann", "bo", "cy", "dee", "eve", "ann", "bo"];

type Question = Result<Option<u64>, Ask>;
type Said = Result<Answer, Problem>;

struct Chair {
    key: &'static str,
    ticket: u64,
    out: bool,
}

struct Table {
    seats: Vec<Chair>,
    stake: u32,
    started: bool,
    /// Once over: the seats in the order they came in.
    places: Option<Vec<Vec<usize>>>,
    settled: bool,
}

/// The site's side of the pots, and nothing of the games.
#[derive(Default)]
struct Site {
    rev: u64,
    next: u64,
    rooms: BTreeMap<u64, Table>,
    dues: BTreeMap<&'static str, Vec<Due>>,
    /// Every ticket ever posted: the real site keeps them for 60 days.
    used: BTreeSet<u64>,
    /// The ledger can't be written or read.
    shut: bool,
    games: u32,
    /// What all settled pots paid, less what they cost.
    balance: i64,
}

impl Site {
    /// A new seat for `key`: not beside another of theirs still unsettled, and
    /// never with a ticket posted before, even one refused.
    fn may_buy(&mut self, key: &str, buy: Buy) -> bool {
        let new = self.used.insert(buy.ticket);
        let seats = || {
            self.rooms
                .values()
                .filter(|r| !r.settled)
                .flat_map(|r| &r.seats)
        };
        new && !self.shut && buy.allowed() && !seats().any(|s| s.key == key)
    }

    fn act(&mut self, key: &'static str, ask: Ask) {
        self.rev += 1;
        match ask {
            Ask::Open { pot: Some(buy), .. } if self.may_buy(key, buy) => {
                self.next += 1;
                let table = Table {
                    seats: vec![Chair {
                        key,
                        ticket: buy.ticket,
                        out: false,
                    }],
                    stake: buy.stake,
                    started: false,
                    places: None,
                    settled: false,
                };
                self.rooms.insert(self.next, table);
            }
            Ask::Sit {
                room,
                pot: Some(buy),
            } if self.may_buy(key, buy) => {
                if let Some(table) = self.rooms.get_mut(&room).filter(|t| {
                    !t.started
                        && t.stake == buy.stake
                        && t.seats.len() < 6
                        && t.seats.iter().all(|s| s.key != key)
                }) {
                    table.seats.push(Chair {
                        key,
                        ticket: buy.ticket,
                        out: false,
                    });
                }
            }
            Ask::Leave { room } => {
                let Some(table) = self.rooms.get_mut(&room).filter(|t| t.places.is_none()) else {
                    return;
                };
                let Some(at) = table.seats.iter().position(|s| s.key == key && !s.out) else {
                    return;
                };
                if !table.started {
                    table.seats.remove(at);
                    if table.seats.is_empty() {
                        self.rooms.remove(&room);
                    }
                    return;
                }
                table.seats[at].out = true;
                let left: Vec<usize> = (0..table.seats.len())
                    .filter(|&i| !table.seats[i].out)
                    .collect();
                if left.len() == 1 {
                    table.places = Some(vec![left]);
                }
            }
            Ask::Start { room, .. } => {
                if let Some(table) = self
                    .rooms
                    .get_mut(&room)
                    .filter(|t| !t.shut_to(key) && t.seats.len() >= 2)
                {
                    table.started = true;
                }
            }
            Ask::PotGot { ticket } if !self.shut => {
                self.dues
                    .entry(key)
                    .or_default()
                    .retain(|d| d.ticket != ticket);
            }
            _ => {}
        }
    }

    /// Write a finished game's pot down, all at once.
    fn settle(&mut self) {
        if self.shut {
            return;
        }
        for (&id, table) in self
            .rooms
            .iter_mut()
            .filter(|(_, t)| t.places.is_some() && !t.settled)
        {
            let places = table.places.clone().unwrap_or_default();
            let paid = table.seats.len();
            let shares = pays(table.stake, paid, &places);
            for (i, seat) in table.seats.iter().enumerate() {
                let (place, pay) = shares
                    .iter()
                    .find(|p| p.0 == i)
                    .map_or((paid as u8, 0), |p| (p.1, p.2));
                self.dues.entry(seat.key).or_default().push(Due {
                    ticket: seat.ticket,
                    game: NightGame::Dice,
                    room: id,
                    stake: table.stake,
                    pay,
                    place,
                    of: paid as u8,
                    at: 0,
                });
                self.balance += i64::from(pay) - i64::from(table.stake);
            }
            table.settled = true;
            self.games += 1;
            self.rev += 1;
        }
    }

    fn view(&self, id: u64, table: &Table, key: &str) -> RoomView {
        let your = table.seats.iter().position(|s| s.key == key && !s.out);
        RoomView {
            id,
            game: NightGame::Dice,
            seats: table
                .seats
                .iter()
                .map(|s| SeatView {
                    key: s.key.to_owned(),
                    buddy: s.out,
                    away: false,
                })
                .collect(),
            host: table.seats.first().map(|s| s.key.to_owned()),
            invited: Vec::new(),
            slow: false,
            your,
            started: table.started,
            over: table.places.is_some() && table.settled,
            stake: Some(table.stake),
            settling: table.places.is_some() && !table.settled,
            winners: Vec::new(),
            turn: Vec::new(),
            left_ms: None,
            view: None,
        }
    }

    fn answer(&self, key: &str) -> Answer {
        let tickets = self
            .rooms
            .values()
            .filter(|r| !r.settled)
            .flat_map(|r| &r.seats)
            .filter(|s| s.key == key)
            .map(|s| s.ticket)
            .collect();
        let owed = self.dues.get(key).cloned().unwrap_or_default();
        Answer {
            word: Word::Ok,
            rev: self.rev,
            rooms: self
                .rooms
                .iter()
                .map(|(&id, t)| self.view(id, t, key))
                .collect(),
            pot: (!self.shut).then_some(PotState { tickets, owed }),
            ..Answer::default()
        }
    }
}

impl Table {
    /// May `key` not start it?
    fn shut_to(&self, key: &str) -> bool {
        self.started || self.seats.first().is_none_or(|s| s.key != key)
    }
}

struct Pc {
    account: &'static str,
    dir: PathBuf,
    room: GameRoom,
    igloo: Igloo,
    seen: u64,
    life: u32,
    full: bool,
}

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
    site: Site,
    ctx: egui::Context,
    notes: Notifications,
    pcs: Vec<Pc>,
    up: Sender<(usize, Question, Sender<Said>)>,
    asked: Receiver<(usize, Question, Sender<Said>)>,
    wires: Vec<Wire>,
    /// Posts given up on that may still arrive, and ones that did.
    late: Vec<(&'static str, Ask)>,
    posted: Vec<(&'static str, Ask)>,
    /// Shells spent and given outside the pots.
    spent: u64,
    helped: u64,
    count: BTreeMap<&'static str, u32>,
    seed: u64,
}

fn transport(pc: usize, up: &Sender<(usize, Question, Sender<Said>)>) -> GameRoom {
    let up = Mutex::new(up.clone());
    let service = Service::fake(Arc::new(move |question| {
        let (reply, answer) = mpsc::channel();
        let _ = up.lock().unwrap().send((pc, question, reply));
        answer.recv().unwrap_or(Err(Problem::Trouble))
    }));
    GameRoom {
        service: Some(service),
        ..GameRoom::default()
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
        let dir =
            std::env::temp_dir().join(format!("banada-room-random-{seed}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let (up, asked) = mpsc::channel();
        let mut world = World {
            site: Site::default(),
            ctx: egui::Context::default(),
            notes: Notifications::default(),
            pcs: Vec::new(),
            up,
            asked,
            wires: Vec::new(),
            late: Vec::new(),
            posted: Vec::new(),
            spent: 0,
            helped: 0,
            count: BTreeMap::new(),
            seed: seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1,
        };
        for (i, account) in PCS.into_iter().enumerate() {
            let dir = dir.join(format!("pc{i}"));
            fs::create_dir_all(&dir).unwrap();
            let mut igloo = Igloo::open(Some(dir.clone()), &format!("pc{i}"));
            let shells = 60 + world.roll(300);
            igloo.update(|s| s.shells = shells.into());
            let room = transport(i, &world.up);
            world.pcs.push(Pc {
                account,
                dir,
                room,
                igloo,
                seen: 0,
                life: 0,
                full: false,
            });
        }
        world
    }

    fn roll(&mut self, n: u32) -> u32 {
        self.seed ^= self.seed << 13;
        self.seed ^= self.seed >> 7;
        self.seed ^= self.seed << 17;
        (self.seed % u64::from(n.max(1))) as u32
    }

    fn saw(&mut self, what: &'static str) {
        *self.count.entry(what).or_default() += 1;
    }

    fn total(&self) -> i64 {
        self.pcs.iter().map(|p| net(p.igloo.get())).sum()
    }

    /// Take what PC `i` has just sent off its transport.
    fn collect(&mut self, i: usize) {
        let new = self.pcs[i].room.service.as_ref().unwrap().sent() - self.pcs[i].seen;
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

    /// One frame of PC `i`. Nothing but a game counted changes what is the
    /// player's.
    fn frame(&mut self, i: usize, signed_in: bool) {
        let before = self.pcs[i].igloo.get().clone();
        let pc = &mut self.pcs[i];
        pc.room
            .poll(&self.ctx, signed_in, &mut pc.igloo, &[], &mut self.notes);
        let after = pc.igloo.get().clone();
        self.account(i, &before, &after);
        self.collect(i);
    }

    fn account(&mut self, i: usize, before: &IglooSave, after: &IglooSave) {
        let owed = self.pcs[i]
            .room
            .service
            .as_ref()
            .unwrap()
            .answer()
            .and_then(|a| a.pot.as_ref())
            .map_or(&[][..], |p| &p.owed);
        let due_to: i64 = after
            .poker
            .done
            .iter()
            .filter(|t| !before.poker.done.contains(t))
            .map(|t| {
                owed.iter()
                    .find(|d| d.ticket == *t)
                    .expect("settled by what was owed")
            })
            .map(|due| i64::from(due.pay) - i64::from(due.stake))
            .sum();
        assert!(after.helped <= after.total().up_to_u32(), "{after:?}");
        assert_eq!(net(after), net(before) + due_to, "{before:?} {after:?}");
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
            self.frame(i, true);
            let pc = &mut self.pcs[i];
            if pc.room.pots.pending.is_none() && (pc.room.pots.tell.is_empty() || !pc.igloo.kept())
            {
                break;
            }
        }
    }

    fn reach(&mut self, w: usize) {
        if self.wires[w].answer.is_some() {
            return;
        }
        let (account, question) = (self.wires[w].account, self.wires[w].question.clone());
        if let Err(ask) = question {
            self.posted.push((account, ask.clone()));
            self.site.act(account, ask);
        }
        self.wires[w].answer = Some(self.site.answer(account));
    }

    /// Wire `w` comes back to its PC: with the answer, or without one.
    fn back(&mut self, w: usize, lost: bool) {
        let wire = self.wires.remove(w);
        let said = match wire.answer {
            Some(answer) if !lost => Ok(answer),
            answer => {
                if let (None, Err(ask)) = (answer, wire.question) {
                    self.late.push((wire.account, ask));
                }
                Err(Problem::SiteOff)
            }
        };
        let _ = wire.reply.send(said);
        if wire.life != self.pcs[wire.pc].life {
            return;
        }
        while self.pcs[wire.pc]
            .room
            .service
            .as_ref()
            .unwrap()
            .waiting_on(wire.number)
        {
            self.frame(wire.pc, true);
            std::thread::yield_now();
        }
        self.run(wire.pc);
    }

    fn drain(&mut self) {
        while !self.wires.is_empty() {
            self.reach(0);
            self.back(0, false);
        }
    }

    fn open(&mut self, i: usize) {
        let pc = &mut self.pcs[i];
        pc.room.on_screen = true;
        pc.room.service.as_mut().unwrap().retry();
        self.run(i);
    }

    fn close(&mut self, i: usize) {
        self.pcs[i].room.left();
        self.run(i);
    }

    /// PC `i` opens a pot table, or sits at one.
    fn buy(&mut self, i: usize) {
        if !self.pcs[i].room.on_screen {
            self.open(i);
        }
        let stake = [25, 25, 50, 100][self.roll(4) as usize];
        let pick = self.roll(8);
        let pc = &mut self.pcs[i];
        let room = &mut pc.room;
        let Some(answer) = room.service.as_ref().unwrap().answer() else {
            return;
        };
        let join = answer
            .rooms
            .iter()
            .find(|r| !r.started && r.your.is_none())
            .cloned();
        match join.filter(|_| pick > 0) {
            Some(table) => room.sit(&mut pc.igloo, &table),
            None => room.open_table(
                &mut pc.igloo,
                kind_of(NightGame::Dice).unwrap(),
                stake,
                Value::Null,
            ),
        }
        if pc.room.pots.pending.is_some() {
            if pc.full {
                self.saw("seat not saved");
            }
            self.saw("bought");
        }
        self.run(i);
    }

    /// Somebody at a table presses Start or gets up.
    fn press(&mut self, i: usize, leave: bool) {
        let room = &self.pcs[i].room;
        let Some(answer) = room.service.as_ref().unwrap().answer() else {
            return;
        };
        let ready = |r: &&RoomView| r.your == Some(0) && !r.started && r.seats.len() >= 2;
        let Some((id, started)) = answer
            .rooms
            .iter()
            .find(|r| {
                if leave {
                    r.your.is_some() && !r.over
                } else {
                    ready(r)
                }
            })
            .map(|r| (r.id, r.started))
        else {
            return;
        };
        if leave {
            self.saw(if started {
                "left a game"
            } else {
                "left a lobby"
            });
        }
        self.pcs[i].room.send(if leave {
            Ask::Leave { room: id }
        } else {
            Ask::Start {
                room: id,
                buddies: 0,
            }
        });
        self.run(i);
    }

    /// The game ends some way, ties and all.
    fn finish(&mut self) {
        let ids: Vec<u64> = self
            .site
            .rooms
            .iter()
            .filter(|(_, t)| t.started && t.places.is_none())
            .map(|(&id, _)| id)
            .collect();
        if ids.is_empty() {
            return;
        }
        let id = ids[self.roll(ids.len() as u32) as usize];
        let mut left: Vec<usize> = (0..self.site.rooms[&id].seats.len())
            .filter(|&i| !self.site.rooms[&id].seats[i].out)
            .collect();
        let mut places: Vec<Vec<usize>> = Vec::new();
        while !left.is_empty() {
            let seat = left.swap_remove(self.roll(left.len() as u32) as usize);
            match places.last_mut() {
                Some(group) if self.roll(4) == 0 => group.push(seat),
                _ => places.push(vec![seat]),
            }
        }
        self.site.rooms.get_mut(&id).unwrap().places = Some(places);
        self.site.rev += 1;
        self.site.settle();
    }

    /// A game is called off, a lobby lapses, or an old room is cleared away.
    fn gone(&mut self) {
        let ids: Vec<u64> = self
            .site
            .rooms
            .iter()
            .filter(|(_, t)| t.places.is_none() || t.settled)
            .map(|(&id, _)| id)
            .collect();
        if ids.is_empty() {
            return;
        }
        let id = ids[self.roll(ids.len() as u32) as usize];
        if self.site.rooms[&id].places.is_none() {
            self.saw("called off");
        }
        self.site.rooms.remove(&id);
        self.site.rev += 1;
    }

    fn crash(&mut self, i: usize) {
        if self.pcs[i].full {
            self.full(i);
        }
        let room = transport(i, &self.up);
        let pc = &mut self.pcs[i];
        pc.room = room;
        // Quitting waits for the saver; then the file is all there is.
        let id = format!("pc{i}");
        pc.igloo = Igloo::open(None, &id);
        pc.igloo = Igloo::open(Some(pc.dir.clone()), &id);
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
        // What failed meanwhile is tried again, as the app does.
        while !pc.full && !pc.igloo.kept() {
            pc.igloo.save_again(Duration::ZERO);
            std::thread::yield_now();
        }
        if pc.full {
            self.saw("disk full");
        }
    }

    fn held(&self, i: usize) -> bool {
        self.pcs[i].igloo.get().poker.hold.is_some()
    }

    /// A day goes by for PC `i`'s hold, and the site says nothing, or the PC
    /// is signed out.
    fn silent(&mut self, i: usize, signed_out: bool) {
        if !self.held(i) {
            return;
        }
        self.pcs[i]
            .igloo
            .update(|s| s.poker.hold.iter_mut().for_each(|h| h.since -= SILENT_SECS));
        if signed_out {
            self.frame(i, false);
            assert!(!self.held(i) || self.pcs[i].room.pots.pending.is_some());
            self.saw("given back signed out");
            return;
        }
        let before = self.notes.newest_first().count();
        for _ in 0..8 {
            self.pcs[i].room.service.as_mut().unwrap().retry();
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

    /// Shells are spent, or the Walrus helps.
    fn purse(&mut self, i: usize) {
        let pc = &mut self.pcs[i];
        // Not while a crash could still take it back.
        while !pc.igloo.settled() {
            std::thread::yield_now();
        }
        if pc.full || !pc.igloo.kept() {
            return;
        }
        if self.seed & 1 == 0 {
            if pc.igloo.update(|s| economy::buy_treat(s, Treat::Salmon)) {
                self.spent += u64::from(Treat::Salmon.price().unwrap_or(0));
            }
        } else {
            let before = pc.igloo.get().total();
            let days = pc.igloo.get().day + 1;
            let helped = pc.igloo.update(|s| {
                s.day = days;
                s.today = Default::default();
                economy::walrus(s)
            });
            if helped {
                self.helped += u64::from(pc.igloo.get().total().up_to_u32() - before.up_to_u32());
                self.saw("walrus");
            }
        }
    }

    /// The site's ledger works again.
    fn mend(&mut self) {
        self.site.shut = false;
        self.site.rev += 1;
        self.site.settle();
    }

    fn event(&mut self) {
        // Neither the ledger nor a disk stays broken for long.
        if self.roll(30) == 0 {
            if self.site.shut {
                self.mend();
            }
            if let Some(i) = self.pcs.iter().position(|p| p.full) {
                self.full(i);
            }
        }
        let i = self.roll(PCS.len() as u32) as usize;
        let wire = (!self.wires.is_empty()).then(|| self.roll(self.wires.len() as u32) as usize);
        match self.roll(1000) {
            // The network: mostly in order, sometimes not, sometimes never.
            0..=279 => {
                for _ in 0..3.min(self.wires.len()) {
                    self.reach(0);
                    self.back(0, false);
                }
            }
            280..=319 => {
                if let Some(w) = wire {
                    self.reach(w);
                }
            }
            320..=359 => {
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
            360..=384 => {
                if let Some(w) = wire {
                    self.saw("lost");
                    self.back(w, true);
                }
            }
            385..=399 => {
                if !self.late.is_empty() {
                    let at = self.roll(self.late.len() as u32) as usize;
                    let (account, ask) = self.late.remove(at);
                    self.site.act(account, ask);
                    self.saw("late");
                }
            }
            400..=409 => {
                if !self.posted.is_empty() {
                    let at = self.roll(self.posted.len() as u32) as usize;
                    let (account, ask) = self.posted[at].clone();
                    self.site.act(account, ask);
                    self.saw("repeated");
                }
            }
            410..=589 => self.buy(i),
            590..=719 => self.press(i, false),
            720..=739 => self.press(i, true),
            740..=809 => self.finish(),
            810..=819 => self.gone(),
            820..=879 => self.open(i),
            880..=899 => self.close(i),
            900..=909 => self.crash(i),
            910..=915 => {
                if !self.pcs[i].full {
                    self.full(i);
                }
            }
            // The site's ledger fails.
            916..=921 => {
                (self.site.shut, self.site.rev) = (true, self.site.rev + 1);
                self.saw("ledger failed");
            }
            934..=945 => {
                let account = FRIENDS[self.roll(5) as usize];
                let account = if self.roll(2) == 0 { PCS[i] } else { account };
                if self.pcs[i].account != account {
                    self.pcs[i].account = account;
                    self.saw("signed in as another");
                }
            }
            946..=949 => self.silent(i, false),
            950..=953 => self.silent(i, true),
            _ => self.purse(i),
        }
    }

    /// Everything on its way arrives, every game ends, and every PC hears as
    /// everyone.
    fn settle(&mut self) {
        self.site.shut = false;
        for i in 0..PCS.len() {
            if self.pcs[i].full {
                self.full(i);
            }
            self.close(i);
        }
        while let Some((account, ask)) = self.late.pop() {
            self.site.act(account, ask);
        }
        self.drain();
        while self
            .site
            .rooms
            .values()
            .any(|t| t.started && t.places.is_none())
        {
            self.finish();
        }
        self.site.settle();
        self.site.rooms.retain(|_, t| t.settled);
        self.site.rev += 1;
        for account in FRIENDS {
            for i in 0..PCS.len() {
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
fn whatever_happens_no_shell_is_made_or_lost_at_the_pot_tables() {
    let mut seen: BTreeMap<&str, u32> = BTreeMap::new();
    for seed in [3, 11, 29, 71, 97, 131, 173, 211] {
        let mut world = World::new(seed);
        let start = world.total();
        for _ in 0..8000 {
            world.event();
        }
        world.settle();
        assert!(
            (0..PCS.len()).all(|i| !world.held(i)),
            "seed {seed}: something is still held"
        );
        assert!(
            world.site.dues.values().all(|d| d.is_empty()),
            "seed {seed}: something was never counted: {:?}",
            world.site.dues
        );
        assert_eq!(
            world.site.balance, 0,
            "seed {seed}: a pot is shared out whole"
        );
        // Exactly: what was spent and what the Walrus gave.
        assert_eq!(
            world.total() + i64::try_from(world.spent).unwrap(),
            start + i64::try_from(world.helped).unwrap(),
            "seed {seed}"
        );
        *seen.entry("games").or_default() += world.site.games;
        for (what, n) in &world.count {
            *seen.entry(what).or_default() += n;
        }
        for pc in &world.pcs {
            let _ = fs::remove_dir_all(pc.dir.parent().unwrap());
        }
    }
    println!("{seen:?}");
    for what in [
        "games",
        "bought",
        "left a lobby",
        "left a game",
        "lost",
        "late",
        "repeated",
        "out of order",
        "called off",
        "crash",
        "disk full",
        "seat not saved",
        "ledger failed",
        "signed in as another",
        "given back after a day",
        "given back signed out",
        "walrus",
    ] {
        assert!(seen.get(what).is_some_and(|&n| n > 0), "{what}: {seen:?}");
    }
}

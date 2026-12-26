//! Pot rooms as the site keeps them: paid once, or given back.

use std::sync::atomic::{AtomicU32, Ordering};

use banada_core::{
    holdem::Rng,
    pot::{Due, Pot, BUY_INS},
    rooms::{Dice, Rules},
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use super::*;
use crate::holdem::Pal;

/// Everyone adds 1 to 3 twice, in turn; the highest score wins, ties shared.
#[derive(Serialize, Deserialize)]
struct Race {
    scores: Vec<u8>,
    moves: usize,
}

impl Race {
    fn ranked(&self) -> Vec<Vec<usize>> {
        let mut all = self.scores.clone();
        all.sort_unstable_by(|a, b| b.cmp(a));
        all.dedup();
        all.iter().map(|top| (0..self.scores.len()).filter(|&s| self.scores[s] == *top).collect()).collect()
    }

    fn done(&self) -> bool {
        self.moves == 2 * self.scores.len()
    }
}

impl Rules for Race {
    const GAME: NightGame = NightGame::Dice;
    const NAME: &'static str = "Race";
    const MIN_SEATS: usize = 2;
    const MAX_SEATS: usize = 6;
    const TURN_SECS: Option<u32> = Some(30);
    const POT: Pot = Pot::May;
    type Move = u8;
    type View = Vec<u8>;

    fn new(seats: usize, _: &Value, _: u64, _: &mut Dice) -> Self {
        Race { scores: vec![0; seats], moves: 0 }
    }
    fn turn(&self) -> Vec<usize> {
        if self.done() {
            vec![]
        } else {
            vec![self.moves % self.scores.len()]
        }
    }
    fn play(&mut self, seat: usize, m: u8, _: u64, _: &mut Dice) -> bool {
        if Rules::turn(self) != [seat] || !(1..=3).contains(&m) {
            return false;
        }
        self.scores[seat] += m;
        self.moves += 1;
        true
    }
    fn view(&self, _: Option<usize>) -> Vec<u8> {
        self.scores.clone()
    }
    fn winners(&self) -> Option<Vec<usize>> {
        let first = self.ranked().remove(0);
        self.done().then(|| if first.len() == self.scores.len() { vec![] } else { first })
    }
    fn places(&self, _: usize) -> Vec<Vec<usize>> {
        self.ranked()
    }
    fn bot(&self, seat: usize, _: BotStyle, _: &mut Dice) -> u8 {
        1 + (seat % 3) as u8
    }
}

static RACE: GameKind = GameKind::of::<Race>();

fn kinds(_: NightGame) -> Option<&'static GameKind> {
    Some(&RACE)
}

const NAMES: [&str; 5] = ["a", "b", "c", "d", "e"];
const T: u64 = 1_800_000_000_000;

fn friends() -> Friends {
    NAMES.iter().map(|k| (format!("site-{k}"), Pal { key: (*k).to_owned(), temper: Temper::Sleepy, skill: 0 })).collect()
}

fn site(k: &str) -> String {
    format!("site-{k}")
}

struct Dir(PathBuf);

impl Dir {
    fn new() -> Dir {
        static MADE: AtomicU32 = AtomicU32::new(0);
        let n = MADE.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!("banada-pot-{}-{n}", std::process::id()));
        drop(fs::remove_dir_all(&path));
        fs::create_dir_all(&path).unwrap();
        Dir(path)
    }

    /// Writes of `name` fail while a folder sits where its new copy goes.
    fn block(&self, name: &str, on: bool) {
        let tmp = self.0.join(name).with_extension("tmp");
        if on {
            fs::create_dir_all(tmp).unwrap();
        } else {
            drop(fs::remove_dir(tmp));
        }
    }

    fn ledger(&self) -> Value {
        fs::read(self.0.join("pot.json")).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
    }

    fn dues(&self) -> Vec<(String, Due)> {
        let all: BTreeMap<String, Vec<Due>> = serde_json::from_value(self.ledger()["dues"].clone()).unwrap_or_default();
        all.into_iter().flat_map(|(key, list)| list.into_iter().map(move |d| (key.clone(), d))).collect()
    }
}

impl Drop for Dir {
    fn drop(&mut self) {
        drop(fs::remove_dir_all(&self.0));
    }
}

fn store(dir: &Dir) -> Store {
    crate::open_games::open_all(&dir.0);
    let mut s = Store::open(dir.0.clone(), 1, kinds, || Some(0));
    s.friends = friends();
    s
}

/// What the site answers `key`'s app, which asks at `now`.
fn ask(s: &mut Store, key: &str, ask: Ask, now: u64) -> Answer {
    s.ask(&site(key), &site(key), friends(), ask, now)
}

fn look(s: &mut Store, key: &str, now: u64) -> Answer {
    ask(s, key, Ask::PotGot { ticket: 0 }, now)
}

fn buy(ticket: u64, stake: u32) -> Option<Buy> {
    Some(Buy { stake, ticket })
}

fn open(pot: Option<Buy>) -> Ask {
    Ask::Open { game: NightGame::Dice, invite: vec![], options: Value::Null, pot }
}

fn play(room: u64, m: u8) -> Ask {
    Ask::Play { room, m: json!(m) }
}

/// The room of a started pot game of `keys`, tickets 1, 2, ..., 50 each.
fn begin(s: &mut Store, keys: &[&str]) -> u64 {
    let id = ask(s, keys[0], open(buy(1, 50)), T).rooms.iter().map(|r| r.id).max().unwrap();
    for (i, key) in keys.iter().enumerate().skip(1) {
        ask(s, key, Ask::Sit { room: id, pot: buy(i as u64 + 1, 50) }, T);
    }
    let answer = ask(s, keys[0], Ask::Start { room: id, buddies: 3 }, T);
    let room = answer.rooms.iter().find(|r| r.id == id).unwrap();
    assert!(room.started && room.seats.len() == keys.len());
    id
}

/// Everyone moves in turn; the first scores most.
fn play_out(s: &mut Store, id: u64, keys: &[&str], now: u64) -> Answer {
    let mut last = Answer::default();
    for turn in 0..2 * keys.len() {
        let seat = turn % keys.len();
        last = ask(s, keys[seat], play(id, if seat == 0 { 3 } else { 1 }), now);
    }
    last
}

fn tickets(a: &Answer) -> Vec<u64> {
    a.pot.clone().unwrap().tickets
}

fn owed(a: &Answer) -> Vec<(u64, u32)> {
    a.pot.clone().unwrap().owed.iter().map(|d| (d.ticket, d.pay)).collect()
}

#[test]
fn a_pot_is_paid_once_and_each_sees_their_own() {
    let dir = Dir::new();
    let mut s = store(&dir);
    let id = begin(&mut s, &["a", "b", "c"]);
    let a = look(&mut s, "b", T);
    assert_eq!((tickets(&a), owed(&a), a.rooms[0].stake), (vec![2], vec![], Some(50)));
    assert!(!serde_json::to_string(&a).unwrap().contains("site-"));
    let done = play_out(&mut s, id, &["a", "b", "c"], T);
    assert_eq!((done.rooms[0].over, done.rooms[0].settling, &done.rooms[0].winners), (true, false, &vec![0]));
    assert_eq!((tickets(&done), owed(&done)), (vec![], vec![(3, 0)]));
    assert_eq!(owed(&look(&mut s, "a", T)), [(1, 150)]);
    // Nothing from the night's side: no due, one win counted.
    assert!(done.night.dues.is_empty());
    let book = fs::read_to_string(dir.0.join(BOOK)).unwrap();
    assert!(book.contains(r#""wins":{"site-a":{"dice":1}}"#), "{book}");
    assert!(ask(&mut s, "a", Ask::PotGot { ticket: 1 }, T).pot.unwrap().owed.is_empty());
    assert!(dir.dues().iter().all(|d| d.1.ticket != 1), "written down before it is told");
    s = store(&dir);
    assert_eq!(owed(&look(&mut s, "b", T + 1000)), [(2, 0)]);
    assert!(owed(&look(&mut s, "a", T + 1000)).is_empty());
}

#[test]
fn one_seat_a_friend_and_no_ticket_twice() {
    let dir = Dir::new();
    let mut s = store(&dir);
    let first = open(buy(1, 25));
    let id = ask(&mut s, "a", first.clone(), T).rooms[0].id;
    assert_eq!(ask(&mut s, "a", first.clone(), T).rooms.len(), 1, "the same post again");
    // Left before the start: the seat and its ticket go, for good.
    let gone = ask(&mut s, "a", Ask::Leave { room: id }, T);
    assert!(gone.rooms[0].seats.is_empty() && tickets(&gone).is_empty());
    let late = ask(&mut s, "a", first, T);
    assert!(late.rooms.is_empty() && tickets(&late).is_empty(), "nor much later");
    s = store(&dir);
    assert!(ask(&mut s, "a", open(buy(1, 25)), T).rooms.is_empty(), "nor after a restart");
    let id = ask(&mut s, "a", open(buy(2, 25)), T).rooms[0].id;
    let other = ask(&mut s, "b", open(buy(3, 25)), T).rooms.iter().map(|r| r.id).max().unwrap();
    for bad in [Ask::Sit { room: other, pot: buy(4, 25) }, Ask::Sit { room: id, pot: buy(3, 25) }] {
        assert_eq!(tickets(&ask(&mut s, "a", bad, T)), [2], "one seat over all rooms");
    }
    // Refused, then free again: the refused post still does nothing.
    ask(&mut s, "a", Ask::Leave { room: id }, T);
    assert!(tickets(&ask(&mut s, "a", Ask::Sit { room: other, pot: buy(4, 25) }, T)).is_empty());
    assert_eq!(tickets(&ask(&mut s, "a", Ask::Sit { room: other, pot: buy(5, 25) }, T)), [5]);
}

#[test]
fn nothing_about_shells_while_the_ledger_cant_be_read() {
    let dir = Dir::new();
    let mut s = store(&dir);
    let id = begin(&mut s, &["a", "b"]);
    ask(&mut s, "a", play(id, 3), T);
    fs::rename(dir.0.join("pot.json"), dir.0.join("kept")).unwrap();
    fs::create_dir(dir.0.join("pot.json")).unwrap();
    let mut s = store(&dir);
    let a = ask(&mut s, "b", play(id, 2), T + 100);
    assert_eq!(a.pot, None);
    assert!(a.rooms[0].view == Some(json!([3, 0])), "a pot room waits");
    assert_eq!(s.next_due(), None);
    for refused in [open(buy(9, 25)), Ask::Leave { room: id }] {
        let a = ask(&mut s, "a", refused, T + 100);
        assert_eq!((a.pot, a.rooms.len()), (None, 1));
    }
    // Nor is it moved for, or called off, however long it takes.
    assert_eq!(look(&mut s, "c", T + 3_600_000).rooms.len(), 1);
    let fun = ask(&mut s, "c", open(None), T + 3_600_000);
    assert_eq!(fun.rooms.len(), 2, "rooms for fun go on");
    fs::remove_dir(dir.0.join("pot.json")).unwrap();
    fs::rename(dir.0.join("kept"), dir.0.join("pot.json")).unwrap();
    // c is still about, so c's table still waits.
    look(&mut s, "c", T + 7_200_000);
    let back = look(&mut s, "a", T + 7_200_000);
    assert_eq!((tickets(&back), back.rooms.len()), (vec![1], 2));
}

#[test]
fn a_rooms_file_that_cant_be_read_is_left_alone() {
    let dir = Dir::new();
    let mut s = store(&dir);
    begin(&mut s, &["a", "b"]);
    fs::rename(dir.0.join(FILE), dir.0.join("kept")).unwrap();
    fs::create_dir(dir.0.join(FILE)).unwrap();
    // Ids start at the time, so above those of an earlier run.
    let mut s = Store::open(dir.0.clone(), 100, kinds, || Some(0));
    s.friends = friends();
    let a = ask(&mut s, "c", open(None), T);
    assert_eq!((a.pot, a.rooms.len()), (None, 1));
    assert!(dir.0.join(FILE).is_dir());
    assert!(ask(&mut s, "d", open(buy(9, 25)), T).rooms.len() == 1, "closed");
    fs::remove_dir(dir.0.join(FILE)).unwrap();
    fs::rename(dir.0.join("kept"), dir.0.join(FILE)).unwrap();
    let back = look(&mut s, "a", T);
    assert_eq!((tickets(&back), back.rooms.iter().filter(|r| r.stake.is_some()).count()), (vec![1], 1));
}

#[test]
fn a_damaged_rooms_file_is_set_aside_and_buy_ins_come_back() {
    let dir = Dir::new();
    let mut s = store(&dir);
    begin(&mut s, &["a", "b"]);
    fs::write(dir.0.join(FILE), b"[{").unwrap();
    let mut s = store(&dir);
    assert!(tickets(&look(&mut s, "a", T)).is_empty());
    let aside = fs::read_dir(&dir.0).unwrap().filter_map(Result::ok).any(|f| f.file_name().to_string_lossy().starts_with("rooms.damaged-"));
    assert!(aside);
}

#[test]
fn a_pot_that_cant_be_written_waits() {
    let dir = Dir::new();
    let mut s = store(&dir);
    let id = begin(&mut s, &["a", "b"]);
    dir.block("pot.json", true);
    let a = play_out(&mut s, id, &["a", "b"], T);
    assert_eq!((a.rooms[0].over, a.rooms[0].settling, tickets(&a), owed(&a)), (false, true, vec![2], vec![]));
    assert!(dir.dues().is_empty());
    // Kept however long the site can't write, and tried again after 5 seconds.
    let a = look(&mut s, "a", T + 2 * DONE_MS);
    assert_eq!((a.rooms.len(), tickets(&a)), (1, vec![1]));
    dir.block("pot.json", false);
    assert!(look(&mut s, "a", T + 2 * DONE_MS + PAY_AGAIN_MS - 1).rooms[0].settling);
    let a = look(&mut s, "a", T + 2 * DONE_MS + PAY_AGAIN_MS);
    assert_eq!((a.rooms[0].over, owed(&a)), (true, vec![(1, 100)]));
}

#[test]
fn a_crash_between_the_two_files_pays_once_and_counts_the_win_once() {
    let dir = Dir::new();
    let mut s = store(&dir);
    let id = begin(&mut s, &["a", "b"]);
    for (key, m) in [("a", 3), ("b", 1), ("a", 3)] {
        ask(&mut s, key, play(id, m), T);
    }
    let before = fs::read(dir.0.join(FILE)).unwrap();
    ask(&mut s, "b", play(id, 1), T);
    assert_eq!(dir.dues().len(), 2);
    // `rooms.json` as it was written just before the ledger: over, unpaid.
    let mut rooms: Vec<Value> = serde_json::from_slice(&fs::read(dir.0.join(FILE)).unwrap()).unwrap();
    rooms[0]["settled"] = json!(false);
    for stale in [serde_json::to_vec(&rooms).unwrap(), before] {
        fs::write(dir.0.join(FILE), stale).unwrap();
        let mut s = store(&dir);
        let a = look(&mut s, "a", T + 1000);
        assert_eq!((a.rooms.len(), tickets(&a), owed(&a)), (0, vec![], vec![(1, 100)]));
        assert_eq!(dir.dues().len(), 2);
        let book = fs::read_to_string(dir.0.join(BOOK)).unwrap();
        assert!(book.contains(r#""wins":{"site-a":{"dice":1}}"#), "{book}");
        // Ids go on above what has paid.
        assert!(ask(&mut s, "c", open(None), T + 1000).rooms[0].id > id);
    }
}

#[test]
fn a_restart_costs_no_turn_and_an_empty_table_is_called_off() {
    let dir = Dir::new();
    let mut s = store(&dir);
    begin(&mut s, &["a", "b"]);
    // Down for an hour: the turn starts again.
    let mut s = store(&dir);
    let a = look(&mut s, "a", T + 3_600_000);
    assert_eq!((tickets(&a), a.rooms[0].left_ms), (vec![1], Some(30_000)));
    // One friend watching keeps it going, turns running out until "a" is out.
    let mut now = T + 3_600_000;
    for _ in 0..20 {
        now += 20_000;
        look(&mut s, "b", now);
    }
    assert!(owed(&look(&mut s, "a", now)) == [(1, 0)]);

    let id = begin_after(&mut s, now);
    // Nobody there: moves made for people don't keep it.
    let a = look(&mut s, "c", now + ALONE_MS - 1);
    assert_eq!(a.rooms.iter().filter(|r| r.id == id).count(), 1);
    let a = look(&mut s, "a", now + ALONE_MS);
    assert!(a.rooms.iter().all(|r| r.id != id));
    assert!(tickets(&a).is_empty() && owed(&a).iter().all(|d| d.0 != 11), "given back, not paid");
    assert!(tickets(&look(&mut s, "b", now + ALONE_MS)).is_empty());
}

#[test]
fn a_game_waits_for_everyone_and_who_is_gone_gets_up() {
    let dir = Dir::new();
    let mut s = store(&dir);
    let id = ask(&mut s, "a", open(buy(1, 50)), T).rooms[0].id;
    ask(&mut s, "b", Ask::Sit { room: id, pot: buy(2, 50) }, T);
    // "b" closed Banada: nothing is played for their shells.
    let later = T + AWAY_SECS * 1000;
    let a = ask(&mut s, "a", Ask::Start { room: id, buddies: 0 }, later);
    assert!(!a.rooms[0].started && a.rooms[0].seats[1].away);
    // A restart gives them their five minutes again, then the seat is free.
    let mut s = store(&dir);
    look(&mut s, "a", T + ALONE_MS);
    assert_eq!(look(&mut s, "a", T + 2 * ALONE_MS - 1).rooms[0].seats.len(), 2);
    assert_eq!(look(&mut s, "a", T + 2 * ALONE_MS).rooms[0].seats.len(), 1);
    assert!(tickets(&look(&mut s, "b", T + 2 * ALONE_MS)).is_empty());
    ask(&mut s, "b", Ask::Sit { room: id, pot: buy(3, 50) }, T + 2 * ALONE_MS);
    assert!(ask(&mut s, "a", Ask::Start { room: id, buddies: 0 }, T + 2 * ALONE_MS).rooms[0].started);
}

fn begin_after(s: &mut Store, now: u64) -> u64 {
    let id = ask(s, "a", open(buy(11, 50)), now).rooms.iter().map(|r| r.id).max().unwrap();
    ask(s, "b", Ask::Sit { room: id, pot: buy(12, 50) }, now);
    ask(s, "a", Ask::Start { room: id, buddies: 0 }, now);
    id
}

#[test]
fn signing_in_moves_the_seat_and_what_is_owed() {
    let dir = Dir::new();
    let mut s = store(&dir);
    // "pc-a" nobody is signed in on.
    let mut all = friends();
    all.insert("pc-a".to_owned(), Pal { key: "p".to_owned(), temper: Temper::Sleepy, skill: 0 });
    let id = s.ask("pc-a", "pc-a", all.clone(), open(buy(1, 50)), T).rooms[0].id;
    s.ask(&site("b"), &site("b"), all, Ask::Sit { room: id, pot: buy(2, 50) }, T);
    let a = s.ask(&site("a"), "pc-a", friends(), Ask::Start { room: id, buddies: 0 }, T);
    assert_eq!((tickets(&a), a.rooms[0].your, a.rooms[0].started), (vec![1], Some(0), true));
    for turn in 0..4 {
        let (key, pc) = if turn % 2 == 0 { (site("a"), "pc-a".to_owned()) } else { (site("b"), site("b")) };
        s.ask(&key, &pc, friends(), play(id, if turn % 2 == 0 { 3 } else { 1 }), T);
    }
    let a = s.ask(&site("a"), "pc-a", friends(), Ask::PotGot { ticket: 0 }, T);
    assert_eq!(owed(&a), [(1, 100)]);
    assert!(dir.dues().iter().any(|d| d.0 == site("a") && d.1.pay == 100));
}

#[test]
fn a_ticket_the_disk_wont_take_is_not_given_up_on() {
    let dir = Dir::new();
    let mut s = store(&dir);
    dir.block("pot.json", true);
    let post = open(buy(1, 25));
    let a = ask(&mut s, "a", post.clone(), T);
    // Refused, and the app isn't told so until the ticket is down as used.
    assert_eq!((a.pot, a.rooms.len()), (None, 0));
    assert!(ask(&mut s, "a", post.clone(), T).rooms.is_empty());
    dir.block("pot.json", false);
    let a = look(&mut s, "a", T);
    assert!(tickets(&a).is_empty());
    assert!(dir.ledger()["tickets"]["1"].is_u64());
    assert!(ask(&mut s, "a", post, T).rooms.is_empty(), "arriving again seats nobody");
}

#[test]
fn nothing_is_told_while_the_rooms_cant_be_written() {
    let dir = Dir::new();
    let mut s = store(&dir);
    let id = ask(&mut s, "a", open(buy(1, 25)), T).rooms[0].id;
    dir.block(FILE, true);
    assert_eq!(ask(&mut s, "a", Ask::Leave { room: id }, T).pot, None);
    // A restart now brings the seat back, and the app still holds its shells.
    let mut again = store(&dir);
    dir.block(FILE, false);
    assert_eq!(tickets(&look(&mut again, "a", T)), [1]);
}

// ---------------------------------------------------------------------- Soak

/// A friend's app, as far as shells go.
#[derive(Default)]
struct App {
    purse: i64,
    /// The ticket and buy-in it has down.
    hold: Option<(u64, u32)>,
}

#[derive(Default)]
struct Counts {
    paid: u32,
    given_back: u32,
    crashes: u32,
    paid_with_rooms_unwritten: u32,
}

struct World {
    dir: Dir,
    store: Store,
    now: u64,
    rng: Rng,
    apps: [App; 5],
    /// Posts still on their way: they may arrive much later.
    late: Vec<(usize, Ask)>,
    /// Posts that arrived, to arrive again.
    posted: Vec<(usize, Ask)>,
    /// Every due ever on disk, by room and ticket.
    dues: BTreeMap<u64, BTreeMap<u64, Due>>,
    given_back: BTreeSet<u64>,
    ticket: u64,
    rooms_blocked: bool,
    seed: u64,
}

const PURSE: i64 = 1000;

impl World {
    fn new(seed: u64) -> World {
        let dir = Dir::new();
        let store = store(&dir);
        let apps = std::array::from_fn(|_| App { purse: PURSE, hold: None });
        World { dir, store, now: T, rng: Rng::new(seed), apps, late: Vec::new(), posted: Vec::new(), dues: BTreeMap::new(), given_back: BTreeSet::new(), ticket: 0, rooms_blocked: false, seed }
    }

    fn n(&mut self, n: u64) -> u64 {
        self.rng.next_u64() % n
    }

    /// `post` reaches the site, and (unless lost) the answer its app.
    fn deliver(&mut self, who: usize, post: Ask, answered: bool, counts: &mut Counts) {
        let had = self.dues.len();
        let answer = ask(&mut self.store, NAMES[who], post.clone(), self.now);
        self.posted.push((who, post));
        self.check();
        if self.rooms_blocked && self.dues.len() > had {
            counts.paid_with_rooms_unwritten += 1;
        }
        if answered {
            self.heard(who, answer, counts);
        }
    }

    /// The app settles what it holds by an answer.
    fn heard(&mut self, who: usize, answer: Answer, counts: &mut Counts) {
        let Some(pot) = answer.pot else { return };
        let Some((ticket, stake)) = self.apps[who].hold else { return };
        let sure = !self.late.iter().any(|(w, p)| *w == who && ticket_of(p) == Some(ticket));
        if let Some(due) = pot.owed.iter().find(|d| d.ticket == ticket) {
            assert!(due.possible(stake), "seed {}: {due:?}", self.seed);
            self.apps[who] = App { purse: self.apps[who].purse + i64::from(due.pay), hold: None };
            counts.paid += 1;
            let got = Ask::PotGot { ticket };
            if self.n(4) > 0 {
                self.deliver(who, got, false, counts);
            }
        } else if sure && !pot.tickets.contains(&ticket) {
            self.apps[who] = App { purse: self.apps[who].purse + i64::from(stake), hold: None };
            self.given_back.insert(ticket);
            counts.given_back += 1;
        }
    }

    /// Take in what is on disk: a room's dues appear all at once, for
    /// everyone who paid, to the shell, and never for a buy-in given back.
    fn check(&mut self) {
        let mut now: BTreeMap<u64, BTreeMap<u64, Due>> = BTreeMap::new();
        for (_, due) in self.dir.dues() {
            let ticket = due.ticket;
            assert!(now.entry(due.room).or_default().insert(ticket, due).is_none(), "seed {}: paid twice", self.seed);
        }
        for (room, dues) in now {
            if let Some(before) = self.dues.get(&room) {
                assert!(dues.iter().all(|(t, d)| before.get(t).is_some_and(|b| (b.pay, b.of) == (d.pay, d.of))), "seed {}: room {room} paid again", self.seed);
                continue;
            }
            let first = dues.values().next().unwrap().clone();
            assert_eq!(dues.len(), usize::from(first.of), "seed {}: not everyone", self.seed);
            assert_eq!(dues.values().map(|d| d.pay).sum::<u32>(), first.stake * u32::from(first.of), "seed {}: {dues:?}", self.seed);
            assert!(dues.keys().all(|t| !self.given_back.contains(t)), "seed {}: paid after it was given back {dues:?}", self.seed);
            self.dues.insert(room, dues);
        }
    }

    /// The rooms still being sat in or played.
    fn rooms(&self) -> Vec<(u64, Option<u32>, bool)> {
        self.store.rooms.iter().filter(|r| !r.over()).map(|r| (r.id, r.stake(), r.started())).collect()
    }

    fn step(&mut self, counts: &mut Counts) {
        let who = self.n(5) as usize;
        let rooms = self.rooms();
        let pick = self.n(rooms.len().max(1) as u64) as usize;
        let room = rooms.get(pick).map_or(1, |r| r.0);
        let answered = self.n(10) > 0;
        match self.n(100) {
            // Open or sit, with a buy-in put down first.
            0..=24 => {
                if self.apps[who].hold.is_some() {
                    return;
                }
                self.ticket += 1;
                // Mostly to a table that waits, so that games fill and start.
                let target = rooms.iter().find(|r| !r.2 && r.1.is_some()).filter(|_| self.n(8) > 0);
                let stake = match target.and_then(|r| r.1) {
                    Some(stake) if self.n(8) > 0 => stake,
                    _ => BUY_INS[self.n(3) as usize],
                };
                let (ticket, pot) = (self.ticket, buy(self.ticket, stake));
                let post = target.map_or_else(|| open(pot), |r| Ask::Sit { room: r.0, pot });
                self.apps[who] = App { purse: self.apps[who].purse - i64::from(stake), hold: Some((ticket, stake)) };
                match self.n(20) {
                    0 => {}
                    1 | 2 => self.late.push((who, post)),
                    _ => self.deliver(who, post, answered, counts),
                }
            }
            25..=26 => self.deliver(who, open(None), answered, counts),
            27..=36 => self.deliver(who, Ask::Start { room, buddies: 2 }, answered, counts),
            37..=62 => {
                // Whoever's turn it is, mostly.
                let turn = self.store.rooms.iter().find(|r| r.id == room).and_then(|r| {
                    let seat = r.shown("", self.now).turn.first().copied()?;
                    NAMES.iter().position(|n| site(n) == r.seats()[seat].key)
                });
                let who = turn.filter(|_| self.n(5) > 0).unwrap_or(who);
                let m = 1 + self.n(3) as u8;
                self.deliver(who, play(room, m), answered, counts);
            }
            63..=66 => self.deliver(who, Ask::Leave { room }, answered, counts),
            67..=75 => {
                let post = Ask::PotGot { ticket: 0 };
                self.deliver(who, post, true, counts);
            }
            76..=79 => {
                if let Some(at) = (!self.late.is_empty()).then(|| self.rng.next_u64() as usize % self.late.len()) {
                    let (who, post) = self.late.remove(at);
                    self.deliver(who, post, answered, counts);
                }
            }
            80..=83 => {
                if let Some(at) = (!self.posted.is_empty()).then(|| self.rng.next_u64() as usize % self.posted.len()) {
                    let (who, post) = self.posted[at].clone();
                    self.deliver(who, post, answered, counts);
                }
            }
            84..=91 => {
                self.now += match self.n(20) {
                    0 if self.n(3) == 0 => ALONE_MS + self.n(ALONE_MS),
                    1..=5 => 30_000 + self.n(40_000),
                    _ => self.n(3000),
                };
            }
            92..=94 => {
                self.rooms_blocked = self.n(2) == 0;
                self.dir.block(FILE, self.rooms_blocked);
            }
            95 => {
                let on = self.n(3) == 0;
                self.dir.block("pot.json", on);
            }
            _ => {
                if self.n(3) > 0 {
                    return;
                }
                self.store = store(&self.dir);
                counts.crashes += 1;
                // A post of a buy-in that the disk never took, and then a
                // restart, is a post that never came: nobody can know it again.
                let used = self.dir.ledger()["tickets"].clone();
                self.posted.retain(|(_, p)| ticket_of(p).is_none_or(|t| used.get(t.to_string()).is_some()));
            }
        }
    }

    /// Everything arrives, the disk works, everyone looks until nothing is
    /// held: every shell is in a purse, and no more than there were.
    fn drain(&mut self, counts: &mut Counts) {
        self.dir.block(FILE, false);
        self.dir.block("pot.json", false);
        self.rooms_blocked = false;
        while let Some((who, post)) = self.late.pop() {
            self.deliver(who, post, true, counts);
        }
        for round in 0..60 {
            // Then nobody comes for a while, and after a day lobbies go.
            self.now += if round % 10 == 9 { LOBBY_MS } else { 40_000 };
            for who in 0..5 {
                self.deliver(who, Ask::PotGot { ticket: 0 }, true, counts);
            }
        }
        let held: Vec<_> = self.apps.iter().filter_map(|a| a.hold).collect();
        assert!(held.is_empty(), "seed {}: still down {held:?}", self.seed);
        assert_eq!(self.apps.iter().map(|a| a.purse).sum::<i64>(), 5 * PURSE, "seed {}", self.seed);
    }
}

fn ticket_of(post: &Ask) -> Option<u64> {
    match post {
        Ask::Open { pot, .. } | Ask::Sit { pot, .. } => pot.map(|b| b.ticket),
        _ => None,
    }
}

#[test]
fn no_shell_is_made_or_lost_whatever_happens() {
    let mut counts = Counts::default();
    let seeds: u64 = std::env::var("POT_SEEDS").ok().and_then(|s| s.parse().ok()).unwrap_or(25);
    for seed in 1..=seeds {
        let mut world = World::new(seed);
        for _ in 0..300 {
            world.step(&mut counts);
        }
        world.drain(&mut counts);
    }
    eprintln!("paid {} given back {} crashes {} paid with rooms.json behind {}", counts.paid, counts.given_back, counts.crashes, counts.paid_with_rooms_unwritten);
    assert!(counts.paid > seeds as u32 && counts.given_back > seeds as u32 && counts.crashes > 0 && counts.paid_with_rooms_unwritten > 0);
}

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use super::*;
use crate::pot::{self, Buy, Pot};

/// Take one or two from a pile; who takes the last wins.
#[derive(Serialize, Deserialize)]
struct Pile {
    left: u8,
    seats: usize,
    at: usize,
    won: Option<usize>,
}

impl Rules for Pile {
    const GAME: NightGame = NightGame::Cards;
    const NAME: &'static str = "Pile";
    const MIN_SEATS: usize = 2;
    const MAX_SEATS: usize = 3;
    const TURN_SECS: Option<u32> = Some(20);
    type Move = u8;
    type View = u8;

    fn new(seats: usize, _: &Value, _: u64, _: &mut Dice) -> Self {
        Pile { left: 4, seats, at: 0, won: None }
    }
    fn turn(&self) -> Vec<usize> {
        if self.won.is_some() {
            vec![]
        } else {
            vec![self.at]
        }
    }
    fn play(&mut self, seat: usize, m: u8, _: u64, _: &mut Dice) -> bool {
        if seat != self.at || self.won.is_some() || !(1..=2).contains(&m) || m > self.left {
            return false;
        }
        self.left -= m;
        if self.left == 0 {
            self.won = Some(seat);
        }
        self.at = (self.at + 1) % self.seats;
        true
    }
    fn view(&self, _: Option<usize>) -> u8 {
        self.left
    }
    fn winners(&self) -> Option<Vec<usize>> {
        self.won.map(|s| vec![s])
    }
    fn bot(&self, _: usize, _: BotStyle, _: &mut Dice) -> u8 {
        1
    }
}

static PILE: GameKind = GameKind::of::<Pile>();
const STYLE: BotStyle = BotStyle { temper: Temper::Sleepy, skill: 0 };

fn dice() -> impl FnMut(u32) -> u32 {
    |_| 0
}

fn two() -> Room {
    let mut room = Room::open(1, &PILE, "a", vec!["b".into()], Value::Null, 0);
    assert!(!room.sit("c", 0), "not asked");
    assert!(room.sit("b", 0));
    assert!(!room.start("b", &[], 0, 0, &mut dice()), "only the host deals");
    assert!(room.start("a", &[], 0, 0, &mut dice()));
    room
}

#[test]
fn friends_play_to_a_winner_reported_once() {
    let mut room = two();
    assert!(!room.play("b", &json!(1), 1000, &mut dice()), "not b's turn");
    assert!(!room.play("a", &json!("two"), 1000, &mut dice()));
    assert!(room.play("a", &json!(2), 1000, &mut dice()));
    assert!(room.play("b", &json!(2), 2000, &mut dice()));
    let done = room.take_finished().unwrap();
    assert_eq!((done.winners, done.players, done.ended), (vec!["b".to_owned()], vec!["a".to_owned(), "b".to_owned()], 2));
    assert!(room.take_finished().is_none());
}

#[test]
fn a_buddy_fills_the_table_and_its_win_is_nobodys() {
    let mut room = Room::open(1, &PILE, "a", vec![], Value::Null, 0);
    assert!(room.start("a", &[("c".to_owned(), STYLE)], 0, 0, &mut dice()));
    assert!(room.play("a", &json!(2), 0, &mut dice()));
    assert_eq!(room.next_due(), Some(BOT_MS));
    assert!(!room.tick(BOT_MS - 1, &mut dice()));
    assert!(room.tick(BOT_MS, &mut dice()));
    assert!(room.play("a", &json!(1), 3000, &mut dice()));
    assert!(room.over());
    assert!(room.take_finished().is_none(), "one friend alone is practice");
}

#[test]
fn slow_and_away_friends_are_moved_for() {
    let mut room = two();
    assert_eq!(room.next_due(), Some(20_000));
    assert!(room.presence(|k| k != "a"));
    assert_eq!(room.next_due(), Some(AWAY_MS));
    assert!(room.tick(AWAY_MS, &mut dice()));
    assert_eq!(room.shown("b", AWAY_MS).turn, vec![1]);
}

#[test]
fn leaving_hands_the_seat_to_the_buddy() {
    let mut room = two();
    assert!(room.leave("a", STYLE, 0));
    assert!(room.tick(BOT_MS, &mut dice()));
    assert_eq!(room.host(), Some("b"));
    assert!(!room.empty());
    assert!(room.leave("b", STYLE, BOT_MS));
    assert!(room.empty());
}

#[test]
fn a_saved_room_goes_on_and_hides_from_the_seatless() {
    let room = two();
    let saved = serde_json::to_string(&room.save()).unwrap();
    let mut back = Room::load(serde_json::from_str(&saved).unwrap(), |_| Some(&PILE)).unwrap();
    assert_eq!(back.shown("a", 0).view, Some(json!(4)));
    assert_eq!(back.shown("z", 0).view, None);
    assert!(back.play("a", &json!(1), 0, &mut dice()));
}

// ------------------------------------------------------------------ Pot rooms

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
}

impl Rules for Race {
    const GAME: NightGame = NightGame::Dice;
    const NAME: &'static str = "Race";
    const MIN_SEATS: usize = 1;
    const MAX_SEATS: usize = 8;
    const TURN_SECS: Option<u32> = None;
    const POT: Pot = Pot::May;
    type Move = u8;
    type View = Vec<u8>;

    fn new(seats: usize, _: &Value, _: u64, _: &mut Dice) -> Self {
        Race { scores: vec![0; seats], moves: 0 }
    }
    fn turn(&self) -> Vec<usize> {
        if self.moves == 2 * self.scores.len() {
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
        (self.moves == 2 * self.scores.len()).then(|| if first.len() == self.scores.len() { vec![] } else { first })
    }
    fn places(&self, _: usize) -> Vec<Vec<usize>> {
        self.ranked()
    }
    fn bot(&self, _: usize, _: BotStyle, _: &mut Dice) -> u8 {
        1
    }
}

/// The race as a game only ever played for a pot, under Igloo 21's name.
struct Only;

impl Only {
    fn kind() -> GameKind {
        let mut kind = GameKind::of::<Race>();
        (kind.pot, kind.game) = (Pot::Only, NightGame::Igloo21);
        kind
    }
}

static RACE: GameKind = GameKind::of::<Race>();

fn buy(ticket: u64) -> Option<Buy> {
    Some(Buy { stake: 50, ticket })
}

/// A started pot game of `n` friends: "a", "b", ... with tickets 1, 2, ...
fn pot_of(kind: &'static GameKind, n: usize) -> Room {
    let mut room = Room::open_with(7, kind, "a", vec![], Value::Null, buy(1), 0).unwrap();
    for i in 1..n {
        assert!(room.sit_with(&name(i), buy(i as u64 + 1), 0));
    }
    assert!(room.start("a", &[("z".to_owned(), STYLE)], 3, 0, &mut dice()));
    room
}

fn name(i: usize) -> String {
    char::from(b'a' + i as u8).to_string()
}

fn pays_of(room: &Room) -> Vec<(String, u8, u32)> {
    room.dues(9).into_iter().map(|(key, d)| (key, d.place, d.pay)).collect()
}

fn due(key: &str, place: u8, pay: u32) -> (String, u8, u32) {
    (key.to_owned(), place, pay)
}

#[test]
fn who_may_put_down_what() {
    let open = |kind, buy| Room::open_with(1, kind, "a", vec![], Value::Null, buy, 0);
    assert!(open(&PILE, buy(1)).is_none(), "never for a pot");
    assert!(open(&PILE, None).is_some());
    let only: &'static GameKind = Box::leak(Box::new(Only::kind()));
    assert!(open(only, None).is_none() && open(only, buy(1)).is_some());
    for bad in [Buy { stake: 30, ticket: 1 }, Buy { stake: 50, ticket: 0 }] {
        assert!(open(&RACE, Some(bad)).is_none());
    }
    let mut pot = open(&RACE, buy(1)).unwrap();
    assert!(!pot.sit("b", 0) && !pot.sit_with("b", Some(Buy { stake: 25, ticket: 2 }), 0) && !pot.sit_with("b", buy(1), 0));
    assert!(!pot.start("a", &[("z".to_owned(), STYLE)], 3, 0, &mut dice()), "friends only, two at the least");
    for i in 1..pot::MOST_SEATS {
        assert!(pot.sit_with(&name(i), buy(i as u64 + 1), 0));
    }
    assert!(!pot.sit_with("g", buy(9), 0), "six pay into a pot at most");
    assert!(pot.leave("b", STYLE, 0));
    assert_eq!(pot.seats().iter().map(|s| s.ticket).collect::<Vec<_>>(), [1, 3, 4, 5, 6]);
    assert!(pot.start("a", &[("z".to_owned(), STYLE)], 3, 0, &mut dice()));
    assert_eq!(pot.seats().len(), 5, "no buddies beside them");
    let mut fun = open(&RACE, None).unwrap();
    assert!(!fun.sit_with("b", buy(2), 0));
}

#[test]
fn a_pot_is_told_only_once_written_down() {
    let mut room = pot_of(&RACE, 4);
    for (seat, m) in [3, 2, 1, 1, 3, 2, 1, 1].into_iter().enumerate() {
        assert!(room.play(&name(seat % 4), &json!(m), 1000, &mut dice()));
    }
    let shown = room.shown("a", 1000);
    assert_eq!((shown.over, shown.settling, shown.winners, shown.turn, shown.stake), (false, true, vec![], vec![], Some(50)));
    assert!(room.over() && room.take_finished().is_none());
    assert_eq!(pays_of(&room), [due("a", 1, 130), due("b", 2, 70), due("c", 3, 0), due("d", 3, 0)]);
    room.paid(2000);
    let shown = room.shown("a", 2000);
    assert_eq!((shown.over, shown.settling, shown.winners), (true, false, vec![0]));
    let done = room.take_finished().unwrap();
    assert_eq!((done.pot, done.winners, done.players.len(), done.ended), (true, vec!["a".to_owned()], 4, 1));
    room.paid(3000);
    assert!(room.take_finished().is_none());
    // Getting up afterwards changes nothing of what is owed.
    assert!(room.leave("a", STYLE, 3000));
    assert_eq!(pays_of(&room)[0], due("a", 1, 130));
}

#[test]
fn leaving_a_pot_game_gives_up_the_buy_in() {
    let mut room = pot_of(&RACE, 3);
    assert!(room.play("a", &json!(3), 0, &mut dice()));
    assert!(room.leave("a", STYLE, 0));
    assert_eq!((room.seat_of("a"), room.host(), room.over()), (None, Some("b"), false));
    assert!(!room.play("a", &json!(3), 0, &mut dice()) && !room.leave("a", STYLE, 0));
    assert!(room.play("b", &json!(1), 0, &mut dice()));
    assert!(room.play("c", &json!(2), 0, &mut dice()));
    // The seat is played on, plainly.
    assert_eq!(room.next_due(), Some(BOT_MS));
    assert!(room.tick(BOT_MS, &mut dice()));
    assert!(room.play("b", &json!(2), 2000, &mut dice()));
    assert!(room.play("c", &json!(3), 2000, &mut dice()));
    // Seat a has the most points but one, and neither wins nor is placed.
    assert_eq!(pays_of(&room), [due("a", 3, 0), due("b", 2, 0), due("c", 1, 150)]);
}

#[test]
fn the_last_one_in_has_won() {
    let mut room = pot_of(&RACE, 3);
    assert!(room.leave("c", STYLE, 0));
    assert!(room.leave("a", STYLE, 5000));
    assert!(room.over() && room.next_due().is_none() && !room.tick(100_000, &mut dice()));
    assert_eq!(pays_of(&room), [due("a", 3, 0), due("b", 1, 150), due("c", 3, 0)]);
    room.paid(6000);
    assert_eq!(room.shown("b", 6000).winners, [1]);
    assert_eq!(room.take_finished().unwrap().winners, ["b"]);
}

#[test]
fn three_turns_run_out_and_the_seat_is_out() {
    let mut room = pot_of(&RACE, 2);
    // No turn time of the game's own: a minute, away or not.
    assert!(room.presence(|k| k != "a"));
    assert_eq!(room.next_due(), Some(60_000));
    assert!(!room.tick(59_999, &mut dice()) && room.tick(60_000, &mut dice()));
    assert_eq!(room.seats()[0].missed, 1);
    assert!(room.play("b", &json!(1), 60_000, &mut dice()));
    assert!(room.tick(120_000, &mut dice()));
    assert_eq!((room.seats()[0].missed, room.over()), (2, false));
    assert!(room.play("b", &json!(1), 120_000, &mut dice()));
    assert_eq!(room.shown("b", 120_000).winners, Vec::<usize>::new());

    let mut room = pot_of(&RACE, 3);
    let mut now = 0;
    // "b" plays in time once, which clears the count.
    for turn in 0..5 {
        now += 60_000;
        if turn == 4 {
            assert!(room.play("b", &json!(1), now, &mut dice()));
        } else {
            assert!(room.tick(now, &mut dice()));
        }
    }
    assert_eq!(room.seats().iter().map(|s| s.missed).collect::<Vec<_>>(), [2, 0, 1]);
    now += 60_000;
    assert!(room.tick(now, &mut dice()));
    assert_eq!((room.seats()[2].missed, room.seats()[2].out, room.seats()[2].buddy), (2, false, None));
}

#[test]
fn a_third_miss_puts_a_seat_out() {
    let mut room = pot_of(&RACE, 3);
    room.seats[0].missed = 2;
    assert!(room.tick(60_000, &mut dice()));
    assert!(room.seats()[0].out && room.seats()[0].buddy.is_some() && room.seat_of("a").is_none());
    room.seats[1].missed = 2;
    assert!(room.tick(120_000, &mut dice()));
    assert_eq!((room.over(), room.last_in), (true, Some(2)));
}

#[test]
fn clocks_stop_while_nobody_is_there() {
    let mut room = pot_of(&RACE, 2);
    assert!(room.presence(|_| false));
    assert_eq!((room.next_due(), room.shown("a", 0).left_ms), (None, None));
    assert!(!room.tick(1_000_000, &mut dice()));
    assert!(room.presence(|k| k == "b"));
    assert!(!room.tick(1_000_000, &mut dice()));
    assert_eq!(room.next_due(), Some(1_060_000));
    room.hear(1_000_000);
    assert!(!room.abandoned(1_000_009, 10) && room.abandoned(1_000_010, 10));
}

#[test]
fn a_pot_room_goes_on_after_a_restart() {
    let mut room = pot_of(&RACE, 2);
    assert!(room.play("a", &json!(2), 0, &mut dice()));
    room.seats[1].missed = 1;
    let saved = serde_json::to_string(&room.save()).unwrap();
    let mut back = Room::load(serde_json::from_str(&saved).unwrap(), |_| Some(&RACE)).unwrap();
    assert!(!back.abandoned(u64::MAX, 0), "not looked at yet");
    back.resume(500_000);
    assert_eq!((back.stake(), back.next_due(), back.seats()), (Some(50), Some(560_000), room.seats()));
    // A table for fun is written as it always was.
    let fun = serde_json::to_string(&two().save()).unwrap();
    for word in ["stake", "settled", "last_in", "ticket", "out", "missed", "stood_since"] {
        assert!(!fun.contains(&format!("\"{word}\"")), "{word}");
    }
}

#[test]
fn igloo_21_for_the_pot_is_told_to_nobody() {
    let only: &'static GameKind = Box::leak(Box::new(Only::kind()));
    let mut room = pot_of(only, 2);
    assert!(room.leave("a", STYLE, 0));
    room.paid(0);
    assert!(room.settled() && room.take_finished().is_none());
}

// -------------------------------------------------------------- Game clocks

const HOURS_4: u64 = 4 * 3_600_000;

/// Chess for the pot, "a" White: it moved at 1 min and "b" has thought 40 s.
fn pot_chess() -> Room {
    let chess = super::kind(NightGame::Chess).unwrap();
    let mut room = pot_of(chess, 2);
    assert!(room.play("a", &json!({"move": "e2e4"}), 60_000, &mut dice()));
    assert!(!room.tick(100_000, &mut dice()));
    room.hear(100_000);
    room
}

fn chess(room: &Room) -> crate::chess::table::View {
    serde_json::from_value(room.shown("a", 0).view.unwrap()).unwrap()
}

/// Both clocks as they were when the friends left, 40 s into "b"'s turn.
fn assert_as_left(room: &Room, back: u64) {
    let view = chess(room);
    assert_eq!((room.over(), view.end), (false, None));
    assert_eq!((view.left_ms, view.deadline), ([545_000, 600_000], back + 560_000));
}

#[test]
fn chess_clocks_stop_while_nobody_is_there() {
    let mut room = pot_chess();
    assert!(room.presence(|_| false));
    assert!(!room.tick(HOURS_4, &mut dice()));
    assert!(room.presence(|_| true));
    assert!(!room.tick(HOURS_4, &mut dice()));
    assert_as_left(&room, HOURS_4);

    // A move that arrives before the next tick is not too late either.
    let mut room = pot_chess();
    assert!(room.presence(|_| false) && room.presence(|_| true));
    assert!(room.play("b", &json!({"move": "e7e5"}), HOURS_4, &mut dice()));
    assert_eq!(chess(&room).left_ms, [545_000, 565_000]);
}

#[test]
fn chess_clocks_stop_over_a_restart() {
    let reload = |room: &Room| {
        let saved = serde_json::to_string(&room.save()).unwrap();
        Room::load(serde_json::from_str(&saved).unwrap(), super::kind).unwrap()
    };
    // Written down with nobody there, and not looked at for a while.
    let mut room = pot_chess();
    assert!(room.presence(|_| false));
    let mut back = reload(&reload(&room));
    back.resume(HOURS_4);
    assert!(!back.tick(2 * HOURS_4, &mut dice()));
    assert!(back.presence(|_| true));
    assert!(!back.tick(2 * HOURS_4, &mut dice()));
    assert_as_left(&back, 2 * HOURS_4);

    // Written down under way: the turn begins again, as the room's own does.
    let mut back = reload(&pot_chess());
    back.resume(HOURS_4);
    assert!(!back.tick(HOURS_4, &mut dice()));
    assert_eq!((back.over(), chess(&back).deadline), (false, HOURS_4 + 600_000));
}

#[test]
fn a_chess_clock_runs_while_anyone_is_there() {
    // "b" is to move; only "a" is away, then only "b".
    for away in ["a", "b"] {
        let mut room = pot_chess();
        room.presence(|k| k != away);
        assert!(!room.tick(200_000, &mut dice()));
        room.presence(|_| true);
        assert!(!room.tick(200_000, &mut dice()));
        assert_eq!(chess(&room).deadline, 660_000, "{away}");
    }
}

#[test]
fn a_pot_chess_game_is_still_lost_on_time() {
    let mut room = pot_chess();
    // Turns short of the room's five minutes, until "b" has none left.
    assert!(room.play("b", &json!({"move": "e7e5"}), 300_000, &mut dice()));
    assert!(room.play("a", &json!({"move": "g1f3"}), 301_000, &mut dice()));
    assert!(room.play("b", &json!({"move": "b8c6"}), 590_000, &mut dice()));
    assert!(room.play("a", &json!({"move": "f1c4"}), 591_000, &mut dice()));
    let deadline = chess(&room).deadline;
    assert!(!room.tick(deadline - 1, &mut dice()));
    assert!(room.tick(deadline, &mut dice()));
    room.paid(deadline);
    assert_eq!((room.over(), room.shown("a", deadline).winners), (true, vec![0]));
}

#[test]
fn an_igloo_21_beat_has_one_wait_for_all() {
    let igloo = super::kind(NightGame::Igloo21).unwrap();
    let mut room = pot_of(igloo, 3);
    let pick = json!("stand");
    assert!(room.play("a", &pick, 20_000, &mut dice()));
    assert_eq!(room.next_due(), Some(30_000), "a pick is no new beat");
    assert!(room.tick(30_000, &mut dice()));
    assert_eq!(room.next_due(), Some(30_000), "nor is a turn that ran out");
    assert!(room.tick(30_000, &mut dice()));
    assert_eq!(room.seats().iter().map(|s| s.missed).collect::<Vec<_>>(), [0, 1, 1]);
}

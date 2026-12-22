use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use super::*;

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

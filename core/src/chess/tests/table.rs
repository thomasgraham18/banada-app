use serde_json::{json, Value};

use crate::{
    buddy::Temper,
    chess::{
        table::{Play, Strength, Table, View},
        Draw, End, Game, How, Side,
    },
    gamenight_result::{Finished, Moment, NightGame},
    pot::Buy,
    rooms::{kind, BotStyle, Room, Rules, BOT_MS},
};

const STYLE: BotStyle = BotStyle { temper: Temper::Sleepy, skill: 1 };

fn dice() -> impl FnMut(u32) -> u32 {
    |_| 0
}

/// "a" hosts and is White.
fn room(options: Value) -> Room {
    let chess = kind(NightGame::Chess).expect("chess is at the table");
    let mut room = Room::open(1, chess, "a", vec![], options, 0);
    assert!(room.sit("b", 0));
    assert!(!room.sit("c", 0), "two seats");
    assert!(room.start("a", &[], 0, 0, &mut dice()));
    room
}

fn friends() -> Room {
    room(json!({"side": "white"}))
}

fn send(room: &mut Room, key: &str, m: Value, now: u64) -> bool {
    room.play(key, &m, now, &mut dice())
}

fn view(room: &Room) -> View {
    serde_json::from_value(room.shown("z", 0).view.expect("anyone may watch")).unwrap()
}

/// Alternate from "a", starting at whoever is to move.
fn play(room: &mut Room, moves: &str) {
    for m in moves.split(' ') {
        let key = if view(room).moves.len().is_multiple_of(2) { "a" } else { "b" };
        assert!(send(room, key, json!({ "move": m }), 1000), "{m}");
    }
}

/// Ten moves each with no repetition to speak of.
const TEN_EACH: &str = "a2a3 a7a6 b2b3 b7b6 c2c3 c7c6 d2d3 d7d6 e2e3 e7e6 f2f3 f7f6 g2g3 g7g6 h2h3 h7h6 a3a4 a6a5 b3b4 b6b5";

#[test]
fn a_whole_game_to_checkmate_reported_once() {
    let mut room = friends();
    play(&mut room, "e2e4 e7e5 f1c4 b8c6 d1h5 g8f6 h5f7");
    assert!(room.over());
    assert_eq!(view(&room).end, Some(End::Won { by: Side::White, how: How::Checkmate }));
    assert_eq!(room.shown("b", 0).winners, vec![0]);
    let done = room.take_finished().expect("a finish on the board always counts");
    assert_eq!(
        done,
        Finished {
            game: NightGame::Chess,
            started: 0,
            ended: 1,
            players: vec!["a".into(), "b".into()],
            winners: vec!["a".into()],
            moment: Some(Moment { word: "quick_mate".into(), about: "b".into(), by: Some("a".into()), n: 3 }),
            pot: false,
        }
    );
    assert!(room.take_finished().is_none());
    assert!(!send(&mut room, "b", json!({"move": "e8f7"}), 1000));
}

#[test]
fn moves_off_turn_or_against_the_rules_are_refused() {
    let mut room = friends();
    assert!(!send(&mut room, "b", json!({"move": "e7e5"}), 0));
    assert!(!send(&mut room, "b", json!({"move": "e2e4"}), 0), "not b's pawn");
    assert!(!send(&mut room, "a", json!({"move": "e2e5"}), 0));
    assert!(!send(&mut room, "a", json!({"move": "nonsense"}), 0));
    assert!(!send(&mut room, "a", json!("checkmate"), 0));
    assert!(!send(&mut room, "z", json!("resign"), 0));
    assert!(view(&room).moves.is_empty());
    assert_eq!(room.shown("a", 0).turn, vec![0]);
}

#[test]
fn resigning_counts_from_ten_moves_each() {
    for (plies, counted) in [(0, false), (19, false), (20, true)] {
        let mut room = friends();
        let moves: Vec<&str> = TEN_EACH.split(' ').take(plies).collect();
        if plies > 0 {
            play(&mut room, &moves.join(" "));
        }
        // Off turn or not.
        assert!(send(&mut room, "a", json!("resign"), 2000));
        assert!(room.over());
        assert_eq!(view(&room).end, Some(End::Won { by: Side::Black, how: How::Resigned }));
        assert_eq!(view(&room).counts, counted, "{plies}");
        let report = room.take_finished();
        assert_eq!(report.map(|r| r.winners), counted.then(|| vec!["b".to_owned()]), "{plies}");
    }
}

#[test]
fn leaving_gives_the_game_up() {
    let mut room = friends();
    play(&mut room, TEN_EACH);
    assert!(room.leave("b", STYLE, 3000));
    assert_eq!(view(&room).end, Some(End::Won { by: Side::White, how: How::Left }));
    assert_eq!(room.take_finished().unwrap().winners, vec!["a".to_owned()]);
}

#[test]
fn draw_offers() {
    let mut room = friends();
    assert!(!send(&mut room, "b", json!("accept_draw"), 0), "nothing offered");
    assert!(send(&mut room, "b", json!("offer_draw"), 0));
    assert_eq!(view(&room).offer, Some(1));
    assert!(!send(&mut room, "b", json!("accept_draw"), 0), "not one's own");
    assert!(send(&mut room, "a", json!("decline_draw"), 0));
    assert_eq!(view(&room).offer, None);
    assert!(!send(&mut room, "b", json!("offer_draw"), 0), "one a move");
    // By moving on, too.
    assert!(send(&mut room, "a", json!("offer_draw"), 0));
    play(&mut room, "e2e4");
    assert_eq!(view(&room).offer, Some(0), "it travels with the move");
    play(&mut room, "e7e5");
    assert_eq!(view(&room).offer, None);
    assert!(send(&mut room, "b", json!("offer_draw"), 1000));
    assert!(send(&mut room, "a", json!("accept_draw"), 1000));
    assert_eq!(view(&room).end, Some(End::Drawn(Draw::Agreed)));
    assert_eq!(room.shown("a", 0).winners, Vec::<usize>::new());
    assert!(room.over() && room.take_finished().is_none(), "too early to count");
}

#[test]
fn a_live_clock_runs_out() {
    let mut room = room(json!({"side": "white", "pace": "quick"}));
    assert!(!room.slow());
    assert_eq!(room.next_due(), Some(300_000));
    assert!(send(&mut room, "a", json!({"move": "e2e4"}), 100_000));
    assert_eq!(view(&room).left_ms, [203_000, 300_000]);
    assert_eq!(room.next_due(), Some(400_000));
    assert!(!room.tick(399_999, &mut dice()));
    assert!(!send(&mut room, "b", json!({"move": "e7e5"}), 400_000), "too late");
    assert!(room.tick(400_000, &mut dice()));
    assert!(room.over());
    assert_eq!(view(&room).end, Some(End::Won { by: Side::White, how: How::Time }));
    assert_eq!(room.next_due(), None);
    assert!(room.take_finished().is_none(), "one move is no game");
}

#[test]
fn by_post_is_slow_and_times_each_move() {
    let mut room = room(json!({"side": "black", "pace": "day3"}));
    assert!(room.slow() && room.shown("a", 0).slow);
    assert_eq!(room.shown("a", 0).turn, vec![1], "b has White");
    const DAY: u64 = 86_400_000;
    assert_eq!(room.next_due(), Some(3 * DAY));
    assert!(send(&mut room, "b", json!({"move": "e2e4"}), 2 * DAY));
    assert_eq!(room.next_due(), Some(5 * DAY));
    assert!(room.tick(5 * DAY, &mut dice()));
    assert_eq!(view(&room).end, Some(End::Won { by: Side::White, how: How::Time }));
}

#[test]
fn a_saved_game_goes_on() {
    let mut room = friends();
    play(&mut room, "e2e4 e7e5");
    let chess = kind(NightGame::Chess).unwrap();
    let load = |room: &Room| {
        let text = serde_json::to_string(&room.save()).unwrap();
        Room::load(serde_json::from_str(&text).unwrap(), |_| Some(chess)).unwrap()
    };
    let mut back = load(&room);
    assert_eq!(view(&back), view(&room));
    assert!(send(&mut back, "a", json!("resign"), 1000));
    assert_eq!(view(&load(&back)).end, Some(End::Won { by: Side::Black, how: How::Resigned }));
}

#[test]
fn a_buddy_plays_the_other_seat() {
    let chess = kind(NightGame::Chess).unwrap();
    let mut room = Room::open(1, chess, "a", vec![], json!({"side": "white"}), 0);
    assert!(room.start("a", &[("c".to_owned(), STYLE)], 0, 0, &mut dice()));
    let mut now = 0;
    for _ in 0..15 {
        let m = Game::from_moves(&view(&room).moves).unwrap().legal()[0];
        assert!(send(&mut room, "a", json!({ "move": m }), now));
        now += BOT_MS;
        if room.over() {
            return;
        }
        assert_eq!(room.next_due(), Some(now));
        assert!(room.tick(now, &mut dice()), "the buddy moves");
    }
    assert_eq!(view(&room).moves.len(), 30);
}

#[test]
fn a_buddy_takes_a_draw_it_likes() {
    // Level, and 15 moves each.
    let moves = format!("{TEN_EACH} a1a2 a8a7 h1h2 h8h7 a2a1 a7a8 h2h1 h7h8 b1a3 b8a6");
    let moves: Vec<&str> = moves.split(' ').collect();
    let state = |offer: Value| -> Table {
        serde_json::from_value(json!({
            "pace": "standard", "white": 1, "moves": moves, "end": null, "offer": offer,
            "offered": [null, null], "left": [600000, 600000], "since": 0,
        }))
        .unwrap()
    };
    assert_eq!(state(json!(0)).bot(1, STYLE, &mut dice()), Play::AcceptDraw);
    assert!(matches!(state(Value::Null).bot(1, STYLE, &mut dice()), Play::Move(_)));
    assert!(serde_json::from_value::<Table>(json!({"moves": ["e2e5"]})).is_err());
}

#[test]
fn a_game_on_this_pc_has_no_clock() {
    let mut room = room(json!({"side": "white", "solo": true}));
    assert!(view(&room).untimed);
    assert_eq!(room.next_due(), None, "nothing runs out");
    assert!(!room.tick(u64::MAX / 2, &mut dice()));
    assert!(send(&mut room, "a", json!({"move": "e2e4"}), 90 * 24 * 3_600_000));
}

#[test]
fn strength_moves_a_buddy_a_step_and_never_past_the_walrus() {
    let young = BotStyle { temper: Temper::Brave, skill: 0 };
    let old = BotStyle { temper: Temper::Brave, skill: 3 };
    assert_eq!(Strength::Easy.style(young).level, 0);
    assert_eq!(Strength::Easy.style(old).level, 2);
    assert_eq!(Strength::Own.style(old).level, 3);
    assert_eq!(Strength::Hard.style(young).level, 1);
    assert_eq!(Strength::Hard.style(old).level, 3, "only the Walrus plays at 4");
    let walrus = Strength::Walrus.style(young);
    assert_eq!((walrus.level, walrus.temper), (4, None));
    assert_eq!(view(&room(json!({"strength": "walrus"}))).strength, Strength::Walrus);
}

#[test]
fn carrying_on_later_turns_a_live_game_slow() {
    let mut room = friends();
    assert!(send(&mut room, "a", json!("offer_later"), 1000));
    assert!(!send(&mut room, "a", json!("accept_later"), 1000), "not one's own");
    // A move by the other side turns it down.
    play(&mut room, "e2e4 e7e5");
    assert_eq!(view(&room).later, None);
    assert!(!room.slow());
    assert!(send(&mut room, "b", json!("offer_later"), 2000));
    assert!(send(&mut room, "a", json!("accept_later"), 5000));
    assert!(room.slow() && room.shown("a", 5000).slow);
    const DAY: u64 = 86_400_000;
    assert_eq!(view(&room).left_ms, [3 * DAY; 2]);
    assert_eq!(room.next_due(), Some(5000 + 3 * DAY));
    assert!(!send(&mut room, "a", json!("offer_later"), 6000), "already slow");
    let chess = kind(NightGame::Chess).unwrap();
    let text = serde_json::to_string(&room.save()).unwrap();
    let back = Room::load(serde_json::from_str(&text).unwrap(), |_| Some(chess)).unwrap();
    assert!(back.slow());
    assert_eq!(view(&back), view(&room));
}

#[test]
fn no_carrying_on_later_alone_by_post_or_for_shells() {
    for options in [json!({"side": "white", "solo": true}), json!({"side": "white", "pace": "day1"})] {
        assert!(!send(&mut room(options), "a", json!("offer_later"), 0));
    }
    let chess = kind(NightGame::Chess).unwrap();
    let buy = |ticket| Some(Buy { stake: 25u32.into(), ticket });
    let mut pot = Room::open_with(1, chess, "a", vec![], Value::Null, buy(1), 0).expect("a pot table");
    assert!(pot.sit_with("b", buy(2), 0));
    assert!(pot.start("a", &[], 0, 0, &mut dice()));
    assert!(view(&pot).pot);
    assert!(!send(&mut pot, "a", json!("offer_later"), 0) && !send(&mut pot, "b", json!("offer_later"), 0));
}

#[test]
fn taking_back_and_hints_are_for_games_on_this_pc() {
    let solo = || room(json!({"side": "white", "solo": true}));
    let mut r = solo();
    assert!(!send(&mut r, "a", json!("take_back"), 0), "nothing to take back");
    // While the buddy is about to move: just the one move.
    assert!(send(&mut r, "a", json!({"move": "e2e4"}), 0));
    assert!(send(&mut r, "a", json!("take_back"), 0));
    assert_eq!((view(&r).moves.len(), view(&r).backs_left), (0, 2));
    // After its answer: both.
    play(&mut r, "e2e4 e7e5");
    assert!(send(&mut r, "a", json!("take_back"), 0));
    assert!(view(&r).moves.is_empty());
    assert!(send(&mut r, "a", json!("hint"), 0));
    assert!(view(&r).hint.is_some());
    assert!(!send(&mut r, "a", json!("hint"), 0), "one is showing");
    play(&mut r, "e2e4 e7e5");
    assert_eq!((view(&r).hint, view(&r).hints_left), (None, 2));
    for mut r in [friends(), room(json!({"side": "white", "solo": true, "strength": "walrus"}))] {
        play(&mut r, "e2e4 e7e5");
        assert!(!send(&mut r, "a", json!("take_back"), 1000) && !send(&mut r, "a", json!("hint"), 1000));
    }
}

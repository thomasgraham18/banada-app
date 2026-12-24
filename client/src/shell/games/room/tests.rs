//! What a pot table offers, says and sends, frame by frame without a window.

use std::{
    fs,
    path::PathBuf,
    sync::{Arc, Mutex},
};

use banada_core::{
    buddy::{Friend, Standing},
    gamenight::{Guest, NightState, NightView, Phase, Rsvp},
    open_games::Closed,
    pot::{Buy, Due, PotState},
    rooms::SeatView,
    talk::{GameBoard, Line, TalkAnswer, Tally},
};
use eframe::egui::{vec2, Event, PointerButton, Pos2, Rect};

use super::lobby::games::{shown, Choice, Filter};
use super::*;
use crate::games::economy::pot::{self as money, SILENT_SECS};

struct Rig {
    /// Where the page last asked to go.
    nav: Option<Nav>,
    ctx: egui::Context,
    room: GameRoom,
    igloo: Igloo,
    settings: crate::services::settings::SettingsStore,
    notes: Notifications,
    /// What the made-up site answers, and what it was asked.
    answer: Arc<Mutex<Answer>>,
    asked: Arc<Mutex<Vec<Ask>>>,
    dir: Option<PathBuf>,
    time: f64,
    /// The words of the last frame, with where each stands.
    said: Vec<(String, Pos2)>,
    window: egui::Vec2,
}

impl Drop for Rig {
    fn drop(&mut self) {
        if let Some(dir) = &self.dir {
            let _ = fs::remove_dir_all(dir);
        }
    }
}

fn takes_buy_ins() -> Answer {
    Answer {
        pot: Some(PotState::default()),
        ..Answer::default()
    }
}

fn view(
    id: u64,
    game: NightGame,
    seats: &[&str],
    your: Option<usize>,
    stake: Option<u32>,
) -> RoomView {
    RoomView {
        id,
        game,
        seats: seats
            .iter()
            .map(|k| SeatView {
                key: (*k).to_owned(),
                buddy: false,
                away: false,
            })
            .collect(),
        host: seats.first().map(|k| (*k).to_owned()),
        invited: Vec::new(),
        slow: false,
        your,
        started: false,
        over: false,
        stake,
        settling: false,
        winners: Vec::new(),
        turn: Vec::new(),
        left_ms: None,
        view: None,
    }
}

impl Rig {
    /// `name`: of its own folder; empty for a PC that can't save.
    fn new(name: &str, shells: u32, answer: Answer) -> Rig {
        let dir = (!name.is_empty()).then(|| {
            std::env::temp_dir().join(format!("banada-room-pot-{name}-{}", std::process::id()))
        });
        if let Some(dir) = &dir {
            let _ = fs::remove_dir_all(dir);
            fs::create_dir_all(dir).unwrap();
        }
        let mut igloo = Igloo::open(dir.clone(), "me");
        igloo.update(|s| s.shells = shells.into());
        let ctx = egui::Context::default();
        kit::setup(&ctx);
        let (answer, asked) = (
            Arc::new(Mutex::new(answer)),
            Arc::new(Mutex::new(Vec::new())),
        );
        let (says, hears) = (answer.clone(), asked.clone());
        let service = Service::fake(Arc::new(move |question| {
            if let Err(ask) = question {
                hears.lock().unwrap().push(ask);
            }
            Ok(says.lock().unwrap().clone())
        }));
        let room = GameRoom {
            service: Some(service),
            ..GameRoom::default()
        };
        let mut rig = Rig {
            nav: None,
            ctx,
            room,
            igloo,
            settings: crate::shell::games::tests::settings(),
            notes: Notifications::default(),
            answer,
            asked,
            dir,
            time: 1.0,
            said: Vec::new(),
            window: vec2(1100.0, 2400.0),
        };
        rig.settle();
        rig
    }

    fn poll(&mut self) {
        self.room
            .poll(&self.ctx, true, &mut self.igloo, &[], &mut self.notes);
    }

    fn frame(&mut self, events: Vec<Event>) {
        self.poll();
        self.time += 0.2;
        let input = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, self.window)),
            time: Some(self.time),
            events,
            ..Default::default()
        };
        let mut desk = Desk {
            igloo: &mut self.igloo,
            settings: &mut self.settings,
            notes: &mut self.notes,
            moves: true,
            village: &mut Default::default(),
        };
        let (room, mut nav) = (&mut self.room, None);
        let mut out = self.ctx.run_ui(input, |ui| {
            nav = room.show(ui, &mut desk, &[]);
        });
        self.nav = nav.or(self.nav.take());
        out.textures_delta.clear();
        self.said.clear();
        out.shapes
            .iter()
            .for_each(|s| read(&s.shape, &mut self.said));
        // A glow draws its words many times, a few points apart: once each.
        let mut once: Vec<(String, Pos2)> = Vec::new();
        for (words, at) in self.said.drain(..) {
            if !once.iter().any(|o| o.0 == words && o.1.distance(at) < 10.0) {
                once.push((words, at));
            }
        }
        self.said = once;
    }

    /// Frames until the site has been heard and nothing is on its way.
    fn settle(&mut self) {
        for _ in 0..200 {
            self.frame(Vec::new());
            std::thread::sleep(std::time::Duration::from_millis(2));
            let service = self.room.service.as_ref().unwrap();
            if service.answer().is_some()
                && self.room.pots.pending.is_none()
                && !service.posting()
                && self.igloo.settled()
            {
                break;
            }
        }
        // The newest answer is drawn.
        if let Some(service) = &mut self.room.service {
            service.retry();
        }
        for _ in 0..5 {
            self.frame(Vec::new());
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
    }

    fn says(&self, words: &str) -> usize {
        self.said
            .iter()
            .filter(|(t, _)| t.to_lowercase().contains(&words.to_lowercase()))
            .count()
    }

    /// What `game`'s chip for `stake` says of why it's off.
    fn off(&self, game: &str, stake: u32) -> Option<String> {
        let kind = kinds().find(|k| k.name == game).unwrap();
        self.room
            .buy_ins(self.igloo.get(), kind)
            .0
            .into_iter()
            .find(|c| c.stake == stake)?
            .why
    }

    /// Click `game`'s tile, so that its card is the one shown.
    fn pick(&mut self, game: &str) {
        self.press(game, 0);
    }

    /// Which one of everything reading exactly `label` belongs to `game` in
    /// the picked game's card, for `press`.
    fn under(&self, game: &str, label: &str) -> Option<usize> {
        // The card's title comes after the tile.
        let from = self.said.iter().rposition(|(t, _)| t == game)?;
        let more = self.said[from + 1..]
            .iter()
            .position(|(t, _)| kinds().any(|k| k.name == t))
            .map_or(self.said.len(), |n| from + 1 + n);
        let count = |to: usize| {
            self.said[..to]
                .iter()
                .filter(|(t, _)| t.eq_ignore_ascii_case(label))
                .count()
        };
        (count(more) > count(from)).then(|| count(from))
    }

    /// Press the `nth` thing that reads exactly `label`.
    fn press(&mut self, label: &str, nth: usize) {
        let at = self
            .said
            .iter()
            .filter(|(t, _)| t.eq_ignore_ascii_case(label))
            .nth(nth)
            .map(|s| s.1);
        let at = at.unwrap_or_else(|| panic!("no {label}: {:?}", self.said));
        let button = |pressed| Event::PointerButton {
            pos: at,
            button: PointerButton::Primary,
            pressed,
            modifiers: Default::default(),
        };
        self.frame(vec![Event::PointerMoved(at)]);
        self.frame(vec![button(true)]);
        self.frame(vec![button(false)]);
        self.settle();
    }

    fn asked(&self) -> Vec<Ask> {
        std::mem::take(&mut *self.asked.lock().unwrap())
    }

    fn money(&self) -> (u32, u32) {
        (
            self.igloo.get().shells.up_to_u32(),
            self.igloo.get().total().up_to_u32(),
        )
    }
}

fn read(shape: &egui::Shape, words: &mut Vec<(String, Pos2)>) {
    match shape {
        egui::Shape::Text(t) => {
            words.push((t.galley.text().to_owned(), t.pos + t.galley.size() / 2.0))
        }
        egui::Shape::Vec(all) => all.iter().for_each(|s| read(s, words)),
        _ => {}
    }
}

fn buy_of(ask: &Ask) -> Option<Buy> {
    match ask {
        Ask::Open { pot, .. } | Ask::Sit { pot, .. } => *pot,
        _ => None,
    }
}

#[test]
fn each_game_offers_what_it_may_be_played_for() {
    let mut rig = Rig::new("offers", 500, takes_buy_ins());
    // Snowballs may, Icicles only, Doodles never.
    for (game, fun, stakes) in [
        ("Snowballs", true, true),
        ("Icicles", false, true),
        ("Doodles", false, false),
    ] {
        rig.pick(game);
        let has = |game, label| rig.under(game, label).is_some();
        // For fun is picked at first and writes no bet; a buy-in does.
        assert_eq!(
            (
                has(game, "for\nfun"),
                has(game, "bet 25, friends can sit down")
            ),
            (fun && stakes, !fun && stakes),
            "{game}: {:?}",
            rig.said
        );
        assert_eq!(
            has(game, "against buddies"),
            game != "Icicles",
            "{game}: {:?}",
            rig.said
        );
        assert!(
            ["25", "50", "100"].iter().all(|b| has(game, b) == stakes),
            "{game}: {:?}",
            rig.said
        );
    }
}

#[test]
fn a_buy_in_is_on_disk_before_it_is_asked_for_and_a_fun_table_has_none() {
    let mut rig = Rig::new("sends", 500, takes_buy_ins());
    // Snowballs for fun, then Doodles: no stake, nothing held.
    for game in ["Snowballs", "Doodles"] {
        rig.pick(game);
        rig.press("open a table", rig.under(game, "open a table").unwrap());
        let asked = rig.asked();
        assert!(
            matches!(&asked[..], [Ask::Open { pot: None, .. }]),
            "{asked:?}"
        );
        assert_eq!(rig.money(), (500, 500));
    }
    // The pick stays, and the button says what it costs.
    rig.pick("Snowballs");
    rig.press("50", rig.under("Snowballs", "50").unwrap());
    assert_eq!(
        rig.says("bet 50, friends can sit down"),
        1,
        "{:?}",
        rig.said
    );
    rig.press(
        "open a table",
        rig.under("Snowballs", "open a table").unwrap(),
    );
    let asked = rig.asked();
    let [Ask::Open {
        game: NightGame::Dice,
        pot: Some(buy),
        ..
    }] = &asked[..]
    else {
        panic!("{asked:?}")
    };
    assert!(buy.allowed() && buy.stake == 50);
    // The site shows no such ticket, so it comes straight back.
    assert_eq!(
        (rig.money(), rig.igloo.get().poker.hold),
        ((500, 500), None)
    );
    assert!(rig.under("Snowballs", "open a table").is_some());
}

#[test]
fn a_seat_the_site_shows_stays_held() {
    let mut rig = Rig::new("held", 200, takes_buy_ins());
    rig.answer.lock().unwrap().rooms = vec![view(3, NightGame::Dice, &["bo"], None, Some(50))];
    rig.settle();
    assert_eq!(rig.says("your seat: 50 shells"), 1, "{:?}", rig.said);
    let (answer, asked) = (rig.answer.clone(), rig.asked.clone());
    // The site takes the seat as soon as it is asked.
    rig.room.service = Some(Service::fake(Arc::new(move |question| {
        if let Err(ask) = question {
            if let Some(buy) = buy_of(&ask) {
                let mut now = answer.lock().unwrap();
                now.rooms = vec![view(3, NightGame::Dice, &["bo", "me"], Some(1), Some(50))];
                now.pot = Some(PotState {
                    tickets: vec![buy.ticket],
                    owed: Vec::new(),
                });
            }
            asked.lock().unwrap().push(ask);
        }
        Ok(answer.lock().unwrap().clone())
    })));
    rig.settle();
    rig.press("join", 0);
    let asked = rig.asked();
    assert!(
        matches!(
            &asked[..],
            [Ask::Sit {
                room: 3,
                pot: Some(Buy { stake: 50, .. })
            }]
        ),
        "{asked:?}"
    );
    assert_eq!(rig.money(), (150, 200));
    assert_eq!((rig.says("you bet 50 shells, an evening. 2 in."), rig.says("winner takes all: your bet back, and as much again for each friend you beat. with four or more, first gets 65% and second 35%. paid when the game ends."), rig.says("start with buddies")), (1, 1, 0), "{:?}", rig.said);
}

#[test]
fn what_cannot_be_paid_is_off_and_says_why() {
    for (name, shells, helped, stake, why) in [
        ("poor", 30, 0, 50, "You need 50 shells."),
        (
            "helped",
            50,
            40,
            25,
            "The Walrus's help can't buy a seat: you'd need 65 shells.",
        ),
    ] {
        let mut rig = Rig::new(name, shells, takes_buy_ins());
        rig.igloo.update(|s| s.helped = helped);
        rig.settle();
        rig.pick("Snowballs");
        // The chip says so under the pointer; a game for fun isn't in doubt.
        assert_eq!(
            (rig.off("Snowballs", stake).as_deref(), rig.says(why)),
            (Some(why), 0)
        );
        rig.press("50", 0);
        rig.press("open a table", 0);
        assert!(rig.asked().iter().all(|a| buy_of(a).is_none()));
        assert_eq!(rig.money(), (shells, shells));
    }
    // A site that can't say takes no buy-in.
    let mut rig = Rig::new("shut", 500, Answer::default());
    rig.pick("Icicles");
    assert_eq!(
        rig.off("Icicles", 50).as_deref(),
        Some("The server can't take buy-ins just now.")
    );
    rig.press("open a table", 0);
    assert_eq!((rig.asked(), rig.money()), (vec![], (500, 500)));
}

#[test]
fn without_a_folder_to_save_in_nothing_is_paid() {
    let mut rig = Rig::new("", 500, takes_buy_ins());
    rig.pick("Icicles");
    rig.press("open a table", 0);
    assert_eq!(
        (rig.asked(), rig.money(), rig.igloo.get().poker.hold),
        (vec![], (500, 500), None)
    );
    assert_eq!(rig.notes.newest_first().count(), 1);
}

/// A rig at a started pot table with a 50-shell seat held (ticket 7).
fn playing(name: &str) -> Rig {
    let mut answer = takes_buy_ins();
    answer.pot = Some(PotState {
        tickets: vec![7],
        owed: Vec::new(),
    });
    answer.rooms = vec![RoomView {
        started: true,
        view: Some(Value::Null),
        ..view(3, NightGame::Dice, &["bo", "me", "cy"], Some(1), Some(50))
    }];
    let mut rig = Rig::new(name, 200, takes_buy_ins());
    rig.igloo
        .update(|s| assert!(money::buy(s, money::Whose::Room, 7, 3, 50, now_ms() / 1000)));
    *rig.answer.lock().unwrap() = answer;
    rig.settle();
    rig.press("open", 0);
    rig
}

#[test]
fn leaving_a_started_pot_game_is_asked_twice() {
    let mut rig = playing("leave");
    assert_eq!(
        (
            rig.says("you bet 50 shells, an evening. 3 in."),
            rig.says("winner takes all: win and you get 150 shells back. paid when the game ends."),
            rig.says("a made-up board")
        ),
        (1, 1, 1),
        "{:?}",
        rig.said
    );
    rig.press("give up my seat", 0);
    assert!(rig.asked().is_empty());
    rig.press("stay", 0);
    assert_eq!(rig.says("lose your"), 0);
    rig.press("give up my seat", 0);
    rig.press("leave and lose your 50 shells?", 0);
    assert_eq!(rig.asked(), [Ask::Leave { room: 3 }]);
    assert_eq!(rig.money(), (150, 200), "held until the pot is counted");
}

#[test]
fn the_end_is_counted_told_and_said_back() {
    let due = Due {
        ticket: 7,
        game: NightGame::Dice,
        room: 3,
        stake: 50,
        pay: 150,
        place: 1,
        of: 3,
        at: 0,
    };
    let mut rig = playing("end");
    {
        let mut now = rig.answer.lock().unwrap();
        now.rooms[0].settling = true;
        now.rev += 1;
    }
    rig.settle();
    assert_eq!(
        (
            rig.says("counting the pot."),
            rig.says("a made-up board"),
            rig.says("give up my seat")
        ),
        (1, 0, 0),
        "{:?}",
        rig.said
    );
    {
        let mut now = rig.answer.lock().unwrap();
        (now.rooms[0].settling, now.rooms[0].over) = (false, true);
        now.pot = Some(PotState {
            tickets: Vec::new(),
            owed: vec![due],
        });
        now.rev += 1;
    }
    rig.settle();
    assert_eq!(rig.money(), (300, 300));
    assert_eq!(
        (rig.says("you won 100 shells."), rig.says("a made-up board")),
        (1, 1),
        "{:?}",
        rig.said
    );
    assert_eq!(rig.notes.newest_first().count(), 0, "it was looked at");
    // Said back only once the save is on disk, however slow that is.
    let mut asked = rig.asked();
    for _ in 0..500 {
        if asked.contains(&Ask::PotGot { ticket: 7 }) {
            break;
        }
        rig.frame(Vec::new());
        std::thread::sleep(std::time::Duration::from_millis(10));
        asked.extend(rig.asked());
    }
    assert!(asked.contains(&Ask::PotGot { ticket: 7 }), "{asked:?}");
    // And for the counters, once.
    let results = rig.igloo.get().stats.games["dice"].friends;
    assert_eq!(results.won + results.drawn + results.lost, 1);
}

#[test]
fn a_pot_counted_elsewhere_is_told_in_a_note() {
    let mut rig = playing("note");
    rig.press("all tables", 0);
    rig.answer.lock().unwrap().pot = Some(PotState {
        tickets: Vec::new(),
        owed: vec![Due {
            ticket: 7,
            game: NightGame::Dice,
            room: 3,
            stake: 50,
            pay: 0,
            place: 3,
            of: 3,
            at: 0,
        }],
    });
    rig.settle();
    assert_eq!(rig.money(), (150, 150));
    let notes: Vec<String> = rig.notes.newest_first().map(|n| n.title.clone()).collect();
    assert_eq!(notes, ["You lost 50 shells."]);
}

#[test]
fn signed_out_for_a_day_the_buy_in_comes_back() {
    let mut rig = Rig::new("out", 200, takes_buy_ins());
    let since = now_ms() / 1000;
    for (age, after) in [(0, (150, 200)), (SILENT_SECS, (200, 200))] {
        rig.igloo.update(|s| {
            s.poker.hold = None;
            s.shells = 200u32.into();
            assert!(money::buy(s, money::Whose::Room, 7, 3, 50, since - age));
        });
        rig.room
            .poll(&rig.ctx.clone(), false, &mut rig.igloo, &[], &mut rig.notes);
        assert_eq!(rig.money(), after);
    }
}

const LONG: &str = "Wwwwwwwwwwwwwwwwwwww";

fn friends(name: &str, n: usize) -> Vec<Friend> {
    (0..n)
        .map(|i| {
            let text = format!(r#"{{"friends":[{{"key":"f{i}","name":"{name}","owner":"{name}","species":"fox","glow":"mint","accent":"amber","temper":"nosy","days":40,"here":true}}]}}"#);
            banada_core::buddy::parse_lineup(text.as_bytes()).unwrap().remove(0)
        })
        .collect()
}

/// The room's own page at every window size (`shell::sizes`).
fn fits(name: &str, rig: &mut Rig, friends: &[Friend]) {
    crate::shell::sizes::fits(name, |ui| {
        let mut desk = Desk {
            igloo: &mut rig.igloo,
            settings: &mut rig.settings,
            notes: &mut rig.notes,
            moves: false,
            village: &mut Default::default(),
        };
        rig.room.show(ui, &mut desk, friends);
    });
}

fn night(phase: Phase, friends: &[Friend]) -> NightState {
    let guest = |key: &str| Guest {
        key: key.to_owned(),
        rsvp: Some(Rsvp::In),
        votes: vec![NightGame::Holdem],
        seated: phase != Phase::Planned,
        ..Default::default()
    };
    let at = now_ms() / 1000 + if phase == Phase::Planned { 7 * 3600 } else { 0 };
    let view = NightView {
        at,
        caller: "me".to_owned(),
        phase,
        guests: std::iter::once("me")
            .chain(friends.iter().map(|f| f.key.as_str()))
            .map(guest)
            .collect(),
        game: (phase == Phase::Playing).then(|| "holdem".to_owned()),
        round: 0,
    };
    NightState {
        night: Some(view),
        you: "me".to_owned(),
        now: now_ms() / 1000,
        won: 12,
        ..Default::default()
    }
}

#[test]
fn a_bare_room_fits_every_window() {
    let mut rig = Rig::new("bare", 0, takes_buy_ins());
    rig.room.closed = Closed::at_first();
    fits("Game room, no friends and few games", &mut rig, &[]);
}

#[test]
fn a_full_room_fits_every_window() {
    let friends = friends(LONG, 6);
    let seats = ["f0", "f1", "f2", "f3"];
    let tables = [
        NightGame::Chess,
        NightGame::FourInARow,
        NightGame::Dice,
        NightGame::Cards,
    ];
    for (name, phase) in [("planned", Phase::Planned), ("playing", Phase::Playing)] {
        let mut answer = takes_buy_ins();
        answer.rooms = tables
            .iter()
            .enumerate()
            .map(|(i, &game)| {
                view(
                    i as u64 + 1,
                    game,
                    &seats[i..],
                    (i == 0).then_some(0),
                    (i == 2).then_some(25),
                )
            })
            .collect();
        answer.night = night(phase, &friends);
        let mut rig = Rig::new(name, 500, answer);
        rig.igloo.update(|s| s.shells = Shells::PURSE);
        rig.settings.update(|s| s.buddy.name = LONG.into());
        rig.room.lobby.chosen = Some(Choice::Table(NightGame::Chess));
        fits(
            &format!("Game room, four tables and a night {name}"),
            &mut rig,
            &friends,
        );
    }
}

/// Every tile: the pointer shows it on the table, a click picks it, and only
/// the button starts it.
#[test]
fn every_game_on_the_shelf_behaves_the_same() {
    let mut rig = Rig::new("shelf", 500, takes_buy_ins());
    rig.settle();
    assert_eq!(rig.room.lobby.chosen, None);
    for tile in shown(&Default::default(), Filter::All).into_iter().take(9) {
        rig.press(tile.name, 0);
        assert_eq!(rig.room.lobby.chosen, Some(tile.choice), "{}", tile.name);
        assert!(rig.nav.is_none(), "{} started", tile.name);
        let button = if tile.choice.table().is_some() {
            "Open a table"
        } else {
            "Play"
        };
        assert!(
            rig.said.iter().any(|(t, _)| t.eq_ignore_ascii_case(button)),
            "{}: {:?}",
            tile.name,
            rig.said
        );
    }
    rig.press("Igloo 21", 0);
    rig.press("Play", 0);
    assert!(matches!(rig.nav, Some(Nav::Go(Page::Igloo21))));
}

/// No night called yet, and nights won before: the words beside the title.
#[test]
fn a_room_with_a_night_to_call_fits_every_window() {
    let mut answer = takes_buy_ins();
    answer.night = NightState {
        you: "me".to_owned(),
        now: now_ms() / 1000,
        won: 12,
        ..Default::default()
    };
    let mut rig = Rig::new("call", 500, answer);
    fits("Game room, a night to call", &mut rig, &friends(LONG, 6));
}

#[test]
fn the_boards_fit_every_window() {
    let mut friends = friends(LONG, 8);
    friends.iter_mut().for_each(|f| {
        f.standing = Some(Standing {
            level: 50,
            prestige: 9,
            purse: Shells::PURSE,
            things: 99,
            ..Standing::default()
        })
    });
    let rows: Vec<Tally> = friends
        .iter()
        .map(|f| Tally {
            key: f.key.clone(),
            wins: 4_000_000,
        })
        .collect();
    let board = GameBoard {
        game: "chess".into(),
        month: rows.clone(),
        all: rows,
        holder: Some("f0".into()),
    };
    let mut rig = Rig::new("boards", 500, takes_buy_ins());
    rig.room.side.open_boards();
    rig.room.side.pick = "chess";
    rig.room.side.got.insert(
        "chess",
        Some(TalkAnswer {
            board: Some(board),
            ..TalkAnswer::default()
        }),
    );
    fits("A game's board", &mut rig, &friends);
    rig.room.side.village = Some(board::Village::Level);
    fits("A village board", &mut rig, &friends);
}

#[test]
fn the_rulings_fit_every_window() {
    let friends = friends(LONG, 8);
    let moments: Vec<Line> = (1..6)
        .map(|id| Line {
            id,
            game: "chess".into(),
            word: "streak".into(),
            about: "f0".into(),
            by: Some("f1".into()),
            n: 30,
            at: 1000,
        })
        .collect();
    let mut rig = Rig::new("rulings", 500, takes_buy_ins());
    rig.room.side.rulings = talk::rulings(&moments, &friends, "me", LONG);
    assert_eq!(rig.room.side.rulings.len(), 5);
    rig.room.side.open_rulings();
    fits("Thaw & Order", &mut rig, &friends);
}

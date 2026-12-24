//! The screen against the rules in a room of three, frame by frame, without a
//! window.

use banada_core::{
    gamenight_result::NightGame,
    rooms::{kind, Room},
};

use super::*;
use crate::shell::games::room::screens::{screen, SeatFace};

/// Frames until the cards lie there; what the last one says.
fn frames(
    ctx: &egui::Context,
    table: &mut PotTable,
    room: &Room,
    now: u64,
    time: &mut f64,
    size: Vec2,
) -> String {
    let shown = room.shown("a", now);
    let faces: Vec<SeatFace> = ["You", "Pip", "Sam"]
        .map(|n| SeatFace {
            name: n.into(),
            dressed: None,
            buddy: false,
            away: false,
            standing: None,
        })
        .into();
    let seated = Seated {
        view: shown.view.as_ref().unwrap(),
        your: shown.your,
        turn: &shown.turn,
        over: shown.over,
        winners: &shown.winners,
        seats: &faces,
        left_ms: shown.left_ms,
        moves: true,
    };
    let mut said = String::new();
    for _ in 0..80 {
        *time += 0.1;
        let input = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)),
            time: Some(*time),
            ..Default::default()
        };
        let mut out = ctx.run_ui(input, |ui| {
            assert!(table.show(ui, &seated).is_none(), "nothing is pressed");
        });
        out.textures_delta.clear();
        said.clear();
        out.shapes.iter().for_each(|s| read(&s.shape, &mut said));
    }
    said
}

fn read(shape: &egui::Shape, words: &mut String) {
    match shape {
        egui::Shape::Text(t) => {
            words.push_str(t.galley.text());
            words.push('\n');
        }
        egui::Shape::Vec(all) => all.iter().for_each(|s| read(s, words)),
        _ => {}
    }
}

#[test]
fn ten_rounds_on_the_screen_from_the_first_deal_to_the_order() {
    let ctx = egui::Context::default();
    kit::setup(&ctx);
    let mut n = 0;
    let mut dice = move |m: u32| {
        n += 7919;
        n % m.max(1)
    };
    let mut room = Room::open(
        1,
        kind(NightGame::Igloo21).unwrap(),
        "a",
        vec![],
        Value::Null,
        0,
    );
    assert!(room.sit("b", 0) && room.sit("c", 0) && room.start("a", &[], 0, 0, &mut dice));
    let (mut table, mut time, mut now) = (PotTable::default(), 1.0, 0);
    let (mut buttons, mut ready, mut between) = (false, false, false);
    while !room.over() {
        let said = frames(&ctx, &mut table, &room, now, &mut time, vec2(1000.0, 800.0));
        assert!(
            said.contains("ROUND ") && said.contains(" / 10") && said.contains("TOTAL "),
            "{said}"
        );
        buttons |= said.contains("STAND");
        ready |= said.contains("Ready.");
        between |= said.contains("Next round in a moment.");
        // `a` picks what is offered; the others are moved for.
        now += 1000;
        let hit = room.play("a", &"stand".into(), now, &mut dice)
            || room.play("a", &"decline".into(), now, &mut dice);
        if !hit {
            now = room.next_due().unwrap_or(now);
            room.tick(now, &mut dice);
        }
    }
    assert!(buttons && ready && between, "{buttons} {ready} {between}");
    let said = frames(&ctx, &mut table, &room, now, &mut time, vec2(1000.0, 800.0));
    assert!(
        said.contains("1. ") && said.contains("ROUND 10 / 10"),
        "{said}"
    );
}

/// The room ends it when only one friend is still in: no buttons, who won.
#[test]
fn an_early_end_says_who_is_left() {
    let ctx = egui::Context::default();
    kit::setup(&ctx);
    let mut room = Room::open(
        1,
        kind(NightGame::Igloo21).unwrap(),
        "a",
        vec![],
        Value::Null,
        0,
    );
    let mut dice = |m: u32| 7 % m.max(1);
    assert!(room.sit("b", 0) && room.sit("c", 0) && room.start("a", &[], 0, 0, &mut dice));
    let shown = room.shown("a", 0);
    let faces: Vec<SeatFace> = ["You", "Pip", "Sam"]
        .map(|n| SeatFace {
            name: n.into(),
            dressed: None,
            buddy: false,
            away: false,
            standing: None,
        })
        .into();
    let seated = Seated {
        view: shown.view.as_ref().unwrap(),
        your: shown.your,
        turn: &[],
        over: true,
        winners: &[1],
        seats: &faces,
        left_ms: None,
        moves: false,
    };
    let mut table = PotTable::default();
    let mut said = String::new();
    for _ in 0..3 {
        let input = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1000.0, 800.0))),
            ..Default::default()
        };
        let mut out = ctx.run_ui(input, |ui| drop(table.show(ui, &seated)));
        out.textures_delta.clear();
        said.clear();
        out.shapes.iter().for_each(|s| read(&s.shape, &mut said));
    }
    assert!(
        said.contains("PIP TAKES IT") && said.contains("1. ") && !said.contains("STAND"),
        "{said}"
    );
}

#[test]
fn points_show_a_half_only_when_there_is_one() {
    assert_eq!(
        [6, 3, 0, -1, -4].map(points),
        ["+3", "+1.5", "0", "-0.5", "-2"]
    );
}

#[test]
fn the_room_has_a_screen_for_it() {
    assert!(screen(NightGame::Igloo21).is_some());
}

#[test]
fn the_pot_game_fits_every_window() {
    let ctx = egui::Context::default();
    kit::setup(&ctx);
    let mut dice = {
        let mut n = 0;
        move |m: u32| {
            n += 7919;
            n % m.max(1)
        }
    };
    let mut room = Room::open(
        1,
        kind(NightGame::Igloo21).unwrap(),
        "a",
        vec![],
        Value::Null,
        0,
    );
    assert!(room.sit("b", 0) && room.sit("c", 0) && room.start("a", &[], 0, 0, &mut dice));
    let shown = room.shown("a", 0);
    let faces: Vec<SeatFace> = ["Christopher", "Pip", "Sam"]
        .map(|n| SeatFace {
            name: n.into(),
            dressed: None,
            buddy: false,
            away: false,
            standing: None,
        })
        .into();
    let seated = Seated {
        view: shown.view.as_ref().unwrap(),
        your: shown.your,
        turn: &shown.turn,
        over: false,
        winners: &[],
        seats: &faces,
        left_ms: shown.left_ms,
        moves: false,
    };
    let mut table = PotTable::default();
    crate::shell::games::tabletop::sweep::sweep(&ctx, "pot", 0, false, |input| {
        ctx.run_ui(input, |ui| drop(table.show(ui, &seated)))
    });
}

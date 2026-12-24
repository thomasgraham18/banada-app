//! `do "board whiteout <state>"` of the screen tests: a solo table set up in a
//! fixed position, the drawing's own, against the lineup's buddies.

use banada_core::{
    buddy::{Friend, Temper},
    games_cards::{deck, Card, Face},
};
use serde_json::json;

use super::Whiteout;
use crate::shell::games::room::GameRoom;

pub(in crate::shell) const STATES: [&str; 8] = ["start", "two", "six", "storm", "last", "drawn", "many", "over"];

fn card(colour: Option<u8>, face: Face) -> Card {
    Card { colour, face }
}

fn number(colour: u8, n: u8) -> Card {
    card(Some(colour), Face::Number(n))
}

pub(in crate::shell) fn open(room: &mut GameRoom, state: &str, friends: &[Friend]) -> bool {
    let now = crate::shell::games::room::now_ms();
    let others = match state {
        "two" => 1,
        "six" => 5,
        _ => 3,
    };
    let mut pile = deck();
    let mut take = |want: Card| {
        if let Some(i) = pile.iter().position(|&c| c == want) {
            pile.swap_remove(i);
        }
        want
    };
    let last = card(None, if state == "storm" { Face::Blizzard } else { Face::Sky });
    let mine: Vec<Card> = match state {
        "last" => vec![number(2, 6)],
        "over" => Vec::new(),
        _ => vec![number(0, 4), card(Some(0), Face::Snowball), number(2, 2), number(2, 8), number(3, 5), card(Some(1), Face::Slip), last],
    };
    let mut mine: Vec<Card> = mine.into_iter().map(&mut take).collect();
    if state == "many" {
        mine.extend(deck().into_iter().filter(|c| c.colour == Some(1)).take(18).map(&mut take));
    }
    let top = take(number(2, 4));
    let mut hands = vec![mine];
    for i in 0..others {
        let held = if state == "last" { 3 + i } else { 6 + i % 2 };
        let hand: Vec<Card> = pile.split_off(pile.len().saturating_sub(held));
        hands.push(hand);
    }
    let friend = |i: usize| friends.get(i).map_or_else(|| format!("twin-{i}"), |f| f.key.clone());
    let tempers = [Temper::Chatty, Temper::Brave, Temper::Nosy, Temper::Gremlin, Temper::Sleepy];
    let seats: Vec<_> = std::iter::once(json!({"key": "you", "buddy": null}))
        .chain((0..others).map(|i| json!({"key": friend(i), "buddy": {"temper": tempers[i % 5], "skill": 1}})))
        .collect();
    let drawn = (state == "drawn").then(|| number(2, 8));
    let saved = json!({
        "game": "cards",
        "seats": seats,
        "state": {
            "hands": hands, "pile": pile, "played": [top], "colour": 2, "turn": 0, "backwards": false,
            "storm": match state { "storm" => 8, "last" => 3, "over" => 4, _ => 2 },
            "drawn": drawn, "failed": vec![None::<u8>; others + 1], "last": null, "turns": 0, "stuck": 0,
            "over": state == "over", "solo": true,
        },
        "started": now,
        "ended": (state == "over").then_some(now),
        "since": now,
        "touched": now,
    });
    room.test_put(saved, Box::<Whiteout>::default())
}

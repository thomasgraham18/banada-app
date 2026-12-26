//! A made-up site for pictures and for trying the page out. The table is set
//! up as wanted and takes what the player says. The hands in it are dealt and
//! played by the real rules, so what is shown could happen.

use std::{sync::Mutex, thread, time::Duration};

use banada_core::{
    hands::Word,
    holdem::{
        self, Answer, Ask, Chair, Deck, Due, Emote, Gesture, Hand, Kind, Move, Phase, Placed, GameEnd, Reaction, Rng, Shown,
        Street, SEATS,
    },
};

use super::{live, Problem};

/// The states there is a picture of.
#[cfg(any(test, feature = "ui-testing"))]
pub const STATES: [&str; 16] = ["packed", "empty", "seated", "shells", "turn", "raise", "waiting", "runout", "choosing", "showdown", "over", "late", "full", "away", "off", "six"];

/// The player's seat where a state has one.
pub const ME: usize = 2;
pub const GAME: u64 = 100;
/// The ticket this PC holds where a state has a seat.
pub const TICKET: u64 = 4242;

/// What this PC would be holding there: the shells of its seat.
pub fn holding(state: &str) -> Option<u32> {
    match state {
        "seated" | "turn" | "raise" | "waiting" | "choosing" | "showdown" | "away" | "six" => Some(0),
        "shells" | "runout" | "over" => Some(50),
        _ => None,
    }
}

fn chair(friends: &[String], i: usize, real: bool) -> Chair {
    Chair { key: friends.get(i).cloned().unwrap_or_default(), real, ..Chair::default() }
}

fn me(key: &str) -> Chair {
    Chair { key: key.to_owned(), you: true, real: true, ..Chair::default() }
}

/// A hand among the taken chairs, played by a script until `state` is there.
fn hand(state: &str, chairs: &[Chair]) -> Option<(Hand, Phase)> {
    let stacks: [u32; SEATS] = std::array::from_fn(|i| if chairs[i].key.is_empty() { 0 } else { [1180, 940, 1000, 880, 1000, 1000][i] });
    let button = stacks.iter().rposition(|&s| s > 0)?;
    let seed = if state == "showdown" { 11 } else { 7 };
    let mut dice = Rng::new(seed);
    let deck = Deck::shuffled(&mut |n| Some(dice.below(n)))?;
    let mut hand = Hand::deal(&stacks, button, (10, 20), deck)?;
    let target = match state {
        "raise" => Street::Turn,
        "choosing" => Street::River,
        _ => Street::Flop,
    };
    let mut bet_made = false;
    for _ in 0..60 {
        if hand.is_over() {
            break;
        }
        if hand.waiting_for_street() {
            // A runout is looked at with three cards down.
            if state == "runout" && !hand.board().is_empty() {
                return Some((hand, Phase::Dealing));
            }
            hand.next_street();
            continue;
        }
        let seat = hand.turn()?;
        let legal = hand.legal(seat);
        let call = if legal.check { Move::Check } else { Move::Call };
        let there = hand.street() == target;
        let play = match state {
            "runout" => legal.raise.map_or(call, |r| Move::Raise { to: r.1 }),
            "choosing" if there && seat != ME => {
                if bet_made {
                    Move::Fold
                } else {
                    call
                }
            }
            "choosing" if there => {
                bet_made = true;
                legal.raise.map_or(call, |r| Move::Raise { to: r.0 })
            }
            "showdown" => call,
            _ if there && seat == ME => {
                if state == "waiting" {
                    hand.play(seat, call).ok()?;
                }
                break;
            }
            _ if there && !bet_made => {
                bet_made = true;
                legal.raise.map_or(call, |r| Move::Raise { to: r.0.max(60).min(r.1) })
            }
            _ => call,
        };
        hand.play(seat, play).ok()?;
    }
    if hand.is_over() {
        hand.finish();
    }
    let phase = match () {
        _ if state == "choosing" => Phase::Choosing,
        _ if hand.is_over() => Phase::Shown,
        _ => Phase::Acting,
    };
    Some((hand, phase))
}

fn table(state: &str, friends: &[String], my_key: &str) -> Answer {
    let mut answer = Answer { word: Word::Ok, rev: 1, game: GAME, ..Answer::default() };
    let mut chairs = vec![Chair::default(); SEATS];
    answer.board = vec![(friends.first().cloned().unwrap_or_default(), 4), (my_key.to_owned(), 2), (friends.get(1).cloned().unwrap_or_default(), 1)];
    answer.tusk = friends.first().cloned();
    match state {
        "empty" | "off" => {}
        "seated" | "shells" => {
            chairs[0] = chair(friends, 0, true);
            chairs[ME] = me(my_key);
            answer.kind = Some(if state == "shells" { Kind::Shells(50) } else { Kind::Chips });
            answer.ticket = Some(TICKET);
            answer.left_ms = 23_000;
        }
        "packed" => {
            chairs = (0..SEATS).map(|i| chair(friends, i, true)).collect();
            for (i, c) in chairs.iter_mut().enumerate().filter(|(_, c)| c.key.is_empty()) {
                c.key = format!("regular:{i}");
            }
            answer.kind = Some(Kind::Shells(100));
            answer.left_ms = 23_000;
        }
        "over" => {
            answer.tusk = Some(my_key.to_owned());
            answer.board = vec![(friends.first().cloned().unwrap_or_default(), 4), (my_key.to_owned(), 3)];
            let place = |key: String, place, pay| Placed { key, place, real: true, pay };
            let k = |i: usize| friends.get(i).cloned().unwrap_or_default();
            answer.last = Some(GameEnd {
                game: GAME - 1,
                kind: Some(Kind::Shells(50)),
                places: vec![place(my_key.to_owned(), 1, 130), place(k(0), 2, 70), place(k(1), 3, 0), place(k(2), 4, 0)],
            });
            answer.owed = vec![Due { ticket: TICKET, game: GAME - 1, kind: Kind::Shells(50), stake: 50, pay: 130, place: 1, of: 4, real: 4, knockouts: 0, marks: vec![], at: 0 }];
        }
        _ => {
            chairs[0] = chair(friends, 0, true);
            chairs[1] = chair(friends, 1, true);
            chairs[ME] = me(my_key);
            chairs[3] = chair(friends, 2, false);
            answer.kind = Some(if state == "runout" { Kind::Shells(50) } else { Kind::Chips });
            match state {
                "late" => {
                    chairs[ME] = Chair::default();
                    answer.late = true;
                }
                "full" => {
                    chairs = (0..SEATS).map(|i| chair(friends, i, true)).collect();
                    for (i, c) in chairs.iter_mut().enumerate() {
                        if c.key.is_empty() {
                            c.key = format!("regular:{i}");
                        }
                    }
                }
                // Every chair taken and one of them yours.
                "six" => {
                    for (i, friend) in [(3, 2), (4, 3), (5, 4)] {
                        chairs[i] = chair(friends, friend, true);
                    }
                    answer.ticket = Some(TICKET);
                }
                _ => answer.ticket = Some(TICKET),
            }
            let script = match state {
                "late" | "full" | "away" | "six" => "turn",
                s => s,
            };
            if let Some((hand, phase)) = hand(script, &chairs) {
                answer.phase = phase;
                answer.left_ms = match phase {
                    Phase::Acting => 13_000,
                    Phase::Choosing => 4_000,
                    Phase::Shown => 5_000,
                    _ => 1_000,
                };
                answer.table = Some(holdem::table(&hand, 3, &Shown::of(&hand, [0; SEATS])));
                if !matches!(state, "late" | "full") {
                    answer.mine = Some(holdem::mine(&hand, ME));
                }
            }
            if state == "away" {
                chairs[ME].away = true;
                if let Some(mine) = &mut answer.mine {
                    mine.legal = None;
                }
                if let Some(table) = &mut answer.table {
                    table.turn = Some(0);
                }
            }
            if state == "six" {
                // Everybody says something, for how it all fits.
                for (i, chair) in chairs.iter_mut().enumerate() {
                    let what = [Emote::SlowClap, Emote::Cheer, Emote::Laugh][i % 3];
                    chair.reaction = Some(Reaction { what, n: 1 });
                }
            }
            if state == "turn" {
                chairs[1].reaction = Some(Reaction { what: Emote::Laugh, n: 1 });
                chairs[3].tell = Some(Gesture::Tap);
            }
        }
    }
    answer.chairs = chairs;
    answer
}

/// The table in `state` (one of `STATES`), with these friends' keys and the
/// player's own.
pub fn new(state: &str, friends: &[String], me: &str) -> live::Site<Answer> {
    let off = state == "off";
    let first = table(state, friends, me);
    let (friends, me) = (friends.to_vec(), me.to_owned());
    let site = Mutex::new(first);
    std::sync::Arc::new(move |question| {
        if off {
            return Err(Problem::SiteOff);
        }
        let mut table = site.lock().unwrap_or_else(|e| e.into_inner());
        match question {
            Ok(had) => {
                if had == Some(table.rev) {
                    drop(table);
                    thread::sleep(Duration::from_millis(500));
                    table = site.lock().unwrap_or_else(|e| e.into_inner());
                }
            }
            Err(ask) => {
                say(&mut table, ask, &friends, &me);
                table.rev += 1;
            }
        }
        Ok(table.clone())
    })
}

fn say(answer: &mut Answer, ask: Ask, friends: &[String], my_key: &str) {
    let mine = answer.chairs.iter().position(|c| c.you);
    match ask {
        Ask::Sit { ticket, kind, .. } if mine.is_none() => {
            let free = if answer.chairs[ME].key.is_empty() { Some(ME) } else { answer.chairs.iter().position(|c| c.key.is_empty()) };
            if let Some(i) = free {
                answer.chairs[i] = me(my_key);
                (answer.ticket, answer.kind) = (Some(ticket), Some(kind));
                if answer.table.is_some() {
                    answer.late = false;
                } else if answer.chairs.iter().filter(|c| !c.key.is_empty()).count() >= 2 {
                    answer.left_ms = 30_000;
                }
            }
        }
        Ask::Deal { .. } => *answer = table("turn", friends, my_key),
        Ask::Back => {
            if let Some(i) = mine {
                answer.chairs[i].away = false;
            }
        }
        Ask::Leave => {
            if let Some(i) = mine {
                if answer.table.is_none() {
                    answer.chairs[i] = Chair::default();
                    (answer.ticket, answer.left_ms) = (None, 0);
                } else {
                    answer.chairs[i].away = true;
                }
            }
        }
        Ask::Queue { on } => answer.queued = on,
        Ask::Move { play, .. } => {
            let Some(table) = &mut answer.table else { return };
            let Some(i) = table.turn.filter(|&i| Some(i) == mine) else { return };
            table.seats[i].last = Some(play);
            table.seats[i].folded |= play == Move::Fold;
            let to = match play {
                Move::Call => table.bet,
                Move::Raise { to } => to,
                _ => table.seats[i].bet,
            };
            let more = to.saturating_sub(table.seats[i].bet).min(table.seats[i].stack);
            (table.seats[i].bet, table.seats[i].stack) = (table.seats[i].bet + more, table.seats[i].stack - more);
            table.bet = table.bet.max(table.seats[i].bet);
            if let Some(pot) = table.pots.last_mut() {
                *pot += more;
            }
            table.step += 1;
            table.turn = Some((i + 1) % SEATS);
            if let Some(mine) = &mut answer.mine {
                mine.legal = None;
            }
        }
        Ask::Show { .. } => answer.phase = Phase::Shown,
        Ask::React { what } => {
            if let Some(c) = mine.and_then(|i| answer.chairs.get_mut(i)) {
                c.reaction = Some(Reaction { what, n: c.reaction.map_or(1, |r| r.n + 1) });
            }
        }
        Ask::Got { ticket } => answer.owed.retain(|d| d.ticket != ticket),
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_state_is_what_it_says() {
        let friends: Vec<String> = ["a", "b", "c", "d", "e", "f"].map(str::to_owned).to_vec();
        for state in STATES {
            let a = table(state, &friends, "me");
            assert_eq!(a.chairs.len(), SEATS, "{state}");
            let legal = a.mine.as_ref().and_then(|m| m.legal);
            match state {
                "turn" | "raise" => assert!(legal.is_some_and(|l| l.call.is_some() && l.raise.is_some()), "{state}: {legal:?}"),
                "waiting" => assert!(legal.is_none() && a.phase == Phase::Acting),
                "runout" => assert!(a.phase == Phase::Dealing && a.table.as_ref().is_some_and(|t| t.board.len() == 3 && t.seats.iter().filter(|s| s.cards.len() == 2).count() == 4), "{:?}", a.table),
                "choosing" => assert!(a.phase == Phase::Choosing && a.table.as_ref().is_some_and(|t| t.end.as_ref().is_some_and(|e| e.won[ME] > 0)), "{:?}", a.table),
                "showdown" => assert!(a.phase == Phase::Shown && a.table.as_ref().is_some_and(|t| t.board.len() == 5)),
                _ => {}
            }
            assert_eq!(a.ticket.is_some(), holding(state).is_some() && state != "over", "{state}");
        }
    }
}

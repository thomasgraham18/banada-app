use banada_core::shells::Shells;

use super::*;
use crate::games::{blackjack as rules, save::IglooSave};
use banada_core::blackjack::Stake;

#[test]
fn time_counts_only_in_front_and_with_somebody_there() {
    let mut kept = Kept::default();
    let mut tracker = Tracker::default();
    let mut tick = |kept: &mut Kept, place, now: f64, input, focused| tracker.tick(kept, place, now, input, focused);
    tick(&mut kept, Place::Igloo21, 0.0, true, true);
    for s in 1..=300 {
        tick(&mut kept, Place::Igloo21, f64::from(s), false, true);
    }
    // Two minutes after the last input, then nobody.
    assert_eq!(kept.stats.games[&Game::Igloo21].seconds, 120);
    tick(&mut kept, Place::Plinko, 301.0, true, false);
    tick(&mut kept, Place::Plinko, 302.0, false, false);
    assert!(!kept.stats.games.contains_key(&Game::Plinko), "behind another window");
    // A PC that slept is no hour of play.
    tick(&mut kept, Place::Plinko, 4000.0, true, true);
    assert_eq!(kept.stats.games[&Game::Plinko].seconds, 5);
    assert_eq!(kept.stats.last, Some(Last { at: Place::Plinko, what: Happened::Looked }));
    // The room is no game.
    tick(&mut kept, Place::Room, 4001.0, true, true);
    assert_eq!(kept.stats.games.len(), 2);
}

#[test]
fn bets_wins_and_hands_come_from_real_play() {
    let mut kept = Kept::default();
    let mut tracker = Tracker::default();
    let mut save = IglooSave { shells: Shells::from(1000u32), ..IglooSave::default() };
    let unit = Shells::from(1u32);
    tracker.watch(&mut kept, &save, unit);
    // A ten and a four against a nine, stood on: lost.
    rules::set_up(&mut save, Stake::Shells(50), &[8, 24], &[&[9, 29]]);
    rules::stand(&mut save);
    save.stats.twentyone.solo.hands = 1;
    tracker.watch(&mut kept, &save, unit);
    assert_eq!((kept.stats.usual_bet, kept.stats.games[&Game::Igloo21].rounds), (50, 1));
    assert_eq!(kept.stats.last, Some(Last { at: Place::Igloo21, what: Happened::Lost }));
    // Two chips down Plinko, one a winner.
    save.plinko.dropped = 1;
    save.plinko.best = Shells::from(400u32);
    save.shells += Shells::from(100u32);
    tracker.watch(&mut kept, &save, unit);
    assert_eq!(kept.stats.biggest_win, 400);
    // Hands won and drops that paid more than their chip.
    save.stats.twentyone.solo.won = 1;
    save.plinko.paid_more = 1;
    tracker.watch(&mut kept, &save, unit);
    save.plinko.dropped = 1;
    save.plinko.paid_more = 1;
    let played = |game| kept.stats.games[&game];
    assert_eq!((played(Game::Igloo21).won, played(Game::Plinko).won), (1, 1));
    assert_eq!(kept.stats.last, Some(Last { at: Place::Plinko, what: Happened::Won }));
    tracker.broke(&mut kept, Place::Plinko, &save);
    Tracker::opened(&mut kept);
    assert_eq!((kept.stats.broke, kept.stats.opened), (1, 1));
}

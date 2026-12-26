//! Whole games through core's rules, every view or only some of them, at any
//! frame times: the chips are counted at every frame and every rest.

use banada_core::{
    buddy::Temper,
    holdem::{decide, mine, table, Card, Deck, Game, Legal, Mine, Move, Rng, Shown, Style, TableView, Who, SEATS, START},
};

use super::{
    says::{self, Line, Tone},
    Comes, Raise, Refusal, Show, Size, Stage, Tag, What,
};

/// Every view of a game, in order, with the move that led to none left out.
fn game(seed: u64, players: usize) -> Vec<(TableView, Mine)> {
    let mut dice = Rng::new(seed);
    let mut seats: [Option<Who>; SEATS] = Default::default();
    let first = dice.below(SEATS as u32) as usize;
    for k in 0..players {
        let temper = [Temper::Brave, Temper::Gremlin, Temper::Nosy, Temper::Sleepy][dice.below(4) as usize];
        seats[(first + k) % SEATS] = Some(Who { key: format!("p{k}"), real: false, temper, skill: dice.below(4) as u8 });
    }
    let me = first;
    let mut game = Game::new(seats, me).expect("two or more");
    let mut all = Vec::new();
    while !game.over() && game.hand_no() < 40 {
        assert!(game.next_hand(Deck::shuffled(&mut |n| Some(dice.below(n))).expect("a deck")));
        let chose = dice.below(4) as u8;
        let mut push = |game: &Game, chose: u8| {
            let hand = game.hand().expect("dealt");
            let mut shows = [0; SEATS];
            shows.iter_mut().for_each(|s| *s = chose);
            all.push((table(hand, game.hand_no(), &Shown::of(hand, shows)), mine(hand, me)));
        };
        push(&game, 0);
        loop {
            let hand = game.hand().expect("dealt");
            if hand.is_over() {
                break;
            }
            if hand.waiting_for_street() {
                game.hand_mut().expect("in play").next_street();
            } else {
                let seat = hand.turn().expect("someone's turn");
                let legal = hand.legal(seat);
                let view = table(hand, game.hand_no(), &Shown::default());
                // Wild enough for side pots, all-ins and short raises.
                let mv = match dice.below(10) {
                    0 => legal.raise.map_or(Move::Fold, |(_, high)| Move::Raise { to: high }),
                    1 | 2 => legal.raise.map_or(Move::Fold, |(low, high)| Move::Raise { to: low + dice.below(high - low + 1) }),
                    3 => Move::Fold,
                    4 => if legal.check { Move::Check } else { Move::Call },
                    _ => decide(&view, &mine(hand, seat), &Style::of(game.who(seat).expect("seated")), &mut Rng::new(dice.below(u32::MAX).into())).play,
                };
                if game.play(seat, mv).is_err() {
                    game.play(seat, if legal.check { Move::Check } else { Move::Fold }).expect("resting");
                }
            }
            if game.hand().expect("dealt").is_over() {
                break;
            }
            push(&game, 0);
        }
        assert!(game.settle());
        push(&game, 0);
        // A winner by folds may show afterwards.
        if chose > 0 {
            push(&game, chose);
        }
    }
    all
}

fn total(view: &TableView) -> u32 {
    let stacks: u32 = view.seats.iter().map(|s| s.stack).sum();
    stacks + if view.end.is_some() { 0 } else { view.pots.iter().sum() }
}

/// What holds at every frame: no chip made or lost, nothing ahead of the view.
fn frame(show: &Show, view: &TableView, chips: u32, busy: bool) {
    let shown: u32 = (0..SEATS).map(|i| show.stack(i) + show.bet(i)).sum::<u32>() + show.pot();
    assert_eq!(shown + show.flying(), chips, "hand {} step {}", view.hand, view.step);
    assert!(view.board.starts_with(show.board()), "a card the view hasn't");
    for (i, seat) in view.seats.iter().enumerate().take(SEATS) {
        let open = show.open(i);
        assert!(!show.folded(i) || seat.folded || seat.out, "seat {i} folded early");
        assert!(open.iter().all(|c| seat.cards.contains(c)), "seat {i} open: {open:?}");
    }
    if show.stage() != Stage::Play {
        assert!(view.end.is_some());
    }
    if !busy {
        rest(show, view);
    }
}

/// And at rest: the table is what the view says.
fn rest(show: &Show, view: &TableView) {
    let at = format!("hand {} step {} board {}", view.hand, view.step, view.board.len());
    assert_eq!(show.flying(), 0, "{at}");
    let bets: u32 = (0..SEATS).map(|i| show.bet(i)).sum();
    let want = if view.end.is_some() { 0 } else { view.pots.iter().sum() };
    assert_eq!(show.pot() + bets, want, "{at}");
    assert_eq!(show.number(), show.pot(), "{at}");
    assert_eq!(show.board(), view.board.as_slice(), "{at}");
    for (i, spot) in view.seats.iter().enumerate() {
        assert_eq!(show.stack(i), spot.stack, "{at} seat {i}");
        assert_eq!(show.folded(i) && !spot.out, spot.folded && !spot.out, "{at} seat {i}");
        assert_eq!(show.open(i), spot.cards.as_slice(), "{at} seat {i}");
        assert_eq!(show.dealt(i), if spot.out { 0 } else { 2 }, "{at} seat {i}");
        let bet = if view.turn.is_some() { spot.bet } else { 0 };
        if view.end.is_none() {
            assert_eq!(show.bet(i), bet, "{at} seat {i}");
        }
    }
    assert_eq!(show.stage(), if view.end.is_some() { Stage::Said } else { Stage::Play }, "{at}");
}

/// Show a game's views: each `every`-th (0: at random), looked at at random
/// times, new ones arriving also while it is still busy if `hasty`.
fn play(views: &[(TableView, Mine)], seed: u64, every: usize, hasty: bool, moves: bool) -> u32 {
    let mut dice = Rng::new(seed ^ 0x5eed);
    let mut show = Show::unlaid();
    let mut time = 1.0;
    let mut chips = total(&views[0].0);
    let mut last_hand = 0;
    for (k, (view, own)) in views.iter().enumerate() {
        let skipped = match every {
            0 => dice.below(3) != 0,
            n => k % n != 0,
        };
        if skipped && k + 1 != views.len() {
            continue;
        }
        if view.hand != last_hand {
            (chips, last_hand) = (total(view), view.hand);
        }
        let mut frames = 0;
        loop {
            let busy = show.advance(view, Some(own), moves, time);
            frame(&show, view, chips, busy);
            if dice.below(60) == 0 {
                show.skip(time);
            }
            frames += 1;
            if !busy || hasty && dice.below(4) == 0 {
                break;
            }
            assert!(frames < 2000, "never rests");
            assert!(show.next_at().is_some());
            time += match dice.below(8) {
                0 => f64::from(dice.below(3000)) / 1000.0,
                1 => 0.0,
                _ => f64::from(dice.below(200)) / 1000.0,
            };
        }
        time += f64::from(dice.below(500)) / 1000.0;
    }
    // Let the last one run out.
    let (view, own) = views.last().expect("some");
    while show.advance(view, Some(own), moves, time) {
        time += 0.2;
    }
    rest(&show, view);
    show.snaps
}

#[test]
fn every_view_is_followed_chip_by_chip() {
    for seed in 0..60 {
        let views = game(seed, 2 + seed as usize % 5);
        assert_eq!(play(&views, seed, 1, false, true), 0, "seed {seed}");
        assert_eq!(play(&views, seed, 1, true, true), 0, "seed {seed} hasty");
    }
}

#[test]
fn skipped_views_lose_nothing() {
    for seed in 0..60 {
        let views = game(seed + 1000, 2 + seed as usize % 5);
        for every in [0, 2, 3, 7] {
            assert_eq!(play(&views, seed, every, false, true), 0, "seed {seed} every {every}");
            assert_eq!(play(&views, seed, every, true, true), 0, "seed {seed} every {every} hasty");
        }
        play(&views, seed, 40, true, true);
        assert_eq!(play(&views, seed, 0, false, false), 0, "seed {seed} still");
    }
}

/// The random games reach the hard cases, and each is shown, not skipped over.
#[test]
fn the_games_reach_every_step() {
    let (mut hands, mut dealt, mut back, mut pooled, mut sides, mut split, mut runouts, mut beats, mut looks) = (0, 0, 0, 0, 0, 0, 0, 0, 0);
    for seed in 0..60 {
        let views = game(seed, 2 + seed as usize % 5);
        let mut show = Show::unlaid();
        let mut time = 0.0;
        let mut last = 0;
        for (view, own) in &views {
            if view.hand != last {
                (hands, last) = (hands + 1, view.hand);
            }
            loop {
                let busy = show.advance(view, Some(own), true, time);
                for e in show.events() {
                    match e.what {
                        What::NewHand => dealt += 1,
                        What::Return { from_pot: false, .. } => back += 1,
                        What::Return { .. } => pooled += 1,
                        What::Pay { pot, .. } if pot > 0 => sides += 1,
                        What::Beat => beats += 1,
                        _ => {}
                    }
                }
                looks += u32::from(show.stage() == Stage::Look);
                runouts += u32::from(show.runout());
                split += u32::from(view.end.as_ref().is_some_and(|e| e.pots.iter().any(|p| p.winners.len() > 1)));
                if !busy {
                    break;
                }
                time = show.next_at().expect("more");
            }
        }
    }
    assert_eq!(dealt, hands, "a hand was put down at once");
    let all = [back, pooled, sides, split, runouts, beats, looks];
    assert!(all.iter().all(|&n| n > 0), "{all:?}");
}

/// Whatever a hand brings you more than you had is counted up, all of it at
/// once, and is yours when the count is over; at the friends' table that is
/// before the site deals on.
#[test]
fn your_win_is_counted_up() {
    let (mut wins, mut tiers) = (0, [0; 4]);
    for seed in 0..60 {
        for within in [None, Some(1.6)] {
            let views = game(seed, 2 + seed as usize % 5);
            let mut show = Show::unlaid();
            show.within = within;
            let (mut time, mut had, mut counted) = (0.0, 0, None);
            for (view, own) in &views {
                loop {
                    let busy = show.advance(view, Some(own), true, time);
                    for e in show.events().to_vec() {
                        match e.what {
                            What::NewHand => (had, counted) = (view.seats[own.seat].stack + view.seats[own.seat].bet, None),
                            What::Win(win) => {
                                wins += 1;
                                assert!(counted.replace(win).is_none(), "counted twice");
                                assert!(show.winning());
                                assert!(within.is_none_or(|w| e.secs <= w + 1e-9), "{}", e.secs);
                                tiers[usize::from(crate::shell::games::full_table::tier(win.net.into(), win.top))] += 1;
                                // Not yours yet.
                                assert_eq!(show.stack(own.seat) + win.amount, view.seats[own.seat].stack);
                            }
                            What::Pay { seat, .. } => assert!(seat != own.seat || counted.is_none(), "paid twice"),
                            _ => {}
                        }
                    }
                    if !busy {
                        break;
                    }
                    time = show.next_at().expect("more");
                }
                if view.end.is_some() {
                    let now = view.seats[own.seat].stack;
                    assert_eq!(counted.map(|w| w.net), (now > had).then(|| now - had), "seed {seed} hand {}", view.hand);
                    assert!(!show.winning());
                }
            }
        }
    }
    assert!(wins > 100 && tiers.iter().all(|&n| n > 0), "{wins} {tiers:?}");
}

#[test]
fn a_visit_and_animations_off_put_everything_there() {
    let views = game(7, 5);
    for (view, own) in &views {
        let mut show = Show::default();
        assert!(!show.advance(view, Some(own), true, 3.0));
        rest(&show, view);
        assert!(show.events().is_empty());
    }
}

#[test]
fn the_first_deal_goes_round_in_the_drawings_times() {
    let views = game(3, 4);
    let (view, own) = &views[0];
    let mut show = Show::unlaid();
    let mut events = Vec::new();
    let mut time = 10.0;
    while show.advance(view, Some(own), true, time) {
        events.extend_from_slice(show.events());
        time = show.next_at().expect("more to come");
    }
    events.extend_from_slice(show.events());
    let flies: Vec<f64> = events.iter().filter(|e| matches!(e.what, What::Fly { .. })).map(|e| e.at - 10.0).collect();
    assert!(flies.len() == 2 && flies[0].abs() < 1e-9 && (flies[1] - 0.16).abs() < 1e-9, "{flies:?}");
    let cards: Vec<(usize, f64)> = events.iter().filter_map(|e| match e.what { What::Card { seat: Some(s), .. } => Some((s, e.at)), _ => None }).collect();
    assert_eq!(cards.len(), 8);
    assert!((cards[0].1 - 10.8).abs() < 1e-9, "{cards:?}");
    for pair in cards.windows(2) {
        let want = if pair[0].0 == own.seat { 0.17 } else { 0.095 };
        assert!((pair[1].1 - pair[0].1 - want).abs() < 1e-9);
    }
    assert_eq!(show.mine(), own.cards.as_slice());
}

#[test]
fn hurrying_is_quicker() {
    let views = game(11, 3);
    let run = |hurry: bool| {
        let mut show = Show::unlaid();
        let mut time = 0.0;
        for (view, own) in views.iter().take(12) {
            while {
                let busy = show.advance(view, Some(own), true, time);
                if hurry {
                    show.skip(time);
                }
                busy
            } {
                time = show.next_at().expect("more");
            }
        }
        time
    };
    assert!(run(true) < run(false) * 0.7);
}

fn legal(low: u32, high: u32, call: u32) -> Legal {
    Legal { check: call == 0, call: (call > 0).then_some(call), raise: Some((low, high)) }
}

fn facing(bet: u32, pot: u32, big: u32, step: u32) -> TableView {
    TableView { hand: 1, step, street: banada_core::holdem::Street::Flop, button: 0, blinds: (big / 2, big), level: 0, board: vec![], pots: vec![pot], bet, turn: Some(0), seats: vec![], end: None }
}

#[test]
fn raises_add_up_as_in_the_drawing() {
    let mut r = Raise::default();
    // 20 of your own are in, the bet is 40, a raise starts at 80.
    r.sync(&facing(40, 100, 20, 1), 20);
    let can = legal(80, 1000, 20);
    assert_eq!((r.to(&can), r.laid(), r.any(), r.comes(&can)), (Some(80), 0, false, Comes::Nothing));
    assert_eq!(r.ring(&can), Some(Refusal::PickUp));
    // A chip stays that chip, however small.
    assert_eq!(r.add(&can, 10), None);
    assert_eq!((r.laid(), r.to(&can), r.comes(&can)), (10, Some(80), Comes::MoreToCall(10)));
    r.add(&can, 10);
    assert_eq!((r.laid(), r.comes(&can)), (20, Comes::Call));
    r.add(&can, 25);
    assert_eq!((r.laid(), r.comes(&can)), (45, Comes::MoreToRaise(15)));
    r.add(&can, 25);
    assert_eq!((r.laid(), r.to(&can), r.comes(&can)), (70, Some(90), Comes::Raise));
    r.undo();
    assert_eq!(r.laid(), 45);
    r.double(&can);
    // 20 and 45, twice.
    assert_eq!((r.laid(), r.to(&can)), (110, Some(130)));
    (0..5).for_each(|_| r.undo());
    assert!(!r.any() && !r.can_undo());

    r.sync(&facing(40, 100, 20, 9), 0);
    let can = legal(80, 1000, 40);
    r.half(&can);
    // 40 + (100 + 40) / 2 = 110.
    assert_eq!((r.to(&can), r.lit()), (Some(110), Some(Size::Half)));
    r.pot(&can);
    assert_eq!((r.to(&can), r.lit()), (Some(180), Some(Size::Pot)));
    r.pot(&can);
    assert_eq!(r.lit(), Some(Size::Pot));
    r.double(&can);
    assert_eq!((r.to(&can), r.lit()), (Some(360), None));
    r.max(&can);
    assert_eq!((r.to(&can), r.lit()), (Some(1000), Some(Size::Max)));
    assert_eq!(r.add(&can, 5), Some(Refusal::AllIn));
    r.take_back(false);
    assert_eq!(r.to(&can), Some(360));
    r.take_back(true);
    assert!(!r.any() && r.lit().is_none());
    r.double(&can);
    assert_eq!(r.to(&can), Some(160));
    r.clear();
    assert!(!r.any());

    // All in may be no five; a quick pick otherwise is.
    r.max(&legal(80, 997, 40));
    assert_eq!(r.to(&legal(80, 997, 40)), Some(997));
    r.clear();
    r.sync(&facing(40, 103, 20, 2), 0);
    assert!(!r.can_undo(), "forgotten at another step");
    r.half(&can);
    assert_eq!(r.to(&can), Some(110));
    assert_eq!(r.add(&Legal::default(), 5), Some(Refusal::CallOrFold));

    r.take(4);
    assert_eq!(r.held(), Some(4));
    r.sync(&facing(0, 100, 100, 3), 0);
    assert_eq!(r.worth(), [50, 100, 250, 500, 1000]);
    assert_eq!(r.held(), None);
    r.take(0);
    assert_eq!(r.ring(&legal(100, 900, 0)), None);
    assert_eq!((r.laid(), r.comes(&legal(100, 900, 0))), (50, Comes::MoreToRaise(50)));
    // More than you have can't lie there.
    r.add(&legal(100, 900, 0), 1000);
    assert_eq!((r.laid(), r.comes(&legal(100, 900, 0))), (900, Comes::Raise));
}

fn names(i: usize) -> String {
    ["You", "Pickle", "Waffles", "Biscuit", "Juniper", "Clover"][i].to_owned()
}

#[test]
fn every_line_of_the_walrus() {
    use banada_core::holdem::Street;
    let all = [
        (Line::None, ""),
        (Line::BlindsUp { bigger_chips: true }, "Blinds go up. Bigger chips, too."),
        (Line::BlindsUp { bigger_chips: false }, "Blinds go up."),
        (Line::Blinds(0), "Two seats start the pot. We take turns."),
        (Line::Blinds(20), "Your turn to start the pot: 20."),
        (Line::YourMove { raiser: None, check: true, owe: 0, new: false }, "Your move. Checking is free."),
        (Line::YourMove { raiser: None, check: false, owe: 20, new: false }, "Your move. 20 to stay in."),
        (Line::YourMove { raiser: Some((1, false)), check: false, owe: 40, new: false }, "Pickle raised. 40 to stay in."),
        (Line::YourMove { raiser: Some((1, true)), check: false, owe: 1200, new: false }, "Pickle bet. 1,200 to stay in."),
        (Line::Stays(40), "Your 40 stays in the pot."),
        (Line::LetMeSee, "Let me see..."),
        (Line::CardsUp, "No more bets. Cards up."),
        (Line::Street(Street::Flop), "The flop."),
        (Line::Street(Street::Turn), "The turn."),
        (Line::Street(Street::River), "The river."),
        (Line::Yours, "These two are yours alone."),
        (Line::YourMove { raiser: None, check: true, owe: 0, new: true }, "Nobody has bet. Checking is free."),
        (Line::YourMove { raiser: Some((1, false)), check: false, owe: 40, new: true }, "40 to stay in. Not sure? Ask me."),
        (Line::FoldFine, "Folding is fine. Most hands aren\u{2019}t worth it."),
        (Line::NewStreet(Street::Flop), "These are for everyone. Best five cards win."),
        (Line::NewStreet(Street::Turn), "One more for everyone."),
        (Line::NewStreet(Street::River), "The last card. Then we see who wins."),
        (Line::WellPlayed, "Well played."),
    ];
    for (line, words) in all {
        assert_eq!(says::line(&line, &names), words);
    }
}

#[test]
fn keys_tags_and_prints() {
    let can = legal(80, 1000, 40);
    assert_eq!(says::fold_tip(&can, 20), "Give up this hand. The 20 you put in stays in the pot.");
    assert_eq!(says::fold_tip(&can, 0), "Give up this hand.");
    assert_eq!(says::fold_tip(&legal(80, 1000, 0), 20), "");
    assert_eq!(says::call_face(None, 500), "Call");
    assert_eq!(says::call_face(Some(&can), 500), "Call 40");
    assert_eq!(says::call_face(Some(&can), 40), "All in 40");
    assert_eq!(says::call_face(Some(&legal(80, 1000, 0)), 500), "Check");
    assert_eq!(says::call_tip(&can), "Put in 40 to stay in this hand.");
    assert_eq!(says::call_tip(&legal(80, 1000, 0)), "Stay in without paying.");
    assert_eq!(says::raise_face(Some(&can), Some(80), 40), "Raise to 80");
    assert_eq!(says::raise_face(Some(&can), Some(80), 0), "Bet 80");
    assert_eq!(says::raise_face(Some(&can), Some(1000), 40), "All in 1,000");
    assert_eq!(says::raise_face(None, None, 0), "Raise");
    assert_eq!(says::raise_tip(80, 20), "Put in 60. Everyone else has to match it or fold.");
    assert_eq!(says::refusal(Refusal::PickUp), "Pick up a chip first");
    assert_eq!(says::refusal(Refusal::CallOrFold), "You can only call or fold now");
    assert_eq!(says::refusal(Refusal::AllIn), "That\u{2019}s all your chips");
    for (what, bet, words) in [
        (Comes::MoreToCall(1200), 40, "1,200 more to call"),
        (Comes::Call, 40, "That\u{2019}s a call"),
        (Comes::MoreToRaise(15), 40, "15 more to raise"),
        (Comes::Raise, 40, "That\u{2019}s a raise"),
        (Comes::MoreToRaise(10), 0, "10 more to bet"),
        (Comes::Raise, 0, "That\u{2019}s a bet"),
    ] {
        assert_eq!(says::comes(what, bet).as_deref(), Some(words));
    }
    assert_eq!(says::comes(Comes::Nothing, 40), None);
    for (tag, words, tone) in [
        (Tag::Fold, "Fold", Tone::Lose),
        (Tag::Check, "Check", Tone::Even),
        (Tag::AllIn, "All in", Tone::AllIn),
        (Tag::Call, "Call", Tone::Win),
        (Tag::Raise, "Raise", Tone::Up),
        (Tag::Bet, "Bet", Tone::Up),
        (Tag::Hand { words: "Pair of nines".into(), won: true }, "Pair", Tone::Win),
        (Tag::Hand { words: "High card, ace".into(), won: false }, "Ace high", Tone::Lose),
        (Tag::Hand { words: "Two pair, kings and nines".into(), won: false }, "Two pair", Tone::Lose),
    ] {
        assert_eq!(says::tag(&tag), (words.to_owned(), tone));
    }
    assert_eq!(says::pot(1200, &[]), ("Pot", "1,200".to_owned()));
    assert_eq!(says::pot(500, &[300, 200]), ("Pots", "300 + 200".to_owned()));
    assert_eq!(says::under(980, false, None), "980");
    assert_eq!(says::under(980, true, None), "Away, 980");
    assert_eq!(says::under(0, false, Some(3)), "out, 3rd");
    assert_eq!(says::clip("NorthernLights88"), "NorthernL\u{2026}");
    assert_eq!(says::clip("Juniper"), "Juniper");
    let mut view = facing(0, 0, 20, 0);
    assert_eq!(says::blinds(&view), ("Blinds 10 / 20".to_owned(), "Up in 6 hands".to_owned()));
    view.hand = 6;
    assert_eq!(says::blinds(&view).1, "Up next hand");
    view.level = 7;
    assert_eq!(says::blinds(&view).1, "As high as they go");
    assert_eq!(says::start(), "Everyone starts with 1,000 chips, never shells. Last one with chips wins.");
    let won = says::game_end(1, Some("22.5M"));
    assert_eq!((won.title.as_str(), won.sub.as_str(), won.tone), ("You win the game", "22.5M shells", Tone::Win));
    let third = says::game_end(3, None);
    assert_eq!((third.title.as_str(), third.sub.as_str(), third.tone), ("You finish 3rd", "", Tone::Calm));
    assert_eq!(says::game_end(2, Some("7.5M")).tone, Tone::Even);
}

fn cards(all: &[(u8, u8)]) -> Vec<Card> {
    // (rank 1 to 13, suit).
    all.iter().map(|&(r, s)| Card(s * 13 + r - 1)).collect()
}

/// A finished hand between seats 0 (you), 1 and 2.
fn ended(holes: &[Option<Vec<Card>>], board: &[Card], pots: &[(u32, Vec<usize>)]) -> TableView {
    use banada_core::holdem::{best, HandEnd, Spot, Taken};
    let mut view = facing(0, 0, 20, 5);
    view.board = board.to_vec();
    view.turn = None;
    view.seats = (0..SEATS)
        .map(|i| match holes.get(i) {
            Some(Some(cards)) => Spot { stack: 1000, cards: cards.clone(), ..Spot::default() },
            Some(None) => Spot { stack: 1000, folded: true, ..Spot::default() },
            None => Spot { out: true, ..Spot::default() },
        })
        .collect();
    let judged = |i: usize| view.seats[i].cards.len() == 2 && !board.is_empty();
    let word = |i: usize| if judged(i) { best(&[view.seats[i].cards.as_slice(), board].concat()).words() } else { String::new() };
    view.end = Some(HandEnd {
        returned: None,
        pots: pots.iter().map(|(amount, winners)| Taken { amount: *amount, winners: winners.clone() }).collect(),
        won: vec![0; SEATS],
        words: (0..SEATS).map(word).collect(),
        five: vec![vec![]; SEATS],
    });
    view.pots = pots.iter().map(|p| p.0).collect();
    view
}

#[test]
fn every_headline() {
    let board = cards(&[(9, 3), (13, 0), (9, 1), (3, 2), (6, 0)]);
    let head = |view: &TableView, net: Option<i64>| {
        let h = says::headline(view, Some(0), net, &names).expect("ended");
        (h.title, h.sub, h.tone)
    };
    let s = |a: &str, b: &str, t| (a.to_owned(), b.to_owned(), t);
    let pair = Some(cards(&[(12, 2), (12, 1)]));
    let trips = Some(cards(&[(9, 2), (2, 3)]));
    let lower = Some(cards(&[(4, 0), (5, 0)]));

    let folds = ended(&[Some(vec![]), None, None], &[], &[(60, vec![0])]);
    assert_eq!(head(&folds, Some(40)), s("You win 40", "Everyone else folded", Tone::Win));
    let theirs = ended(&[None, Some(vec![]), None], &[], &[(60, vec![1])]);
    assert_eq!(head(&theirs, Some(-20)), s("Pickle wins", "Everyone else folded", Tone::Calm));

    let won = ended(&[trips.clone(), pair.clone(), None], &board, &[(1300, vec![0])]);
    assert_eq!(head(&won, Some(1200)), s("You win 1,200", "Your three of a kind beats Pickle\u{2019}s two pair", Tone::Win));
    let lost = ended(&[pair.clone(), trips.clone(), None], &board, &[(300, vec![1])]);
    assert_eq!(head(&lost, Some(-150)), s("You lose 150", "Pickle\u{2019}s three of a kind beats your two pair", Tone::Lose));
    let pairs = ended(&[lower.clone(), pair.clone(), None], &board, &[(300, vec![1])]);
    assert_eq!(head(&pairs, Some(-150)).1, "Pickle\u{2019}s two pair beat your pair");
    let higher = ended(&[Some(cards(&[(2, 0), (4, 1)])), pair.clone(), None], &cards(&[(9, 3), (13, 0), (8, 1), (3, 2), (6, 0)]), &[(300, vec![1])]);
    assert_eq!(head(&higher, Some(-150)).1, "Pickle\u{2019}s pair beats your king high");
    let kings = ended(&[Some(cards(&[(13, 1), (2, 1)])), Some(cards(&[(12, 1), (12, 2)])), None], &cards(&[(13, 0), (9, 3), (7, 1), (4, 2), (3, 0)]), &[(200, vec![0])]);
    assert_eq!(head(&kings, Some(100)).1, "Your higher pair beats Pickle\u{2019}s");

    let shared = ended(&[pair.clone(), Some(cards(&[(12, 0), (12, 3)])), None], &board, &[(200, vec![1, 0])]);
    assert_eq!(head(&shared, Some(0)), s("Even", "The pot is shared", Tone::Even));
    assert_eq!(head(&shared, None).0, "Pickle and You win");

    let side = ended(&[None, trips.clone(), pair.clone()], &board, &[(600, vec![1]), (200, vec![2])]);
    assert_eq!(head(&side, Some(-20)), s("Pickle wins", "Main pot: Pickle. Side pot: Waffles", Tone::Calm));
}

#[test]
fn your_laid_chips_stay_where_they_lie() {
    // Heads-up, you (the button, small blind) raise with chips in the ring.
    let who = |k: usize| Some(Who { key: format!("p{k}"), real: false, temper: Temper::Brave, skill: 1 });
    let mut game = Game::new([who(0), who(1), None, None, None, None], 0).expect("two");
    let mut dice = Rng::new(1);
    game.next_hand(Deck::shuffled(&mut |n| Some(dice.below(n))).expect("deck"));
    let now = |game: &Game| {
        let hand = game.hand().expect("dealt");
        (table(hand, 1, &Shown::default()), mine(hand, 0))
    };
    let (view, own) = now(&game);
    let mut show = Show::unlaid();
    let mut time = 0.0;
    let settle = |show: &mut Show, view: &TableView, own: &Mine, time: &mut f64| {
        let mut events = Vec::new();
        while {
            let busy = show.advance(view, Some(own), true, *time);
            events.extend_from_slice(show.events());
            busy
        } {
            *time = show.next_at().expect("more");
        }
        events
    };
    settle(&mut show, &view, &own, &mut time);
    assert_eq!(says::line(show.line(), &names), "Your move. 10 to stay in.");
    show.sending(90);
    game.play(0, Move::Raise { to: 100 }).expect("a raise");
    let (view, own) = now(&game);
    let events = settle(&mut show, &view, &own, &mut time);
    assert!(events.iter().all(|e| !matches!(e.what, What::Fly { .. })), "{events:?}");
    assert_eq!((show.bet(0), show.stack(0), show.tag(0)), (100, START - 100, Some(&Tag::Raise)));
    game.play(1, Move::Fold).expect("a fold");
    game.settle();
    let (view, own) = now(&game);
    let events = settle(&mut show, &view, &own, &mut time);
    assert!(events.iter().any(|e| matches!(e.what, What::Return { seat: 0, amount: 80, from_pot: false })), "{events:?}");
    assert_eq!(show.net(), Some(20));
    assert_eq!(says::line(show.line(), &names), "");
}

/// He explains each thing once, whatever comes: never twice, none in a hand
/// you are out of, and nobody waits for it at the friends' table.
#[test]
fn each_new_thing_is_explained_once() {
    let mut met = std::collections::HashSet::new();
    for seed in 0..40 {
        let views = game(seed, 2 + seed as usize % 5);
        let run = |heard: u16, within: Option<f64>| {
            let mut show = Show::unlaid();
            (show.heard, show.asks, show.within) = (heard, true, within);
            let (mut time, mut said) = (0.0, Vec::new());
            for (view, own) in &views {
                loop {
                    let busy = show.advance(view, Some(own), true, time);
                    let line = *show.line();
                    let new = matches!(line, Line::Blinds(_) | Line::Yours | Line::FoldFine | Line::NewStreet(_) | Line::YourMove { new: true, .. });
                    if new && said.last() != Some(&line) {
                        said.push(line);
                    }
                    if !busy {
                        break;
                    }
                    time = show.next_at().expect("more");
                }
            }
            (said, time, show.heard)
        };
        let (said, slow, heard) = run(0, None);
        for (i, line) in said.iter().enumerate() {
            assert!(!said[..i].contains(line), "{line:?} twice, seed {seed}");
            met.insert(says::line(line, &|_| String::new()).split(char::is_numeric).next().map(str::to_owned));
        }
        let (again, quick, _) = run(heard, None);
        assert!(again.is_empty() || heard != 0x1ff, "{again:?}");
        assert!(quick < slow, "there is time to read");
        assert!(run(0, Some(1.6)).1 < slow, "the site's clock runs on");
    }
    assert!(met.len() >= 8, "{met:?}");
}

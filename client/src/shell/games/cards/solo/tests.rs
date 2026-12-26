//! Solo's full table: it fits every window at every number of hands, what is
//! laid step by step ends as what is put down at once, and the purse ends as
//! the save.

use super::super::*;
use super::{show::Stage as At, PlaceBet, Show};
use crate::shell::games::full_table::{self as ft, Pile, Places};
use banada_ui as kit;

/// Three places of two split hands each.
fn six_hands(s: &mut IglooSave) {
    rules::set_up(s, Stake::Shells(25), &[5, 24], &[&[7, 28, 2], &[20, 29]]);
    let first = s.table.round.clone().unwrap();
    s.table.beside = vec![first.clone(), first];
    s.table.spots = vec![2, 1, 0];
    rules::set_sides(s, [5, 10, 25], SideKind::Bounty);
}

#[test]
fn the_full_table_fits_every_window() {
    let states = ["one place", "bets", "hand", "split", "places", "four", "six", "places insurance", "places-over", "six over", "beside"];
    for (turn, state) in states.into_iter().enumerate() {
        let ctx = egui::Context::default();
        kit::setup(&ctx);
        let (mut cards, mut igloo) = (Cards::default(), Igloo::open(None, "x"));
        let (mut settings, mut friends, mut notes) = (super::super::super::tests::settings(), crate::services::friends::Friends::default(), Notifications::default());
        igloo.update(|s| (s.shells, s.table_unit, s.sardines, s.salmon) = (Shells::pow10(10), 12_000_000u32.into(), 3, 1));
        match state {
            "one place" => {
                cards.solo.bets.on[1] = PlaceBet { main: 125, sides: [25, 25, 25] };
                let unit = economy::bet_unit(igloo.get());
                cards.solo.bets.keep(unit);
            }
            "six" | "six over" => {
                igloo.update(|s| {
                    six_hands(s);
                    while state == "six over" && s.table.playing() {
                        rules::stand(s);
                    }
                });
                cards.solo.played = true;
            }
            "places insurance" => {
                cards.preview(&["places"], &mut igloo, &mut settings, &mut friends);
                igloo.update(|s| {
                    s.table.round.iter_mut().chain(&mut s.table.beside).for_each(|r| {
                        r.dealer = [0, 7].map(rules::Card).to_vec();
                        r.asks = true;
                    });
                });
            }
            word => cards.preview(&[word], &mut igloo, &mut settings, &mut friends),
        }
        // The result stays to be looked at.
        cards.solo.hold = true;
        tabletop::sweep::sweep(&ctx, state, turn, false, |input| {
            let mut desk = Desk { igloo: &mut igloo, settings: &mut settings, notes: &mut notes, moves: false, village: &mut Default::default() };
            ctx.run_ui(input, |ui| {
                cards.show(ui, &mut desk, &[], false);
            })
        });
        let hands = cards.solo.show.as_ref().map_or(0, |s| s.hands.len());
        let want = match state {
            "one place" | "bets" | "beside" => 0,
            "hand" => 1,
            "split" => 2,
            "places" | "places insurance" => 3,
            "four" => 4,
            "six" | "six over" => 6,
            _ => hands,
        };
        assert_eq!(hands, want, "{state}");
    }
}

/// What is seen, whatever the piles and cards are called.
type Picture = (Vec<(usize, Vec<u8>, u32, bool)>, usize, Vec<(usize, u32, u32)>, [u32; 3], u64, At);

fn picture(s: &Show) -> Picture {
    let hands = s.hands.iter().map(|h| (h.spot, h.cards.iter().map(|c| c.1.0).collect(), h.bet, h.doubled)).collect();
    let sides = s.sides.iter().map(|c| (c.spot, c.bet, c.pile)).collect();
    (hands, s.dealer, sides, s.insured, s.taken, s.stage)
}

/// Nothing lies there that the save doesn't have.
fn only_what_is_saved(show: &Show, save: &IglooSave) {
    let table = &save.table;
    for spot in 0..3 {
        let Some(round) = super::show::round_at(table, spot) else {
            assert!(show.hands_at(spot).is_empty());
            continue;
        };
        let saved: Vec<_> = round.hands.iter().flat_map(|h| &h.cards).collect();
        for hand in &show.hands[show.hands_at(spot)] {
            assert!(hand.cards.iter().all(|c| saved.contains(&&c.1)), "a card the save doesn't have");
        }
    }
    if let Some(first) = &table.round {
        assert!(show.dealer <= first.dealer.len());
    }
    // His hidden card, and the result, only once every place is done.
    assert!(table.over() || !show.open() && show.stage < At::Result, "{:?} {table:?}", show.stage);
}

#[test]
fn a_few_hundred_rounds_end_the_same_however_they_were_laid() {
    let mut random = 7u64;
    let mut roll = move |n: u64| {
        random = random.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        (random >> 33) % n
    };
    let (mut splits, mut insured, mut three) = (0, 0, 0);
    for seed in 1..=600u64 {
        let mut save = IglooSave { shells: 100_000u32.into(), ..Default::default() };
        let spots: &[u8] = [&[1u8][..], &[2, 1], &[2, 1, 0], &[0], &[2, 0]][roll(5) as usize];
        let bets: Vec<(u32, [u32; 3])> = spots.iter().map(|_| (5 + 5 * roll(8) as u32, std::array::from_fn(|_| if roll(3) == 0 { 5 } else { 0 }))).collect();
        rules::deal_at_home_places(&mut save, &bets, spots, SideKind::Bounty, || seed).unwrap();
        three += u32::from(spots.len() == 3);
        let mut show = Show::default();
        let lay = |show: &mut Show, save: &IglooSave| {
            let mut steps = 0;
            while let Some(step) = show.next(&save.table) {
                show.apply(step, &save.table);
                only_what_is_saved(show, save);
                steps += 1;
                assert!(steps < 200, "seed {seed}: it never stands still at {step:?}");
            }
            assert!(show.fits(&save.table), "seed {seed}");
        };
        lay(&mut show, &save);
        while save.table.playing() {
            if save.table.asking() {
                if roll(2) == 0 && rules::can_insure(&save) {
                    insured += 1;
                    rules::insure(&mut save);
                } else if save.table.current().is_some_and(|r| r.even_money()) && roll(2) == 0 {
                    rules::even_money(&mut save);
                } else {
                    rules::decline(&mut save);
                }
            } else if rules::can_split(&save) && roll(4) > 0 {
                splits += 1;
                rules::split(&mut save);
            } else if rules::can_double(&save) && roll(6) == 0 {
                rules::double(&mut save);
            } else if rules::can_surrender(&save) && roll(10) == 0 {
                rules::surrender(&mut save);
            } else if roll(2) == 0 {
                rules::hit(&mut save);
            } else {
                rules::stand(&mut save);
            }
            lay(&mut show, &save);
        }
        assert_eq!(show.stage, At::Cleared, "seed {seed}");
        let mut at_once = Show::default();
        at_once.forward(&save.table, None);
        assert_eq!(picture(&show), picture(&at_once), "seed {seed}");

        // The purse: as the save has it once the chips are home.
        let mut solo = super::Solo::default();
        let mut shown = Show::default();
        shown.forward(&save.table, Some(super::Step::Clear));
        solo.show = Some(shown);
        assert_eq!(solo.purse(&save).shells, save.shells, "seed {seed}");
        // And before they fly home, without what comes back.
        let mut early = Show::default();
        early.forward(&save.table, Some(super::Step::Home));
        solo.show = Some(early);
        assert!(solo.purse(&save).shells <= save.shells, "seed {seed}");
    }
    assert!(splits > 10 && insured > 5 && three > 50, "{splits} {insured} {three}");
}

/// The words painted on one frame of solo's page.
fn painted(cards: &mut Cards, igloo: &mut Igloo, settings: &mut SettingsStore) -> Vec<String> {
    fn read(shape: &egui::Shape, out: &mut Vec<String>) {
        match shape {
            egui::Shape::Text(t) => out.push(t.galley.text().to_owned()),
            egui::Shape::Vec(all) => all.iter().for_each(|s| read(s, out)),
            _ => {}
        }
    }
    let ctx = egui::Context::default();
    kit::setup(&ctx);
    let mut notes = Notifications::default();
    let mut words = Vec::new();
    for turn in 0..3 {
        let mut desk = Desk { igloo, settings, notes: &mut notes, moves: false, village: &mut Default::default() };
        let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(960.0, 660.0))), time: Some(10.0 + 5.0 * f64::from(turn)), ..Default::default() };
        let mut out = ctx.run_ui(input, |ui| {
            cards.show(ui, &mut desk, &[], false);
        });
        out.textures_delta.clear();
        words.clear();
        out.shapes.iter().for_each(|s| read(&s.shape, &mut words));
    }
    words
}

#[test]
fn the_walrus_answers_only_when_asked_and_by_the_book() {
    let mut settings = super::super::super::tests::settings();
    let mut friends = crate::services::friends::Friends::default();
    for (state, answer) in [("hand", Some("I’d take a card.")), ("pair", Some("I’d stand.")), ("insurance", Some("No thanks, if it were me.")), ("lost", None)] {
        let (mut cards, mut igloo, mut notes) = (Cards::default(), Igloo::open(None, "x"), Notifications::default());
        igloo.update(|s| s.shells = 10_000u32.into());
        cards.preview(&[state], &mut igloo, &mut settings, &mut friends);
        let words = painted(&mut cards, &mut igloo, &mut settings);
        assert!(!words.iter().any(|w| w.starts_with("By the book")), "{state}: {words:?}");
        assert_eq!(words.iter().any(|w| w == "Ask Mr. Walrus"), answer.is_some(), "{state}: {words:?}");
        assert_eq!(cards.solo.asked, None, "{state}");
        let mut desk = Desk { igloo: &mut igloo, settings: &mut settings, notes: &mut notes, moves: false, village: &mut Default::default() };
        cards.ask(&mut desk);
        assert_eq!(cards.solo.asked, answer, "{state}");
        // His view is what he says, during the insurance question too (#67).
        if let Some(said) = answer {
            let words = painted(&mut cards, &mut igloo, &mut settings);
            assert!(words.iter().any(|w| w == said), "{state}: {words:?}");
        }
    }
}

/// Solo's table played without a window, a hundredth of a second a frame.
struct Played {
    ctx: egui::Context,
    cards: Cards,
    igloo: Igloo,
    settings: SettingsStore,
    notes: Notifications,
    village: crate::services::village::Village,
    places: Places,
    time: f64,
    moves: bool,
}

impl Played {
    fn new(moves: bool) -> Played {
        let ctx = egui::Context::default();
        kit::setup(&ctx);
        let mut igloo = Igloo::open(None, "x");
        igloo.update(|s| (s.shells, s.table_unit) = (Shells::pow10(9), 1u32.into()));
        let places = Places::long(Rect::from_min_size(Pos2::ZERO, vec2(1280.0, 800.0)));
        Played { ctx, cards: Cards::default(), igloo, settings: super::super::super::tests::settings(), notes: Notifications::default(), village: Default::default(), places, time: 10.0, moves }
    }

    fn act(&mut self, change: impl FnOnce(&mut IglooSave)) {
        let mut desk = Desk { igloo: &mut self.igloo, settings: &mut self.settings, notes: &mut self.notes, moves: self.moves, village: &mut self.village };
        self.cards.act(&mut desk, change);
    }

    fn frame(&mut self) {
        self.time += 0.01;
        let solo = &mut self.cards.solo;
        solo.scene.begin(self.time, self.moves, &super::CHIPS.map(u64::from));
        let mut desk = Desk { igloo: &mut self.igloo, settings: &mut self.settings, notes: &mut self.notes, moves: self.moves, village: &mut self.village };
        solo.knocked_on(&self.ctx);
        solo.advance(&self.ctx, &mut desk, self.time);
        solo.scene.tick_count(&self.places);
    }

    fn show(&self) -> &Show {
        self.cards.solo.show.as_ref().expect("a hand is on")
    }

    fn lying(&self) -> Vec<(u64, u64)> {
        let solo = &self.cards.solo;
        let now = solo.scene.now();
        let hands = self.show().hands.iter().map(|h| (Pile::Hand(h.key), h.bet));
        let sides = self.show().sides.iter().map(|s| (super::side_pile(s.spot, s.kind), s.pile));
        hands.chain(sides).map(|(pile, total)| (solo.scene.flights.lying(pile, total.into(), now), total.into())).collect()
    }
}

#[test]
fn knocking_brings_the_same_round_sooner() {
    let play = |seed: u64, knocking: bool| {
        let mut table = Played::new(true);
        table.act(|s| rules::deal_at_home_places(s, &[(5, [0; 3])], &[1], SideKind::Bounty, || seed).expect("dealt"));
        for frame in 0.. {
            assert!(frame < 6000, "seed {seed}: stuck at {:?}", table.show());
            if knocking && frame % 30 == 0 {
                let time = table.time;
                table.cards.solo.scene.knock_at(pos2(0.0, 0.0), time);
            }
            table.frame();
            let save = table.igloo.get();
            if table.show().stage == At::Cleared {
                break;
            }
            if save.table.playing() && !table.cards.solo.busy(&save.table) && table.show().started {
                let turn: fn(&mut IglooSave) = if save.table.asking() { rules::decline } else { rules::stand };
                table.act(turn);
            }
        }
        (table.cards.solo.history.clone(), table.igloo.get().shells, table.time)
    };
    for seed in 1..=6 {
        let (calm, hurried) = (play(seed, false), play(seed, true));
        assert_eq!((&calm.0, &calm.1), (&hurried.0, &hurried.1), "seed {seed}");
        assert!(hurried.2 < calm.2 - 0.5, "seed {seed}: {} against {}", hurried.2, calm.2);
    }
}

#[test]
fn a_counted_round_tells_nothing_early_and_ends_on_exactly_what_is_paid() {
    let mut random = 5u64;
    let mut roll = move |n: u64| {
        random = random.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        (random >> 33) % n
    };
    let (mut won, mut lost, mut sided, mut slow, mut skipped, mut tiers) = (0, 0, 0, 0, 0, [0; 4]);
    for seed in 1..=420u64 {
        let skipping = seed % 2 == 0;
        let mut table = Played::new(true);
        // (Half are turned slowly, so that both ways are tried.)
        table.cards.solo.reveal.sure = seed % 2 == 0;
        let spots: &[u8] = [&[1u8][..], &[2, 1], &[2, 1, 0], &[0]][roll(4) as usize];
        // (All sizes of bet, so that every tier comes.)
        let size = [5, 25, 80, 200, 200, 200][roll(6) as usize];
        let bets: Vec<(u32, [u32; 3])> = spots.iter().map(|_| (size, std::array::from_fn(|_| if roll(3) == 0 { 25 } else { 0 }))).collect();
        table.act(|s| rules::deal_at_home_places(s, &bets, spots, SideKind::Bounty, || seed).expect("dealt"));
        let (mut times, mut stage) = (Vec::new(), At::Play);
        let history = table.cards.solo.history.len();
        let mut was_slow = false;
        for frame in 0.. {
            assert!(frame < 6000, "seed {seed}: stuck at {:?}", table.show());
            table.frame();
            let show = table.show().clone();
            was_slow |= show.slow;
            // Until a face shows, no side bet or result is told.
            assert!(!show.hushed() || !show.told, "seed {seed}");
            let save = table.igloo.get();
            if show.stage != stage {
                stage = show.stage;
                times.push((stage, table.time));
            }
            let solo = &table.cards.solo;
            // Nothing is written down, and no result is said, before the hit.
            if !show.told && show.stage < At::Cleared {
                assert_eq!((solo.history.len(), solo.result_at), (history, None), "seed {seed}");
            }
            if let Some((reads, tier)) = solo.scene.count_reads() {
                let to = if show.side_head { solo.sides_shown } else { u64::try_from(save.table.gain().shells).unwrap_or(0) };
                assert!(reads <= to, "seed {seed}: {reads} over {to}");
                if !solo.scene.counting() {
                    assert_eq!(reads, to, "seed {seed}");
                    // Every chip that was thrown has landed.
                    if show.stage < At::Home {
                        assert!(table.lying().iter().all(|(there, all)| there == all), "seed {seed} {tier}: {:?}", table.lying());
                    }
                }
            }
            if show.stage == At::Landed {
                for (h, hand) in show.hands.iter().enumerate() {
                    let (round, i) = show.of(&save.table, h).expect("its hand");
                    assert_eq!(hand.bet, super::show::home(round, i), "seed {seed}");
                }
            }
            if show.stage == At::Cleared {
                break;
            }
            if skipping && table.cards.solo.rushing() && roll(80) == 0 {
                skipped += 1;
                let time = table.time;
                table.cards.solo.rush(time);
            }
            let save = table.igloo.get();
            let ready = save.table.playing() && !table.cards.solo.busy(&save.table) && !table.cards.solo.scene.counting() && table.show().started && !table.show().side_head;
            if ready {
                let turn: fn(&mut IglooSave) = if save.table.asking() {
                    rules::decline
                } else if rules::can_split(save) && roll(2) == 0 {
                    rules::split
                } else if rules::can_double(save) && roll(5) == 0 {
                    rules::double
                } else if roll(3) == 0 {
                    rules::hit
                } else {
                    rules::stand
                };
                table.act(turn);
            }
        }
        let save = table.igloo.get();
        let net = save.table.gain().shells;
        assert_eq!(table.cards.solo.history.len(), history + 1, "seed {seed}");
        assert_eq!(table.cards.solo.purse(save).shells, save.shells, "seed {seed}");
        slow += u32::from(was_slow);
        let at = |want: At| times.iter().find(|t| t.0 == want).map(|t| t.1);
        sided += u32::from(table.cards.solo.sides_shown > 0);
        let result = at(At::Result).expect("a result");
        if net > 0 {
            won += 1;
            let landed = at(At::Landed).expect("a win is told on landing");
            let tier = ft::count::tier(net as u64 - table.cards.solo.sides_shown.min(net as u64), rules::MAX_BET);
            tiers[usize::from(tier)] += 1;
            // A small win is as quick as it ever was.
            if tier == 0 {
                assert!(landed - result <= 0.35 + 0.62 + 0.1, "seed {seed}: {}", landed - result);
            }
        } else {
            lost += 1;
            assert_eq!(at(At::Landed), None, "seed {seed}");
            let (paid, home) = (at(At::Paid).expect("paid"), at(At::Home).expect("home"));
            assert!((paid - result - 0.35).abs() < 0.03 && (home - paid - 2.15).abs() < 0.03, "seed {seed}: {} {}", paid - result, home - paid);
        }
    }
    assert!(won > 60 && lost > 60 && sided > 15 && slow > 10 && skipped > 20 && tiers.iter().all(|&n| n > 5), "{won} {lost} {sided} {slow} {skipped} {tiers:?}");
}

#[test]
fn leaving_mid_count_writes_the_round_down_once_and_hangs_nowhere() {
    let mut table = Played::new(true);
    table.act(|s| {
        rules::set_up(s, Stake::Shells(200), &[9, 6], &[&[9, 8]]);
        rules::stand(s);
    });
    while !table.cards.solo.scene.counting() {
        table.frame();
    }
    table.cards.left();
    for _ in 0..800 {
        table.frame();
        assert!(!table.cards.solo.scene.counting());
    }
    assert_eq!((table.cards.solo.history.len(), table.show().stage), (1, At::Cleared));
}

/// Space on a result, then Space again and again: the same steps go by in a
/// moment, the cards are swept, the same bet comes back once, and nothing is
/// dealt while its chips are still on the way.
#[test]
fn spamming_space_hurries_the_round_repeats_the_bet_and_deals_only_what_is_seen() {
    let ctx = egui::Context::default();
    kit::setup(&ctx);
    let (mut cards, mut igloo) = (Cards::default(), Igloo::open(None, "x"));
    let (mut settings, mut notes) = (super::super::super::tests::settings(), Notifications::default());
    igloo.update(|s| s.shells = Shells::pow10(9));
    cards.solo.bets.on[1] = PlaceBet { main: 25, sides: [0, 0, 0] };
    cards.solo.bets.keep(economy::bet_unit(igloo.get()));
    let screen = Rect::from_min_size(Pos2::ZERO, vec2(1280.0, 800.0));
    let mut time = 10.0;
    let mut frame = |cards: &mut Cards, igloo: &mut Igloo, space: bool| {
        time += 0.03;
        // (Let go again each time: a key still down would only repeat.)
        let key = |pressed| egui::Event::Key { key: egui::Key::Space, physical_key: None, pressed, repeat: false, modifiers: Default::default() };
        let events = if space { vec![key(true), key(false)] } else { Vec::new() };
        let mut desk = Desk { igloo, settings: &mut settings, notes: &mut notes, moves: true, village: &mut Default::default() };
        let input = egui::RawInput { screen_rect: Some(screen), time: Some(time), events, ..Default::default() };
        let mut out = ctx.run_ui(input, |ui| drop(cards.show(ui, &mut desk, &[], false)));
        out.textures_delta.clear();
        time
    };
    frame(&mut cards, &mut igloo, false);
    frame(&mut cards, &mut igloo, false);
    let mut rounds = 0;
    let mut hurried = 0;
    let mut pressed_at = None;
    for i in 0..4000 {
        // A press every fifth frame: 150 ms apart.
        let was = (cards.solo.betting() && !cards.solo.dealing(), cards.solo.resulting(), igloo.get().table.clone());
        let flying = cards.solo.scene.flights.betting(cards.solo.scene.now());
        let now = frame(&mut cards, &mut igloo, i % 5 == 0);
        if was.1 && i % 5 == 0 && pressed_at.is_none() && cards.solo.skipping {
            pressed_at = Some(now);
        }
        if let Some(at) = pressed_at.filter(|_| cards.solo.betting()) {
            assert!(now - at < 0.8, "fast-forward took {}", now - at);
            (pressed_at, hurried) = (None, hurried + 1);
        }
        // Insurance isn't Space's to answer here.
        if igloo.get().table.current().is_some_and(|r| r.asks) {
            let mut desk_village = Default::default();
            let mut desk = Desk { igloo: &mut igloo, settings: &mut super::super::super::tests::settings(), notes: &mut Notifications::default(), moves: true, village: &mut desk_village };
            cards.act(&mut desk, rules::decline);
        }
        if igloo.get().table.playing() && !was.2.playing() {
            rounds += 1;
            assert!(!flying, "dealt while the bet was still flying");
            assert_eq!(cards.solo.bets.total(), 25);
        }
        // Stand is not Space's here: do it for the player.
        if igloo.get().table.playing() && !cards.solo.busy(&igloo.get().table) && i % 40 == 0 {
            let mut village = Default::default();
            let mut desk = Desk { igloo: &mut igloo, settings: &mut super::super::super::tests::settings(), notes: &mut Notifications::default(), moves: true, village: &mut village };
            cards.act(&mut desk, rules::stand);
        }
        if rounds == 8 {
            break;
        }
    }
    assert!(rounds == 8 && hurried >= 6, "{rounds} rounds, {hurried} hurried");
}

#[test]
fn without_movement_the_number_is_there_at_once_and_nothing_waits_longer() {
    let mut table = Played::new(false);
    table.act(|s| {
        rules::set_up(s, Stake::Shells(200), &[9, 6], &[&[9, 8]]);
        rules::stand(s);
    });
    table.frame();
    assert_eq!((table.cards.solo.scene.count_reads(), table.show().stage, table.cards.solo.history.len()), (Some((200, 2)), At::Landed, 1));
    let since = table.time;
    while table.show().stage != At::Cleared {
        table.frame();
    }
    assert!(table.time - since < 2.6, "{}", table.time - since);
}

#[test]
fn the_test_tools_wins_are_wins() {
    for (word, tier, slow) in [("win-good", 1, false), ("win-big", 2, false), ("win-huge", 3, false), ("win-flip", 3, true), ("win-blackjack", 2, false), ("win-side", 0, false)] {
        let mut table = Played::new(true);
        table.cards.preview_win(word, &mut table.igloo);
        let (mut seen, mut was_slow) = (0, false);
        // Until the number's hit: the side bet's, or the round's.
        for _ in 0..3000 {
            table.frame();
            was_slow |= table.show().slow;
            if let Some((_, tier)) = table.cards.solo.scene.count_reads().filter(|_| !table.cards.solo.scene.counting()) {
                seen = tier;
                break;
            }
        }
        assert_eq!(was_slow, slow, "{word}");
        if word == "win-side" {
            assert!(table.cards.solo.sides_shown > 0 && table.igloo.get().table.playing(), "{word}");
        } else {
            assert_eq!(seen, tier, "{word}: {:?}", table.igloo.get().table.gain());
        }
    }
}

#[test]
fn a_right_click_on_your_buddy_opens_the_emote_wheel_and_a_click_picks_one() {
    use crate::shell::games::full_table::emotes;
    use egui::{Event, PointerButton};
    let ctx = egui::Context::default();
    kit::setup(&ctx);
    let (mut cards, mut igloo) = (Cards::default(), Igloo::open(None, "x"));
    let (mut settings, mut notes) = (super::super::super::tests::settings(), Notifications::default());
    igloo.update(|s| s.shells = Shells::pow10(6));
    let screen = Rect::from_min_size(Pos2::ZERO, vec2(1280.0, 800.0));
    let mut time = 10.0;
    let mut frame = |cards: &mut Cards, events: Vec<Event>, moves: bool| {
        time += 0.5;
        let mut desk = Desk { igloo: &mut igloo, settings: &mut settings, notes: &mut notes, moves, village: &mut Default::default() };
        let input = egui::RawInput { screen_rect: Some(screen), time: Some(time), events, ..Default::default() };
        let mut out = ctx.run_ui(input, |ui| {
            cards.show(ui, &mut desk, &[], false);
        });
        out.textures_delta.clear();
    };
    let button = |pos: Pos2, button: PointerButton, pressed: bool| Event::PointerButton { pos, button, pressed, modifiers: Default::default() };
    let click = |cards: &mut Cards, frame: &mut dyn FnMut(&mut Cards, Vec<Event>, bool), at: Pos2, which: PointerButton, moves: bool| {
        frame(cards, vec![Event::PointerMoved(at), button(at, which, true)], moves);
        frame(cards, vec![button(at, which, false)], moves);
    };
    frame(&mut cards, vec![], true);
    frame(&mut cards, vec![], true);
    let buddy = cards.solo.emotes.rect.expect("your buddy is drawn").center();

    // Where nothing may move there is no wheel.
    click(&mut cards, &mut frame, buddy, PointerButton::Secondary, false);
    assert!(!cards.solo.emotes.is_open());
    // Nor from a right click beside the buddy.
    click(&mut cards, &mut frame, screen.center(), PointerButton::Secondary, true);
    assert!(!cards.solo.emotes.is_open());

    // On it: it opens, and stays open when the button is let go.
    click(&mut cards, &mut frame, buddy, PointerButton::Secondary, true);
    assert!(cards.solo.emotes.is_open());
    let (middle, r, _) = emotes::ring(screen, buddy);
    for i in 0..8 {
        assert!(screen.shrink(20.0).contains(emotes::key_at(middle, r, i)), "key {i} is on the screen");
    }
    // A click on a key picks it and closes the wheel.
    click(&mut cards, &mut frame, emotes::key_at(middle, r, 2), PointerButton::Primary, true);
    assert!(!cards.solo.emotes.is_open());
    assert_eq!(cards.solo.emotes.picked(), Some(kit::emote::Emote::WHEEL[2]));

    // Held, slid to a key and let go picks too; a click beside the keys closes it.
    frame(&mut cards, vec![], true);
    frame(&mut cards, vec![Event::PointerMoved(buddy), button(buddy, PointerButton::Secondary, true)], true);
    let key = emotes::key_at(middle, r, 5);
    frame(&mut cards, vec![Event::PointerMoved(key)], true);
    frame(&mut cards, vec![button(key, PointerButton::Secondary, false)], true);
    assert!(!cards.solo.emotes.is_open());
    assert_eq!(cards.solo.emotes.picked(), Some(kit::emote::Emote::WHEEL[5]));
    frame(&mut cards, vec![], true);
    click(&mut cards, &mut frame, buddy, PointerButton::Secondary, true);
    assert!(cards.solo.emotes.is_open());
    click(&mut cards, &mut frame, middle, PointerButton::Primary, true);
    assert!(!cards.solo.emotes.is_open());
    // Nothing was bet or dealt by any of it.
    assert!(cards.solo.betting() && cards.solo.bets.on.iter().all(|b| b.main == 0));
}

#[test]
fn no_key_reaches_the_table_under_the_emote_wheel_and_a_deal_ends_an_emote() {
    use crate::shell::games::full_table::emotes;
    use egui::{Event, Key, PointerButton};
    let ctx = egui::Context::default();
    kit::setup(&ctx);
    let (mut cards, mut igloo) = (Cards::default(), Igloo::open(None, "x"));
    let (mut settings, mut notes) = (super::super::super::tests::settings(), Notifications::default());
    igloo.update(|s| s.shells = Shells::pow10(6));
    cards.solo.bets.on[1] = PlaceBet { main: 125, sides: [0, 0, 0] };
    cards.solo.bets.keep(economy::bet_unit(igloo.get()));
    let screen = Rect::from_min_size(Pos2::ZERO, vec2(1280.0, 800.0));
    let mut time = 10.0;
    let mut frame = |cards: &mut Cards, events: Vec<Event>| {
        time += 0.5;
        let mut desk = Desk { igloo: &mut igloo, settings: &mut settings, notes: &mut notes, moves: true, village: &mut Default::default() };
        let input = egui::RawInput { screen_rect: Some(screen), time: Some(time), events, ..Default::default() };
        let mut out = ctx.run_ui(input, |ui| {
            cards.show(ui, &mut desk, &[], false);
        });
        out.textures_delta.clear();
    };
    let button = |pos: Pos2, button: PointerButton, pressed: bool| Event::PointerButton { pos, button, pressed, modifiers: Default::default() };
    let key_event = |key: Key, pressed: bool| Event::Key { key, physical_key: None, pressed, repeat: false, modifiers: Default::default() };
    frame(&mut cards, vec![]);
    frame(&mut cards, vec![]);
    let buddy = cards.solo.emotes.rect.expect("your buddy is drawn").center();
    frame(&mut cards, vec![Event::PointerMoved(buddy), button(buddy, PointerButton::Secondary, true)]);
    frame(&mut cards, vec![button(buddy, PointerButton::Secondary, false)]);
    assert!(cards.solo.emotes.is_open());
    // Space would deal: not under the wheel.
    frame(&mut cards, vec![key_event(Key::Space, true), key_event(Key::Space, false)]);
    frame(&mut cards, vec![]);
    assert!(cards.solo.emotes.is_open() && cards.solo.betting() && !cards.solo.dealing());
    // Escape closes the wheel and nothing else.
    frame(&mut cards, vec![key_event(Key::Escape, true), key_event(Key::Escape, false)]);
    assert!(!cards.solo.emotes.is_open() && cards.solo.betting());
    // Pick one, then deal: the buddy stands for the cards.
    frame(&mut cards, vec![]);
    frame(&mut cards, vec![Event::PointerMoved(buddy), button(buddy, PointerButton::Secondary, true)]);
    frame(&mut cards, vec![button(buddy, PointerButton::Secondary, false)]);
    let (middle, r, _) = emotes::ring(screen, buddy);
    let at = emotes::key_at(middle, r, 6);
    frame(&mut cards, vec![Event::PointerMoved(at), button(at, PointerButton::Primary, true)]);
    frame(&mut cards, vec![button(at, PointerButton::Primary, false)]);
    assert_eq!(cards.solo.emotes.picked(), Some(kit::emote::Emote::WHEEL[6]));
    frame(&mut cards, vec![]);
    frame(&mut cards, vec![key_event(Key::Space, true), key_event(Key::Space, false)]);
    frame(&mut cards, vec![]);
    assert!(cards.solo.dealing() || !cards.solo.betting(), "Space deals again once the wheel is shut");
    assert_eq!(cards.solo.emotes.picked(), None);
}

#[test]
fn your_buddy_answers_the_result_by_itself_and_not_before() {
    use crate::shell::games::full_table::emotes::{reaction, Ended};
    use egui::{Event, Key};
    let ctx = egui::Context::default();
    kit::setup(&ctx);
    let (mut cards, mut igloo) = (Cards::default(), Igloo::open(None, "x"));
    let (mut settings, mut notes) = (super::super::super::tests::settings(), Notifications::default());
    igloo.update(|s| s.shells = Shells::pow10(6));
    cards.solo.bets.on[1] = PlaceBet { main: 125, sides: [0, 0, 0] };
    cards.solo.bets.keep(economy::bet_unit(igloo.get()));
    let screen = Rect::from_min_size(Pos2::ZERO, vec2(1280.0, 800.0));
    let key = |key: Key, pressed: bool| Event::Key { key, physical_key: None, pressed, repeat: false, modifiers: Default::default() };
    let (mut time, mut seen, mut rounds) = (10.0, 0, 0);
    for n in 0..1200 {
        time += 0.1;
        // Deal with Space, then stand on whatever comes.
        let events = match n % 10 {
            0 if cards.solo.betting() && !cards.solo.dealing() => vec![key(Key::Space, true), key(Key::Space, false)],
            5 if !cards.solo.betting() => vec![key(Key::S, true), key(Key::S, false)],
            _ => vec![],
        };
        let mut desk = Desk { igloo: &mut igloo, settings: &mut settings, notes: &mut notes, moves: true, village: &mut Default::default() };
        let d = desk.dressed();
        let input = egui::RawInput { screen_rect: Some(screen), time: Some(time), events, ..Default::default() };
        let mut out = ctx.run_ui(input, |ui| {
            cards.show(ui, &mut desk, &[], false);
        });
        out.textures_delta.clear();
        let table = &igloo.get().table;
        let told = cards.solo.resulting() && cards.solo.show.as_ref().is_some_and(|s| s.told);
        let does = cards.solo.emotes.reacting().or(cards.solo.emotes.picked());
        if !told {
            // Nothing by itself while cards are out and nothing is said yet.
            assert_eq!(does.filter(|_| !cards.solo.betting()), None, "frame {n}");
            continue;
        }
        let net = super::words::net_of(table, igloo.get().table_unit);
        let four = kit::buddy3d::four_legged(&d);
        let may: Vec<Option<kit::emote::Emote>> = match net {
            0 => vec![None],
            n if n > 0 => vec![reaction(d.buddy.temper, four, Ended::Won, cards.solo.hand), reaction(d.buddy.temper, four, Ended::Big, cards.solo.hand)],
            _ => vec![reaction(d.buddy.temper, four, Ended::Lost, cards.solo.hand), None],
        };
        if let Some(does) = does {
            assert!(may.contains(&Some(does)), "frame {n}: {does:?} after {net}");
            seen += 1;
        }
        rounds += 1;
    }
    assert!(rounds > 0 && seen > 0, "{rounds} frames with a result, {seen} with an answer");
}

/// Every mix of filled and empty hands, dealt and played out: the purse moves
/// by exactly what the table says was won or lost.
#[test]
fn no_shell_is_made_or_lost_whichever_hands_are_bet() {
    for filled in 1..8u32 {
        let spots: Vec<usize> = (0..3).filter(|i| filled & 1 << i != 0).collect();
        for seed in 1..40u64 {
            let (mut cards, mut igloo) = (Cards::default(), Igloo::open(None, "x"));
            let (mut settings, mut notes) = (super::super::super::tests::settings(), Notifications::default());
            igloo.update(|s| (s.shells, s.table_unit) = (Shells::pow10(9), 1u32.into()));
            let before = igloo.get().shells;
            cards.solo.bets.at(1u32.into(), 1_000_000);
            // Five chips and twenty-five: odd bets, whose halves must come out.
            cards.solo.bets.press(super::Press::Chip([0, 2][seed as usize % 2]), 1_000_000);
            for &spot in &spots {
                cards.solo.bets.press(super::Press::Ring(spot), 1_000_000);
                cards.solo.bets.press(super::Press::Tab(spot, seed as usize % 3), 1_000_000);
            }
            let mut desk = Desk { igloo: &mut igloo, settings: &mut settings, notes: &mut notes, moves: false, village: &mut Default::default() };
            cards.deal_bets(&mut desk, || seed);
            assert_eq!(cards.solo.problem, None, "{spots:?} seed {seed}");
            assert_eq!(igloo.get().table.rounds().count(), spots.len(), "{spots:?} seed {seed}");
            igloo.update(|s| {
                while s.table.playing() {
                    if s.table.asking() {
                        if seed % 4 < 2 && rules::can_insure(s) {
                            rules::insure(s);
                        } else {
                            rules::decline(s);
                        }
                    } else if seed % 2 == 0 && rules::can_split(s) {
                        rules::split(s);
                    } else if seed % 7 == 0 && rules::can_surrender(s) {
                        rules::surrender(s);
                    } else if seed % 3 == 0 && rules::can_double(s) {
                        rules::double(s);
                    } else {
                        rules::stand(s);
                    }
                }
            });
            let save = igloo.get();
            // The table counts in chips and half chips.
            let (up, moved) = save.table.gain().at(economy::bet_unit(save));
            let (now, then) = if up { (save.shells.saturating_sub(moved), before) } else { (save.shells, before.saturating_sub(moved)) };
            assert_eq!(now, then, "{spots:?} seed {seed}");
        }
    }
}

#[test]
fn a_pile_with_a_half_chip_says_it_on_the_way_home_too() {
    let unit = banada_core::shells::Shells::from(5u32);
    let mut save = IglooSave::default();
    rules::set_up(&mut save, Stake::Shells(25), &[8, 24], &[&[13, 11]]);
    save.table.round.as_mut().unwrap().half = true;
    rules::stand(&mut save);
    let mut before = Show::default();
    before.forward(&save.table, Some(super::Step::Home));
    let mut after = Show::default();
    after.forward(&save.table, None);
    let mut solo = super::Solo::default();
    solo.scene.begin(1.0, true, &[1, 2, 5]);
    super::fly::send(&mut solo.scene, super::Step::Home, &before, &after, &save.table, unit);
    // 25 and three halves of it, 62 and a half chips of 5: the half shell
    // rounds up.
    assert_eq!(solo.scene.flights.said(), [(62, Some(313u32.into()))]);
}


/// #3: between rounds the chips on the left place send the stack out of their
/// way. A hand not yet dealt once counted as one playing elsewhere.
#[test]
fn bets_on_the_left_move_the_stack_out_of_their_way() {
    let mut igloo = Igloo::open(None, "x");
    igloo.update(|s| (s.shells, s.table_unit) = (Shells::pow10(9), 1u32.into()));
    let mut settings = super::super::super::tests::settings();
    let mut cards = Cards::default();
    painted(&mut cards, &mut igloo, &mut settings);
    assert!(cards.solo.scene.roomy, "nothing is bet");
    cards.preview_places("bets", &mut igloo);
    painted(&mut cards, &mut igloo, &mut settings);
    assert!(!cards.solo.scene.roomy);
}

/// Thomas, December 25: a side bet's win was "so easy to miss". It stays up
/// longer, and your keys wait no longer for it.
#[test]
fn a_side_bets_win_stays_up_without_holding_up_the_hand() {
    let mut table = Played::new(true);
    // A ten and a three against a nine of the same suit: its flush wins 21+3.
    table.act(|s| {
        rules::set_up(s, Stake::Shells(50), &[8, 24], &[&[9, 3]]);
        rules::set_sides(s, [5, 10, 5], SideKind::Bounty);
    });
    let mut moved_on = None;
    for _ in 0..600 {
        table.frame();
        let show = table.show();
        if moved_on.is_none() && show.started && !show.side_head && table.cards.solo.side_stays > f64::MIN {
            moved_on = Some(table.time);
        }
        if moved_on.is_some() {
            break;
        }
    }
    let moved_on = moved_on.expect("the side bet was said");
    let stays = table.cards.solo.side_stays - moved_on;
    assert!((1.5..=2.0).contains(&stays), "stays {stays}");
    // Still said, with the hand yours; gone after its time.
    table.frame();
    let solo = &table.cards.solo;
    assert!(!table.show().side_head && table.igloo.get().table.playing());
    assert!(solo.side_up(table.show(), table.time));
    assert!(solo.side_up(table.show(), solo.side_stays - 0.02));
    assert!(!solo.side_up(table.show(), solo.side_stays));
}

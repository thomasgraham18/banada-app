//! Solo's full table: it fits every window at every number of hands, what is
//! laid step by step ends as what is put down at once, and the purse ends as
//! the save.

use super::super::*;
use super::{show::Stage as At, PlaceBet, Show};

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
        let desk = Desk { igloo: &mut igloo, settings: &mut settings, notes: &mut notes, moves: false, village: &mut Default::default() };
        cards.ask(&desk);
        assert_eq!(cards.solo.asked, answer, "{state}");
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

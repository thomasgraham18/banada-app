//! Igloo 21's page: the words of its results and solo played frame by frame.

use super::*;

/// The page itself, frame by frame, without a window.
struct Rig {
    ctx: egui::Context,
    cards: Cards,
    igloo: Igloo,
    settings: SettingsStore,
    notes: Notifications,
    time: f64,
}

impl Rig {
    /// Draw frames for `seconds`; what the last one says.
    fn frames(&mut self, seconds: f64, moves: bool) -> String {
        let mut words = String::new();
        let until = self.time + seconds;
        while self.time < until {
            self.time += 0.05;
            let input = egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1500.0, 900.0))),
                time: Some(self.time),
                ..Default::default()
            };
            let mut desk = Desk { igloo: &mut self.igloo, settings: &mut self.settings, notes: &mut self.notes, moves, village: &mut Default::default() };
            let cards = &mut self.cards;
            let mut out = self.ctx.run_ui(input, |ui| {
                cards.show(ui, &mut desk, &[], false);
            });
            out.textures_delta.clear();
            words.clear();
            out.shapes.iter().for_each(|s| read(&s.shape, &mut words));
        }
        words
    }

    /// Put 25 on the middle place and deal it.
    fn deal(&mut self, seed: u64) {
        self.with(|cards, desk, _| {
            cards.solo.bets.on[1].main = 25;
            let unit = economy::bet_unit(desk.igloo.get());
            cards.solo.bets.keep(unit);
            cards.deal_bets(desk, || seed);
        });
    }

    fn with(&mut self, f: impl FnOnce(&mut Cards, &mut Desk, f64)) {
        let mut desk = Desk { igloo: &mut self.igloo, settings: &mut self.settings, notes: &mut self.notes, moves: true, village: &mut Default::default() };
        f(&mut self.cards, &mut desk, self.time);
    }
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
fn a_lost_round_says_so_and_the_next_can_be_dealt() {
    // A hand that the you lose if the player just stands.
    let lost = |seed: &u64| {
        let mut s = IglooSave { shells: 1000u32.into(), ..Default::default() };
        rules::deal(&mut s, Stake::Shells(25), || *seed).unwrap();
        let open = s.table.playing();
        rules::stand(&mut s);
        open && !s.table.playing() && s.shells == 975
    };
    let seed = (1..).find(lost).unwrap();
    for moves in [true, false] {
        let ctx = egui::Context::default();
        kit::setup(&ctx);
        let mut igloo = Igloo::open(None, "x");
        igloo.update(|s| s.shells = 1000u32.into());
        let mut rig = Rig { ctx, cards: Cards::default(), igloo, settings: super::super::tests::settings(), notes: Notifications::default(), time: 5.0 };
        // Nothing is put down yet.
        let words = rig.frames(0.1, moves);
        assert!(words.contains("DEAL\n") && words.contains("PLACE YOUR BET"), "{words}");
        rig.deal(seed);
        let words = rig.frames(3.0, moves);
        assert!(words.contains("STAND\n") && !words.contains("YOU LOSE") && !words.contains("DEAL "), "{words}");
        rig.with(|cards, desk, _| cards.act(desk, rules::stand));
        if moves {
            // Not a word before the walrus has turned its card over.
            assert!(!rig.frames(0.1, moves).contains("YOU LOSE"));
        }
        // Long enough for the cards and the result, not for it to go.
        let words = rig.frames(if moves { 2.4 } else { 0.5 }, moves);
        for want in ["YOU LOSE", "last −25", "975"] {
            assert!(words.contains(want), "{want}: {words}");
        }
        assert!(!words.contains("STAND\n") && !words.contains("DEAL "), "nothing to press: {words}");
        // It goes by itself, and the next bet can be put down.
        let words = rig.frames(8.0, moves);
        assert!(!words.contains("YOU LOSE") && words.contains("REPEAT\n"), "{words}");
        rig.deal(1);
        assert_eq!(rig.cards.solo.problem, None);
        assert!(!rig.frames(0.1, true).contains("YOU LOSE"));
    }
}

/// The village earns and saves while a finished hand's table is clear.
#[test]
fn a_save_from_elsewhere_doesnt_bring_the_result_back() {
    let folder = std::env::temp_dir().join(format!("banada-igloo21-clear-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    let ctx = egui::Context::default();
    kit::setup(&ctx);
    let mut igloo = Igloo::open(Some(folder.clone()), "x");
    igloo.update(|s| s.shells = 1000u32.into());
    let mut rig = Rig { ctx, cards: Cards::default(), igloo, settings: super::super::tests::settings(), notes: Notifications::default(), time: 5.0 };
    rig.frames(0.1, true);
    rig.with(|cards, desk, _| cards.act(desk, |s| rules::deal(s, Stake::Shells(25), || 1).unwrap()));
    rig.with(|cards, desk, _| cards.act(desk, rules::stand));
    let saved = |rig: &mut Rig| {
        while !rig.igloo.settled() {
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
    };
    saved(&mut rig);
    let words = rig.frames(18.0, true);
    assert!(words.contains("REPEAT\n"), "{words}");
    let mut unsettled = 0;
    for _ in 0..200 {
        rig.igloo.update(|s| s.shells += Shells::from(1u32));
        unsettled += u32::from(!rig.igloo.settled());
        let words = rig.frames(0.05, true);
        assert!(words.contains("PLACE YOUR BET") && words.contains("REPEAT\n") && !words.contains("YOU HAVE"), "{words}");
    }
    assert!(unsettled > 0, "no frame was drawn while a save was on its way");
    saved(&mut rig);
    drop(rig);
    let _ = std::fs::remove_dir_all(folder);
}

#[test]
fn insurance_is_asked_and_settled_on_the_page() {
    let ctx = egui::Context::default();
    kit::setup(&ctx);
    let mut igloo = Igloo::open(None, "x");
    igloo.update(|s| {
        s.shells = 975u32.into();
        rules::set_up(s, Stake::Shells(25), &[0, 24], &[&[9, 33]]);
        s.table.round.as_mut().unwrap().asks = true;
    });
    let mut rig = Rig { ctx, cards: Cards::default(), igloo, settings: super::super::tests::settings(), notes: Notifications::default(), time: 5.0 };
    let words = rig.frames(1.0, true);
    assert!(words.contains("INSURANCE\n") && words.contains("12 more") && words.contains("NO THANKS"), "{words}");
    assert!(!words.contains("HAS BLACKJACK") && !words.contains("an ace and a ten:"), "no hint of what is under the ace");
    rig.with(|cards, desk, _| cards.act(desk, rules::insure));
    let words = rig.frames(4.0, true);
    // Insurance won back what the hand lost.
    for want in ["YOU LOSE", "last −1"] {
        assert!(words.contains(want), "{want}: {words}");
    }
    // The chips fly home and the purse counts up to what was saved.
    // (The digits' own roll is slow in frames made by hand, so the number the
    // purse is given is what is looked at.)
    let came = (0..120).any(|_| {
        rig.frames(0.1, true);
        rig.cards.solo.purse(rig.igloo.get()).shells == 999
    });
    assert!(came, "the winnings never came home");
}

#[test]
fn insurance_and_surrender_have_their_words() {
    let ending = |dealer: &[u8], insured: u32, bet: u32, end: fn(&mut IglooSave)| {
        let mut s = IglooSave { shells: 500u32.into(), ..Default::default() };
        rules::set_up(&mut s, Stake::Shells(bet), dealer, &[&[9, 32]]);
        s.table.round.as_mut().unwrap().insured = insured;
        end(&mut s);
        let head = solo::words::head_of(&s.table, Money { unit: Shells::ZERO, play: false });
        (head.title, head.amount, head.under)
    };
    let said = |title: &str, amount: &str| (title.to_owned(), amount.to_owned(), String::new());
    // Insurance won back what the hand lost.
    assert_eq!(ending(&[0, 25], 50, 100, rules::stand), said("Even", ""));
    assert_eq!(ending(&[0, 7], 12, 25, rules::stand), said("You lose", "37"));
    assert_eq!(ending(&[9, 25], 0, 25, rules::surrender), said("Surrendered", "12"));
}

#[test]
fn every_result_has_its_words() {
    let shells = Stake::Shells(25);
    for (stake, dealer, hands, title, amount, under) in [
        (shells, vec![8, 25], vec![vec![9, 33]], "You lose", "25", ""),
        (shells, vec![8, 24], vec![vec![9, 33, 50]], "Bust", "25", ""),
        (shells, vec![0, 25], vec![vec![9, 33]], "You lose", "25", ""),
        (shells, vec![0, 25], vec![vec![4, 30, 0]], "You lose", "25", "His blackjack beats 21"),
        (shells, vec![8, 3, 25], vec![vec![9, 33]], "You win 25", "", ""),
        (shells, vec![7, 25], vec![vec![9, 33]], "Push", "", ""),
        (shells, vec![7, 25], vec![vec![13, 11]], "You win 37", "", ""),
        (shells, vec![7, 25], vec![vec![9, 34], vec![9, 32]], "Even", "", ""),
    ] {
        let mut s = IglooSave { shells: 100u32.into(), ..Default::default() };
        let hands: Vec<&[u8]> = hands.iter().map(Vec::as_slice).collect();
        rules::set_up(&mut s, stake, &dealer, &hands);
        hands.iter().for_each(|_| rules::stand(&mut s));
        let got = solo::words::head_of(&s.table, Money { unit: Shells::ZERO, play: false });
        assert_eq!((got.title.as_str(), got.amount.as_str(), got.under.as_str()), (title, amount, under), "{dealer:?}");
    }
}

#[test]
fn the_nearest_bet_stays_within_the_tables_and_the_purse() {
    // Never under the table's least, nor over what there is.
    assert_eq!(nearest_bet(100u32.into(), 1_000_000u32.into(), MAX_BET), MIN_BET);
    assert_eq!(nearest_bet(1_000_000u32.into(), 100u32.into(), 37), 35);
    assert_eq!(nearest_bet(1_000_000u32.into(), 100u32.into(), 3), 0);
    assert_eq!(nearest_bet(Shells::ZERO, 100u32.into(), MAX_BET), 0);
}

#[test]
fn a_reopened_page_is_empty_and_offers_the_last_bet_in_todays_chips() {
    for unit in [90_000u32, 130_000] {
        let ctx = egui::Context::default();
        kit::setup(&ctx);
        let mut igloo = Igloo::open(None, "x");
        igloo.update(|s| {
            s.shells = 100_000_000u32.into();
            rules::set_up(s, Stake::Shells(25), &[8, 25], &[&[9, 33]]);
            rules::stand(s);
            s.table_unit = unit.into();
        });
        let mut rig = Rig { ctx, cards: Cards::default(), igloo, settings: super::super::tests::settings(), notes: Notifications::default(), time: 5.0 };
        // Nothing is put down: the last bet is a press away, at today's chip.
        let words = rig.frames(1.0, true);
        assert!(words.contains("REPEAT\n") && !words.contains("YOU LOSE"), "a finished hand goes straight to betting: {words}");
        assert_eq!(rig.cards.solo.bets.total(), 0);
    }
}

#[test]
fn a_press_hurries_the_result_but_not_at_once() {
    let ctx = egui::Context::default();
    kit::setup(&ctx);
    let mut igloo = Igloo::open(None, "x");
    igloo.update(|s| {
        s.shells = 975u32.into();
        rules::set_up(s, Stake::Shells(25), &[8, 25], &[&[9, 33]]);
    });
    let mut rig = Rig { ctx, cards: Cards::default(), igloo, settings: super::super::tests::settings(), notes: Notifications::default(), time: 5.0 };
    rig.frames(0.2, false);
    rig.with(|cards, desk, _| cards.act(desk, rules::stand));
    let space = |rig: &mut Rig| {
        rig.time += 0.05;
        let input = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1500.0, 900.0))),
            time: Some(rig.time),
            events: vec![egui::Event::Key { key: egui::Key::Space, physical_key: None, pressed: true, repeat: false, modifiers: Default::default() }],
            ..Default::default()
        };
        let mut desk = Desk { igloo: &mut rig.igloo, settings: &mut rig.settings, notes: &mut rig.notes, moves: false, village: &mut Default::default() };
        let cards = &mut rig.cards;
        let mut out = rig.ctx.run_ui(input, |ui| drop(cards.show(ui, &mut desk, &[], false)));
        out.textures_delta.clear();
    };
    assert!(rig.frames(0.1, false).contains("YOU LOSE"));
    space(&mut rig);
    assert!(rig.frames(0.3, false).contains("YOU LOSE"), "too soon to skip");
    space(&mut rig);
    let words = rig.frames(0.1, false);
    assert!(!words.contains("YOU LOSE") && words.contains("PLACE YOUR BET"), "{words}");
}

#[test]
fn the_amounts_shown_are_the_rules_own() {
    let money = Money { unit: 12_000_000u32.into(), play: false };
    // An odd number of chips: the half is rounded as the rules round it.
    let mut s = IglooSave { shells: 1_000_000_000u32.into(), table_unit: money.unit, ..Default::default() };
    rules::set_up(&mut s, Stake::Shells(25), &[8, 25], &[&[9, 31]]);
    let before = s.shells;
    rules::surrender(&mut s);
    assert_eq!(s.shells, before + rules::in_shells(13, money.unit));
    let head = solo::words::head_of(&s.table, money);
    assert_eq!((head.title.as_str(), head.amount.as_str()), ("Surrendered", "144M"));
}

#[test]
fn nothing_hints_at_the_result_before_the_cards_lie_there() {
    // One hand the player wins and one the walrus does, by standing.
    for (won, plate) in [(true, "YOU WIN"), (false, "YOU LOSE")] {
        let seed = (1..)
            .find(|seed| {
                let mut s = IglooSave { shells: 1000u32.into(), ..Default::default() };
                rules::deal(&mut s, Stake::Shells(25), || *seed).unwrap();
                let open = s.table.playing() && !s.table.round.as_ref().unwrap().asks;
                rules::stand(&mut s);
                open && s.shells == if won { 1025u32 } else { 975 }
            })
            .unwrap();
        let ctx = egui::Context::default();
        kit::setup(&ctx);
        let mut igloo = Igloo::open(None, "x");
        igloo.update(|s| s.shells = 1000u32.into());
        let mut rig = Rig { ctx, cards: Cards::default(), igloo, settings: super::super::tests::settings(), notes: Notifications::default(), time: 5.0 };
        rig.frames(0.1, true);
        rig.deal(seed);
        let early = [plate, "WALRUS HAS\n", "beats your", "He went over", "DEAL ", "won\n", "lost\n", "1,025", "+25 shells", "-25 shells", "\n+25\n", "\n-25\n"];
        let check = |words: &str| {
            for no in early {
                assert!(!words.contains(no), "{no}: {words}");
            }
        };
        // The deal and the player's turn.
        for _ in 0..40 {
            check(&rig.frames(0.05, true));
        }
        rig.with(|cards, desk, _| cards.act(desk, rules::stand));
        // Until the walrus has drawn its last card.
        let mut frames = 0;
        loop {
            let words = rig.frames(0.05, true);
            let mut busy = true;
            rig.with(|cards, desk, _| busy = cards.solo.busy(&desk.igloo.get().table));
            if !busy {
                break;
            }
            // The frame that lays the last card may show it all.
            if !words.contains(plate) {
                for no in ["DEAL ", "1,025", "beats your"] {
                    assert!(!words.contains(no), "{no}: {words}");
                }
            } else {
                panic!("the result shows while the walrus plays: {words}");
            }
            frames += 1;
            assert!(frames < 200);
        }
        assert!(rig.frames(1.0, true).contains(plate));
    }
}

#[test]
fn solo_fits_every_window() {
    for (turn, state) in ["new", "hand", "lost", "blackjack", "four", "split", "insurance", "surrendered"].into_iter().enumerate() {
        let ctx = egui::Context::default();
        kit::setup(&ctx);
        let (mut cards, mut igloo) = (Cards::default(), Igloo::open(None, "x"));
        let (mut settings, mut friends, mut notes) = (super::super::tests::settings(), crate::services::friends::Friends::default(), Notifications::default());
        igloo.update(|s| {
            (s.shells, s.table_unit) = (banada_core::shells::Shells::pow10(10), 12_000_000u32.into());
        });
        cards.preview(&[state], &mut igloo, &mut settings, &mut friends);
        tabletop::sweep::sweep(&ctx, state, turn, false, |input| {
            let mut desk = Desk { igloo: &mut igloo, settings: &mut settings, notes: &mut notes, moves: false, village: &mut Default::default() };
            ctx.run_ui(input, |ui| {
                cards.show(ui, &mut desk, &[], false);
            })
        });
    }
}

/// The keys and the switch of the top row stand beside Mr. Walrus's doorway,
/// however long the purse is.
#[test]
fn no_key_lies_on_the_doorway() {
    use crate::shell::games::full_table::{ice, Places};
    let ctx = egui::Context::default();
    kit::setup(&ctx);
    ctx.enable_accesskit();
    let mut time = 0.0;
    for state in ["hand", "table-betting"] {
        for shells in [250_000u64.into(), 92_600_004u64.into(), 999_999_999_999u64.into(), banada_core::shells::Shells::pow10(40).times(888)] {
            let (mut settings, mut notes) = (super::super::tests::settings(), Notifications::default());
            let mut igloo = Igloo::open(None, "x");
            let mut cards = Cards::default();
            cards.preview(&[state], &mut igloo, &mut settings, &mut crate::services::friends::Friends::default());
            igloo.update(|s| s.shells = shells);
            for (w, h) in [(960.0, 660.0), (1280.0, 800.0), (1366.0, 768.0), (1720.0, 1300.0), (1920.0, 1080.0), (3440.0, 1440.0)] {
                let mut keys = Vec::new();
                let mut door = [0.0; 2];
                for _ in 0..3 {
                    time += 1.0;
                    let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(w, h - 36.0))), time: Some(time), focused: true, ..Default::default() };
                    let mut out = ctx.run_ui(input, |ui| {
                        let stage = tabletop::Stage::new(ui.ctx(), ui.max_rect());
                        let line = stage.raised(ui.max_rect().top()).at(0.0, stage.pick(44.0, 23.0)).y;
                        door = ice::door_sides(&Places::long(ui.max_rect()), line, tabletop::row_foot(&stage, ui.max_rect().top()));
                        let mut desk = Desk { igloo: &mut igloo, settings: &mut settings, notes: &mut notes, moves: false, village: &mut Default::default() };
                        cards.show(ui, &mut desk, &[], true);
                    });
                    out.textures_delta.clear();
                    let nodes = out.platform_output.accesskit_update.expect("it is on").nodes;
                    keys = nodes.into_iter().filter_map(|(_, n)| Some((n.label()?.to_owned(), n.bounds()?))).filter(|(l, _)| l.starts_with("Rare hands") || ["Sound", "Rules", "Hands of the day"].contains(&l.as_str())).collect();
                }
                assert!(keys.len() >= 3, "{state} {w}x{h}: {keys:?}");
                for (name, key) in keys {
                    let what = format!("{state} {w}x{h}, {} shells: {name} at {} to {}, the doorway {door:?}", shells.words(), key.x0, key.x1);
                    assert!(key.x1 as f32 <= door[0] + 6.0 || key.x0 as f32 >= door[1] - 1.0, "{what}");
                    assert!((key.x1 as f32) < w, "{what}");
                }
            }
        }
    }
}

/// R puts the last bet back, also when it is pressed while the last hand
/// still lies there.
#[test]
fn repeat_pressed_over_a_result_is_kept() {
    let ctx = egui::Context::default();
    kit::setup(&ctx);
    let folder = std::env::temp_dir().join(format!("banada-igloo21-repeat-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    let mut igloo = Igloo::open(Some(folder), "x");
    igloo.update(|save| save.shells = 1000u32.into());
    let mut rig = Rig { ctx, cards: Cards::default(), igloo, settings: super::super::tests::settings(), notes: Notifications::default(), time: 5.0 };
    rig.frames(1.0, false);
    rig.deal(2);
    rig.frames(0.2, false);
    rig.with(|cards, desk, _| cards.act(desk, rules::stand));
    // Till the result is up (saving takes its own time).
    for _ in 0..100 {
        if rig.frames(0.1, false).contains("YOU ") {
            break;
        }
    }
    rig.time += 0.05;
    let input = egui::RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1500.0, 900.0))),
        time: Some(rig.time),
        events: vec![egui::Event::Key { key: egui::Key::R, physical_key: None, pressed: true, repeat: false, modifiers: Default::default() }],
        ..Default::default()
    };
    let mut desk = Desk { igloo: &mut rig.igloo, settings: &mut rig.settings, notes: &mut rig.notes, moves: false, village: &mut Default::default() };
    let cards = &mut rig.cards;
    let mut out = rig.ctx.run_ui(input, |ui| drop(cards.show(ui, &mut desk, &[], false)));
    out.textures_delta.clear();
    // The result stands, the table clears, and only then the chips go down.
    for _ in 0..8 {
        rig.frames(0.5, false);
    }
    assert!(rig.cards.solo.bets.total() > 0, "the bet is back on the table");
}

/// The "last" line is what the purse really gained or lost, side bets and
/// insurance included, over many random rounds.
#[test]
fn last_is_the_purse_after_less_the_purse_before() {
    let ctx = egui::Context::default();
    kit::setup(&ctx);
    let folder = std::env::temp_dir().join(format!("banada-igloo21-last-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    let mut igloo = Igloo::open(Some(folder), "x");
    igloo.update(|save| save.shells = 1_000_000u32.into());
    let mut rig = Rig { ctx, cards: Cards::default(), igloo, settings: super::super::tests::settings(), notes: Notifications::default(), time: 5.0 };
    let mut insured = 0;
    for seed in 1..=300u64 {
        rig.cards = Cards::default();
        let before = rig.igloo.get().shells;
        rig.with(|cards, desk, _| {
            cards.solo.bets.on[1].main = 20;
            cards.solo.bets.on[1].sides = [10, 5, 5];
            if seed % 3 == 0 {
                cards.solo.bets.on[2].main = 15;
                cards.solo.bets.on[2].sides = [5, 0, 10];
            }
            cards.solo.bets.keep(economy::bet_unit(desk.igloo.get()));
            cards.deal_bets(desk, || seed);
        });
        for _ in 0..40 {
            if !rig.igloo.get().table.playing() {
                break;
            }
            insured += u32::from(seed % 2 == 0 && rules::can_insure(rig.igloo.get()));
            rig.with(|cards, desk, _| {
                cards.act(desk, |s| {
                    if s.table.current().is_some_and(|r| r.asks) {
                        if seed % 2 == 0 && rules::can_insure(s) { rules::insure(s) } else { rules::decline(s) }
                    } else if seed % 4 == 0 {
                        rules::hit(s)
                    } else {
                        rules::stand(s)
                    }
                })
            });
        }
        let save = rig.igloo.get();
        assert!(!save.table.playing(), "seed {seed}");
        let (up, moved) = save.table.gain().at(save.table_unit);
        let after = save.shells;
        if up {
            assert_eq!(after, before + moved, "seed {seed}");
        } else {
            assert_eq!(after + moved, before, "seed {seed}");
        }
    }
    assert!(insured > 0);
}

#[test]
fn a_rare_hand_goes_into_the_book_with_the_round_that_made_it() {
    let dir = std::env::temp_dir().join(format!("banada-rare-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let mut rig = Rig {
        ctx: egui::Context::default(),
        cards: Cards::default(),
        igloo: Igloo::open(Some(dir.clone()), "x"),
        settings: super::super::tests::settings(),
        notes: Notifications::default(),
        time: 1.0,
    };
    rig.with(|cards, desk, _| {
        desk.igloo.update(|s| {
            s.shells = 1000u32.into();
            // Three sevens against nineteen.
            rules::set_up(s, Stake::Shells(25), &[9, 8], &[&[6, 19, 45]]);
        });
        cards.act(desk, rules::stand);
        cards.act(desk, rules::stand);
    });
    drop(rig);
    let again = Igloo::open(Some(dir.clone()), "x");
    assert_eq!(again.get().found(banada_core::rare::Rare::GoodCatch), 1);
    let _ = std::fs::remove_dir_all(dir);
}

/// #65 (it came back once): at the insurance question Space says No thanks,
/// the key the approved drawing shows there.
#[test]
fn space_answers_no_thanks() {
    let ctx = egui::Context::default();
    kit::setup(&ctx);
    let mut igloo = Igloo::open(None, "x");
    igloo.update(|s| {
        s.shells = 975u32.into();
        rules::set_up(s, Stake::Shells(25), &[0, 8], &[&[9, 33]]);
        s.table.round.iter_mut().for_each(|r| r.asks = true);
    });
    assert!(igloo.get().table.asking());
    let mut rig = Rig { ctx, cards: Cards::default(), igloo, settings: super::super::tests::settings(), notes: Notifications::default(), time: 5.0 };
    let words = rig.frames(3.0, true);
    assert!(words.contains("NO THANKS"), "{words}");
    rig.time += 0.05;
    let input = egui::RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1500.0, 900.0))),
        time: Some(rig.time),
        events: vec![egui::Event::Key { key: egui::Key::Space, physical_key: None, pressed: true, repeat: false, modifiers: Default::default() }],
        ..Default::default()
    };
    let mut desk = Desk { igloo: &mut rig.igloo, settings: &mut rig.settings, notes: &mut rig.notes, moves: true, village: &mut Default::default() };
    let cards = &mut rig.cards;
    let mut out = rig.ctx.run_ui(input, |ui| drop(cards.show(ui, &mut desk, &[], false)));
    out.textures_delta.clear();
    rig.frames(0.5, true);
    assert!(!rig.igloo.get().table.asking(), "Space did not answer");
}

/// Thomas: the card breaks the total down. What it lists adds up to it.
#[test]
fn the_parts_of_a_round_add_up_to_its_total() {
    use banada_core::blackjack::{Hand, Side, SideKind};
    let money = Money { unit: Shells::ZERO, play: false };
    let hand = |outcome, doubled| Hand { cards: Vec::new(), doubled, done: true, outcome: Some(outcome) };
    let side = |kind, chips, pays| Side { kind, chips, pays };
    let round = |hands: Vec<Hand>, sides: Vec<Side>| Round { stake: Stake::Shells(50), dealer: Vec::new(), hands, asks: false, insured: 0, sides, half: false };
    let said = |rounds: &[Round]| super::parts_of(rounds, money).iter().map(|p| format!("{} {}", p.label, p.amount)).collect::<Vec<_>>().join(", ");
    let total = |rounds: &[Round]| rounds.iter().map(|r| r.gain().shells).sum::<i64>();
    let one = [round(vec![hand(Outcome::Win, false)], vec![side(SideKind::Pairs, 25, 8)])];
    assert_eq!((said(&one).as_str(), total(&one)), ("Main bet +50, Pairs +200", 250));
    let split = [round(vec![hand(Outcome::Lose, false), hand(Outcome::Win, true)], vec![side(SideKind::Pairs, 10, 3), side(SideKind::Bounty, 15, 0)])];
    assert_eq!((said(&split).as_str(), total(&split)), ("Hand 1 \u{2212}50, Hand 2 +100, Pairs +30, Side bets \u{2212}15", 65));
    // The main bet alone needs no second line; a blackjack is named.
    assert_eq!(said(&[round(vec![hand(Outcome::Win, false)], Vec::new())]), "");
    assert_eq!(said(&[round(vec![hand(Outcome::Blackjack, false)], Vec::new())]), "Blackjack +75");
}

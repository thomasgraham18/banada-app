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
            let mut desk = Desk {
                igloo: &mut self.igloo,
                settings: &mut self.settings,
                notes: &mut self.notes,
                moves,
                village: &mut Default::default(),
            };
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
        let mut desk = Desk {
            igloo: &mut self.igloo,
            settings: &mut self.settings,
            notes: &mut self.notes,
            moves: true,
            village: &mut Default::default(),
        };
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
    // A hand that the walrus wins if the player just stands.
    let lost = |seed: &u64| {
        let mut s = IglooSave {
            shells: 1000u32.into(),
            ..Default::default()
        };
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
        let mut rig = Rig {
            ctx,
            cards: Cards::default(),
            igloo,
            settings: super::super::tests::settings(),
            notes: Notifications::default(),
            time: 5.0,
        };
        // Nothing is put down yet.
        let words = rig.frames(0.1, moves);
        assert!(
            words.contains("DEAL\n") && words.contains("click a chip first"),
            "{words}"
        );
        rig.deal(seed);
        let words = rig.frames(3.0, moves);
        assert!(
            words.contains("STAND\n") && !words.contains("WALRUS WINS") && !words.contains("DEAL "),
            "{words}"
        );
        rig.with(|cards, desk, _| cards.act(desk, rules::stand));
        if moves {
            // Not a word before the walrus has turned its card over.
            assert!(!rig.frames(0.1, moves).contains("WALRUS WINS"));
        }
        // Long enough for the cards and the result, not for it to go.
        let words = rig.frames(if moves { 2.4 } else { 0.5 }, moves);
        for want in ["WALRUS WINS", "His ", "-25", "975"] {
            assert!(words.contains(want), "{want}: {words}");
        }
        assert!(
            !words.contains("STAND\n") && !words.contains("DEAL "),
            "nothing to press: {words}"
        );
        // It goes by itself, and the next bet can be put down.
        let words = rig.frames(3.0, moves);
        assert!(
            !words.contains("WALRUS WINS")
                && words.contains("DEAL ")
                && words.contains("same as last time · win +25"),
            "{words}"
        );
        rig.deal(1);
        assert_eq!(rig.cards.solo.problem, None);
        assert!(!rig.frames(0.1, true).contains("WALRUS WINS"));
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
    let mut rig = Rig {
        ctx,
        cards: Cards::default(),
        igloo,
        settings: super::super::tests::settings(),
        notes: Notifications::default(),
        time: 5.0,
    };
    rig.frames(0.1, true);
    rig.with(|cards, desk, _| {
        cards.act(desk, |s| rules::deal(s, Stake::Shells(25), || 1).unwrap())
    });
    rig.with(|cards, desk, _| cards.act(desk, rules::stand));
    let saved = |rig: &mut Rig| {
        while !rig.igloo.settled() {
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
    };
    saved(&mut rig);
    assert!(rig.frames(12.0, true).contains("DEAL "));
    let mut unsettled = 0;
    for _ in 0..200 {
        rig.igloo.update(|s| s.shells += Shells::from(1u32));
        unsettled += u32::from(!rig.igloo.settled());
        let words = rig.frames(0.05, true);
        assert!(
            words.contains("PLACE YOUR BET")
                && words.contains("DEAL ")
                && !words.contains("YOU HAVE"),
            "{words}"
        );
    }
    assert!(
        unsettled > 0,
        "no frame was drawn while a save was on its way"
    );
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
    let mut rig = Rig {
        ctx,
        cards: Cards::default(),
        igloo,
        settings: super::super::tests::settings(),
        notes: Notifications::default(),
        time: 5.0,
    };
    let words = rig.frames(1.0, true);
    assert!(
        words.contains("INSURANCE\n")
            && words.contains("costs 12 and pays 24 shells if he has blackjack")
            && words.contains("NO THANKS")
            && !words.contains("STAND\n"),
        "{words}"
    );
    assert!(
        !words.contains("HAS BLACKJACK") && !words.contains("an ace and a ten:"),
        "no hint of what is under the ace"
    );
    rig.with(|cards, desk, _| cards.act(desk, rules::insure));
    let words = rig.frames(2.4, true);
    for want in ["WALRUS WINS", "blackjack. Insurance paid 24 shells."] {
        assert!(words.contains(want), "{want}: {words}");
    }
    // The chips fly home and the purse counts up to what was saved.
    // (The digits' own roll is slow in frames made by hand, so the number the
    // purse is given is what is looked at.)
    let came = (0..60).any(|_| {
        rig.frames(0.1, true);
        rig.cards.solo.purse(rig.igloo.get()).shells == 999
    });
    assert!(came, "the winnings never came home");
}

#[test]
fn insurance_and_surrender_have_their_words() {
    let ending = |dealer: &[u8], insured: u32, bet: u32, end: fn(&mut IglooSave)| {
        let mut s = IglooSave {
            shells: 500u32.into(),
            ..Default::default()
        };
        rules::set_up(&mut s, Stake::Shells(bet), dealer, &[&[9, 32]]);
        s.table.round.as_mut().unwrap().insured = insured;
        end(&mut s);
        let round = s.table.round.as_ref().unwrap();
        let money = Money {
            unit: Shells::ZERO,
            play: false,
        };
        (
            headline_words(round, money),
            change(round.hand_gain(), Shells::ZERO),
        )
    };
    let said = ending(&[0, 25], 50, 100, rules::stand);
    assert_eq!((said.0 .0.as_str(), said.1.as_str()), ("Even", ""));
    assert_eq!(
        said.0 .1,
        "His ace and ten: blackjack. Insurance paid 100 shells."
    );
    let said = ending(&[0, 7], 12, 25, rules::stand);
    assert_eq!(
        (said.0 .0.as_str(), said.1.as_str()),
        ("Walrus wins", "-37 shells")
    );
    assert!(
        said.0 .1.ends_with("Insurance lost 12 shells."),
        "{}",
        said.0 .1
    );
    let said = ending(&[9, 25], 0, 25, rules::surrender);
    assert_eq!(
        (said.0, said.1.as_str()),
        (
            ("Surrendered".to_owned(), "You get 13 back.".to_owned()),
            "-12 shells"
        )
    );
}

#[test]
fn every_result_has_its_words() {
    let shells = Stake::Shells(25);
    for (stake, dealer, hands, title, sentence, paid) in [
        (
            shells,
            vec![8, 25],
            vec![vec![9, 33]],
            "Walrus wins",
            "His 19 beats your 18.",
            "-25 shells",
        ),
        (
            shells,
            vec![8, 24],
            vec![vec![9, 33, 50]],
            "Walrus wins",
            "Your 28 went over 21.",
            "-25 shells",
        ),
        (
            shells,
            vec![0, 25],
            vec![vec![9, 33]],
            "Walrus wins",
            "His ace and ten: blackjack.",
            "-25 shells",
        ),
        (
            shells,
            vec![8, 3, 25],
            vec![vec![9, 33]],
            "You win 25",
            "He went over with 23.",
            "+25 shells",
        ),
        (
            shells,
            vec![7, 25],
            vec![vec![9, 34]],
            "You win 25",
            "Your 19 beats his 18.",
            "+25 shells",
        ),
        (
            shells,
            vec![7, 25],
            vec![vec![9, 33]],
            "Push",
            "18 each. Your bet comes back.",
            "",
        ),
        (
            shells,
            vec![7, 25],
            vec![vec![13, 11]],
            "Blackjack! You win 37",
            "Your ace and ten beat his 18.",
            "+37 shells",
        ),
        (
            Stake::Sardine,
            vec![7, 25],
            vec![vec![13, 11]],
            "Blackjack!",
            "Your sardine becomes a salmon.",
            "-1 sardine, +1 salmon",
        ),
        (
            Stake::Salmon,
            vec![7, 25],
            vec![vec![9, 34], vec![9, 34]],
            "You win 2 salmon",
            "He has 18.",
            "+2 salmon",
        ),
        (
            shells,
            vec![7, 25],
            vec![vec![9, 34], vec![9, 32]],
            "Even",
            "He has 18.",
            "",
        ),
    ] {
        let mut s = IglooSave {
            shells: 100u32.into(),
            sardines: 5,
            salmon: 5,
            ..Default::default()
        };
        let hands: Vec<&[u8]> = hands.iter().map(Vec::as_slice).collect();
        rules::set_up(&mut s, stake, &dealer, &hands);
        hands.iter().for_each(|_| rules::stand(&mut s));
        let round = s.table.round.as_ref().unwrap();
        let money = Money {
            unit: Shells::ZERO,
            play: false,
        };
        let got = headline_words(round, money);
        assert_eq!(
            (
                got.0.as_str(),
                got.1.as_str(),
                change(round.hand_gain(), Shells::ZERO).as_str()
            ),
            (title, sentence, paid)
        );
    }
}

#[test]
fn the_nearest_bet_stays_within_the_tables_and_the_purse() {
    // Never under the table's least, nor over what there is.
    assert_eq!(
        nearest_bet(100u32.into(), 1_000_000u32.into(), MAX_BET),
        MIN_BET
    );
    assert_eq!(nearest_bet(1_000_000u32.into(), 100u32.into(), 37), 35);
    assert_eq!(nearest_bet(1_000_000u32.into(), 100u32.into(), 3), 0);
    assert_eq!(nearest_bet(Shells::ZERO, 100u32.into(), MAX_BET), 0);
}

#[test]
fn a_reopened_page_says_same_only_for_the_same_shells() {
    for (unit, same) in [(90_000u32, true), (130_000, false)] {
        let ctx = egui::Context::default();
        kit::setup(&ctx);
        let mut igloo = Igloo::open(None, "x");
        igloo.update(|s| {
            s.shells = 100_000_000u32.into();
            rules::set_up(s, Stake::Shells(25), &[8, 25], &[&[9, 33]]);
            rules::stand(s);
            s.table_unit = unit.into();
        });
        let mut rig = Rig {
            ctx,
            cards: Cards::default(),
            igloo,
            settings: super::super::tests::settings(),
            notes: Notifications::default(),
            time: 5.0,
        };
        // This village makes a chip worth less than either.
        let words = rig.frames(1.0, true);
        assert!(
            words.contains("DEAL ") && !words.contains("WALRUS WINS"),
            "a finished hand goes straight to betting: {words}"
        );
        let now = economy::bet_unit(rig.igloo.get());
        let chips = nearest_bet(
            rules::in_shells(25, unit.into()),
            now,
            MAX_BET.min(rules::chips_in(rig.igloo.get().shells, now)),
        );
        assert_eq!(rig.cards.solo.bets.on[1].main, chips);
        let really = rules::in_shells(chips.into(), now) == rules::in_shells(25, unit.into());
        assert_eq!(
            words.contains("same as last time"),
            really,
            "{unit} {same}: {words}"
        );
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
    let mut rig = Rig {
        ctx,
        cards: Cards::default(),
        igloo,
        settings: super::super::tests::settings(),
        notes: Notifications::default(),
        time: 5.0,
    };
    rig.frames(0.2, false);
    rig.with(|cards, desk, _| cards.act(desk, rules::stand));
    let space = |rig: &mut Rig| {
        rig.time += 0.05;
        let input = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1500.0, 900.0))),
            time: Some(rig.time),
            events: vec![egui::Event::Key {
                key: egui::Key::Space,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: Default::default(),
            }],
            ..Default::default()
        };
        let mut desk = Desk {
            igloo: &mut rig.igloo,
            settings: &mut rig.settings,
            notes: &mut rig.notes,
            moves: false,
            village: &mut Default::default(),
        };
        let cards = &mut rig.cards;
        let mut out = rig
            .ctx
            .run_ui(input, |ui| drop(cards.show(ui, &mut desk, &[], false)));
        out.textures_delta.clear();
    };
    assert!(rig.frames(0.1, false).contains("WALRUS WINS"));
    space(&mut rig);
    assert!(
        rig.frames(0.3, false).contains("WALRUS WINS"),
        "too soon to skip"
    );
    space(&mut rig);
    let words = rig.frames(0.1, false);
    assert!(
        !words.contains("WALRUS WINS") && words.contains("PLACE YOUR BET"),
        "{words}"
    );
}

#[test]
fn the_amounts_shown_are_the_rules_own() {
    let money = Money {
        unit: 12_000_000u32.into(),
        play: false,
    };
    // An odd number of chips: the half is rounded as the rules round it.
    let stake = Stake::Shells(25);
    assert_eq!(signed(if_it_ends(stake, Outcome::Win), money), "+300M");
    assert_eq!(
        signed(if_it_ends(stake, Outcome::Blackjack), money),
        "+444M"
    );
    assert_eq!(signed(if_it_ends(stake, Outcome::Lose), money), "-300M");
    assert_eq!(insurance_pays(stake, 12), 24);
    let mut s = IglooSave {
        shells: 1_000_000_000u32.into(),
        table_unit: 12_000_000u32.into(),
        ..Default::default()
    };
    rules::set_up(&mut s, stake, &[8, 25], &[&[9, 31]]);
    let [double, _, back] = solo::words::move_words(stake, money);
    assert_eq!(
        (double.as_str(), back.as_str()),
        ("bet 300M more, one card", "get 156M back")
    );
    // What the button says is what comes back.
    let before = s.shells;
    rules::surrender(&mut s);
    assert_eq!(s.shells, before + rules::in_shells(13, money.unit));
    let round = s.table.round.as_ref().unwrap();
    assert_eq!(headline_words(round, money).1, "You get 156M back.");
    let treat = if_it_ends(Stake::Sardine, Outcome::Blackjack);
    assert_eq!(signed(treat, money), "-1 sardine, +1 salmon");
    assert_eq!(
        signed(if_it_ends(stake, Outcome::Blackjack), Money::PLAY),
        "+37"
    );
}

#[test]
fn nothing_hints_at_the_result_before_the_cards_lie_there() {
    // One hand the player wins and one the walrus does, by standing.
    for (won, plate) in [(true, "YOU WIN"), (false, "WALRUS WINS")] {
        let seed = (1..)
            .find(|seed| {
                let mut s = IglooSave {
                    shells: 1000u32.into(),
                    ..Default::default()
                };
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
        let mut rig = Rig {
            ctx,
            cards: Cards::default(),
            igloo,
            settings: super::super::tests::settings(),
            notes: Notifications::default(),
            time: 5.0,
        };
        rig.frames(0.1, true);
        rig.deal(seed);
        let early = [
            plate,
            "WALRUS HAS\n",
            "beats your",
            "He went over",
            "DEAL ",
            "won\n",
            "lost\n",
            "1,025",
            "+25 shells",
            "-25 shells",
            "\n+25\n",
            "\n-25\n",
        ];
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
    for (turn, state) in [
        "new",
        "hand",
        "lost",
        "blackjack",
        "four",
        "split",
        "insurance",
        "surrendered",
    ]
    .into_iter()
    .enumerate()
    {
        let ctx = egui::Context::default();
        kit::setup(&ctx);
        let (mut cards, mut igloo) = (Cards::default(), Igloo::open(None, "x"));
        let (mut settings, mut friends, mut notes) = (
            super::super::tests::settings(),
            crate::services::friends::Friends::default(),
            Notifications::default(),
        );
        igloo.update(|s| {
            (s.shells, s.table_unit) =
                (banada_core::shells::Shells::pow10(10), 12_000_000u32.into());
        });
        cards.preview(&[state], &mut igloo, &mut settings, &mut friends);
        tabletop::sweep::sweep(&ctx, state, turn, false, |input| {
            let mut desk = Desk {
                igloo: &mut igloo,
                settings: &mut settings,
                notes: &mut notes,
                moves: false,
                village: &mut Default::default(),
            };
            ctx.run_ui(input, |ui| {
                cards.show(ui, &mut desk, &[], false);
            })
        });
    }
}

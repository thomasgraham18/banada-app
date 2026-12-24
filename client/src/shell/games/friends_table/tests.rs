//! The friends' page against the fake site, frame by frame, without a window.

use super::*;
use crate::services::friends::Friends;
use eframe::egui;

/// The page against the fake site, frame by frame, without a window.
struct Rig {
    ctx: egui::Context,
    table: FriendsTable,
    igloo: Igloo,
    settings: SettingsStore,
    notes: Notifications,
    friends: Friends,
    time: f64,
}

impl Rig {
    fn new(state: &str) -> Rig {
        let ctx = egui::Context::default();
        kit::setup(&ctx);
        let (mut settings, mut friends, mut table) = (
            crate::shell::games::tests::settings(),
            Friends::default(),
            FriendsTable::default(),
        );
        let mut igloo = Igloo::open(None, "x");
        table.preview(state, &mut igloo, &mut settings, &mut friends);
        igloo.update(|s| s.shells = 100u32.into());
        Rig {
            ctx,
            table,
            igloo,
            settings,
            notes: Notifications::default(),
            friends,
            time: 5.0,
        }
    }

    /// Frames until the site has answered and the cards lie there; what
    /// the last one says.
    fn settle(&mut self) -> String {
        self.frames(200)
    }

    fn frames(&mut self, n: usize) -> String {
        let mut said = String::new();
        for _ in 0..n {
            self.time += 0.1;
            let input = egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1000.0, 900.0))),
                time: Some(self.time),
                ..Default::default()
            };
            let mut desk = Desk {
                igloo: &mut self.igloo,
                settings: &mut self.settings,
                notes: &mut self.notes,
                moves: true,
                village: &mut Default::default(),
            };
            let (table, friends, time) = (&mut self.table, self.friends.others(), self.time);
            let mut out = self.ctx.run_ui(input, |ui| {
                table.poll(ui.ctx(), desk.igloo, desk.notes);
                table.lay(ui, &desk, time);
                table.show(ui, &mut desk, friends, false, time);
            });
            out.textures_delta.clear();
            said.clear();
            out.shapes.iter().for_each(|s| read(&s.shape, &mut said));
            std::thread::sleep(Duration::from_millis(3));
        }
        said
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
fn someone_new_at_the_table_is_asked_about_once() {
    let mut rig = Rig::new("picking");
    rig.settle();
    assert!(!rig.table.stranger(rig.friends.others()));
    assert!(rig.table.stranger(&[]));
    assert!(!rig.table.stranger(&[]));
}

#[test]
fn every_state_says_what_it_should() {
    for (state, want) in [
        ("empty", "TAKE A SEAT"),
        ("empty", "PLAY FOR THE POT"),
        ("seated", "PLAY FOR FUN"),
        ("betting", "PLACE YOUR BET"),
        ("betting", " s\n"),
        ("asking", "NO THANKS"),
        ("picking", "STAND\n"),
        ("ready", "Ready. Waiting for Sam."),
        ("split", "STAND\n"),
        ("over", "YOU WIN 50"),
        ("rich", "1.8B"),
        ("rich-betting", "PLAY FOR FUN"),
        ("bonus", "The whole table beat the Walrus: +5 for you."),
        ("full", "All five seats are taken. You can watch."),
        ("off", "The server is off right now."),
    ] {
        // A finished round is read before it has had its moment.
        let said = Rig::new(state).frames(if matches!(state, "over" | "bonus") {
            70
        } else {
            200
        });
        assert!(said.contains(want), "{state}: {want}: {said}");
    }
}

#[test]
fn a_result_stands_for_its_moment_and_then_the_bets_show() {
    let mut rig = Rig::new("over");
    let said = rig.frames(70);
    assert!(
        said.contains("YOU WIN 50") && !said.contains("PLACE YOUR BET"),
        "{said}"
    );
    let said = rig.frames(40);
    assert!(
        !said.contains("YOU WIN 50")
            && said.contains("PLACE YOUR BET")
            && said.contains("PLAY FOR FUN"),
        "{said}"
    );
    // And they stay, whatever else is saved meanwhile.
    for _ in 0..60 {
        rig.igloo.update(|s| s.shells += Shells::from(1u32));
        let said = rig.frames(1);
        assert!(
            !said.contains("YOU WIN 50") && said.contains("PLACE YOUR BET"),
            "{said}"
        );
    }
}

#[test]
fn the_others_sit_in_seat_order_around_you() {
    assert_eq!(felt::sides(Some(2), SEATS), (vec![0, 1], vec![3, 4]));
    // Round the table from you: two before you at the left, two after.
    assert_eq!(felt::sides(Some(0), SEATS), (vec![3, 4], vec![1, 2]));
    assert_eq!(felt::sides(Some(4), SEATS), (vec![2, 3], vec![0, 1]));
    // Looking on: all five, three and two.
    assert_eq!(felt::sides(None, SEATS), (vec![0, 1, 2], vec![3, 4]));
    // A small game at the pot's table: one other, three others.
    assert_eq!(felt::sides(Some(1), 2), (vec![], vec![0]));
    assert_eq!(felt::sides(Some(0), 4), (vec![3], vec![1, 2]));
}

#[test]
fn friends_stand_round_the_table_in_seat_order() {
    // You in the middle: two before you at the left, two after at the right.
    assert_eq!(
        felt::slots(Some(2), SEATS),
        [Some(1), Some(0), None, Some(3), Some(2)]
    );
    assert_eq!(
        felt::slots(Some(0), SEATS),
        [None, Some(3), Some(2), Some(1), Some(0)]
    );
    // Looking on: the fifth takes your place.
    assert_eq!(felt::slots(None, SEATS), felt::slots(Some(2), SEATS));
    // Every pot table, from every seat: no two in one place.
    for n in 2..=SEATS {
        for me in 0..n {
            let slots = felt::slots(Some(me), n);
            assert_eq!(slots[me], None, "{n} {me}");
            for (i, slot) in slots.iter().enumerate() {
                assert!(
                    i == me || slot.is_some() && !slots[i + 1..].contains(slot),
                    "{n} {me}: {slots:?}"
                );
            }
        }
    }
}

/// The smallest window leaves the table 700 wide, under the top row.
fn smallest() -> Places {
    Places::new(Rect::from_min_size(Pos2::ZERO, vec2(700.0, 576.0)))
}

#[test]
fn split_seats_fit_at_the_smallest_window() {
    for size in [vec2(700.0, 576.0), vec2(960.0, 560.0), vec2(1660.0, 975.0)] {
        let p = Places::new(Rect::from_min_size(Pos2::ZERO, size));
        for counts in [
            vec![7],
            vec![3, 2],
            vec![5, 4, 3],
            vec![5, 4, 3, 6],
            vec![2, 2, 2, 2],
        ] {
            let mut seats: Vec<Vec<Rect>> = Vec::new();
            for slot in [Some(0), Some(1), Some(2), Some(3), None] {
                let hands = felt::friend_cards(&p, slot, &counts);
                assert_eq!(hands.iter().map(Vec::len).collect::<Vec<_>>(), counts);
                // One hand never lies over another.
                for (n, cards) in hands.iter().enumerate() {
                    for other in &hands[n + 1..] {
                        assert!(
                            cards
                                .iter()
                                .all(|a| other.iter().all(|b| !a.shrink(0.5).intersects(*b))),
                            "{counts:?} {slot:?}"
                        );
                    }
                }
                let all: Vec<Rect> = hands.into_iter().flatten().collect();
                for card in &all {
                    assert!(
                        card.left() >= 0.0 && card.right() <= p.vw && card.top() >= 0.0,
                        "{counts:?} {slot:?} {card:?}"
                    );
                    // Over the moves and their clock.
                    assert!(
                        card.bottom() < p.move_clock().top(),
                        "{counts:?} {slot:?} {card:?}"
                    );
                    // Clear of the Walrus's cards, and at the sides of yours.
                    assert!(
                        (0..7).all(|i| !card.intersects(p.dealer_card(7, i))),
                        "{counts:?} {slot:?} {card:?}"
                    );
                    assert!(
                        slot.is_none() || (0..2).all(|i| !card.intersects(p.card(0, 1, 2, i))),
                        "{counts:?} {slot:?} {card:?}"
                    );
                }
                assert!(
                    seats
                        .iter()
                        .all(|other| other.iter().all(|a| all.iter().all(|b| !a.intersects(*b)))),
                    "{counts:?} {slot:?}"
                );
                if slot.is_some() {
                    seats.push(all);
                }
            }
        }
    }
}

#[test]
fn friends_cards_keep_clear_of_your_split_hands() {
    for size in [vec2(700.0, 576.0), vec2(1000.0, 700.0), vec2(1660.0, 975.0)] {
        for mine in [vec![3, 2], vec![2, 2, 2], vec![4, 2, 3, 2]] {
            let mut p = Places::new(Rect::from_min_size(Pos2::ZERO, size));
            p.clear_of(&mine);
            let of = mine.len();
            for slot in (0..4).map(Some) {
                for card in felt::friend_cards(&p, slot, &[3]).into_iter().flatten() {
                    assert!(
                        card.left() >= 0.0 && card.right() <= p.vw,
                        "{size:?} {mine:?} {slot:?} {card:?}"
                    );
                    for (h, &n) in mine.iter().enumerate() {
                        assert!(
                            (0..n).all(|i| !card.intersects(p.card(h, of, n, i))),
                            "{size:?} {mine:?} {slot:?} {card:?}"
                        );
                    }
                }
            }
        }
    }
}

#[test]
fn long_names_are_cut_short_inside_their_seat() {
    let long = "Bartholomew Snowdrift the Very Long";
    for state in ["picking", "split", "full", "empty"] {
        let mut rig = Rig::new(state);
        rig.settle();
        let mut friends = rig.friends.others().to_vec();
        friends
            .iter_mut()
            .for_each(|f| f.card.name = long.to_owned());
        let size = vec2(700.0, 576.0);
        let mut shapes = Vec::new();
        for _ in 0..3 {
            rig.time += 0.1;
            let input = egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)),
                time: Some(rig.time),
                ..Default::default()
            };
            let mut desk = Desk {
                igloo: &mut rig.igloo,
                settings: &mut rig.settings,
                notes: &mut rig.notes,
                moves: false,
                village: &mut Default::default(),
            };
            let (table, friends, time) = (&mut rig.table, &friends, rig.time);
            let mut out = rig.ctx.run_ui(input, |ui| {
                egui::CentralPanel::default()
                    .frame(egui::Frame::new())
                    .show(ui, |ui| {
                        drop(table.show(ui, &mut desk, friends, false, time))
                    });
            });
            out.textures_delta.clear();
            shapes = out.shapes;
        }
        let p = smallest();
        let mut texts = Vec::new();
        shapes.iter().for_each(|s| laid(&s.shape, &mut texts));
        let mut names = 0;
        for (words, rect) in texts {
            assert!(
                rect.left() >= -1.0 && rect.right() <= size.x + 1.0,
                "{state}: {words}: {rect:?}"
            );
            if words.starts_with("Bartholomew") && !words.contains(" at the table") {
                names += 1;
                // No wider than the room under a seat.
                assert!(rect.width() <= p.len(161.0), "{state}: {rect:?}");
            }
        }
        assert!(names > 0, "{state}");
    }
}

/// Each text drawn, with where it lies.
fn laid(shape: &egui::Shape, texts: &mut Vec<(String, Rect)>) {
    match shape {
        egui::Shape::Text(t) => texts.push((
            t.galley.text().to_owned(),
            t.galley.rect.translate(t.pos.to_vec2()),
        )),
        egui::Shape::Vec(all) => all.iter().for_each(|s| laid(s, texts)),
        _ => {}
    }
}

#[test]
fn a_bet_is_held_before_it_goes_and_comes_back_paid() {
    let mut rig = Rig::new("seated");
    rig.settle();
    let desk_round = rig.table.service.answer().map(|a| a.round).unwrap_or(0);
    assert!(rig
        .igloo
        .update(|i| economy::table_bet(i, desk_round, 30, false)));
    rig.table.pending = Some(Pending {
        ask: Ask::Bet {
            round: desk_round,
            amount: 30,
            fun: false,
            salt: 0,
            unit: Default::default(),
            sides: [0; 3],
        },
        more: 30,
    });
    let said = rig.settle();
    assert!(
        said.contains("BET 30\n")
            && said.contains("you're in")
            && said.contains("WAITING FOR THE OTHERS"),
        "{said}"
    );
    // The bet stays lying in your ring.
    assert!(said.lines().any(|line| line == "30"), "{said}");
    assert_eq!(
        (
            rig.igloo.get().shells,
            rig.igloo.get().held.map(|h| h.shells)
        ),
        (70u32.into(), Some(30))
    );
}

/// A site that deals the player in alone the moment they bet, plays the
/// round out and opens it. `rigged`: one of their cards is not the shoe's.
fn honest_site(rigged: bool) -> crate::services::table::fake::Site {
    use banada_core::fair::{Played, Proof, Seated, Secret, Spot};
    use banada_core::{blackjack::Table, table::Settled};
    let secret = |round: u64| Secret::new([round as u8; 32]);
    let mut seats = vec![Chair::default(); SEATS];
    seats[2] = Chair {
        key: "me".into(),
        you: true,
        ..Chair::default()
    };
    let now = Answer {
        word: banada_core::hands::Word::Ok,
        rev: 1,
        round: 7,
        me: Some(2),
        seats,
        seal: Some(secret(7).seal(7)),
        ..Answer::default()
    };
    let now = std::sync::Mutex::new(now);
    std::sync::Arc::new(move |question| {
        let mut now = now.lock().unwrap_or_else(|e| e.into_inner());
        if let Err(Ask::Bet {
            round,
            amount,
            salt,
            ..
        }) = question
        {
            let seated = vec![Seated {
                seat: 2,
                bet: amount,
                salt: Some(salt),
            }];
            let (a, b) = secret(round).seeds(round, &seated);
            let (mut shoe, walrus) = (Table::shuffled(a), Table::shuffled(b));
            let mut spot = Spot::deal(amount, &mut shoe, &walrus).expect("a bet within the limits");
            let mut plays = Vec::new();
            for beat in 0..3 {
                if spot.playing() && spot.asks() == (beat == 0) {
                    let play = if beat == 0 {
                        Play::Decline
                    } else {
                        Play::Stand
                    };
                    plays.push(Played {
                        beat,
                        seat: 2,
                        play,
                    });
                    spot.play(&mut shoe, play);
                }
            }
            let dealt = spot.table.round.clone().expect("dealt");
            let chair = &mut now.seats[2];
            (chair.past_bet, chair.hands, chair.gain) =
                (amount, dealt.hands.clone(), Some(dealt.gain().shells));
            if rigged {
                chair.hands[0].cards[0].0 = (chair.hands[0].cards[0].0 + 1) % 52;
            }
            now.walrus = dealt.dealer;
            now.owed = vec![Settled {
                round,
                staked: spot.staked,
                back: spot.back,
                bonus: false,
                at: 0,
            }];
            now.proof = Some(Proof {
                round,
                seal: secret(round).seal(round),
                secret: banada_core::update::to_hex(&secret(round).open()),
                seats: seated,
                plays,
            });
            (now.over, now.round, now.seal) =
                (true, round + 1, Some(secret(round + 1).seal(round + 1)));
            now.rev += 1;
        }
        if let Err(Ask::Got { round }) = question {
            now.owed.retain(|s| s.round != round);
            now.rev += 1;
        }
        if question == Ok(Some(now.rev)) {
            drop(now);
            std::thread::sleep(Duration::from_millis(5));
            return Err(Problem::SiteOff);
        }
        Ok(now.clone())
    })
}

/// The Rules panel has the seal of the coming round.
fn sealed(rig: &Rig) -> bool {
    rig.table
        .rules_words()
        .iter()
        .any(|w| w.starts_with("Cards sealed "))
}

/// Press "Bet" for the answer on screen.
fn press(rig: &mut Rig, amount: u32) {
    let answer = rig.table.service.answer().cloned().expect("a table");
    let mut desk = Desk {
        igloo: &mut rig.igloo,
        settings: &mut rig.settings,
        notes: &mut rig.notes,
        moves: true,
        village: &mut Default::default(),
    };
    let table = &mut rig.table;
    let mut out = rig.ctx.run_ui(Default::default(), |ui| {
        table.place(ui, &mut desk, &answer, amount, [0; 3], false)
    });
    out.textures_delta.clear();
}

#[test]
fn a_round_bet_on_is_checked_against_the_seal_once() {
    for rigged in [false, true] {
        let mut rig = Rig::new("seated");
        rig.table.service = Service::fake(honest_site(rigged));
        let said = rig.settle();
        assert!(sealed(&rig) && !said.contains("Checked:"), "{said}");
        press(&mut rig, 30);
        let promise = rig.table.promise.expect("kept");
        assert_eq!((promise.round, promise.seat, promise.bet), (7, 2, 30));
        let said = rig.settle();
        let (yes, no) = (
            "Checked: these cards match the seal",
            "This round's cards don't match the seal",
        );
        assert_eq!(
            (said.contains(yes), said.contains(no)),
            (!rigged, rigged),
            "{said}"
        );
        assert!(sealed(&rig), "the next round's: {said}");
        rig.settle();
        let save = rig.igloo.get();
        assert_eq!(
            (
                save.stats.proven.rounds,
                save.stats.proven.broken,
                save.proofs.len()
            ),
            (1, u32::from(rigged), 1),
            "once"
        );
        assert_eq!(
            (save.proofs[0].promise, save.proofs[0].broken.is_some()),
            (promise, rigged)
        );
        assert!(rig.table.promise.is_none() && save.held.is_none());
    }
}

#[test]
fn without_a_promise_nothing_is_claimed() {
    // As after a restart in the middle of a round: the bet is held, and
    // what was promised about it is gone.
    let mut rig = Rig::new("seated");
    rig.table.service = Service::fake(honest_site(false));
    rig.settle();
    press(&mut rig, 30);
    rig.table.promise = None;
    let said = rig.settle();
    assert!(
        !said.contains("Checked:") && !said.contains("match the seal"),
        "{said}"
    );
    let save = rig.igloo.get();
    assert_eq!(
        (save.stats.proven.rounds, save.proofs.len(), save.held),
        (0, 0, None)
    );
}

#[test]
fn a_round_that_is_never_opened_couldnt_be_checked() {
    let mut rig = Rig::new("kept-back");
    let site = honest_site(false);
    rig.table.service = Service::fake(std::sync::Arc::new(move |question| {
        site(question).map(|a| Answer { proof: None, ..a })
    }));
    rig.settle();
    press(&mut rig, 30);
    let said = rig.settle();
    assert!(said.contains("This round couldn't be checked"), "{said}");
    let save = rig.igloo.get();
    assert_eq!(
        (
            save.stats.proven.rounds,
            save.stats.proven.broken,
            save.stats.proven.unchecked,
            save.proofs.len()
        ),
        (0, 0, 1, 0)
    );
}

#[test]
fn another_pc_that_bet_first_accuses_nobody() {
    let mut rig = Rig::new("two-pcs");
    let site = honest_site(false);
    // The site took the other PC's bet: another salt, the same shells.
    rig.table.service = Service::fake(std::sync::Arc::new(move |question| {
        site(match question {
            Err(Ask::Bet {
                round,
                amount,
                fun,
                salt,
                unit,
                sides,
            }) => Err(Ask::Bet {
                round,
                amount,
                fun,
                salt: salt ^ 1,
                unit,
                sides,
            }),
            other => other,
        })
    }));
    rig.settle();
    press(&mut rig, 30);
    let said = rig.settle();
    assert!(
        said.contains("couldn't be checked") && !said.contains("don't match"),
        "{said}"
    );
    assert_eq!(
        (
            rig.igloo.get().stats.proven.broken,
            rig.igloo.get().stats.proven.unchecked
        ),
        (0, 1)
    );
}

#[test]
fn a_finished_round_is_paid_once_and_told() {
    let mut rig = Rig::new("bonus");
    rig.settle();
    // 100, plus 100 back and the bonus; 50 were already held.
    assert_eq!(
        (
            rig.igloo.get().shells,
            rig.igloo.get().held,
            rig.igloo.get().last_paid
        ),
        (205u32.into(), None, 99)
    );
    assert!(
        rig.table
            .service
            .answer()
            .is_some_and(|a| a.owed.is_empty()),
        "the site was told"
    );
    let t = &rig.igloo.get().stats.twentyone.friends;
    assert_eq!(
        (t.rounds, t.put.up_to_u32(), t.back.up_to_u32()),
        (1, 50, 100),
        "once, by the site's sums"
    );
}

#[test]
fn ten_minutes_without_the_site_gives_the_bet_back() {
    let mut rig = Rig::new("off");
    rig.igloo.update(|s| {
        s.held = Some(crate::games::save::Held {
            round: 7,
            shells: 40,
            unit: Default::default(),
        })
    });
    rig.table.heard = Instant::now()
        .checked_sub(GIVE_UP)
        .expect("a PC that has been on a while");
    // A PC just woken tries a few times before it gives up.
    rig.settle();
    assert_eq!(rig.igloo.get().shells, 100);
    for _ in 0..TRIES {
        rig.table.service.retry();
        rig.settle();
    }
    assert_eq!(
        (
            rig.igloo.get().shells,
            rig.igloo.get().held,
            rig.igloo.get().last_paid
        ),
        (140u32.into(), None, 7)
    );
}

#[test]
fn leaving_in_a_round_says_so_once() {
    let mut rig = Rig::new("picking");
    rig.settle();
    rig.table.left();
    rig.table
        .poll(&rig.ctx.clone(), &mut rig.igloo, &mut rig.notes);
    assert_eq!(rig.notes.newest_first().count(), 1);
    // Back again: the seat is taken back.
    let said = rig.settle();
    assert!(
        rig.table
            .service
            .answer()
            .and_then(Answer::mine)
            .is_some_and(|c| !c.away),
        "{said}"
    );
    rig.table.left();
    rig.table
        .poll(&rig.ctx.clone(), &mut rig.igloo, &mut rig.notes);
    assert_eq!(rig.notes.newest_first().count(), 1);
}

#[test]
fn cards_come_out_right_to_left_and_the_walrus_last() {
    let hand = |cards: &[u8]| Hand {
        cards: cards.iter().copied().map(Card).collect(),
        doubled: false,
        done: false,
        outcome: None,
    };
    let chair = |cards: &[u8]| Chair {
        hands: if cards.is_empty() {
            vec![]
        } else {
            vec![hand(cards)]
        },
        ..Chair::default()
    };
    let mut answer = Answer {
        phase: Phase::Picking,
        round: 1,
        seats: vec![
            chair(&[1, 2]),
            chair(&[]),
            chair(&[7, 20]),
            chair(&[]),
            chair(&[3, 4]),
        ],
        walrus: vec![Card(9)],
        ..Answer::default()
    };
    let mut cloth = Cloth::default();
    let order = |cloth: &mut Cloth, answer: &Answer| {
        cloth.reconcile(answer);
        std::iter::from_fn(|| {
            let next = cloth.next(answer)?;
            cloth.put(answer, next);
            Some(next.map(|(whose, i)| (whose.map(|w| w.0), i)))
        })
        .collect::<Vec<_>>()
    };
    let c = |seat, i| Some((Some(seat), i));
    let w = |i| Some((None, i));
    assert_eq!(
        order(&mut cloth, &answer),
        [
            c(4, 0),
            c(2, 0),
            c(0, 0),
            w(0),
            c(4, 1),
            c(2, 1),
            c(0, 1),
            w(1)
        ]
    );
    // A split moves one card over; then a card each, right to left.
    answer.seats[2].hands = vec![hand(&[7, 30]), hand(&[20, 31])];
    answer.seats[0].hands = vec![hand(&[1, 2, 5])];
    assert_eq!(order(&mut cloth, &answer), [c(2, 1), c(2, 1), c(0, 2)]);
    // The end: the hidden card turns over, then it draws.
    (answer.phase, answer.over, answer.round) = (Phase::Betting, true, 2);
    answer.walrus = vec![Card(9), Card(1), Card(2)];
    assert_eq!(order(&mut cloth, &answer), [None, w(2)]);
    // The next deal starts on an empty table.
    (answer.phase, answer.over) = (Phase::Picking, false);
    answer.walrus.truncate(1);
    assert_eq!(order(&mut cloth, &answer).len(), 3 + 4 + 2 + 2);
}

#[test]
fn the_friends_table_fits_every_window() {
    for (turn, state) in [
        "empty", "betting", "picking", "split", "over", "full", "off",
    ]
    .into_iter()
    .enumerate()
    {
        let mut rig = Rig::new(state);
        rig.igloo
            .update(|s| s.shells = banada_core::shells::Shells::pow10(10));
        rig.frames(40);
        let Rig {
            ctx,
            table,
            igloo,
            settings,
            notes,
            friends,
            ..
        } = &mut rig;
        top::sweep::sweep(ctx, state, turn, state == "off", |input| {
            let time = input.time.unwrap_or_default();
            let mut desk = Desk {
                igloo,
                settings,
                notes,
                moves: false,
                village: &mut Default::default(),
            };
            ctx.run_ui(input, |ui| {
                table.lay(ui, &desk, time);
                // As under the page's top row.
                let page = ui.max_rect();
                let stage = top::Stage::new(ui.ctx(), page);
                let under = cards::under_row(page, &stage);
                let mut child =
                    ui.new_child(egui::UiBuilder::new().id_salt("friends").max_rect(under));
                table.show(&mut child, &mut desk, friends.others(), false, time);
            })
        });
    }
}

#[test]
fn the_book_line_is_at_the_friends_table_until_switched_off() {
    for (state, move_name) in [
        ("picking", None),
        ("split", None),
        ("asking", Some("No thanks")),
    ] {
        let said = Rig::new(state).settle();
        assert!(said.contains("By the book:\n"), "{state}: {said}");
        if let Some(name) = move_name {
            assert!(
                said.contains(&format!("By the book:\n{name}\n")),
                "{state}: {said}"
            );
        }
        let mut rig = Rig::new(state);
        rig.settings.update(|s| s.skip_book = true);
        let said = rig.settle();
        assert!(
            !said.contains("By the book"),
            "{state}, switched off: {said}"
        );
    }
    // No move to press, no line.
    for state in ["ready", "betting", "seated"] {
        let said = Rig::new(state).settle();
        assert!(!said.contains("By the book"), "{state}: {said}");
    }
}

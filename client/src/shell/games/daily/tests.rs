//! The hands of the day: the words, the pages against the fake site, and
//! solo's `Show` on the site's rounds.

use super::{
    words::{did, listed},
    *,
};
use banada_core::{
    blackjack::Card,
    hands::{Played, Row, REWARD_SHELLS},
};
use crate::services::friends::Friends;
use banada_core::hands::Move;

fn played(dealer: &[u8], hands: &[&[u8]], moves: &[(Play, usize, &[u8])]) -> Played {
    let hand = |cards: &&[u8]| rules::Hand { cards: cards.iter().copied().map(Card).collect(), doubled: false, done: true, outcome: None };
    Played {
        round: Round { stake: rules::Stake::Shells(50), dealer: dealer.iter().copied().map(Card).collect(), hands: hands.iter().map(hand).collect(), asks: false, insured: 0, sides: Vec::new(), half: false },
        moves: moves.iter().map(|(play, hand, cards)| Move { play: *play, hand: *hand, cards: cards.iter().copied().map(Card).collect(), total: 0 }).collect(),
        gain: 0,
    }
}

#[test]
fn what_they_did_in_words() {
    // 9 is a ten, 5 a six, 3 a four, 0 an ace, 7 an eight, 12 a king.
    let nine = [9, 8];
    for (dealer, hands, moves, words) in [
        (nine, vec![&[9u8, 5][..]], vec![(Play::Stand, 0, &[][..])], "stood on 16"),
        (nine, vec![&[9, 5, 3][..]], vec![(Play::Hit, 0, &[3][..])], "hit, got a 4 for 20"),
        (nine, vec![&[9, 5, 1, 0][..]], vec![(Play::Hit, 0, &[1][..]), (Play::Hit, 0, &[0][..])], "hit, got a 2 and an ace for 19"),
        (nine, vec![&[9, 5, 12][..]], vec![(Play::Hit, 0, &[12][..])], "hit, got a king and went over (26)"),
        (nine, vec![&[5, 3, 7][..]], vec![(Play::Double, 0, &[7][..])], "doubled, got an 8 for 18"),
        (nine, vec![&[9, 5][..]], vec![(Play::Surrender, 0, &[][..])], "surrendered"),
        (nine, vec![&[9, 0][..]], vec![], "had blackjack"),
        ([0, 9], vec![&[9, 5][..]], vec![(Play::Decline, 0, &[][..])], "lost to his blackjack"),
        ([0, 5], vec![&[9, 7][..]], vec![(Play::Insure, 0, &[][..]), (Play::Stand, 0, &[][..])], "took insurance, stood on 18"),
        (
            nine,
            vec![&[7, 9][..], &[7, 1, 12][..]],
            vec![(Play::Split, 0, &[9, 1][..]), (Play::Stand, 0, &[][..]), (Play::Hit, 1, &[12][..])],
            "split: stood on 18; hit, got a king for 20",
        ),
    ] {
        assert_eq!(did(&played(&dealer, &hands, &moves)), words);
    }
    assert_eq!(listed(&["Sam".into(), "Jo".into(), "Kim".into()]), "Sam, Jo and Kim");
}

/// The page against the fake site, frame by frame, without a window.
struct Rig {
    ctx: egui::Context,
    daily: Daily,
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
        let (mut settings, mut friends, mut daily) = (super::super::tests::settings(), Friends::default(), Daily::default());
        daily.preview(state, &mut settings, &mut friends);
        daily.bet = table::Bet::of(50);
        let mut igloo = Igloo::open(None, "x");
        igloo.update(|s| s.shells = 100u32.into());
        Rig { ctx, daily, igloo, settings, notes: Notifications::default(), friends, time: 5.0 }
    }

    /// Frames until the site has answered and the cards lie there; what
    /// the last one says.
    fn settle(&mut self) -> String {
        let mut said = String::new();
        for frame in 0..400 {
            self.time += 0.05;
            let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1000.0, 1400.0))), time: Some(self.time), ..Default::default() };
            let mut desk = Desk { igloo: &mut self.igloo, settings: &mut self.settings, notes: &mut self.notes, moves: true, village: &mut Default::default() };
            let (daily, friends, time) = (&mut self.daily, self.friends.others(), self.time);
            let mut out = self.ctx.run_ui(input, |ui| {
                daily.poll(ui, &mut desk);
                daily.show(ui, &mut desk, friends, time);
            });
            out.textures_delta.clear();
            said.clear();
            out.shapes.iter().for_each(|s| read(&s.shape, &mut said));
            if self.daily.hands.busy() {
                std::thread::sleep(Duration::from_millis(5));
            } else if frame > 100 {
                break;
            }
        }
        said
    }

    fn play(&mut self, play: Play) -> String {
        self.daily.hands.ask(Some(play), || {});
        self.settle()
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
fn a_hand_on_the_table_hides_the_walrus_card_until_it_ends() {
    let mut rig = Rig::new("playing");
    let said = rig.settle();
    assert!(said.contains("HAND 3 OF 10") && said.contains("STAND\n"), "{said}");
    assert_eq!(rig.daily.hands.answer().and_then(|a| a.round.as_ref()).map(|r| r.dealer.len()), Some(1));
    let said = rig.play(Play::Stand);
    assert!(said.contains("NEXT HAND") && said.contains("YOU LOSE"), "{said}");
}

#[test]
fn the_last_hand_pays_once_and_leads_to_the_board() {
    let mut rig = Rig::new("last");
    let said = rig.settle();
    // The button says only Deal: what it would deal is in the neon sign.
    assert!(said.contains("HAND 10 OF 10") && said.contains("\nDEAL\n") && said.contains("TOTAL BET\n"), "{said}");
    assert_eq!(rig.igloo.get().shells, 100);
    let mut said = rig.play(Play::Deal(10));
    for play in [Play::Decline, Play::Stand] {
        if rig.daily.hands.answer().is_some_and(|a| a.can(play)) {
            said = rig.play(play);
        }
    }
    assert!(said.contains("SEE THE BOARD"), "{said}");
    assert_eq!((rig.igloo.get().shells, rig.igloo.get().hands_paid), ((100u32 + REWARD_SHELLS).into(), 20_000));
    assert!(rig.daily.hands.answer().is_some_and(|a| !a.reward), "the site was told");
    rig.daily.moved = 10;
    let said = rig.settle();
    for want in ["Same cards, who did best?", "Pixel", "Biscuit", "Hand 1\n", "+15"] {
        assert!(said.contains(want), "{want}: {said}");
    }
    assert_eq!(rig.igloo.get().shells, 100 + REWARD_SHELLS);
    // Every hand of the run once, however many frames.
    let hands = rig.daily.hands.answer().map_or(0, |a| a.past.len()) as u64;
    assert_eq!((rig.igloo.get().stats.twentyone.daily.rounds, hands), (hands, 10));
}

#[test]
fn before_a_run_and_without_the_site() {
    let said = Rig::new("intro").settle();
    assert!(said.contains("PLAY TODAY'S HANDS") && said.contains("played\n") && said.contains("not yet") && !said.contains("CHIPS\n"), "{said}");
    let said = Rig::new("off").settle();
    assert!(said.contains("The server is off") && said.contains("TRY AGAIN"), "{said}");
    let said = Rig::new("signed-out").settle();
    assert!(said.contains("Sign in with Discord"), "{said}");
}

fn hand(cards: &[u8]) -> rules::Hand {
    rules::Hand { cards: cards.iter().copied().map(Card).collect(), doubled: false, done: false, outcome: None }
}

/// The fake site of `state`, its answers changed by `with` before they
/// reach the page.
fn site(rig: &mut Rig, state: &str, with: impl Fn(&banada_core::hands::Ask, &mut Answer) -> Result<(), Problem> + Send + Sync + 'static) {
    use crate::services::hands::fake;
    let keys: Vec<String> = rig.friends.others().iter().map(|f| f.key.clone()).collect();
    let real = fake::new(state, &rig.settings.get().account.as_ref().map(|a| a.key.clone()).unwrap_or_default(), &keys);
    rig.daily.hands = Hands::fake(std::sync::Arc::new(move |ask| {
        let mut answer = real(ask)?;
        with(ask, &mut answer)?;
        Ok(answer)
    }));
}

#[test]
fn a_site_that_cant_be_heard_is_said_at_the_table() {
    let mut rig = Rig::new("playing");
    site(&mut rig, "playing", |ask, _| if ask.play.is_some() { Err(Problem::SiteOff) } else { Ok(()) });
    rig.settle();
    let said = rig.play(Play::Hit);
    assert!(said.contains("The server is off") && said.contains("TRY AGAIN") && said.contains("STAND\n"), "{said}");
}

#[test]
fn the_score_counts_only_what_has_come_home() {
    let mut rig = Rig::new("last");
    rig.settle();
    let before = rig.daily.hands.answer().map_or(0, |a| a.chips);
    // A bet on the ring is taken off the score.
    let said = rig.settle();
    assert!(said.contains(&format!("{} chips", thousands(before - 50))), "{said}");
}

#[test]
fn the_bet_goes_back_click_by_click_and_stays_within_the_site() {
    let mut daily = Daily::default();
    assert_eq!((daily.bet.n, daily.chip), (0, 1));
    daily.bet = table::Bet::of(50);
    // Each click on a chip or the ring is one step back.
    for press in [table::Press::Chip(2), table::Press::Ring, table::Press::Double, table::Press::Max] {
        daily.press(press, MAX_BET);
    }
    assert_eq!(daily.bet.n, MAX_BET);
    for want in [300, 150, 50] {
        daily.press(table::Press::Undo, MAX_BET);
        assert_eq!(daily.bet.n, want);
    }
    // Nothing left to remember: the smallest chip goes.
    daily.press(table::Press::Undo, MAX_BET);
    assert_eq!(daily.bet.n, 0);
    // Clearing can be taken back, and a smaller purse isn't a step.
    daily.press(table::Press::Ring, MAX_BET);
    daily.press(table::Press::Clear, MAX_BET);
    daily.press(table::Press::Undo, 40);
    assert_eq!(daily.bet.n, 40);
    assert_eq!((table::most_of(5000), table::most_of(47), table::most_of(9)), (MAX_BET, 40, 0));
}

/// What is seen, whatever the piles and cards are called.
type Picture = (Vec<(Vec<u8>, u32, bool)>, usize, [u32; 3], u64, At);

fn picture(s: &Show) -> Picture {
    (s.hands.iter().map(|h| (h.cards.iter().map(|c| c.1 .0).collect(), h.bet, h.doubled)).collect(), s.dealer, s.insured, s.taken, s.stage)
}

#[test]
fn random_play_ends_in_the_same_picture_as_fast_forward() {
    use banada_core::hands::Seat;
    let mut random = 11u64;
    let mut roll = move |n: u64| {
        random = random.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        (random >> 33) % n
    };
    let (mut splits, mut insured) = (0, 0);
    for seed in 1..=800u64 {
        let mut seat = Seat { chips: 1000, table: Table::shuffled(seed), walrus: Table::shuffled(seed + 5000) };
        let bet = 10 * (1 + roll(20) as u32);
        rules::deal(&mut seat, rules::Stake::Shells(bet), || 1).unwrap();
        let mut show = Show::default();
        // As the site answers: one card of the Walrus's until the end.
        let sent = |seat: &Seat| {
            let mut round = seat.table.round.clone().unwrap();
            if !round.over() {
                round.dealer.truncate(1);
            }
            Answer { chips: seat.chips, hand: 1, round: Some(round), ..Answer::default() }
        };
        let lay = |show: &mut Show, seat: &Seat| {
            let answer = sent(seat);
            let round = answer.round.clone().unwrap();
            let table = table::table_of(&round);
            let mut steps = 0;
            while let Some(step) = show.next(&table).filter(|s| *s != Step::Clear) {
                show.apply(step, &table);
                steps += 1;
                assert!(steps < 100, "seed {seed}: it never stands still at {step:?}");
                // Nothing lies there that the site hasn't sent.
                let cards: Vec<Card> = round.hands.iter().flat_map(|h| h.cards.iter().copied()).collect();
                assert!(show.hands.iter().flat_map(|h| &h.cards).all(|c| cards.contains(&c.1)), "seed {seed}");
                assert!(show.dealer <= round.dealer.len().max(2), "seed {seed}");
                assert!(round.over() || !show.open() && show.stage < At::Result, "seed {seed}");
                // The score: never more than there was until it is home.
                let chips = table::chips_shown(&answer, Some(&table), Some(show), 0);
                if show.stage < At::Counted {
                    assert_eq!(u64::from(chips), 1000 - show.taken, "seed {seed} {step:?}");
                } else {
                    assert_eq!(chips, seat.chips, "seed {seed}");
                }
            }
            assert!(show.fits(&table), "seed {seed}");
            table
        };
        let mut table = lay(&mut show, &seat);
        while seat.table.playing() {
            let round = seat.table.round.as_ref().unwrap();
            if round.asks {
                if roll(2) == 0 && rules::can_insure(&seat) {
                    insured += 1;
                    rules::insure(&mut seat);
                } else if round.even_money() && roll(2) == 0 {
                    rules::even_money(&mut seat);
                } else {
                    rules::decline(&mut seat);
                }
            } else if rules::can_split(&seat) && roll(4) > 0 {
                splits += 1;
                rules::split(&mut seat);
            } else if rules::can_double(&seat) && roll(6) == 0 {
                rules::double(&mut seat);
            } else if rules::can_surrender(&seat) && roll(10) == 0 {
                rules::surrender(&mut seat);
            } else if roll(2) == 0 {
                rules::hit(&mut seat);
            } else {
                rules::stand(&mut seat);
            }
            table = lay(&mut show, &seat);
        }
        assert_eq!(show.stage, At::Counted, "seed {seed}");
        let mut at_once = Show::default();
        at_once.forward(&table, Some(Step::Clear));
        assert_eq!(picture(&show), picture(&at_once), "seed {seed}");
    }
    assert!(splits > 5 && insured > 5, "{splits} {insured}");
}

#[test]
fn the_hands_of_the_day_fit_every_window() {
    let states = [("intro", false), ("playing", false), ("insurance", false), ("over", false), ("last", false), ("board", true), ("yesterday", true), ("off", true), ("split", false), ("split over", false), ("trouble", false), ("many", true), ("many before", false)];
    for (turn, (state, scrolls)) in states.into_iter().enumerate() {
        let fake = match state {
            "split" | "split over" | "trouble" => "playing",
            "many" => "board",
            "many before" => "intro",
            word => word,
        };
        let mut rig = Rig::new(fake);
        if state.starts_with("split") {
            // Four hands, the most there can be.
            let over = state == "split over";
            site(&mut rig, fake, move |_, answer| {
                if let Some(round) = &mut answer.round {
                    round.hands = [[7, 28], [20, 2], [33, 0], [7, 17]].iter().map(|c| hand(c)).collect();
                    if over {
                        round.dealer = [8, 25, 3].map(Card).to_vec();
                        round.hands.iter_mut().for_each(|h| (h.done, h.outcome) = (true, Some(rules::Outcome::Lose)));
                    }
                }
                Ok(())
            });
        }
        if state.starts_with("many") {
            // Sixteen friends, all of them through.
            rig.friends.make_up(16);
            let keys: Vec<String> = rig.friends.others().iter().map(|f| f.key.clone()).collect();
            site(&mut rig, fake, move |_, answer| {
                answer.played = keys.clone();
                for rows in [&mut answer.board, &mut answer.yesterday] {
                    if let Some(row) = rows.first().cloned() {
                        rows.extend(keys.iter().map(|key| Row { key: key.clone(), ..row.clone() }));
                    }
                }
                Ok(())
            });
        }
        if state == "trouble" {
            site(&mut rig, fake, |ask, _| if ask.play.is_some() { Err(Problem::SiteOff) } else { Ok(()) });
        }
        rig.settle();
        if state == "trouble" {
            rig.play(Play::Hit);
        }
        let Rig { ctx, daily, igloo, settings, notes, friends, .. } = &mut rig;
        crate::shell::games::tabletop::sweep::sweep(ctx, state, turn, scrolls, |input| {
            let time = input.time.unwrap_or_default();
            let mut desk = Desk { igloo, settings, notes, moves: false, village: &mut Default::default() };
            ctx.run_ui(input, |ui| {
                daily.show(ui, &mut desk, friends.others(), time);
            })
        });
    }
}

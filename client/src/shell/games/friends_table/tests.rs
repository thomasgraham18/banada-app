//! The friends' page against the fake site, frame by frame, without a window.

use super::*;
use crate::games::save::Held;
use crate::shell::games::full_table::HandAt;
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
    /// Seconds from one frame to the next.
    step: f64,
    pending: Vec<egui::Event>,
}

impl Rig {
    fn new(state: &str) -> Rig {
        let ctx = egui::Context::default();
        kit::setup(&ctx);
        let (mut settings, mut friends, mut table) = (crate::shell::games::tests::settings(), Friends::default(), FriendsTable::default());
        let mut igloo = Igloo::open(None, "x");
        table.preview(state, &mut igloo, &mut settings, &mut friends);
        igloo.update(|s| s.shells = 100u32.into());
        Rig { ctx, table, igloo, settings, notes: Notifications::default(), friends, time: 5.0, step: 0.1, pending: Vec::new() }
    }

    /// Frames until the site has answered and the cards lie there; what
    /// the last one says.
    fn settle(&mut self) -> String {
        self.frames(200)
    }

    /// One frame with `events`.
    fn send(&mut self, events: Vec<egui::Event>) {
        self.pending = events;
        self.frames(1);
    }

    fn frames(&mut self, n: usize) -> String {
        let mut said = String::new();
        for _ in 0..n {
            self.time += self.step;
            let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1000.0, 900.0))), time: Some(self.time), events: std::mem::take(&mut self.pending), ..Default::default() };
            let mut desk = Desk { igloo: &mut self.igloo, settings: &mut self.settings, notes: &mut self.notes, moves: true, village: &mut Default::default() };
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
fn escape_or_a_click_beside_it_puts_the_reactions_away() {
    let mut rig = Rig::new("picking");
    rig.settle();
    let key = egui::Event::Key { key: egui::Key::Escape, physical_key: None, pressed: true, repeat: false, modifiers: Default::default() };
    let press = egui::Event::PointerButton { pos: pos2(500.0, 300.0), button: egui::PointerButton::Primary, pressed: true, modifiers: Default::default() };
    for shut in [key, press] {
        rig.table.reacting = true;
        assert!(rig.frames(2).to_uppercase().contains("OH NO"));
        rig.send(vec![egui::Event::PointerMoved(pos2(500.0, 300.0)), shut]);
        assert!(!rig.table.reacting);
        assert!(!rig.frames(2).to_uppercase().contains("OH NO"));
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
        ("asking", "NO THANKS"),
        ("picking", "STAND\n"),
        ("ready", "Ready. Waiting for Sam."),
        ("split", "STAND\n"),
        ("over", "YOU WIN 90"),
        ("rich", "1.8B"),
        ("rich-betting", "PLAY FOR FUN"),
        ("bonus", "The whole table beat the Walrus: +5 for you."),
        ("full", "All five seats are taken. You can watch."),
        ("off", "The server is off right now."),
    ] {
        // A finished round is read before it has had its moment.
        let said = Rig::new(state).frames(if matches!(state, "over" | "bonus") { 70 } else { 200 });
        assert!(said.contains(want), "{state}: {want}: {said}");
    }
}

#[test]
fn place_your_bet_waits_for_the_old_cards_to_be_swept_away() {
    let mut rig = Rig::new("over");
    rig.frames(30);
    let mut swept = 0;
    for _ in 0..200 {
        let said = rig.frames(1);
        if rig.table.anim.scene.sweeping() {
            swept += 1;
            assert!(!said.contains("PLACE YOUR BET"), "over the cards: {said}");
        }
    }
    assert!(swept > 0, "no sweep was seen");
    assert!(rig.frames(1).contains("PLACE YOUR BET"));
}

#[test]
fn a_result_stands_for_its_moment_and_then_the_bets_show() {
    let mut rig = Rig::new("over");
    let said = rig.frames(70);
    assert!(said.contains("YOU WIN 90") && !said.contains("PLACE YOUR BET"), "{said}");
    let said = rig.frames(100);
    assert!(!said.contains("YOU WIN 90") && said.contains("PLACE YOUR BET") && said.contains("PLAY FOR FUN"), "{said}");
    // And they stay, whatever else is saved meanwhile.
    for _ in 0..60 {
        rig.igloo.update(|s| s.shells += Shells::from(1u32));
        let said = rig.frames(1);
        assert!(!said.contains("YOU WIN 90") && said.contains("PLACE YOUR BET"), "{said}");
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
    assert_eq!(felt::slots(Some(2), SEATS), [Some(1), Some(0), None, Some(3), Some(2)]);
    assert_eq!(felt::slots(Some(0), SEATS), [None, Some(3), Some(2), Some(1), Some(0)]);
    // Looking on: the fifth takes your place.
    assert_eq!(felt::slots(None, SEATS), felt::slots(Some(2), SEATS));
    // Every pot table, from every seat: no two in one place.
    for n in 2..=SEATS {
        for me in 0..n {
            let slots = felt::slots(Some(me), n);
            assert_eq!(slots[me], None, "{n} {me}");
            for (i, slot) in slots.iter().enumerate() {
                assert!(i == me || slot.is_some() && !slots[i + 1..].contains(slot), "{n} {me}: {slots:?}");
            }
        }
    }
}

/// The smallest window leaves the table 700 wide, under the top row.
fn smallest() -> Places {
    Places::friends(Rect::from_min_size(Pos2::ZERO, vec2(700.0, 576.0)))
}

#[test]
fn split_seats_fit_at_the_smallest_window() {
    for size in [vec2(700.0, 576.0), vec2(960.0, 560.0), vec2(1660.0, 975.0)] {
        let p = Places::friends(Rect::from_min_size(Pos2::ZERO, size));
        for counts in [vec![7], vec![3, 2], vec![5, 4, 3], vec![5, 4, 3, 6], vec![2, 2, 2, 2]] {
            let mut seats: Vec<Vec<Rect>> = Vec::new();
            for slot in [Some(0), Some(1), Some(2), Some(3), None] {
                let hands = felt::friend_cards(&p, slot, &counts);
                assert_eq!(hands.iter().map(Vec::len).collect::<Vec<_>>(), counts);
                // One hand never lies over another.
                for (n, cards) in hands.iter().enumerate() {
                    for other in &hands[n + 1..] {
                        assert!(cards.iter().all(|a| other.iter().all(|b| !a.shrink(0.5).intersects(*b))), "{counts:?} {slot:?}");
                    }
                }
                let all: Vec<Rect> = hands.into_iter().flatten().collect();
                for card in &all {
                    assert!(card.left() >= 0.0 && card.right() <= p.vw && card.top() >= 0.0, "{counts:?} {slot:?} {card:?}");
                    // Over the moves and their clock.
                    assert!(card.bottom() < p.move_clock().top(), "over the moves {size:?} {counts:?} {slot:?} {card:?} {:?}", p.move_clock());
                    // Clear of the Walrus's cards, and at the sides of yours.
                    assert!((0..7).all(|i| !card.intersects(p.dealer_card(7, i))), "his {size:?} {counts:?} {slot:?} {card:?}");
                    assert!(slot.is_none() || (0..2).all(|i| !card.intersects(p.card(HandAt::ALONE, 2, i))), "yours {size:?} {counts:?} {slot:?} {card:?}");
                }
                assert!(seats.iter().all(|other| other.iter().all(|a| all.iter().all(|b| !a.shrink(0.5).intersects(*b)))), "{size:?} {counts:?} {slot:?}");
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
            let p = Places::friends(Rect::from_min_size(Pos2::ZERO, size));
            let spots = vec![1; mine.len()];
            for slot in (0..4).map(Some) {
                for card in felt::friend_cards(&p, slot, &[3]).into_iter().flatten() {
                    assert!(card.left() >= 0.0 && card.right() <= p.vw, "{size:?} {mine:?} {slot:?} {card:?}");
                    for (h, &n) in mine.iter().enumerate() {
                        assert!((0..n).all(|i| !card.intersects(p.card(HandAt::of(&spots, h), n, i))), "{size:?} {mine:?} {slot:?} {card:?}");
                    }
                }
            }
        }
    }
}

/// Of all four friends, their names with a badge and at their longest.
#[test]
fn no_buddy_or_name_lies_on_a_bet_ring() {
    let mut wrong = Vec::new();
    for w in (960..=3440).step_by(40) {
        for h in (660..=1920).step_by(40) {
            let p = Places::friends(Rect::from_min_size(Pos2::ZERO, vec2(w as f32, h as f32 - 36.0)));
            let rings = [0, 1, 2, 3].map(|i| Rect::from_center_size(p.seat(i).chip, p.friend_ring() * 2.0));
            for slot in 0..4 {
                let (foot, size) = p.seat_buddy(slot);
                // With the coloured line round them, and a gap.
                let wide = size * crate::shell::games::full_table::places::BUDDY_WIDE + 4.0;
                let buddy = Rect::from_min_max(foot - vec2(wide, size), foot + vec2(wide, 0.0));
                let foot = p.seat(slot).buddy;
                let (top, high) = (foot.y + p.pick(8.0, 4.0), p.pick(18.2, 15.6));
                let (left, right) = p.name_reach(Some(slot), top + high / 2.0, high);
                let half = (right - left).min(110.0) / 2.0;
                if half < 32.0 {
                    wrong.push(format!("{w}x{h}: name {slot} has only {}", half * 2.0));
                }
                let x = foot.x.clamp(left + half, right - half);
                let name = Rect::from_min_max(pos2(x - half, top), pos2(x + half, top + high));
                for (what, area) in [("buddy", buddy), ("name", name)] {
                    if rings.iter().any(|r| r.intersects(area)) {
                        wrong.push(format!("{w}x{h}: {what} {slot} {area:?} on {rings:?}"));
                    }
                }
            }
        }
    }
    assert!(wrong.is_empty(), "{} sizes:\n{}", wrong.len(), wrong.iter().step_by(wrong.len().div_ceil(14)).cloned().collect::<Vec<_>>().join("\n"));
}

#[test]
fn long_names_are_cut_short_inside_their_seat() {
    let long = "Bartholomew Snowdrift the Very Long";
    for state in ["picking", "split", "full", "empty"] {
        let mut rig = Rig::new(state);
        rig.settle();
        let mut friends = rig.friends.others().to_vec();
        friends.iter_mut().for_each(|f| f.card.name = long.to_owned());
        let size = vec2(700.0, 576.0);
        let mut shapes = Vec::new();
        for _ in 0..3 {
            rig.time += 0.1;
            let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)), time: Some(rig.time), ..Default::default() };
            let mut desk = Desk { igloo: &mut rig.igloo, settings: &mut rig.settings, notes: &mut rig.notes, moves: false, village: &mut Default::default() };
            let (table, friends, time) = (&mut rig.table, &friends, rig.time);
            let mut out = rig.ctx.run_ui(input, |ui| {
                egui::CentralPanel::default().frame(egui::Frame::new()).show(ui, |ui| drop(table.show(ui, &mut desk, friends, false, time)));
            });
            out.textures_delta.clear();
            shapes = out.shapes;
        }
        let p = smallest();
        let mut texts = Vec::new();
        shapes.iter().for_each(|s| laid(&s.shape, &mut texts));
        let mut names = 0;
        for (words, rect) in texts {
            assert!(rect.left() >= -1.0 && rect.right() <= size.x + 1.0, "{state}: {words}: {rect:?}");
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
        egui::Shape::Text(t) => texts.push((t.galley.text().to_owned(), t.galley.rect.translate(t.pos.to_vec2()))),
        egui::Shape::Vec(all) => all.iter().for_each(|s| laid(s, texts)),
        _ => {}
    }
}

#[test]
fn a_bet_is_held_before_it_goes_and_comes_back_paid() {
    let mut rig = Rig::new("seated");
    rig.settle();
    let desk_round = rig.table.service.answer().map(|a| a.round).unwrap_or(0);
    assert!(rig.igloo.update(|i| economy::table_bet(i, desk_round, 30, false)));
    rig.table.pending = Some(Pending { ask: Ask::Bet { round: desk_round, amount: 30, fun: false, salt: 0, unit: Default::default(), sides: [0; 3], third: None, halves: false }, more: 30, halves: 0 });
    let said = rig.settle();
    assert!(said.contains("\nBET\n") && said.contains("TOTAL BET\n") && said.contains("you're in") && said.contains("WAITING FOR THE OTHERS"), "{said}");
    // The bet stays lying in your ring.
    assert!(said.lines().any(|line| line == "30"), "{said}");
    assert_eq!((rig.igloo.get().shells, rig.igloo.get().held.map(|h| h.shells)), (70u32.into(), Some(30)));
}

/// A site that deals the player in alone the moment they bet, plays the
/// round out and opens it. `rigged`: one of their cards is not the shoe's.
fn honest_site(rigged: bool) -> crate::services::table::fake::Site {
    use banada_core::fair::{Played, Proof, Seated, Secret, Spot};
    use banada_core::{blackjack::Table, table::Settled};
    let secret = |round: u64| Secret::new([round as u8; 32]);
    let mut seats = vec![Chair::default(); SEATS];
    seats[2] = Chair { key: "me".into(), you: true, ..Chair::default() };
    let now = Answer { word: banada_core::hands::Word::Ok, rev: 1, round: 7, me: Some(2), seats, seal: Some(secret(7).seal(7)), ..Answer::default() };
    let now = std::sync::Mutex::new(now);
    std::sync::Arc::new(move |question| {
        let mut now = now.lock().unwrap_or_else(|e| e.into_inner());
        if let Err(Ask::Bet { round, amount, salt, .. }) = question {
            let seated = vec![Seated { seat: 2, bet: amount, salt: Some(salt), bust: false }];
            let (a, b) = secret(round).seeds(round, &seated);
            let (mut shoe, walrus) = (Table::shuffled(a), Table::shuffled(b));
            let mut spot = Spot::deal(amount, &mut shoe, &walrus).expect("a bet within the limits");
            let mut plays = Vec::new();
            for beat in 0..3 {
                if spot.playing() && spot.asks() == (beat == 0) {
                    let play = if beat == 0 { Play::Decline } else { Play::Stand };
                    plays.push(Played { beat, seat: 2, play });
                    spot.play(&mut shoe, play);
                }
            }
            let dealt = spot.table.round.clone().expect("dealt");
            let chair = &mut now.seats[2];
            (chair.past_bet, chair.hands, chair.gain) = (amount, dealt.hands.clone(), Some(dealt.gain().shells));
            if rigged {
                chair.hands[0].cards[0].0 = (chair.hands[0].cards[0].0 + 1) % 52;
            }
            now.walrus = dealt.dealer;
            now.owed = vec![Settled { round, staked: spot.staked, back: spot.back, bonus: false, at: 0, staked_halves: 0, back_halves: 0 }];
            now.proof = Some(Proof { round, seal: secret(round).seal(round), secret: banada_core::update::to_hex(&secret(round).open()), seats: seated, plays });
            (now.over, now.round, now.seal) = (true, round + 1, Some(secret(round + 1).seal(round + 1)));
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
    rig.table.rules_words().iter().any(|w| w.starts_with("Cards sealed "))
}

/// Press "Bet" for the answer on screen.
fn press(rig: &mut Rig, amount: u32) {
    let answer = rig.table.service.answer().cloned().expect("a table");
    let mut desk = Desk { igloo: &mut rig.igloo, settings: &mut rig.settings, notes: &mut rig.notes, moves: true, village: &mut Default::default() };
    let table = &mut rig.table;
    let mut out = rig.ctx.run_ui(Default::default(), |ui| table.place(ui, &mut desk, &answer, amount, [0; 3], false));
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
        let (yes, no) = ("Checked: these cards match the seal", "This round's cards don't match the seal");
        assert_eq!((said.contains(yes), said.contains(no)), (!rigged, rigged), "{said}");
        assert!(sealed(&rig), "the next round's: {said}");
        rig.settle();
        let save = rig.igloo.get();
        assert_eq!((save.stats.proven.rounds, save.stats.proven.broken, save.proofs.len()), (1, u32::from(rigged), 1), "once");
        assert_eq!((save.proofs[0].promise, save.proofs[0].broken.is_some()), (promise, rigged));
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
    assert!(!said.contains("Checked:") && !said.contains("match the seal"), "{said}");
    let save = rig.igloo.get();
    assert_eq!((save.stats.proven.rounds, save.proofs.len(), save.held), (0, 0, None));
}

#[test]
fn a_round_that_is_never_opened_couldnt_be_checked() {
    let mut rig = Rig::new("kept-back");
    let site = honest_site(false);
    rig.table.service = Service::fake(std::sync::Arc::new(move |question| site(question).map(|a| Answer { proof: None, ..a })));
    rig.settle();
    press(&mut rig, 30);
    let said = rig.settle();
    assert!(said.contains("This round couldn't be checked"), "{said}");
    let save = rig.igloo.get();
    assert_eq!((save.stats.proven.rounds, save.stats.proven.broken, save.stats.proven.unchecked, save.proofs.len()), (0, 0, 1, 0));
}

#[test]
fn another_pc_that_bet_first_accuses_nobody() {
    let mut rig = Rig::new("two-pcs");
    let site = honest_site(false);
    // The site took the other PC's bet: another salt, the same shells.
    rig.table.service = Service::fake(std::sync::Arc::new(move |question| {
        site(match question {
            Err(Ask::Bet { round, amount, fun, salt, unit, sides, third, halves }) => Err(Ask::Bet { round, amount, fun, salt: salt ^ 1, unit, sides, third, halves }),
            other => other,
        })
    }));
    rig.settle();
    press(&mut rig, 30);
    let said = rig.settle();
    assert!(said.contains("couldn't be checked") && !said.contains("don't match"), "{said}");
    assert_eq!((rig.igloo.get().stats.proven.broken, rig.igloo.get().stats.proven.unchecked), (0, 1));
}

#[test]
fn a_finished_round_is_paid_once_and_told() {
    let mut rig = Rig::new("bonus");
    rig.settle();
    // 100, plus 100 back and the bonus; 50 were already held.
    assert_eq!((rig.igloo.get().shells, rig.igloo.get().held, rig.igloo.get().last_paid), (205u32.into(), None, 99));
    assert!(rig.table.service.answer().is_some_and(|a| a.owed.is_empty()), "the site was told");
    let t = &rig.igloo.get().stats.twentyone.friends;
    assert_eq!((t.rounds, t.put.up_to_u32(), t.back.up_to_u32()), (1, 50, 100), "once, by the site's sums");
}

#[test]
fn ten_minutes_without_the_site_gives_the_bet_back() {
    let mut rig = Rig::new("off");
    rig.igloo.update(|s| s.held = Some(crate::games::save::Held { round: 7, shells: 40, unit: Default::default(), halves: 0 }));
    rig.table.heard = Instant::now().checked_sub(GIVE_UP).expect("a PC that has been on a while");
    // A PC just woken tries a few times before it gives up.
    rig.settle();
    assert_eq!(rig.igloo.get().shells, 100);
    for _ in 0..TRIES {
        rig.table.service.retry();
        rig.settle();
    }
    assert_eq!((rig.igloo.get().shells, rig.igloo.get().held, rig.igloo.get().gave_up.len()), (140u32.into(), None, 1));
}

#[test]
fn leaving_in_a_round_says_so_once() {
    let mut rig = Rig::new("picking");
    rig.settle();
    rig.table.left();
    rig.table.poll(&rig.ctx.clone(), &mut rig.igloo, &mut rig.notes);
    assert_eq!(rig.notes.newest_first().count(), 1);
    // Back again: the seat is taken back.
    let said = rig.settle();
    assert!(rig.table.service.answer().and_then(Answer::mine).is_some_and(|c| !c.away), "{said}");
    rig.table.left();
    rig.table.poll(&rig.ctx.clone(), &mut rig.igloo, &mut rig.notes);
    assert_eq!(rig.notes.newest_first().count(), 1);
}

#[test]
fn cards_come_out_right_to_left_and_the_walrus_last() {
    let hand = |cards: &[u8]| Hand { cards: cards.iter().copied().map(Card).collect(), doubled: false, done: false, outcome: None };
    let chair = |cards: &[u8]| Chair { hands: if cards.is_empty() { vec![] } else { vec![hand(cards)] }, ..Chair::default() };
    let mut answer = Answer { phase: Phase::Picking, round: 1, seats: vec![chair(&[1, 2]), chair(&[]), chair(&[7, 20]), chair(&[]), chair(&[3, 4])], walrus: vec![Card(9)], ..Answer::default() };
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
    assert_eq!(order(&mut cloth, &answer), [c(4, 0), c(2, 0), c(0, 0), w(0), c(4, 1), c(2, 1), c(0, 1), w(1)]);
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
    for (turn, state) in ["empty", "betting", "picking", "split", "over", "full", "off"].into_iter().enumerate() {
        let mut rig = Rig::new(state);
        rig.igloo.update(|s| s.shells = banada_core::shells::Shells::pow10(10));
        rig.frames(40);
        let Rig { ctx, table, igloo, settings, notes, friends, .. } = &mut rig;
        top::sweep::sweep(ctx, state, turn, state == "off", |input| {
            let time = input.time.unwrap_or_default();
            let mut desk = Desk { igloo, settings, notes, moves: false, village: &mut Default::default() };
            ctx.run_ui(input, |ui| {
                table.lay(ui, &desk, time);
                // The whole page, as under the top row.
                let mut child = ui.new_child(egui::UiBuilder::new().id_salt("friends").max_rect(ui.max_rect()));
                table.show(&mut child, &mut desk, friends.others(), false, time);
            })
        });
    }
}

#[test]
fn the_walrus_can_be_asked_while_a_move_can_be_pressed_and_never_speaks_first() {
    for state in ["picking", "split", "asking"] {
        let said = Rig::new(state).settle();
        assert!(said.contains("Ask Mr. Walrus") && !said.contains("By the book"), "{state}: {said}");
    }
    // No move to press, nothing to ask.
    for state in ["ready", "betting", "seated"] {
        let said = Rig::new(state).settle();
        assert!(!said.contains("Ask Mr. Walrus"), "{state}: {said}");
    }
}

#[test]
fn a_chip_is_dragged_onto_your_bet_and_the_bet_off_again() {
    use crate::services::card_sounds::{self, Cue};
    use crate::shell::games::full_table::{Place, Places};
    let mut rig = Rig::new("betting");
    rig.settle();
    let p = Places::friends(Rect::from_min_size(egui::Pos2::ZERO, vec2(1000.0, 900.0)));
    let (ring, nowhere) = (p.at(p.ring(Place::Middle)), p.at(egui::pos2(60.0, 200.0)));
    let button = |at, button, pressed| egui::Event::PointerButton { pos: at, button, pressed, modifiers: Default::default() };
    let drag = |rig: &mut Rig, from, to| {
        rig.send(vec![egui::Event::PointerMoved(from), button(from, egui::PointerButton::Primary, true)]);
        rig.send(vec![egui::Event::PointerMoved(to)]);
        rig.send(vec![button(to, egui::PointerButton::Primary, false)]);
    };
    let before = rig.table.bet.main;
    card_sounds::waiting();
    drag(&mut rig, p.at(p.rack_chip(1)), ring);
    assert_eq!((rig.table.bet.main, rig.table.bet.picked), (before + 10, 1));
    // Heard as it leaves the rack and again as it lands.
    assert_eq!(card_sounds::waiting().iter().map(|h| h.1).collect::<Vec<_>>(), [Cue::Bet, Cue::Bet]);
    rig.send(vec![egui::Event::PointerMoved(ring), button(ring, egui::PointerButton::Secondary, true)]);
    rig.send(vec![button(ring, egui::PointerButton::Secondary, false)]);
    assert!(rig.table.bet.main < before + 10);
    drag(&mut rig, ring, nowhere);
    assert_eq!(rig.table.bet.main, 0);
}

/// A table the test holds in its own hands.
fn held_site(now: std::sync::Arc<std::sync::Mutex<Answer>>) -> crate::services::table::fake::Site {
    std::sync::Arc::new(move |question| {
        if let Err(Ask::Got { round }) = question {
            now.lock().unwrap_or_else(|e| e.into_inner()).owed.retain(|s| s.round != round);
        }
        std::thread::sleep(Duration::from_millis(2));
        Ok(now.lock().unwrap_or_else(|e| e.into_inner()).clone())
    })
}

/// What the player sees of the site's answers: a round being played, and the
/// same round over.
struct Dealt {
    played: Answer,
    over: Answer,
    gain: i64,
    staked: u32,
    rare: Vec<banada_core::rare::Rare>,
}

fn deal(roll: &mut impl FnMut(u32) -> u32) -> Dealt {
    use banada_core::table::Settled;
    let card = |roll: &mut dyn FnMut(u32) -> u32| Card(roll(52) as u8);
    let bet = [5, 25, 100, 200, 200][roll(5) as usize];
    let count = if bet == 200 { 1 + roll(3) as usize } else { 1 };
    let hands: Vec<Hand> = (0..count)
        .map(|_| {
            // Now and then three sevens, so that rare hands come up.
            let cards = if roll(5) == 0 { vec![Card(6), Card(19), Card(45)] } else { (0..2 + roll(2)).map(|_| card(roll)).collect() };
            let outcome = [Outcome::Win, Outcome::Win, Outcome::Lose, Outcome::Push][roll(4) as usize];
            Hand { cards, doubled: roll(2) == 0, done: true, outcome: Some(outcome) }
        })
        .collect();
    let mut sides = Vec::new();
    for kind in SideKind::slots(SideKind::Bounty) {
        if roll(2) == 0 {
            sides.push(Side { kind, chips: 5 + 5 * roll(5), pays: [0, 0, 6, 10, 30][roll(5) as usize] });
        }
    }
    let stake = |h: &Hand| bet * if h.doubled { 2 } else { 1 };
    let staked = hands.iter().map(stake).sum::<u32>() + sides.iter().map(|s| s.chips).sum::<u32>();
    let gain = hands.iter().map(|h| words::gain_if(bet, h.doubled, h.outcome.unwrap())).sum::<i64>() + sides.iter().map(|s| s.gain()).sum::<i64>();
    let walrus: Vec<Card> = (0..2 + roll(3)).map(|_| card(roll)).collect();
    let rare = if gain > 0 { banada_core::rare::found(&[&hands], &walrus) } else { Vec::new() };
    let mut seats = vec![Chair::default(); SEATS];
    let playing: Vec<Hand> = hands.iter().map(|h| Hand { done: false, outcome: None, ..h.clone() }).collect();
    seats[2] = Chair { key: "me".into(), you: true, bet, hands: playing, sides: sides.clone(), ready: true, ..Chair::default() };
    let played = Answer { word: Word::Ok, rev: 2, round: 99, me: Some(2), phase: Phase::Picking, side_bets: true, walrus: walrus[..1].to_vec(), seats, ..Answer::default() };
    let mut over = Answer { rev: 3, round: 100, phase: Phase::Betting, over: true, walrus, ..played.clone() };
    over.seats[2] = Chair { bet: 0, past_bet: bet, hands, gain: Some(gain), ready: false, ..over.seats[2].clone() };
    let back = u32::try_from(i64::from(staked) + gain).unwrap();
    over.owed = vec![Settled { round: 99, staked, back, bonus: false, at: 0, staked_halves: 0, back_halves: 0 }];
    Dealt { played, over, gain, staked, rare }
}

fn book(save: &crate::games::save::IglooSave) -> u32 {
    save.rare_hands.values().sum()
}

#[test]
fn a_win_counts_to_the_sites_gain_whatever_comes_between() {
    use std::sync::{Arc, Mutex};
    let mut seed = 0x9e37_79b9_7f4a_7c15u64;
    let mut roll = move |n: u32| {
        seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        ((seed >> 33) % u64::from(n)) as u32
    };
    let (mut counted, mut slowed, mut cut) = (0, 0, 0);
    for trial in 0..16 {
        let dealt = deal(&mut roll);
        let site = Arc::new(Mutex::new(dealt.played.clone()));
        let mut rig = Rig::new("seated");
        // (Every round turned slowly, so that all of these are tried on one.)
        rig.table.big.reveal.sure = true;
        rig.table.service = Service::fake(held_site(site.clone()));
        rig.igloo.update(|s| {
            (s.shells, s.held, s.counted.table) = (1000u32.into(), Some(Held { round: 99, shells: dealt.staked, unit: 1u32.into(), halves: 0 }), 0);
        });
        let want = Shells::from(u32::try_from(1000 + i64::from(dealt.staked) + dealt.gain).unwrap());
        // All the way it is what there was, or that and all that came back.
        let purse_is = |rig: &Rig, want: Shells| [Shells::from(1000u32), want].contains(&rig.table.shown(rig.igloo.get()).shells);
        rig.step = 0.05 + 0.05 * f64::from(roll(3));
        rig.frames(60);
        *site.lock().unwrap() = dealt.over.clone();
        // Skip it, deal the next round over it, leave, or only watch.
        let way = trial % 4;
        let at = 1 + roll(120) as usize;
        let (mut said_early, mut landed, mut done, mut was_slow) = (false, false, false, false);
        for frame in 0..700 {
            if way == 1 && frame >= at && frame % 7 == 0 && !done {
                let key = egui::Event::Key { key: egui::Key::Space, physical_key: None, pressed: true, repeat: false, modifiers: Default::default() };
                rig.pending = vec![key];
            }
            if way == 2 && frame == at {
                let mut next = dealt.played.clone();
                (next.rev, next.round) = (4, 100);
                let mut now = site.lock().unwrap();
                // What isn't collected yet is still owed.
                next.owed = now.owed.clone();
                *now = next;
                cut += 1;
                done = true;
            }
            if way == 3 && frame == at {
                rig.table.left();
                done = true;
            }
            let said = rig.frames(1);
            let now = rig.table.anim.now();
            was_slow |= rig.table.cloth.hushed();
            let counting = rig.table.anim.scene.counting();
            // (A new round may count its own side bets.)
            if counting && !(way == 2 && done) {
                said_early |= said.contains("Well played") || said.to_uppercase().contains("ALL AHEAD");
                assert!(!rig.table.anim.told(100), "{trial}: told while counting");
            }
            if !landed && rig.table.anim.told(100) && rig.table.anim.counted(100).is_some() {
                landed = true;
                assert_eq!(rig.table.anim.scene.count_reads().map(|c| c.0), Some(dealt.gain as u64), "{trial}");
                for h in 0..4 {
                    assert_eq!(rig.table.anim.scene.flights.in_air(crate::shell::games::full_table::Pile::Hand(h), now), 0, "{trial}: hand {h}");
                }
            }
            assert!(purse_is(&rig, want), "{trial} {way}: the purse in frame {frame}");
            // The book's count waits for the result.
            let shown = rig.table.shown(rig.igloo.get());
            if way == 0 && !dealt.rare.is_empty() && counting {
                assert_eq!(book(&shown), 0, "{trial}: the book told it");
            }
            done |= way < 2 && said.contains("PLACE YOUR BET");
            if done && (way < 2 || frame > at + 20) {
                break;
            }
        }
        assert!(!said_early, "{trial}");
        // Long enough for anything still on its way.
        rig.frames(if way >= 2 { 80 } else { 40 });
        // (A page left before the end had arrived watches it all on return:
        // the winnings too, which the purse shows once they are home.)
        for _ in 0..600 {
            let (table, anim) = (&rig.table, &rig.table.anim);
            let flying = table.service.answer().is_some_and(|a| table.cloth.busy(a) || table.winnings_fly(a, rig.time));
            if !(anim.scene.counting() || anim.scene.number_up() || flying) {
                break;
            }
            rig.frames(1);
            assert!(purse_is(&rig, want), "{trial} {way}: the purse");
        }
        assert!(done, "{trial} {way}: stuck");
        assert!(!rig.table.anim.scene.counting() && !rig.table.cloth.hushed() && !rig.table.anim.scene.number_up(), "{trial} {way}");
        assert!(way == 3 || rig.table.big.unsaid.is_empty(), "{trial} {way}");
        let save = rig.igloo.get();
        if save.held.is_none() {
            assert_eq!(save.shells, want, "{trial}");
            assert_eq!(rig.table.shown(save).shells, want, "{trial}: the purse");
            assert_eq!(book(save), dealt.rare.len() as u32, "{trial}: {way}");
        }
        counted += u32::from(landed);
        slowed += u32::from(was_slow);
        // A restart on the same save, with the site still showing that round.
        *site.lock().unwrap() = dealt.over.clone();
        let before = book(rig.igloo.get());
        rig.table = FriendsTable { service: Service::fake(held_site(site.clone())), ..FriendsTable::default() };
        rig.frames(60);
        assert_eq!(book(rig.igloo.get()), before, "{trial}: noted twice");
    }
    assert!(counted > 5 && slowed > 1 && cut > 3, "{counted} {slowed} {cut}");
}

#[test]
fn no_friends_cards_lie_on_a_betting_ring_or_each_other() {
    use crate::shell::games::full_table::Spot;
    // The table's room in the nine windows the checker looks at.
    for (w, h) in [(960.0, 560.0), (1000.0, 900.0), (1280.0, 620.0), (1280.0, 860.0), (1366.0, 668.0), (1600.0, 900.0), (1720.0, 1200.0), (1920.0, 980.0), (2560.0, 1340.0)] {
        let p = Places::friends(Rect::from_min_size(Pos2::ZERO, vec2(w, h)));
        let (rx, ry) = p.pick((29.4, 25.4), (25.5, 18.6));
        let rings: Vec<Rect> = (0..4).map(|i| Rect::from_center_size(p.spot_at(Spot::Seat(i)), vec2(rx, ry) * 2.0)).collect();
        for counts in [vec![2], vec![3], vec![5], vec![7], vec![3, 2], vec![2, 2, 2, 2]] {
            let seats: Vec<Vec<Rect>> = (0..4).map(|i| felt::friend_cards(&p, Some(i), &counts).into_iter().flatten().collect()).collect();
            for (i, cards) in seats.iter().enumerate() {
                for card in cards {
                    for (j, ring) in rings.iter().enumerate() {
                        assert!(!card.intersects(*ring), "{w}x{h} {counts:?}: seat {i}'s card {card:?} on seat {j}'s ring {ring:?}, rx {}", p.rx);
                    }
                    assert!(seats.iter().enumerate().all(|(j, o)| i == j || o.iter().all(|o| !o.intersects(*card))), "{w}x{h} {counts:?}: seats' cards meet");
                }
            }
        }
    }
}

/// After a split the first hand's total lies between the hands, not on the
/// second one's cards.
#[test]
fn a_split_friends_totals_cover_no_other_hand() {
    use super::felt::friend_cards;
    use crate::shell::games::full_table::{labels::badge_x, Fan, Places};
    for (w, h) in [(960.0, 660.0), (1280.0, 800.0), (1720.0, 1300.0), (2560.0, 1440.0)] {
        let places = Places::friends(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(w, h - 36.0)));
        // A two-number total, the widest.
        let wide = places.pick(46.0, 36.0);
        for slot in 0..4 {
            for counts in [[2, 2], [3, 2], [4, 3]] {
                let hands = friend_cards(&places, Some(slot), &counts);
                let last = hands[0][counts[0] - 1];
                let of = Fan { x0: last.left(), top: last.top(), w: last.width(), step: 0.0, n: 1 };
                let badge_right = badge_x(&places, &of, wide) + wide / 2.0;
                assert!(badge_right <= hands[1][0].left(), "{w}x{h} seat {slot} {counts:?}: {badge_right} over {}", hands[1][0].left());
            }
        }
    }
}

/// A friend who split beside you who split: both of their totals stay clear
/// of your cards.
#[test]
fn your_split_covers_no_friends_total() {
    use super::felt::friend_cards;
    use super::show::my_hand;
    use crate::shell::games::full_table::{labels::badge_x, Fan, Places};
    let mut found = Vec::new();
    for (w, h) in [(960.0, 660.0), (1280.0, 800.0), (1280.0, 960.0), (1366.0, 768.0), (1600.0, 900.0), (1720.0, 1300.0), (1920.0, 1080.0), (2560.0, 1440.0), (3440.0, 1440.0)] {
        let p = Places::friends(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(w, h - 36.0)));
        let (wide, high) = p.pick((46.0, 28.0), (36.0, 22.0));
        let mine: Vec<egui::Rect> = (2..=4).flat_map(|of| (0..of).flat_map(move |hand| (0..5).map(move |i| (of, hand, i)))).map(|(of, hand, i)| p.card(my_hand(hand, of), 5, i)).collect();
        for slot in 0..4 {
            for counts in [vec![2, 2], vec![3, 2], vec![3, 3], vec![2, 2, 2, 2]] {
                for hand in friend_cards(&p, Some(slot), &counts) {
                    let last = hand[hand.len() - 1];
                    let of = Fan { x0: last.left(), top: last.top(), w: last.width(), step: 0.0, n: 1 };
                    let badge = egui::Rect::from_center_size(egui::pos2(badge_x(&p, &of, wide), last.top() + p.pick(2.0, 1.0)), egui::vec2(wide, high));
                    if let Some(card) = mine.iter().find(|c| c.intersects(badge)) {
                        found.push(format!("{w}x{h} seat {slot} {counts:?}: {badge:?} under {card:?}"));
                    }
                }
            }
        }
    }
    assert!(found.is_empty(), "{} {}", found.len(), found[..found.len().min(14)].join("\n"));
}

#[test]
fn your_buddy_answers_the_result_at_the_friends_table_as_at_solos() {
    use crate::shell::games::full_table::emotes::{reaction, Ended};
    use std::sync::{Arc, Mutex};
    let mut seed = 0x51ed_270b_27b4_f3a5u64;
    let mut roll = move |n: u32| {
        seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        ((seed >> 33) % u64::from(n)) as u32
    };
    let (mut wins, mut losses, mut answered) = (0, 0, 0);
    for _ in 0..10 {
        let dealt = deal(&mut roll);
        let site = Arc::new(Mutex::new(dealt.played.clone()));
        let mut rig = Rig::new("seated");
        rig.table.service = Service::fake(held_site(site.clone()));
        rig.igloo.update(|s| {
            (s.shells, s.held, s.counted.table) = (1000u32.into(), Some(Held { round: 99, shells: dealt.staked, unit: 1u32.into(), halves: 0 }), 0);
        });
        let d = crate::shell::buddy::of(rig.settings.get());
        let four = kit::buddy3d::four_legged(&d);
        // While the cards are out it does nothing by itself.
        for _ in 0..60 {
            rig.frames(1);
            assert_eq!(rig.table.emotes.reacting().or(rig.table.emotes.picked()), None);
        }
        *site.lock().unwrap() = dealt.over.clone();
        let gain = dealt.gain;
        let may: Vec<_> = match gain {
            0 => vec![],
            g if g > 0 => vec![reaction(d.buddy.temper, four, Ended::Won, dealt.over.round), reaction(d.buddy.temper, four, Ended::Big, dealt.over.round)],
            _ => vec![reaction(d.buddy.temper, four, Ended::Lost, dealt.over.round)],
        };
        let mut seen = None;
        for _ in 0..400 {
            rig.frames(1);
            if let Some(does) = rig.table.emotes.reacting().or(rig.table.emotes.picked()) {
                assert!(may.contains(&Some(does)), "{does:?} after {gain}");
                seen = Some(does);
            }
        }
        match gain {
            g if g > 0 => {
                wins += 1;
                assert!(seen.is_some(), "a win of {g} shows");
            }
            g if g < 0 => losses += 1,
            _ => assert_eq!(seen, None),
        }
        answered += usize::from(seen.is_some());
    }
    assert!(wins > 0 && losses > 0 && answered >= wins, "{wins} wins, {losses} losses, {answered} answered");
}

/// A side bet's words stay 1.5 to 2 seconds longer than the 1.7 they had, and
/// after a counted number has gone they still have that long.
#[test]
fn a_side_bets_words_stay_longer_at_the_friends_table() {
    let mut anim = super::show::Show::default();
    anim.called = Some((f64::INFINITY, "Pairs wins".into(), String::new()));
    anim.words_stay(20.0);
    let until = anim.called.as_ref().map_or(0.0, |c| c.0);
    assert!((21.5..=22.0).contains(&until), "{until}");
}

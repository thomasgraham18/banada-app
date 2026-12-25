//! The page frame by frame, without a window.

use banada_core::holdem::{Card, Legal, Move, Spot, Street, TableView};

use super::*;
use crate::{games::holdem::ME, services::friends::Friends};

struct Rig {
    /// Sent with the next frame.
    events: Vec<egui::Event>,
    /// The window.
    size: Vec2,
    ctx: egui::Context,
    page: Holdem,
    igloo: Igloo,
    settings: SettingsStore,
    notes: Notifications,
    friends: Friends,
    time: f64,
    last: Vec<egui::epaint::ClippedShape>,
}

impl Rig {
    fn new(state: &str) -> Rig {
        Rig::at(state, Igloo::open(None, "x"))
    }

    fn at(state: &str, mut igloo: Igloo) -> Rig {
        let ctx = egui::Context::default();
        kit::setup(&ctx);
        let (mut settings, mut friends, mut page) = (super::super::tests::settings(), Friends::default(), Holdem::default());
        page.preview(state, &mut igloo, &mut settings, &mut friends);
        Rig { ctx, page, igloo, settings, notes: Notifications::default(), friends, time: 5.0, events: Vec::new(), size: vec2(1500.0, 900.0), last: Vec::new() }
    }

    /// One frame; what it says.
    fn frame(&mut self) -> String {
        self.time += 0.1;
        self.shapes();
        let mut said = String::new();
        self.last.iter().for_each(|s| read(&s.shape, &mut said));
        said
    }

    /// One frame; what it painted.
    fn shapes(&mut self) {
        let input = egui::RawInput { max_texture_side: Some(8192), screen_rect: Some(Rect::from_min_size(Pos2::ZERO, self.size)), time: Some(self.time), events: std::mem::take(&mut self.events), ..Default::default() };
        let mut desk = Desk { igloo: &mut self.igloo, settings: &mut self.settings, notes: &mut self.notes, moves: true, village: &mut Default::default() };
        let (page, friends) = (&mut self.page, self.friends.others());
        let mut out = self.ctx.run_ui(input, |ui| {
            // The friends' table hears its site from here.
            if page.side == Some(Side::Friends) {
                page.poll(ui.ctx(), friends, desk.igloo, desk.notes);
            }
            page.show(ui, &mut desk, friends);
        });
        out.textures_delta.clear();
        self.last = out.shapes;
    }

    /// Every line of words on screen, with where it lies (not the copies that
    /// make words glow).
    fn lines(&self) -> Vec<(String, Rect)> {
        fn walk(shape: &egui::Shape, all: &mut Vec<(String, Rect)>) {
            match shape {
                egui::Shape::Text(t) if t.override_text_color.is_none() && !t.galley.text().is_empty() => {
                    // The ink, so that a line's own spacing counts for nothing.
                    all.push((t.galley.text().to_owned(), t.galley.mesh_bounds.translate(t.pos.to_vec2())));
                }
                egui::Shape::Vec(more) => more.iter().for_each(|s| walk(s, all)),
                _ => {}
            }
        }
        let mut all = Vec::new();
        self.last.iter().for_each(|s| walk(&s.shape, &mut all));
        all
    }

    /// Press what says `words`.
    fn click(&mut self, words: &str) {
        let lines = self.lines();
        // As written if it can be: "NEXT" is a button, "next" a card to come.
        let found = lines.iter().find(|(w, _)| w.trim() == words).or_else(|| lines.iter().find(|(w, _)| w.trim().eq_ignore_ascii_case(words)));
        let at = found.unwrap_or_else(|| panic!("nothing says {words}")).1.center();
        let button = |pressed| egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed, modifiers: Default::default() };
        self.events = vec![egui::Event::PointerMoved(at)];
        self.frame();
        self.events = vec![button(true)];
        self.frame();
        self.events = vec![button(false)];
        self.frame();
        self.frames(8);
    }

    /// Type `key`, and let it take effect.
    fn press(&mut self, key: egui::Key) {
        let event = |pressed| egui::Event::Key { key, physical_key: None, pressed, repeat: false, modifiers: Default::default() };
        self.events = vec![event(true)];
        self.frame();
        self.events = vec![event(false)];
        self.frames(8);
    }

    fn frames(&mut self, n: usize) -> String {
        (0..n).map(|_| self.frame()).last().unwrap_or_default()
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
fn every_state_says_what_it_should() {
    for (state, want) in [
        ("new", "Deal"),
        ("turn", "Ask Mr. Walrus"),
        ("showdown", "You win"),
        ("won", "You win the game"),
        ("lost", "You finish 2nd"),
        ("locked", "Solo opens in a few days."),
        ("lesson", "Nobody else sees them."),
        ("lesson4", "Press one and see what it does."),
    ] {
        let said = Rig::new(state).frames(30);
        assert!(said.to_lowercase().contains(&want.to_lowercase()), "{state}: {want}: {said}");
    }
}

#[test]
fn the_lesson_goes_step_by_step_and_touches_no_game() {
    let mut rig = Rig::new("lesson");
    let read = |rig: &Rig| rig.igloo.get().poker.explained;
    rig.frames(30);
    for _ in 0..3 {
        rig.click("NEXT");
    }
    let shells = rig.igloo.get().shells;
    rig.click("RAISE TO 120");
    let said = rig.frames(5);
    assert!(said.contains("now they have to pay more."), "{said}");
    assert!(rig.igloo.get().poker.solo.is_none() && rig.igloo.get().shells == shells && !read(&rig));
    rig.click("NEXT");
    rig.click("DEAL ME IN");
    assert!(read(&rig));
    assert!(rig.frames(3).to_lowercase().contains("who’s playing?"));
}

#[test]
fn skip_counts_as_read_and_the_list_is_still_there_afterwards() {
    let mut rig = Rig::new("lesson");
    rig.frames(30);
    rig.click("Skip");
    assert!(rig.igloo.get().poker.explained);
    rig.click("Hands");
    let said = rig.frames(3);
    assert!(said.contains("Hands, best to worst") && said.contains("Full house"), "{said}");
    rig.events = vec![egui::Event::Key { key: egui::Key::Escape, physical_key: None, pressed: true, repeat: false, modifiers: Default::default() }];
    rig.frame();
    assert!(!rig.frames(3).contains("Hands, best to worst"), "Escape");
}

#[test]
fn the_page_is_open_from_the_start_and_solo_from_day_four() {
    let mut rig = Rig::new("new");
    rig.settings.update(|s| (s.buddy.gradual, s.buddy.days) = (Some(true), 1));
    rig.settings.update(|s| s.sign_in_ready = true);
    // Before day four the friends' table is what it opens on.
    rig.page = Holdem::default();
    let said = rig.frames(3);
    assert!(said.contains("Sign in with Discord to sit at the friends' table."), "{said}");
    rig.page.side = Some(Side::Solo);
    let said = rig.frames(3);
    assert!(said.contains("Solo opens in a few days.") && !said.to_lowercase().contains("who’s playing?"), "{said}");
    // A buddy from before has it all.
    rig.settings.update(|s| s.buddy.gradual = None);
    let said = rig.frames(3);
    assert!(said.to_lowercase().contains("who’s playing?"), "{said}");
}

#[test]
fn nothing_is_drawn_before_it_is_saved() {
    let dir = std::env::temp_dir().join(format!("banada-holdem-order-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let mut rig = Rig::at("turn", Igloo::open(Some(dir.clone()), "x"));
    rig.frames(60);
    let step = |rig: &Rig| rig.page.solo.drawn_step();
    let on_disk = || {
        let save = Igloo::open(Some(dir.clone()), "x").get().clone();
        let mut solo = save.poker.solo.expect("a game");
        let game = solo.resume().expect("it plays");
        (game.hand_no(), game.hand().expect("a hand").step())
    };
    let mut moved = 0;
    let mut last = step(&rig);
    // Until enough has moved: how long a save takes is the PC's business (a
    // busy one saw a single step in 600 frames).
    let started = std::time::Instant::now();
    for i in 0.. {
        if i >= 600 && (moved > 3 || started.elapsed() > Duration::from_secs(60)) {
            break;
        }
        // Keep the player's seat going too.
        if i % 7 == 0 {
            rig.page.solo.act(&mut rig.igloo, rig.time);
        }
        rig.frame();
        let now = step(&rig);
        if now != last {
            moved += 1;
            let disk = on_disk();
            assert!(now.is_none_or(|n| n <= disk), "drawn {now:?}, on disk {disk:?}");
            last = now;
        }
        std::thread::sleep(Duration::from_millis(2));
    }
    assert!(moved > 3, "{moved}");
    drop(rig);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_whole_game_plays_to_its_result_and_pays_once() {
    let mut rig = Rig::new("new");
    rig.frames(2);
    let pals = rig.igloo.get().poker.pals.clone();
    let seats = solo::test_seats(&pals);
    rig.igloo.update(|s| s.poker.solo = Some(crate::games::holdem::Solo::start(8, seats)));
    for _ in 0..20_000 {
        rig.frame();
        rig.time += 1.0;
        rig.page.solo.act(&mut rig.igloo, rig.time);
        rig.page.solo.deal_on(&mut rig.igloo);
        if rig.igloo.get().poker.solo.as_ref().is_some_and(|s| s.over()) {
            break;
        }
    }
    let save = rig.igloo.get();
    let solo = save.poker.solo.as_ref().unwrap();
    assert!(solo.over() && save.poker.finished && save.today.poker_solo);
    assert!(solo.places.contains(&ME));
    let shells = save.shells;
    rig.frames(20);
    assert_eq!(rig.igloo.get().shells, shells);
}

#[test]
fn leave_game_asks_first_and_costs_what_it_says() {
    let mut rig = Rig::new("turn");
    rig.frames(30);
    let over = |rig: &Rig| rig.igloo.get().poker.solo.as_ref().is_some_and(|s| s.over());
    rig.click("Leave game");
    let said = rig.frames(2);
    assert!(!over(&rig), "the first press only asks");
    assert!(said.contains("Leave this game? It counts as finishing last.") && said.contains("counts as finishing last"), "{said}");
    rig.click("Keep playing");
    assert!(!over(&rig) && rig.frames(2).contains("FOLD"));
    rig.click("Leave game");
    // The second "Leave game" is the one that leaves.
    rig.click("Leave game");
    assert!(over(&rig));
}

#[test]
fn the_list_of_hands_is_put_away_and_the_move_still_made() {
    let mut rig = Rig::new("turn");
    let open = |rig: &mut Rig| rig.frames(2).contains("Hands, best to worst");
    rig.frames(30);
    assert!(!open(&mut rig), "closed until asked for");
    rig.click("Hands");
    assert!(open(&mut rig));
    rig.press(egui::Key::H);
    assert!(!open(&mut rig), "H again");
    rig.click("Hands");
    rig.press(egui::Key::Escape);
    assert!(!open(&mut rig), "Escape");
    rig.click("Hands");
    let moved = |rig: &Rig| rig.igloo.get().poker.solo.as_ref().map_or(0, |s| s.moves.len());
    let before = moved(&rig);
    // While it lies over the table, no key moves and a press only closes it.
    rig.press(egui::Key::S);
    assert!(open(&mut rig) && moved(&rig) == before);
    rig.click("Fold");
    assert!(!open(&mut rig) && moved(&rig) == before, "a press beside it");
    rig.click("Fold");
    assert!(moved(&rig) > before, "and the move is still to be made");
}

#[test]
fn the_others_sit_in_playing_order_from_the_one_after_you() {
    let taken = |seats: &[usize]| std::array::from_fn(|i| seats.contains(&i));
    for (me, seats, want) in [
        (0, &[0, 3][..], &[3][..]),
        (3, &[0, 3], &[0]),
        (0, &[0, 2, 4], &[2, 4]),
        (2, &[0, 2, 4, 5], &[4, 5, 0]),
        // A gap where somebody never sat.
        (4, &[0, 1, 3, 4, 5], &[5, 0, 1, 3]),
        (0, &[0, 1, 2, 3, 4, 5], &[1, 2, 3, 4, 5]),
        (5, &[0, 1, 2, 3, 4, 5], &[0, 1, 2, 3, 4]),
    ] {
        assert_eq!(words::seat_order(Some(me), taken(seats)), want, "{me} of {seats:?}");
    }
    assert_eq!(words::seat_order(None, taken(&[1, 4, 5])), [1, 4, 5]);
}

/// A flop with a bet of 60: seat 0 to act, seat 1 has bet, seat 2 called.
fn a_view() -> TableView {
    let spot = |stack, bet, last| Spot { stack, bet, last, ..Spot::default() };
    let mut seats = vec![
        spot(980, 0, None),
        spot(920, 60, Some(Move::Raise { to: 60 })),
        spot(920, 60, Some(Move::Call)),
        spot(950, 0, Some(Move::Check)),
        spot(940, 0, Some(Move::Fold)),
        spot(1000, 0, None),
    ];
    seats[4].folded = true;
    TableView { hand: 7, step: 3, street: Street::Flop, button: 5, blinds: (20, 40), level: 1, board: vec![], pots: vec![360], bet: 60, turn: Some(0), seats, end: None }
}

#[test]
fn every_move_is_said_in_words_with_its_amount() {
    let mut view = a_view();
    let said = |view: &TableView, seat| words::doing(view, seat, Some(0), Some(60)).0;
    assert_eq!([1, 2, 3, 4, 5].map(|i| said(&view, i)), ["bet 60", "called 60", "checked", "folded", "plays after you"]);
    view.seats[1] = Spot { stack: 860, bet: 120, last: Some(Move::Raise { to: 120 }), ..Spot::default() };
    assert_eq!(said(&view, 1), "raised to 120");
    // Before the flop the blinds are the bet, so a raise is a raise.
    view.street = Street::Preflop;
    assert_eq!(words::doing(&view, 1, Some(0), Some(120)).0, "raised to 120");
    view.seats[5] = Spot { stack: 960, bet: 40, ..Spot::default() };
    assert_eq!(said(&view, 5), "blind 40");
    view.seats[2].all_in = true;
    assert_eq!(said(&view, 2), "all in");
    view.turn = Some(3);
    assert_eq!(said(&view, 3), "thinking...");
    view.seats[5] = Spot { stack: 1000, ..Spot::default() };
    // Seat 3 is on turn, so 5 comes before the player in seat 0.
    assert_eq!(said(&view, 5), "plays before you");
    view.turn = Some(5);
    view.seats[3] = Spot { stack: 1000, ..Spot::default() };
    assert_eq!(said(&view, 3), "plays after you");
    view.seats[5] = Spot { out: true, ..Spot::default() };
    assert_eq!(said(&view, 5), "out");
}

#[test]
fn the_buttons_say_what_they_cost() {
    let lines = |legal: Legal, stack, to| words::moves(&legal, stack, to).map(|b| (b.face, b.line, b.can));
    let all = |f: &str, l: &str, c: bool| (f.to_owned(), l.to_owned(), c);
    assert_eq!(
        lines(Legal { check: false, call: Some(60), raise: Some((120, 980)) }, 980, 120),
        [all("Fold", "quit this hand", true), all("Call 60", "stay in, 920 left", true), all("Raise to 120", "make them pay more", true)]
    );
    assert_eq!(
        lines(Legal { check: true, call: None, raise: Some((40, 1200)) }, 1200, 1200),
        [all("Fold", "checking is free", true), all("Check", "stay in for free", true), all("All in", "put in all your 1,200", true)]
    );
    assert_eq!(
        lines(Legal { check: false, call: Some(500), raise: None }, 500, 0),
        [all("Fold", "quit this hand", true), all("Call 500", "all your chips, all in", true), all("Raise", "calling takes all you have", false)]
    );
    // The accessible names are the old ones.
    let names = words::moves(&Legal { check: false, call: Some(60), raise: Some((120, 980)) }, 980, 120).map(|b| b.name);
    assert_eq!(names, ["Fold", "Call 60", "Raise 120"]);
}

#[test]
fn hands_are_named_for_what_they_are() {
    for (words_, said) in [("Pair of nines", "a pair of nines"), ("Two pair, kings and nines", "kings and nines"), ("Three of a kind, twos", "three twos"), ("Straight, nine high", "a straight, nine high"), ("Straight flush, nine high, fish", "a straight flush, nine high, fish"), ("Flush, moons", "a flush in moons"), ("High card, ace", "ace high")] {
        assert_eq!(words::phrase(words_), said);
    }
    assert_eq!(words::category("Straight flush, nine high, fish"), Some(0));
    assert_eq!(words::category("Straight, nine high"), Some(4));
    // Nines on the table are everyone's; with one of them in hand they aren't.
    let card = |rank: u8, suit: u8| Card(suit * 13 + rank - 1);
    let board = [card(9, 0), card(9, 1), card(4, 2)];
    assert!(words::on_the_table("Pair of nines", &[card(13, 0), card(12, 0)], &board));
    assert!(!words::on_the_table("Three of a kind, nines", &[card(9, 2), card(12, 0)], &board));
    assert!(!words::on_the_table("Pair of nines", &[card(9, 2), card(12, 0)], &[]));
    // A higher flush than the table's is the player's own.
    let fish = [card(2, 1), card(4, 1), card(6, 1), card(8, 1), card(10, 1)];
    assert!(!words::on_the_table("Flush, fish", &[card(1, 1), card(3, 0)], &fish));
    assert!(words::on_the_table("Flush, fish", &[card(3, 0), card(5, 0)], &fish));
}

/// The smallest window's page, a full table and names as long as they get:
/// every line of words is on it and none lies over another.
#[test]
fn it_all_fits_the_smallest_window_with_long_names() {
    let mut rig = Rig::new("turn");
    // What the shell leaves a page of a 960 by 660 window.
    rig.size = vec2(700.0, 624.0);
    rig.igloo.update(|s| {
        s.shells = 48_200_000_000u64.into();
        for pal in s.poker.solo.iter_mut().flat_map(|solo| solo.seats.iter_mut()).flatten() {
            pal.name = "Bartholomew Featherstonehaugh".to_owned();
        }
    });
    rig.frames(30);
    let lines = rig.lines();
    let screen = Rect::from_min_size(Pos2::ZERO, rig.size);
    assert!(lines.len() > 30, "{lines:?}");
    for (i, (words, at)) in lines.iter().enumerate() {
        assert!(screen.expand(0.5).contains_rect(*at), "off the page: {words} {at:?}");
        // (The number on a pile of chips lies on its own shadow.)
        for (other, there) in lines[i + 1..].iter().filter(|(w, r)| w != words || r.center().distance(at.center()) > 2.0) {
            let both = at.intersect(*there);
            assert!(!both.is_positive() || both.width() < 1.0 || both.height() < 1.0, "{words} {at:?} and {other} {there:?}");
        }
    }
}

#[test]
fn holdem_fits_every_window() {
    let solo = [("new", true), ("turn", false), ("showdown", false), ("won", true), ("locked", true), ("lesson", false), ("lesson3", false), ("lesson4", false), ("lesson5", false)];
    let friends = [("empty", true), ("seated", true), ("turn", false), ("runout", false), ("showdown", false), ("over", true), ("off", true), ("full", false), ("away", false), ("late", false), ("choosing", false), ("shells", true)];
    let all = solo.iter().map(|&(s, scrolls)| (false, s, scrolls)).chain(friends.iter().map(|&(s, scrolls)| (true, s, scrolls)));
    for (turn, (with_friends, state, scrolls)) in all.enumerate() {
        let mut rig = Rig::new("new");
        rig.igloo.update(|s| s.shells = banada_core::shells::Shells::pow10(10));
        if with_friends {
            rig.page.preview_friends(state, &mut rig.igloo, &mut rig.settings, &mut rig.friends);
        } else {
            rig.page.preview(state, &mut rig.igloo, &mut rig.settings, &mut rig.friends);
        }
        for _ in 0..60 {
            rig.frame();
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
        let Rig { ctx, page, igloo, settings, notes, friends, .. } = &mut rig;
        let what = if with_friends { format!("friends {state}") } else { format!("solo {state}") };
        tt::sweep::sweep(ctx, &what, turn, scrolls, |input| {
            let mut desk = Desk { igloo, settings, notes, moves: false, village: &mut Default::default() };
            ctx.run_ui(input, |ui| {
                page.show(ui, &mut desk, friends.others());
            })
        });
    }
}

/// The village earns and saves while a hand's result stands.
#[test]
fn a_save_from_elsewhere_doesnt_move_the_table() {
    let folder = std::env::temp_dir().join(format!("banada-holdem-still-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    let mut rig = Rig::at("showdown", Igloo::open(Some(folder.clone()), "x"));
    while !rig.frame().to_lowercase().contains("you win") {
        std::thread::sleep(std::time::Duration::from_millis(2));
        assert!(rig.time < 200.0);
    }
    rig.frames(30);
    let mut unsettled = 0;
    for _ in 0..150 {
        // The next hand would come by itself: hold the clock.
        rig.time -= 0.1;
        rig.igloo.update(|s| s.shells += banada_core::shells::Shells::from(1u32));
        unsettled += u32::from(!rig.igloo.settled());
        let said = rig.frame();
        assert!(said.to_lowercase().contains("you win"), "{said}");
    }
    assert!(unsettled > 0, "no frame was drawn while a save was on its way");
    drop(rig);
    let _ = std::fs::remove_dir_all(folder);
}

#[test]
fn a_chip_in_the_ring_never_bets_by_itself() {
    let mut rig = Rig::new("turn");
    rig.frames(30);
    let moves = |rig: &Rig| rig.igloo.get().poker.solo.as_ref().map_or(0, |s| s.moves.len());
    let before = moves(&rig);
    let laid = |rig: &mut Rig| rig.frames(20).contains("Not bet yet");
    // The quick picks and their keys.
    for key in [egui::Key::Q, egui::Key::A, egui::Key::X, egui::Key::F] {
        rig.press(key);
        assert!(laid(&mut rig), "{key:?}");
        rig.press(egui::Key::C);
        assert!(!laid(&mut rig), "{key:?} cleared");
    }
    // A chip picked up and put into the ring.
    rig.press(egui::Key::Num2);
    let places = crate::shell::games::full_table::places::Places::poker(Rect::from_min_size(Pos2::ZERO, rig.size));
    let at = places.at(places.your_ring_box().center());
    let button = |pressed| egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed, modifiers: Default::default() };
    for event in [egui::Event::PointerMoved(at), button(true), button(false)] {
        rig.events = vec![event];
        rig.frame();
    }
    assert!(laid(&mut rig));
    for key in [egui::Key::Space, egui::Key::Enter] {
        rig.press(key);
    }
    rig.time += 60.0;
    assert!(laid(&mut rig) && moves(&rig) == before, "only Raise bets");
    rig.press(egui::Key::D);
    assert!(moves(&rig) > before);
}

#[test]
fn the_drawn_table_never_shows_anothers_closed_cards() {
    let mut rig = Rig::new("new");
    rig.frames(2);
    let seats = solo::test_seats(&rig.igloo.get().poker.pals.clone());
    let start = |rig: &mut Rig, seed| rig.igloo.update(|s| s.poker.solo = Some(crate::games::holdem::Solo::start(seed, seats.clone())));
    start(&mut rig, 8);
    let (mut mine, mut theirs, mut over) = (0, 0, 0);
    for i in 0..3000u64 {
        rig.frame();
        for (chair, card) in rig.page.solo.faces() {
            if chair == ME {
                mine += 1;
            } else {
                theirs += 1;
                assert!(rig.page.solo.open_cards(chair).contains(&card), "frame {i}: chair {chair} shows {card:?}");
            }
        }
        if i % 4 == 0 {
            rig.page.solo.act(&mut rig.igloo, rig.time);
        }
        // A game that is over is watched to its end, then another begins.
        if rig.igloo.get().poker.solo.as_ref().is_some_and(|s| s.over()) {
            over += 1;
            if over == 60 {
                over = 0;
                start(&mut rig, i);
            }
        }
        rig.time += 0.4;
    }
    // Hands were seen through, and some went to a showdown.
    assert!(mine > 100 && theirs > 0, "{mine} {theirs}");
}

/// High and narrow windows, which the sweep's sizes only brush.
#[test]
fn the_table_fits_a_window_on_its_side() {
    for size in [vec2(700.0, 1100.0), vec2(1080.0, 1920.0), vec2(1366.0, 768.0), vec2(960.0, 660.0)] {
        for state in ["new", "turn", "showdown", "won"] {
            let mut rig = Rig::new(state);
            rig.size = size;
            rig.frames(60);
            let lines = rig.lines();
            let screen = Rect::from_min_size(Pos2::ZERO, rig.size);
            for (i, (words, at)) in lines.iter().enumerate() {
                assert!(screen.expand(1.5).contains_rect(*at), "{state} {size}: off the page: {words} {at:?}");
                for (other, there) in &lines[i + 1..] {
                    let both = at.intersect(*there);
                    // (A glow's copies lie on their own words.)
                    assert!(other == words || !(both.width() > 1.5 && both.height() > 1.5), "{state} {size}: {words} {at:?} and {other} {there:?}");
                }
            }
        }
    }
}

/// Frames of a friends' table, the made-up site given time to answer.
fn hear(rig: &mut Rig, frames: usize) {
    for _ in 0..frames {
        rig.frame();
        std::thread::sleep(std::time::Duration::from_millis(3));
    }
}

fn among(state: &str) -> Rig {
    let mut rig = Rig::new("new");
    rig.page.preview_friends(state, &mut rig.igloo, &mut rig.settings, &mut rig.friends);
    rig
}

#[test]
fn a_full_friends_table_with_long_names_fits() {
    const NAME: &str = "Bartholomew Featherstonehaugh II";
    let sizes = [vec2(960.0, 660.0), vec2(1366.0, 768.0), vec2(1920.0, 1080.0), vec2(700.0, 1100.0), vec2(1080.0, 1920.0), vec2(3440.0, 1440.0)];
    for size in sizes {
        for state in ["six", "full", "late", "choosing", "away", "runout"] {
            let mut rig = among(state);
            rig.friends.rename_all(NAME);
            rig.size = size;
            hear(&mut rig, 80);
            let lines = rig.lines();
            assert!(lines.iter().any(|(w, _)| w.ends_with('\u{2026}')), "{state} {size}: no name cut: {lines:?}");
            let screen = Rect::from_min_size(Pos2::ZERO, rig.size);
            for (i, (words, at)) in lines.iter().enumerate() {
                assert!(screen.expand(1.5).contains_rect(*at), "{state} {size}: off the page: {words} {at:?}");
                for (other, there) in &lines[i + 1..] {
                    let both = at.intersect(*there);
                    assert!(other == words && there.center().distance(at.center()) < 5.0 || !(both.width() > 1.5 && both.height() > 1.5), "{state} {size}: {words} {at:?} and {other} {there:?}");
                }
            }
        }
    }
}

#[test]
fn the_friends_table_never_shows_a_card_the_site_keeps() {
    let (mut mine, mut theirs) = (0, 0);
    for state in ["turn", "raise", "waiting", "runout", "choosing", "showdown", "late", "full", "away", "six"] {
        let mut rig = among(state);
        for i in 0..90 {
            hear(&mut rig, 1);
            let Some(answer) = rig.page.friends.service.answer() else { continue };
            let Some(view) = &answer.table else { continue };
            for &(chair, card) in rig.page.friends.table.faces.iter() {
                let own = answer.mine.as_ref().filter(|m| m.seat == chair);
                if own.is_some_and(|m| m.cards.contains(&card)) {
                    mine += 1;
                } else {
                    theirs += 1;
                    assert!(view.seats[chair].cards.contains(&card), "{state} frame {i}: chair {chair} shows {card:?}");
                }
            }
        }
    }
    assert!(mine > 0 && theirs > 0, "{mine} {theirs}");
}

#[test]
fn a_view_that_arrives_mid_deal_is_caught_up_with() {
    use crate::services::holdem::{fake, Service};
    let mut rig = among("turn");
    hear(&mut rig, 4);
    let keys: Vec<String> = rig.friends.others().iter().map(|f| f.key.clone()).collect();
    let me = crate::shell::buddy::key(rig.settings.get());
    // The same hand a street on, while its flop is still coming.
    rig.page.friends.service = Service::fake(fake::new("raise", &keys, &me));
    hear(&mut rig, 100);
    let view = rig.page.friends.service.answer().and_then(|a| a.table.clone()).expect("a table");
    assert_eq!(view.board.len(), 4);
    let (board, pot) = rig.page.friends.table.lies();
    assert_eq!((board, pot), (view.board.as_slice(), view.pots.iter().sum()));
}

/// A table whose site counts the moves it is sent.
fn counted() -> (Rig, std::sync::Arc<std::sync::atomic::AtomicUsize>) {
    use crate::services::holdem::{fake, Service};
    use std::sync::{atomic::{AtomicUsize, Ordering}, Arc};
    let mut rig = among("turn");
    let keys: Vec<String> = rig.friends.others().iter().map(|f| f.key.clone()).collect();
    let me = crate::shell::buddy::key(rig.settings.get());
    let (site, count) = (fake::new("turn", &keys, &me), Arc::new(AtomicUsize::new(0)));
    let seen = count.clone();
    rig.page.friends.service = Service::fake(Arc::new(move |question| {
        if matches!(question, Err(banada_core::holdem::Ask::Move { .. })) {
            seen.fetch_add(1, Ordering::SeqCst);
        }
        site(question)
    }));
    hear(&mut rig, 80);
    (rig, count)
}

#[test]
fn keys_cant_act_twice_for_one_turn() {
    let (mut rig, count) = counted();
    for key in [egui::Key::W, egui::Key::W, egui::Key::S, egui::Key::D] {
        rig.press(key);
    }
    hear(&mut rig, 60);
    assert_eq!(count.load(std::sync::atomic::Ordering::SeqCst), 1);
}

#[test]
fn a_chip_in_a_friends_ring_never_bets_by_itself() {
    let (mut rig, count) = counted();
    let sent = || count.load(std::sync::atomic::Ordering::SeqCst);
    rig.press(egui::Key::Q);
    assert!(rig.frames(20).contains("Not bet yet"));
    for key in [egui::Key::Space, egui::Key::Enter] {
        rig.press(key);
    }
    hear(&mut rig, 30);
    assert!(rig.frame().contains("Not bet yet"));
    assert_eq!(sent(), 0, "only Raise bets");
    rig.press(egui::Key::D);
    hear(&mut rig, 30);
    assert_eq!(sent(), 1);
}

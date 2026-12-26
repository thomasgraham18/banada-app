use banada_ui as kit;
use eframe::egui::{self, pos2, vec2, Event, Pos2, Rect, Vec2};

use super::*;
use crate::shell::games::full_table::{
    places::{Place, Spot},
    rack::{self, letter, PokerKey, SmallKey},
    spot::{self, Clock, YourRing},
    Scene,
};

const PAGES: [(f32, f32); 8] = [(960.0, 660.0), (1024.0, 768.0), (1366.0, 768.0), (1240.0, 1000.0), (700.0, 1100.0), (1080.0, 1920.0), (1920.0, 1080.0), (3440.0, 1440.0)];

fn at(w: f32, h: f32) -> Places {
    Places::poker(Rect::from_min_size(pos2(7.0, 30.0), vec2(w, h)))
}

fn close(what: &str, got: &[f32], drawn: &[f32]) {
    assert!(got.len() == drawn.len() && got.iter().zip(drawn).all(|(a, b)| (a - b).abs() < 0.01), "{what}: {got:?} is not {drawn:?}");
}

/// The drawing's 1366 by 768, a quarter larger: there the big table's words
/// are large enough to read. The same in units.
const BIG_PAGE: (f32, f32) = (1707.5, 960.0);

/// What `layout()` of the drawing says, in node.
#[test]
fn the_layout_is_the_drawings() {
    let p = at(BIG_PAGE.0, BIG_PAGE.1);
    let o = p.own();
    assert!(!p.small && !o.tall && p.long);
    close("page", &[p.s, p.vw, p.vh, p.cx, p.rx, p.e], &[1.066667, 1600.7813, 900.0, 800.3906, 748.3906, 0.0]);
    close("room", &[p.yb, p.rim, p.arch, p.arch_h, p.wal, p.cy, p.ry], &[228.0, 24.0, 150.0, 170.0, 0.56, 262.0, 626.0]);
    close("middle", &[o.board, o.bw, o.bgap, o.pot, o.pot_d, o.head], &[256.0, 80.0, 11.0, 424.0, 64.0, 388.0]);
    close("yours", &[o.mine, o.cw, o.cgap, o.ring.x, o.ring.y, o.r, p.rack, o.d, o.gap, o.lo, o.lo_h], &[480.0, 100.0, 10.0, 604.3906, 536.0, 48.0, 708.0, 72.0, 92.0, 792.0, 54.0]);
    // Your buddy and the print over it stand higher: drawn, its feet were on
    // the line round the felt.
    close("round", &[o.hands.x, o.hands.y, o.print.x, o.print.y, o.me.x, o.me.y, o.side[0], o.side[1]], &[996.3906, 554.0, 1340.3906, 675.0, 1340.3906, 841.0, 568.0, 535.0]);
    let felt: Vec<f32> = o.felt.into_iter().flatten().flat_map(|r| [r.min.x, r.max.x, r.min.y, r.max.y]).collect();
    // Your chips stop short of the dealer button here, not under it as drawn.
    close("felt", &felt, &[60.0, 507.39, 522.0, 634.0, 60.0, 422.3906, 522.0, 856.0]);
    close("felt chip", &[o.felt_d], &[53.0]);

    let p = at(700.0, 1100.0);
    let o = p.own();
    assert!(p.small && o.tall);
    close("page", &[p.s, p.vw, p.vh, p.cx, p.rx, p.e], &[1.166667, 600.0, 942.8571, 300.0, 272.0, 8.2857]);
    close("room", &[p.yb, p.rim, p.arch, p.arch_h, p.wal, p.cy, p.ry], &[158.2857, 15.0, 96.0, 108.0, 0.36, 182.2857, 752.5714]);
    close("middle", &[o.board, o.bw, o.bgap, o.pot, o.pot_d, o.head], &[188.2857, 56.0, 7.0, 368.2286, 44.0, 304.0857]);
    close("yours", &[o.mine, o.cw, o.cgap, o.ring.x, o.ring.y, o.r, p.rack, o.d, o.gap, o.lo, o.lo_h], &[464.8571, 72.0, 6.0, 158.0, 516.8571, 33.0, 766.3714, 47.0, 60.0, 837.6571, 40.0]);
    // "Hands" is ours: the drawing has it in the top row, which is full here.
    close("round", &[o.hands.x, o.hands.y, o.print.x, o.print.y, o.me.x, o.me.y, o.side[0], o.side[1]], &[76.0, 517.2, 350.0, 629.2857, 518.0, 705.5714, 408.5714, 561.5143]);
    let felt: Vec<f32> = o.felt.into_iter().flatten().flat_map(|r| [r.min.x, r.max.x, r.min.y, r.max.y]).collect();
    close("felt", &felt, &[36.0, 100.0, 539.2, 632.3714, 36.0, 200.0, 632.3714, 672.3714, 36.0, 264.0, 672.3714, 714.3714]);
    close("felt chip", &[o.felt_d], &[38.0]);
}

/// What `place()` of the drawing says: buddy, name, cards, bet, puck, chat. The
/// words of the buddies at the sides are ours: the drawing's lay on other things.
/// So is how little the far edge's open cards rise: the drawing's lay on paws.
#[test]
fn the_places_are_the_drawings() {
    let drawn: [(f32, f32, [[f32; 13]; 5]); 2] = [
        (BIG_PAGE.0, BIG_PAGE.1, [
            [152.8459, 224.0, 152.8459, 334.0, 152.8459, 246.0, 152.8459, 404.0, 100.8459, 404.0, 152.8459, 442.0, 7.0],
            [386.6252, 224.0, 386.6252, 334.0, 386.6252, 246.0, 386.6252, 404.0, 334.6252, 404.0, 386.6252, 442.0, 7.0],
            [1214.1561, 224.0, 1214.1561, 334.0, 1214.1561, 246.0, 1214.1561, 404.0, 1162.1561, 404.0, 1214.1561, 442.0, 7.0],
            [1447.9353, 224.0, 1447.9353, 334.0, 1447.9353, 246.0, 1447.9353, 404.0, 1395.9353, 404.0, 1447.9353, 442.0, 7.0],
            [1490.7813, 568.0, 1490.7813, 574.0, 1360.7813, 498.0, 1360.7813, 634.0, 1308.7813, 634.0, 1360.7813, 514.0, 12.0],
        ]),
        (700.0, 1100.0, [
            [66.0, 408.5714, 66.0, 412.5714, 136.0, 361.5714, 136.0, 446.5714, 99.0, 446.5714, 66.0, 444.5714, 8.0],
            [80.0, 156.2857, 80.0, 229.2857, 80.0, 169.2857, 80.0, 280.2857, 43.0, 280.2857, 80.0, 307.2857, 3.0],
            [520.0, 156.2857, 520.0, 229.2857, 520.0, 169.2857, 520.0, 280.2857, 483.0, 280.2857, 520.0, 307.2857, 3.0],
            [534.0, 408.5714, 534.0, 412.5714, 464.0, 361.5714, 464.0, 446.5714, 427.0, 446.5714, 534.0, 444.5714, 8.0],
            [534.0, 561.5143, 534.0, 565.5143, 464.0, 514.5143, 464.0, 599.5143, 427.0, 599.5143, 534.0, 597.5143, 8.0],
        ]),
    ];
    for (w, h, seats) in drawn {
        let p = at(w, h);
        for (i, want) in seats.iter().enumerate() {
            let s = p.poker_seat(i);
            let got = [s.buddy.x, s.buddy.y, s.name.x, s.name.y, s.cards.x, s.cards.y, s.bet.x, s.bet.y, s.puck.x, s.puck.y, s.chat.x, s.chat.y, s.lift];
            close(&format!("{w}x{h} place {i}"), &got, want);
            assert!(!s.above);
        }
    }
}

fn apart(p: &Places, things: &[(String, Rect)]) -> Vec<String> {
    let page = p.page().expand(0.5);
    let mut wrong = Vec::new();
    for (i, (name, a)) in things.iter().enumerate() {
        if !page.contains_rect(*a) {
            wrong.push(format!("{}x{}: {name} {a:?} leaves {page:?}", p.rect.width(), p.rect.height()));
        }
        for (other, b) in &things[i + 1..] {
            let both = a.intersect(*b);
            // A seat's own things may touch each other.
            let seat = |n: &str| n.split_once(' ').map(|p| p.0.to_owned()).filter(|p| p.len() == 2 && p.starts_with('s'));
            let own = seat(name).is_some() && seat(name) == seat(other);
            if both.width() > 0.5 && both.height() > 0.5 && !own {
                wrong.push(format!("{}x{}: {name} and {other} overlap by {:?}", p.rect.width(), p.rect.height(), both.size()));
            }
        }
    }
    wrong
}

/// Everything the spec names, with `seats` taken.
fn things(p: &Places, seats: &[usize], open: bool) -> Vec<(String, Rect)> {
    let mut out: Vec<(String, Rect)> = Vec::new();
    for &i in seats {
        for (c, r) in p.seat_cards(i, open).into_iter().enumerate() {
            out.push((format!("s{i} card {c}"), r));
        }
        // Open hands leave their rings empty and unpainted.
        if !open {
            out.push((format!("s{i} ring"), p.seat_ring_box(i)));
        }
        out.push((format!("s{i} name"), p.seat_name(i)));
    }
    for k in 0..5 {
        out.push((format!("board {k}"), p.board_card(k)));
    }
    for c in 0..2 {
        out.push((format!("card {c}"), p.my_card(c)));
    }
    let (chips, words) = p.pot_row(p.pick(100.0, 70.0), true);
    let (d, high) = (p.own().pot_d, p.pick(56.0, 38.0));
    out.push(("pot".into(), Rect::from_min_max(pos2(chips.x - d / 2.0, chips.y - high / 2.0), pos2(words + p.pick(100.0, 70.0), chips.y + high / 2.0))));
    out.push(("ring".into(), p.your_ring_box()));
    for (i, r) in p.small_keys().into_iter().enumerate() {
        out.push((format!("small {i}"), r));
    }
    for i in 0..p.chips {
        out.push((format!("chip {i}"), Rect::from_center_size(p.rack_chip(i), Vec2::splat(p.rack_d))));
    }
    for (i, r) in p.move_keys().into_iter().enumerate() {
        out.push((format!("move {i}"), r));
    }
    out.push(("print".into(), p.print_box()));
    out.push(("hands".into(), p.hands_key()));
    out.push(("me".into(), p.my_picture().shrink2(vec2(p.my_picture().width() * 0.12, 0.0))));
    out
}

#[test]
fn everything_is_on_the_page_and_nothing_overlaps() {
    let mut wrong = Vec::new();
    for (w, h) in PAGES {
        let p = at(w, h);
        // Five buddies, friends all round, and a full table watched.
        for seats in [&[0, 1, 2, 3, 4][..], &[0, 1, 2, 3, 4, 5]] {
            let mut list = things(&p, seats, false);
            if seats.len() > 5 {
                list.retain(|t| !["me", "card 0", "card 1", "ring"].contains(&t.0.as_str()) && !t.0.starts_with("small") && !t.0.starts_with("chip") && !t.0.starts_with("move"));
            }
            wrong.extend(apart(&p, &list));
        }
        wrong.extend(apart(&p, &things(&p, &[0, 1, 2, 3, 4], true)));
    }
    wrong.sort();
    wrong.dedup();
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn the_lobbys_keys_are_apart_and_on_the_page() {
    for (w, h) in PAGES {
        let p = at(w, h);
        let mut list: Vec<(String, Rect)> = (0..3).map(|k| (format!("choice {k}"), p.choice_key(k, 3))).collect();
        list.push(("deal".into(), p.coral()));
        list.push(("print".into(), p.print_box()));
        assert_eq!(apart(&p, &list), Vec::<String>::new());
    }
}

#[test]
fn chips_have_their_named_places_and_their_worth() {
    assert_eq!(values(80), [5, 10, 25, 50, 100]);
    assert_eq!(values(100), [50, 100, 250, 500, 1000]);
    let p = at(BIG_PAGE.0, BIG_PAGE.1);
    assert_eq!(p.spot_at(Spot::Bet(Place::Middle)), p.own().ring);
    assert_eq!(p.spot_at(Spot::Seat(2)), p.poker_seat(2).bet);
    assert_eq!(p.spot_at(Spot::Seat(5)), p.own().ring);
    assert_eq!(p.spot_at(Spot::Buddy(2)), p.poker_seat(2).buddy - vec2(0.0, 40.0));
    assert_eq!(p.spot_at(Spot::Pot), pos2(p.cx, p.own().pot));
    close("under", &[p.spot_at(Spot::UnderCards).x, p.spot_at(Spot::UnderCards).y], &[628.3906, 654.0]);
    close("above", &[p.spot_at(Spot::AboveCards).x, p.spot_at(Spot::AboveCards).y], &[663.1906, 398.4]);
    close("rack", &[p.rack_chip(0).x, p.rack_chip(4).x, p.small_keys()[0].min.x, p.small_keys()[3].min.x], &[616.3906, 984.3906, 450.3906, 1054.3906]);
}

#[test]
fn a_pile_keeps_the_very_chips_that_were_laid_on_it() {
    let v = values(20);
    let mut laid = Laid::default();
    let pile = Pile::Bet(Place::Middle);
    assert_eq!(laid.of(pile, 10, &v), [1]);
    assert_eq!(laid.of(pile, 20, &v), [1, 1]);
    assert_eq!(laid.of(pile, 120, &v), [1, 1, 4]);
    // What is taken back comes off the top.
    assert_eq!(laid.of(pile, 20, &v), [1, 1]);
    assert_eq!(laid.of(pile, 15, &v), [1, 0]);
    // Chips worth ten times as much are laid anew.
    assert_eq!(laid.of(pile, 100, &values(100)), [1]);
}

struct Table {
    ctx: egui::Context,
    scene: Scene,
    time: f64,
}

impl Table {
    fn new() -> Table {
        let ctx = egui::Context::default();
        kit::setup(&ctx);
        Table { ctx, scene: Scene::default(), time: 100.0 }
    }

    /// One frame of the keys and your ring: what was pressed.
    fn frame(&mut self, events: Vec<Event>, off: bool) -> (bool, Option<SmallKey>, bool) {
        self.time += 0.05;
        let places = at(1366.0, 768.0);
        let input = egui::RawInput { screen_rect: Some(places.rect), time: Some(self.time), events, ..Default::default() };
        let (mut raise, mut small, mut ring) = (false, None, false);
        let (scene, time) = (&mut self.scene, self.time);
        let mut out = self.ctx.run_ui(input, |ui| {
            rack::keys_off(ui.ctx(), off);
            scene.begin(time, true, &values(20));
            let clock = Some(Clock { left: 0.2, low: true });
            let look = YourRing { name: "Your bet", empty: false, turn: true, makes: Some(crate::shell::games::full_table::ink::AMBER), enabled: true, clock };
            ring = spot::your_ring(ui, &places, scene, &look);
            spot::seat_ring(ui.painter(), &places, 1, false, clock);
            let rect = places.move_keys()[2];
            raise = rack::poker_key(ui, &places, &PokerKey { rect, letter: Some(letter::RAISE), words: "Raise to 40", color: crate::shell::games::full_table::ink::AMBER, lit: true, picked: false, enabled: true });
            small = rack::small_keys(ui, &places, [false, true, true, true, true, true], Some(SmallKey::Half));
            scene.pile(ui.painter(), &places, Pile::Bet(Place::Middle), 40, Spot::Bet(Place::Middle), crate::shell::games::full_table::Width::BET, &|n| n.to_string(), false);
            scene.finish(ui, &places, &|n| n.to_string());
        });
        out.textures_delta.clear();
        (raise, small, ring)
    }
}

fn key(key: egui::Key) -> Vec<Event> {
    vec![Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers: Default::default() }]
}

#[test]
fn keys_answer_their_letters_and_the_pointer() {
    let mut t = Table::new();
    t.frame(Vec::new(), false);
    assert_eq!(t.frame(key(egui::Key::D), false), (true, None, false));
    assert_eq!(t.frame(key(egui::Key::A), false), (false, Some(SmallKey::Half), false));
    // Undo is greyed.
    assert_eq!(t.frame(key(egui::Key::Z), false), (false, None, false));
    // Rules or a question are open.
    assert_eq!(t.frame(key(egui::Key::D), true), (false, None, false));
    let places = at(1366.0, 768.0);
    let click = |c: Pos2| {
        let button = |pressed| Event::PointerButton { pos: c, button: egui::PointerButton::Primary, pressed, modifiers: Default::default() };
        [vec![Event::PointerMoved(c)], vec![button(true)], vec![button(false)]]
    };
    let mut got = Vec::new();
    for events in click(places.at(places.own().ring)) {
        got.push(t.frame(events, false).2);
    }
    assert_eq!(got, [false, false, true]);
}

/// The window's sizes, and what is left of them under the title bar.
fn pages() -> impl Iterator<Item = (f32, f32)> {
    PAGES.into_iter().chain([(1280.0, 720.0)]).flat_map(|(w, h)| [(w, h), (w, h - 36.0)])
}

/// Everything painted, one frame.
fn drawn<T>(w: f32, h: f32, mut draw: impl FnMut(&mut egui::Ui, &Places, &mut Scene) -> T) -> T {
    let ctx = egui::Context::default();
    kit::setup(&ctx);
    let places = at(w, h);
    let mut scene = Scene::default();
    let input = egui::RawInput { screen_rect: Some(places.rect), ..Default::default() };
    let mut got = None;
    let mut out = ctx.run_ui(input, |ui| {
        scene.begin(0.0, false, &values(20));
        got = Some(draw(ui, &places, &mut scene));
    });
    out.textures_delta.clear();
    got.expect("drawn")
}

#[test]
fn the_result_stands_clear_between_the_shared_cards_and_yours() {
    use crate::shell::games::full_table::labels::{self, Head, Tone};
    let names = "NorthernL\u{2026}";
    let heads = [
        (Head::new("You win 6,000", "Everyone else folded", Tone::Win), true),
        (Head::new("You lose 6,000", format!("{names}\u{2019}s higher two pair beats yours"), Tone::Lose), true),
        (Head::new(format!("{names} and {names} win"), format!("Main pot: {names}. Side pot: {names} and {names}"), Tone::Lose), false),
        (Head::new("Even", "The pot is shared", Tone::Even), true),
        (Head::new("You finish 2nd", "7.5M shells", Tone::Even), true),
        (Head::new("You win the game", "22.5M shells", Tone::Win), true),
    ];
    let mut wrong = Vec::new();
    for (w, h) in pages() {
        for (head, aside) in &heads {
            let (places, area) = drawn(w, h, |ui, places, scene| (*places, labels::headline(ui, places, scene, 1, places.headline(), head, *aside)));
            let lift = places.pick(8.0, 5.0);
            // A card that won stands higher than it lies.
            let cards = |r: Rect| places.area(r.translate(vec2(0.0, -lift)).union(r));
            let mut others: Vec<(String, Rect)> = (0..5).map(|k| (format!("board {k}"), cards(places.board_card(k)))).collect();
            others.extend((0..2).map(|c| (format!("card {c}"), cards(places.my_card(c)))));
            others.push(("hands".into(), places.area(places.hands_key())));
            others.push(("ring".into(), places.area(places.your_ring_box())));
            for (name, other) in others {
                // Clear air, not merely apart.
                if area.expand(places.len(2.0)).intersects(other) {
                    wrong.push(format!("{w}x{h}: {:?} {area:?} is at {name} {other:?}", head.title));
                }
            }
            assert!(places.rect.contains_rect(area), "{w}x{h}: off the page");
        }
    }
    wrong.dedup();
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// How far below its feet a buddy's picture has anything, and how large it is
/// painted: both against the size it is painted for, the worst of its ages.
fn reaches_down(species: banada_core::buddy::Species) -> f32 {
    use banada_core::buddy::{Buddy, Glow, Stage, Temper};
    let buddy = Buddy { species, glow: Glow::Violet, accent: Glow::Amber, temper: Temper::Nosy, aura: None };
    let mut most = 0.0f32;
    for stage in Stage::ALL {
        let d = kit::buddy::Dressed { stage, ..kit::buddy::Dressed::plain(buddy) };
        let side = kit::buddy3d::side(&d, 120.0);
        let (rgba, square) = kit::buddy3d::picture(&d, side, false, None).expect("a picture");
        let row = rgba.as_chunks::<4>().0.iter().rposition(|p| p[3] > 127).expect("painted") / side as usize;
        // The square stands in the middle; its feet are 104 of 120 down it.
        let feet = (side as f32 - square) / 2.0 + square * 104.0 / 120.0;
        let grown = 0.65 + 0.35 * d.relative_size().min(1.0);
        most = most.max((row as f32 + 1.0 - feet) / square * (0.92 / kit::buddy3d::tall(&d)).min(1.0) * grown);
    }
    most
}

#[test]
fn a_buddys_name_and_cards_stand_clear_of_its_picture() {
    let worst = banada_core::buddy::Species::ALL.iter().map(|&s| reaches_down(s)).fold(0.0f32, f32::max);
    for (w, h) in PAGES {
        let p = at(w, h);
        for i in 0..6 {
            let (picture, name) = (p.seat_picture(i), p.seat_name(i));
            let (foot, size) = p.poker_painted(picture);
            let lowest = foot.y + worst * size;
            // The far edge's names are a hand of cards further down.
            assert!(lowest + 1.0 <= name.top(), "{w}x{h} place {i}: {lowest} on a name at {}", name.top());
            for open in [false, true] {
                let cards = p.seat_cards(i, open);
                let beside = cards[0].left() > picture.right() || cards[1].right() < picture.left();
                assert!(beside || lowest + 1.0 <= cards[0].top(), "{w}x{h} place {i}: {lowest} on cards at {} (open: {open})", cards[0].top());
            }
        }
    }
}

/// At 1600x960 its feet stood on the line round the felt.
#[test]
fn your_buddys_feet_stand_clear_of_the_felts_edge() {
    let worst = banada_core::buddy::Species::ALL.iter().map(|&s| reaches_down(s)).fold(0.0f32, f32::max);
    for (w, h) in PAGES.into_iter().chain([(1600.0, 924.0), (1600.0, 960.0)]) {
        let p = at(w, h);
        let (foot, size) = p.poker_painted(p.my_picture());
        let edge = p.cy + p.ry - p.rim;
        assert!(foot.y + worst * size + p.pick(10.0, 7.0) <= edge, "{w}x{h}: {} on the edge at {edge}", foot.y + worst * size);
    }
}

#[test]
fn his_long_lines_end_above_the_card_box_and_clear_of_the_purse() {
    use crate::shell::games::full_table::{labels, shoe};
    let lines = [
        "Bets go to the pot. Best hand wins.",
        "Leave this game? You finish last.",
        "Leave? Your seat plays by itself.",
        "NorthernL\u{2026} raised. 2,000 to stay in.",
        "I\u{2019}d fold. Too dear for that hand.",
        "Blinds go up. Bigger chips, too.",
    ];
    let ctx = egui::Context::default();
    kit::setup(&ctx);
    for (w, h) in pages() {
        for line in lines {
            let places = at(w, h);
            let mut scene = Scene::default();
            let input = egui::RawInput { screen_rect: Some(places.rect), ..Default::default() };
            let mut out = ctx.run_ui(input, |ui| {
                scene.begin(0.0, false, &values(20));
                labels::bubble(ui, &places, &mut scene, line);
            });
            let painted: Vec<Rect> = out.shapes.iter().map(|s| s.shape.visual_bounding_rect()).filter(|r| r.is_positive()).collect();
            out.textures_delta.clear();
            let bubble = painted.into_iter().fold(Rect::NOTHING, Rect::union);
            assert!(places.rect.contains_rect(bubble.shrink(1.0)), "{w}x{h}: {line} off the page");
            assert!(bubble.bottom() <= places.at(pos2(0.0, shoe::top(&places))).y + 1.0, "{w}x{h}: {line} on the box");
            // Under the purse, or on the small table beside it.
            let under = bubble.top() >= places.at(places.purse).y + places.len(places.pick(14.0, 12.0)) - 1.0;
            let beside = places.small && bubble.right() <= places.rect.right() - places.len(110.0) && bubble.top() >= places.at(pos2(0.0, 44.0)).y - 1.0;
            assert!(under || beside, "{w}x{h}: {line} in the purse");
        }
    }
}

/// What leaving costs is said on the felt: not on the table's edge, nor on a
/// key, a card or your buddy.
#[test]
fn what_leaving_costs_stands_on_the_felt() {
    for (w, h) in pages() {
        let p = at(w, h);
        let words = Rect::from_center_size(p.leave_note(), vec2(p.move_keys()[2].width() + 30.0, p.pick(16.0, 15.0)));
        assert!(words.bottom() < p.cy + p.ry - p.rim && words.right() < p.cx + p.rx, "{w}x{h}: on the edge");
        let [_, _, leave] = p.move_keys();
        for (what, there) in [("the key", leave), ("a card", p.my_card(1)), ("your buddy", p.my_picture()), ("the blinds", p.print_box())] {
            assert!(!words.intersects(there), "{w}x{h}: {words:?} on {what} {there:?}");
        }
    }
}

/// A shared card that counts rises towards the card box, and so do a buddy's
/// cards when they open.
#[test]
fn the_card_box_touches_no_card_that_rises() {
    use crate::shell::games::full_table::shoe;
    for (w, h) in pages() {
        let places = at(w, h);
        let corners: Vec<Pos2> = shoe::corners(&places).collect();
        // Everything on the lines between its corners is all of its outline.
        let far = |rect: Rect| {
            let lines = corners.iter().flat_map(|&a| corners.iter().map(move |&b| (a, b)));
            lines.flat_map(|(a, b)| (0..=20).map(move |t| a.lerp(b, t as f32 / 20.0))).map(|p| rect.distance_to_pos(p)).fold(f32::INFINITY, f32::min)
        };
        let least = places.pick(8.0, 6.0);
        for k in 0..5 {
            let gap = far(places.board_card(k).translate(vec2(0.0, -places.board_rise())));
            assert!(gap >= least, "{w}x{h}: the box is {gap} from shared card {k}");
        }
        for i in 0..5 {
            for card in places.seat_cards(i, true) {
                let gap = far(card);
                assert!(gap >= least, "{w}x{h}: the box is {gap} from a card at {i}");
            }
        }
    }
}

/// What a friend calls out covers no words, number, card or bet of anybody else's.
#[test]
fn what_friends_say_covers_nothing() {
    use crate::shell::games::full_table::labels;
    let ctx = egui::Context::default();
    kit::setup(&ctx);
    let mut wrong = Vec::new();
    for (w, h) in pages().chain([(830.0, 660.0), (1000.0, 1400.0), (1280.0, 800.0), (1720.0, 1300.0)]) {
        let places = at(w, h);
        let mut all = things(&places, &[0, 1, 2, 3, 4], false);
        // A picture has air round its edge.
        all.iter_mut().filter(|t| t.0 == "me").for_each(|t| t.1 = t.1.shrink(4.0));
        all.extend((0..5).map(|k| (format!("buddy {k}"), places.seat_picture(k).shrink(places.pick(6.0, 4.0)))));
        all.extend((0..5).map(Some).chain([None]).map(|k| (format!("dealer button {k:?}"), places.puck(k))));
        let emotes = ["Hooray!", "Oh!", "Ha ha", "Oh no", "Clap. Clap.", "Phew..."];
        for says in emotes.into_iter().chain(crate::shell::games::holdem::lines::all()) {
            // All at once, and you too (5).
            let mut said: Vec<Rect> = Vec::new();
            for i in 0..6 {
                // Yours first, as the table puts them.
                let i = (i + 5) % 6;
                // Your own buddy has only a few words.
                let says = if i == 5 && !emotes.contains(&says) { "Next time" } else { says };
                let at = (i < 5).then_some(i);
                // Solo's buddies seldom speak at once: only yours does too.
                if !emotes.contains(&says) {
                    said.truncate(1);
                }
                let mut scene = Scene::default();
                let input = egui::RawInput { screen_rect: Some(places.rect), ..Default::default() };
                let mut out = ctx.run_ui(input, |ui| {
                    scene.begin(0.0, false, &values(20));
                    let units: Vec<Rect> = said.iter().map(|r| Rect::from_min_max(places.unit(r.min), places.unit(r.max))).collect();
                    let put = places.chat_box(at, &labels::chat_sizes(ui, &places, says), &units);
                    labels::chat_bubble(ui, &places, &mut scene, put, says);
                });
                let bubble = out.shapes.iter().map(|s| s.shape.visual_bounding_rect()).filter(|r| r.is_positive()).fold(Rect::NOTHING, Rect::union).shrink(1.0);
                out.textures_delta.clear();
                let others = said.iter().enumerate().map(|(k, r)| (format!("words {k}"), *r));
                for (name, r) in all.iter().map(|(n, r)| (n.clone(), places.area(*r))).chain(others) {
                    let both = r.intersect(bubble);
                    if both.width() > 0.5 && both.height() > 0.5 {
                        wrong.push(format!("{w}x{h}: {says} of place {i} on {name} by {:?}", both.size()));
                    }
                }
                let felt = (places.at(pos2(places.cx - places.rx, 0.0)).x, places.at(pos2(places.cx + places.rx, 0.0)).x);
                if bubble.left() < felt.0 + places.len(4.0) || bubble.right() > felt.1 - places.len(4.0) {
                    wrong.push(format!("{w}x{h}: {says} of place {i} on the felt's edge: {bubble:?}, {felt:?}"));
                }
                said.push(bubble);
            }
        }
    }
    assert!(wrong.is_empty(), "{} times\n{}", wrong.len(), wrong.join("\n"));
}

/// The dealer button lies on nothing, at your place or a buddy's.
#[test]
fn the_dealer_button_lies_on_nothing() {
    let mut wrong = Vec::new();
    for (w, h) in pages().chain([(830.0, 660.0), (1000.0, 1400.0), (1720.0, 1300.0)]) {
        let p = at(w, h);
        for seat in [None, Some(0), Some(1), Some(2), Some(3), Some(4)] {
            let puck = p.puck(seat);
            let mut all = things(&p, &[0, 1, 2, 3, 4], false);
            all.push(("seconds".into(), p.my_seconds()));
            for (name, thing) in all {
                // A ring is round: its box's corners are free.
                let on = if name == "ring" {
                    let (off, half) = (puck.center() - thing.center(), thing.size() / 2.0 + Vec2::splat(puck.width() / 2.0 + 2.0));
                    vec2(off.x / half.x, off.y / half.y).length() < 1.0
                } else if name.ends_with("name") {
                    // The chips under a name are a short number.
                    let line = thing.top() + p.pick(18.0, 15.0);
                    let chips = Rect::from_min_max(pos2(thing.center().x - p.pick(26.0, 22.0), line), pos2(thing.center().x + p.pick(26.0, 22.0), thing.bottom()));
                    puck.intersects(thing.with_max_y(line)) || puck.intersects(chips)
                } else {
                    puck.expand(2.0).intersects(thing)
                };
                if on {
                    wrong.push(format!("{w}x{h} place {seat:?}: {puck:?} on {name} {thing:?}"));
                }
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// Beside a buddy the open cards leave room for a tail, and what is said over
/// it stays on the felt.
#[test]
fn a_buddy_at_the_side_has_room_round_it() {
    for (w, h) in pages() {
        let p = at(w, h);
        for i in 0..5 {
            let (picture, cards) = (p.seat_picture(i), p.seat_cards(i, true));
            let pair = cards[0].union(cards[1]);
            if (pair.center().x - picture.center().x).abs() > 1.0 {
                let gap = (picture.left() - pair.right()).max(pair.left() - picture.right());
                assert!(gap >= p.pick(8.0, 6.0) - 0.1, "{w}x{h} place {i}: {gap}");
                let half = p.seat_note_wide(i) / 2.0;
                assert!((picture.center().x - p.cx).abs() + half <= p.rx - 5.9, "{w}x{h} place {i}: words on the rim");
                assert!(half >= 26.0, "{w}x{h} place {i}: {half}");
            }
        }
    }
}

/// Words that are small on the big table are drawn on the small one before
/// they are too small to read.
#[test]
fn the_big_table_is_never_drawn_small() {
    for (w, h) in PAGES {
        let p = at(w, h);
        assert!(p.small || p.s >= 0.9, "{w}x{h}: {}", p.s);
    }
    assert!(at(1366.0, 732.0).small);
}

/// A pot won with everything in it went up to the purse, whose shells have
/// nothing to do with this table: an empty stack had no place.
#[test]
fn winnings_come_to_your_felt_even_when_your_stack_is_empty() {
    for (w, h) in pages() {
        drawn(w, h, |_, p, scene| {
            let at = p.spot_at(scene.poker_home(p));
            let own = p.own();
            assert!(own.felt.into_iter().flatten().any(|r| r.contains(at)), "{w}x{h}: {at:?}");
        });
    }
}

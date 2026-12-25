use banada_ui as kit;
use eframe::egui::{self, pos2, vec2, Event, Pos2, Rect, Vec2};

use super::*;
use crate::shell::games::full_table::{
    places::{Place, Spot},
    rack::{self, letter, PokerKey, SmallKey},
    spot::{self, Clock, Inside, YourRing},
    Scene,
};

const PAGES: [(f32, f32); 8] = [(960.0, 660.0), (1024.0, 768.0), (1366.0, 768.0), (1240.0, 1000.0), (700.0, 1100.0), (1080.0, 1920.0), (1920.0, 1080.0), (3440.0, 1440.0)];

fn at(w: f32, h: f32) -> Places {
    Places::poker(Rect::from_min_size(pos2(7.0, 30.0), vec2(w, h)))
}

fn close(what: &str, got: &[f32], drawn: &[f32]) {
    assert!(got.len() == drawn.len() && got.iter().zip(drawn).all(|(a, b)| (a - b).abs() < 0.01), "{what}: {got:?} is not {drawn:?}");
}

/// What `layout()` of the drawing says, in node.
#[test]
fn the_layout_is_the_drawings() {
    let p = at(1366.0, 768.0);
    let o = p.own();
    assert!(!p.small && !o.tall && p.long);
    close("page", &[p.s, p.vw, p.vh, p.cx, p.rx, p.e], &[0.853333, 1600.7813, 900.0, 800.3906, 748.3906, 0.0]);
    close("room", &[p.yb, p.rim, p.arch, p.arch_h, p.wal, p.cy, p.ry], &[228.0, 24.0, 150.0, 170.0, 0.56, 262.0, 626.0]);
    close("middle", &[o.board, o.bw, o.bgap, o.pot, o.pot_d, o.head], &[256.0, 80.0, 11.0, 424.0, 64.0, 388.0]);
    close("yours", &[o.mine, o.cw, o.cgap, o.ring.x, o.ring.y, o.r, p.rack, o.d, o.gap, o.lo, o.lo_h], &[480.0, 100.0, 10.0, 604.3906, 536.0, 48.0, 708.0, 72.0, 92.0, 792.0, 54.0]);
    close("round", &[o.hands.x, o.hands.y, o.print.x, o.print.y, o.me.x, o.me.y, o.side[0], o.side[1]], &[996.3906, 554.0, 1340.3906, 682.0, 1340.3906, 856.0, 568.0, 535.0]);
    let felt: Vec<f32> = o.felt.into_iter().flatten().flat_map(|r| [r.min.x, r.max.x, r.min.y, r.max.y]).collect();
    close("felt", &felt, &[60.0, 538.3906, 522.0, 634.0, 60.0, 422.3906, 522.0, 856.0]);
    close("felt chip", &[o.felt_d], &[53.0]);

    let p = at(700.0, 1100.0);
    let o = p.own();
    assert!(p.small && o.tall);
    close("page", &[p.s, p.vw, p.vh, p.cx, p.rx, p.e], &[1.166667, 600.0, 942.8571, 300.0, 272.0, 8.2857]);
    close("room", &[p.yb, p.rim, p.arch, p.arch_h, p.wal, p.cy, p.ry], &[158.2857, 15.0, 96.0, 108.0, 0.36, 182.2857, 752.5714]);
    close("middle", &[o.board, o.bw, o.bgap, o.pot, o.pot_d, o.head], &[188.2857, 56.0, 7.0, 368.2286, 44.0, 304.0857]);
    close("yours", &[o.mine, o.cw, o.cgap, o.ring.x, o.ring.y, o.r, p.rack, o.d, o.gap, o.lo, o.lo_h], &[464.8571, 72.0, 6.0, 158.0, 516.8571, 33.0, 766.3714, 47.0, 60.0, 837.6571, 40.0]);
    close("round", &[o.hands.x, o.hands.y, o.print.x, o.print.y, o.me.x, o.me.y, o.side[0], o.side[1]], &[430.0, 336.2286, 350.0, 629.2857, 518.0, 705.5714, 408.5714, 561.5143]);
    let felt: Vec<f32> = o.felt.into_iter().flatten().flat_map(|r| [r.min.x, r.max.x, r.min.y, r.max.y]).collect();
    close("felt", &felt, &[36.0, 115.0, 539.2, 632.3714, 36.0, 200.0, 632.3714, 672.3714, 36.0, 264.0, 672.3714, 714.3714]);
    close("felt chip", &[o.felt_d], &[38.0]);
}

/// What `place()` of the drawing says: buddy, name, cards, bet, puck, chat.
#[test]
fn the_places_are_the_drawings() {
    let drawn: [(f32, f32, [[f32; 13]; 5]); 2] = [
        (1366.0, 768.0, [
            [152.8459, 224.0, 152.8459, 334.0, 152.8459, 246.0, 152.8459, 404.0, 100.8459, 404.0, 152.8459, 442.0, 23.0],
            [386.6252, 224.0, 386.6252, 334.0, 386.6252, 246.0, 386.6252, 404.0, 334.6252, 404.0, 386.6252, 442.0, 23.0],
            [1214.1561, 224.0, 1214.1561, 334.0, 1214.1561, 246.0, 1214.1561, 404.0, 1162.1561, 404.0, 1214.1561, 442.0, 23.0],
            [1447.9353, 224.0, 1447.9353, 334.0, 1447.9353, 246.0, 1447.9353, 404.0, 1395.9353, 404.0, 1447.9353, 442.0, 23.0],
            [1490.7813, 568.0, 1490.7813, 574.0, 1360.7813, 498.0, 1360.7813, 634.0, 1308.7813, 634.0, 1360.7813, 672.0, 12.0],
        ]),
        (700.0, 1100.0, [
            [66.0, 408.5714, 66.0, 412.5714, 136.0, 361.5714, 136.0, 446.5714, 99.0, 446.5714, 114.0, 325.5714, 8.0],
            [80.0, 156.2857, 80.0, 229.2857, 80.0, 169.2857, 80.0, 280.2857, 43.0, 280.2857, 80.0, 307.2857, 13.0],
            [520.0, 156.2857, 520.0, 229.2857, 520.0, 169.2857, 520.0, 280.2857, 483.0, 280.2857, 520.0, 307.2857, 13.0],
            [534.0, 408.5714, 534.0, 412.5714, 464.0, 361.5714, 464.0, 446.5714, 427.0, 446.5714, 486.0, 325.5714, 8.0],
            [534.0, 561.5143, 534.0, 565.5143, 464.0, 514.5143, 464.0, 599.5143, 427.0, 599.5143, 486.0, 478.5143, 8.0],
        ]),
    ];
    for (w, h, seats) in drawn {
        let p = at(w, h);
        for (i, want) in seats.iter().enumerate() {
            let s = p.poker_seat(i);
            let got = [s.buddy.x, s.buddy.y, s.name.x, s.name.y, s.cards.x, s.cards.y, s.bet.x, s.bet.y, s.puck.x, s.puck.y, s.chat.x, s.chat.y, s.lift];
            close(&format!("{w}x{h} place {i}"), &got, want);
            assert_eq!(s.above, p.own().tall && matches!(i, 0 | 3 | 4));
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
        let mut list: Vec<(String, Rect)> = (0..3).map(|k| (format!("choice {k}"), p.choice_key(k))).collect();
        list.push(("deal".into(), p.coral()));
        list.push(("print".into(), p.print_box()));
        assert_eq!(apart(&p, &list), Vec::<String>::new());
    }
}

#[test]
fn chips_have_their_named_places_and_their_worth() {
    assert_eq!(values(80), [5, 10, 25, 50, 100]);
    assert_eq!(values(100), [50, 100, 250, 500, 1000]);
    let p = at(1366.0, 768.0);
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
            let look = YourRing { name: "Your bet", inside: Inside::InPot("40"), turn: true, building: true, enabled: true, clock };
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

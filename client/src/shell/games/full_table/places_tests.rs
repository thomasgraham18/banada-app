use eframe::egui::{pos2, Rect};

use super::*;

fn rooms() -> impl Iterator<Item = Places> {
    let pages = [(940.0, 610.0), (960.0, 620.0), (1010.0, 764.0), (1660.0, 1044.0), (1920.0, 1080.0), (2560.0, 1400.0), (3440.0, 1440.0)];
    let grid = [700.0, 830.0, 1000.0, 1300.0, 1920.0, 2560.0, 3300.0].into_iter().flat_map(|w| [560.0, 660.0, 850.0, 1100.0, 1400.0].into_iter().map(move |h| (w, h)));
    pages.into_iter().chain(grid).map(|(w, h)| Places::long(Rect::from_min_size(pos2(7.0, 30.0), vec2(w, h))))
}

fn apart(what: &str, p: &Places, things: &[(String, Rect)]) {
    let page = p.page().expand(0.5);
    for (i, (name, a)) in things.iter().enumerate() {
        assert!(page.contains_rect(*a), "{what}, {}x{}: {name} {a:?} leaves the page {page:?}", p.rect.width(), p.rect.height());
        for (other, b) in &things[i + 1..] {
            let both = a.intersect(*b);
            assert!(!(both.width() > 0.5 && both.height() > 0.5), "{what}, {}x{}: {name} {a:?} and {other} {b:?} overlap", p.rect.width(), p.rect.height());
        }
    }
}

/// A pile's chips: its box, without its shadow's edge.
fn chips_at(p: &Places, at: Pos2, width: Width) -> Rect {
    let d = p.width(width);
    Rect::from_min_max(pos2(at.x - d / 2.0, at.y - d * 0.4), pos2(at.x + d / 2.0, at.y + d * 0.42))
}

#[test]
fn the_layout_is_the_drawings() {
    let p = Places::long(Rect::from_min_size(Pos2::ZERO, vec2(1920.0, 1080.0)));
    assert!(!p.small && p.long);
    assert!(p.s == 1.2 && (p.vw - 1600.0).abs() < 0.01 && (p.vh - 900.0).abs() < 0.01 && p.e.abs() < 0.01);
    for (got, drawn) in [(p.yb, 228.0), (p.rx, 748.0), (p.cy, 262.0), (p.ry, 626.0), (p.spot, 612.0), (p.act, 790.0), (p.rack, 718.0)] {
        assert!((got - drawn).abs() < 0.01, "{got} {drawn}");
    }
    let p = Places::long(Rect::from_min_size(Pos2::ZERO, vec2(960.0, 620.0)));
    assert!(p.small && p.s == 1.0);
    assert_eq!((p.cx, p.yb, p.rx, p.spot, p.ring(Place::Left).x), (480.0, 146.0, 452.0, 405.0, 248.0));
    // High and narrow or wide: never more than 1.4 points a unit.
    assert_eq!(Places::long(Rect::from_min_size(Pos2::ZERO, vec2(3440.0, 1440.0))).s, 1.4);
}

#[test]
fn betting_at_one_to_three_places_keeps_everything_apart_and_on_the_page() {
    for p in rooms() {
        for count in 1..=3 {
            let places: &[Place] = match count {
                1 => &[Place::Middle],
                2 => &[Place::Left, Place::Middle],
                _ => &Place::ALL,
            };
            let mut things = Vec::new();
            for (i, r) in p.rack_buttons().into_iter().enumerate() {
                things.push((format!("button {i}"), r));
            }
            for i in 0..p.chips {
                things.push((format!("chip {i}"), Rect::from_center_size(p.rack_chip(i), Vec2::splat(p.rack_d))));
            }
            things.push(("coral".into(), p.coral()));
            things.push(("clock".into(), p.bet_clock()));
            for &place in places {
                let c = p.ring(place);
                things.push((format!("{place:?} ring"), Rect::from_center_size(c, vec2(2.0 * p.r, 2.0 * p.r * FLAT))));
                for i in 0..3 {
                    things.push((format!("{place:?} tab {i}"), Rect::from_center_size(p.tab(place, i), vec2(p.r * 0.7, p.r * 0.4))));
                }
            }
            apart(&format!("betting at {count}"), &p, &things);
        }
    }
}

#[test]
fn hands_of_one_to_six_keep_apart_and_on_the_page() {
    // A hand split to three or four beside another place's bet can lay its
    // outer cards over that one's, as in the drawing: not listed here.
    let tables: [&[usize]; 8] = [&[1], &[1, 1], &[1, 1, 1], &[1, 1, 1, 1], &[2, 1, 0], &[2, 1, 1, 0], &[2, 2, 1, 1, 0, 0], &[2, 2, 1]];
    for p in rooms() {
        for spots in tables {
            let cards = if spots.len() == 1 { 6 } else { 3 };
            let mut things = Vec::new();
            for hand in 0..spots.len() {
                let at = HandAt::of(spots, hand);
                let fan = (0..cards).map(|i| p.card(at, cards, i)).reduce(|a, b| a.union(b)).unwrap();
                things.push((format!("hand {hand} cards"), fan));
                things.push((format!("hand {hand} chips"), chips_at(&p, p.spot_at(Spot::Hand(at)), Width::BET)));
            }
            let dealer = (0..5).map(|i| p.dealer_card(5, i)).reduce(|a, b| a.union(b)).unwrap();
            things.push(("dealer".into(), dealer));
            for (i, r) in p.moves(&[Move::Double, Move::Hit, Move::Stand, Move::Split, Move::Surrender]).into_iter().enumerate() {
                things.push((format!("move {i}"), r));
            }
            apart(&format!("{spots:?}"), &p, &things);
        }
    }
}

/// Splits beside other places: up to six hands, no card or bet on another's,
/// none off the table (#4, #7, #9, #13).
#[test]
fn split_hands_beside_other_places_keep_apart_and_on_the_table() {
    let tables: [&[usize]; 8] = [&[1, 1, 0], &[2, 1, 1], &[1, 1, 1, 0], &[2, 1, 1, 1, 0], &[1, 1, 1, 1, 0, 0], &[2, 1, 1, 1, 1, 0], &[2, 2, 2, 2, 1, 0], &[2, 1, 0, 0, 0, 0]];
    for p in rooms() {
        for spots in tables {
            for cards in [2, 3, 6] {
                let mut things = Vec::new();
                for hand in 0..spots.len() {
                    let at = HandAt::of(spots, hand);
                    let fan = (0..cards).map(|i| p.card(at, cards, i)).reduce(|a, b| a.union(b)).unwrap();
                    assert!(fan.left() >= p.cx - p.rx && fan.right() <= p.cx + p.rx, "{spots:?} {cards}: {fan:?}");
                    let chips = chips_at(&p, p.spot_at(Spot::Hand(at)), Width::BET);
                    assert!(chips.left() >= p.cx - p.rx + p.rim && chips.right() <= p.cx + p.rx - p.rim, "{spots:?}: {chips:?}");
                    things.push((format!("hand {hand} cards"), fan));
                    things.push((format!("hand {hand} chips"), chips));
                }
                apart(&format!("{spots:?} {cards}"), &p, &things);
            }
        }
    }
}

/// In a packed row every hand's cards are one size, and up to five of them
/// each show their number whole.
#[test]
fn a_packed_row_has_one_card_size_and_shows_every_number() {
    for p in rooms() {
        for spots in [&[2, 1, 1, 0][..], &[2, 1, 1, 1, 1, 0]] {
            let fans: Vec<_> = (0..spots.len()).flat_map(|h| (2..=5).map(move |n| (h, n))).map(|(h, n)| p.hand_fan(HandAt::of(spots, h), n)).collect();
            for fan in &fans {
                assert!((fan.w - fans[0].w).abs() < 0.01, "{spots:?}: {} and {}", fan.w, fans[0].w);
                assert!(fan.step >= fan.w * 0.55, "{spots:?}: {} of {}", fan.step, fan.w);
            }
        }
        // Shorter hands are given bigger cards, still whole and still apart.
        for spots in [&[2, 1, 1, 0][..], &[2, 2, 1, 1, 0, 0]] {
            let size = |longest: u8| {
                let p = Places { longest, ..p };
                let fans: Vec<_> = (0..spots.len()).map(|h| p.hand_fan(HandAt::of(spots, h), usize::from(longest))).collect();
                for pair in fans.windows(2) {
                    assert!(pair[0].rect(usize::from(longest) - 1).right() < pair[1].rect(0).left(), "{spots:?}, {longest} cards");
                }
                assert!(fans.iter().all(|fan| fan.step >= fan.w * 0.55), "{spots:?}, {longest} cards");
                fans[0].w
            };
            assert!(size(3) > size(4) && size(4) > size(5), "{spots:?}");
            assert!((Places { longest: 2, ..p }.hand_fan(HandAt::of(spots, 0), 2).w - size(3)).abs() < 0.01);
        }
    }
}

/// The tall stack stays beside hands that keep clear of it and falls back
/// when a split row reaches it, at any size.
#[test]
fn a_split_row_that_reaches_the_stack_moves_it() {
    for p in rooms() {
        let row = |spots: &[usize]| (0..spots.len()).map(|i| HandAt::of(spots, i)).collect::<Vec<_>>();
        assert!(p.leaves_the_column(&row(&[1])), "{:?}", p.hand_fan(HandAt::ALONE, 6).x0);
        assert!(!p.leaves_the_column(&row(&[1, 1, 1, 1, 1])), "five from the middle reach it");
        // What it says is clear is clear.
        for spots in [&[1][..], &[1, 1], &[1, 1, 1], &[1, 1, 1, 1], &[2, 1], &[2, 2, 1]] {
            let at = row(spots);
            if p.leaves_the_column(&at) {
                let edge = p.tall_stack().1 + 12.0;
                assert!(at.iter().all(|&a| (0..6).all(|i| p.card(a, 6, i).left() > edge)), "{spots:?}");
            }
        }
    }
}

/// The box a held chip lights for a tip lies beside his window, not over him.
#[test]
fn the_tip_box_is_not_over_the_walrus() {
    for p in rooms() {
        assert!(p.tip().right() + 8.0 < p.cx - p.arch * 0.6, "{:?}", p.tip());
    }
}

/// Whatever can be used, the keys over Hit and Stand stand joined in the
/// middle: no hole where one that can't be used would be.
#[test]
fn the_keys_that_are_shown_touch_and_are_centred() {
    for p in rooms() {
        let can = [Move::Double, Move::Hit, Move::Stand, Move::Split, Move::Surrender];
        let gap = p.pick(11.0, 9.0);
        for pick in 0..32_u32 {
            let some: Vec<Move> = can.iter().enumerate().filter(|(i, _)| pick & (1 << i) != 0).map(|(_, &m)| m).collect();
            let at = p.moves(&some);
            let (big, small): (Vec<_>, Vec<_>) = some.iter().zip(&at).partition(|(m, _)| m.big());
            for (m, r) in big {
                assert_eq!(*r, p.moves(&[*m])[0], "{m:?} moved among {some:?}");
            }
            let Some(all) = small.iter().map(|(_, r)| **r).reduce(Rect::union) else { continue };
            assert!((all.center().x - p.cx).abs() < 0.01, "{some:?} is off the middle");
            for pair in small.windows(2) {
                assert!((pair[1].1.left() - pair[0].1.right() - gap).abs() < 0.01, "a hole among {some:?}");
            }
            assert!(all.bottom() <= p.moves(&[Move::Hit])[0].top(), "{some:?}");
        }
    }
}

#[test]
fn friends_sit_round_the_table_and_on_the_page() {
    for p in rooms() {
        let mut things = Vec::new();
        for i in 0..4 {
            let (foot, b) = p.seat_buddy(i);
            things.push((format!("buddy {i}"), Rect::from_min_size(pos2(foot.x - b * 0.4, foot.y - b), vec2(b * 0.8, b))));
        }
        things.push(("coral".into(), p.coral()));
        let (foot, b) = p.me(true);
        things.push(("me".into(), Rect::from_min_size(pos2(foot.x - b * 0.4, foot.y - b), vec2(b * 0.8, b))));
        apart("friends", &p, &things);
    }
}

#[test]
fn what_is_written_at_the_top_keeps_clear_of_his_cards() {
    for p in rooms() {
        let dealer = p.dealer_fan(4);
        for i in 0..4 {
            assert!(!p.ask().intersects(dealer.rect(i)) && !p.log().shrink2(vec2(20.0, 0.0)).intersects(dealer.rect(i)), "{}x{}", p.rect.width(), p.rect.height());
        }
        assert!(p.ask().right() <= p.cx && p.bubble().0.x >= p.cx);
    }
}

/// The app's own room at the six window sizes it is checked at, and the tall
/// half-screen one.
fn windows() -> impl Iterator<Item = (bool, Places)> {
    let sizes = [(960.0, 660.0), (1280.0, 720.0), (1366.0, 768.0), (1600.0, 900.0), (1920.0, 1080.0), (2560.0, 1440.0), (960.0, 1200.0), (830.0, 660.0), (1000.0, 1400.0), (1280.0, 800.0), (1720.0, 1300.0), (3440.0, 1440.0)];
    sizes.into_iter().flat_map(|(w, h): (f32, f32)| {
        let room = Rect::from_min_size(pos2(0.0, 36.0), vec2(w, h - 36.0));
        [(false, Places::long(room)), (true, Places::friends(room))]
    })
}

fn meet(a: Rect, b: Rect) -> bool {
    let both = a.intersect(b);
    both.width() > 0.5 && both.height() > 0.5
}

/// A hand's cards with the total on the last one's corner.
fn with_total(p: &Places, at: HandAt, n: usize) -> [Rect; 2] {
    let fan = p.hand_fan(at, n);
    let cards = (0..n).map(|i| fan.rect(i)).reduce(|a, b| a.union(b)).unwrap();
    let (w, h) = p.pick((44.0, 28.0), (36.0, 22.0));
    [cards, Rect::from_center_size(pos2(fan.x0 + fan.all() - p.pick(3.0, 2.0), fan.top + p.pick(2.0, 1.0)), vec2(w, h))]
}

#[test]
fn nothing_lies_on_the_card_box_the_rules_board_or_the_discard_tray() {
    let mut found = Vec::new();
    for (friends, p) in windows() {
        let size = format!("{}x{}{}", p.rect.width(), p.rect.height() + 36.0, if friends { " friends" } else { "" });
        let (shoe, board) = (crate::shell::games::full_table::shoe::bounds(&p), p.board_rect(friends));
        if meet(shoe, board) {
            found.push(format!("{size}: board {board:?} on box {shoe:?}"));
        }
        if !p.page().contains_rect(board) {
            found.push(format!("{size}: board {board:?} off the page"));
        }
        let tray = crate::shell::games::full_table::sweep::covered(&p);
        if friends {
            if meet(tray, board) {
                found.push(format!("{size}: tray {tray:?} on board {board:?}"));
            }
            // The far seats' hands and totals.
            for i in [1, 2] {
                let at = p.seat(i).cards;
                let (w, h) = p.pick((60.0, 70.0), (44.0, 50.0));
                let total = Rect::from_min_size(pos2(at.x - w / 2.0, at.y - p.pick(14.0, 11.0)), vec2(w + p.pick(18.0, 14.0), h));
                for (what, r) in [("board", board), ("box", shoe)] {
                    if meet(total, r) {
                        found.push(format!("{size}: seat {i} {total:?} on {what} {r:?}"));
                    }
                }
            }
        } else {
            // By the place each hand stands at: one alone, three places, a
            // split into four, and the left place split.
            let tables: [&[usize]; 5] = [&[1], &[0, 1, 2], &[1, 1, 1, 1], &[0, 0, 1, 2], &[0, 1, 2, 2]];
            for spots in tables {
                for (hand, cards) in (0..spots.len()).flat_map(|h| (2..=6).map(move |n| (h, n))) {
                    for r in with_total(&p, HandAt::of(spots, hand), cards) {
                        if meet(r, tray) {
                            found.push(format!("{size} {spots:?}: hand {hand} of {cards} cards {r:?} on the pile {tray:?}"));
                        }
                    }
                }
            }
            // The side bets of the place beside the board.
            for i in 0..3 {
                let tab = Rect::from_center_size(p.tab(Place::Right, i), vec2(p.r, p.r * 0.6));
                if meet(tab, board) {
                    found.push(format!("{size}: right tab {i} {tab:?} on board {board:?}"));
                }
            }
        }
    }
    assert!(found.is_empty(), "{}", found.join("\n"));
}

/// Nothing stands on the rim (the outline round the felt).
#[test]
fn buddies_and_their_names_stand_on_the_felt() {
    let mut found = Vec::new();
    for (friends, p) in windows() {
        let size = format!("{}x{}{}", p.rect.width(), p.rect.height() + 36.0, if friends { " friends" } else { "" });
        let edge = crate::shell::games::full_table::ice::long_outline(&p, -2.0, 0.0);
        let mut things = Vec::new();
        let (foot, b) = p.me(friends);
        // Tail and all.
        things.push(("you".to_owned(), Rect::from_min_max(pos2(foot.x - b * 0.65, foot.y - b), pos2(foot.x + b * 0.65, foot.y))));
        if friends {
            for i in 0..4 {
                // The buddy, and the name and what goes on under it.
                let (foot, b) = p.seat_buddy(i);
                let under = p.pick(40.0, 28.0);
                things.push((format!("friend {i}"), Rect::from_min_max(pos2(foot.x - b * 0.4, foot.y - b), pos2(foot.x + b * 0.4, foot.y + under))));
            }
        }
        for (name, r) in things {
            for c in [r.left_top(), r.right_top(), r.left_bottom(), r.right_bottom()] {
                if !crate::shell::games::full_table::spot::inside(&edge, c) {
                    found.push(format!("{size}: {name} {r:?} on the rim at {c:?}"));
                    break;
                }
            }
        }
    }
    assert!(found.is_empty(), "{}", found.join("\n"));
}

#[test]
fn the_react_button_keeps_clear_of_the_near_friend_and_the_keys() {
    // And at every size in between: it was a few units' matter.
    let sizes = (830..3500).step_by(10).flat_map(|w| (600..1500).step_by(20).map(move |h| (w as f32, h as f32)));
    let more = sizes.map(|(w, h)| (true, Places::friends(Rect::from_min_size(pos2(0.0, 36.0), vec2(w, h - 36.0)))));
    for (friends, p) in windows().chain(more) {
        if !friends || p.narrow() && p.tall() {
            continue;
        }
        let size = format!("{}x{}", p.rect.width(), p.rect.height() + 36.0);
        let (foot, b) = p.seat_buddy(0);
        let near = Rect::from_min_max(pos2(foot.x - b * 0.65, foot.y - b), pos2(foot.x + b * 0.65, foot.y));
        assert!(!meet(p.react(), near), "{size}: {:?} on {near:?}", p.react());
        for key in p.rack_buttons() {
            // A key's letter sits out past its corner: clear of that too, with air.
            let key = Rect::from_min_max(key.min - vec2(p.pick(10.0, 8.0), p.pick(8.0, 6.0)), key.max).expand(3.0);
            assert!(!meet(p.react(), key), "{size}: {:?} on {key:?}", p.react());
        }
    }
}

#[test]
fn no_buddy_stands_on_a_key() {
    let mut found = Vec::new();
    for (friends, p) in windows() {
        if !friends {
            continue;
        }
        let size = format!("{}x{}", p.rect.width(), p.rect.height() + 36.0);
        let mut buddies = vec![("you", p.me(true))];
        buddies.extend([("left friend", p.seat_buddy(0)), ("right friend", p.seat_buddy(3))]);
        let mut keys: Vec<(&str, Rect)> = ["Undo", "Clear", "x2", "Max"].into_iter().zip(p.rack_buttons()).collect();
        keys.push(("React", p.react()));
        for (who, (foot, b)) in &buddies {
            // Tail and all, with a little air.
            let stands = Rect::from_min_max(pos2(foot.x - b * 0.65, foot.y - b), pos2(foot.x + b * 0.65, foot.y)).expand(3.0);
            for (key, rect) in &keys {
                // A key's letter sits out past its corner.
                let letter = if *key == "React" { vec2(0.0, 0.0) } else { vec2(p.pick(10.0, 8.0), p.pick(8.0, 6.0)) };
                let rect = &Rect::from_min_max(rect.min - letter, rect.max);
                if meet(stands, *rect) {
                    found.push(format!("{size}: {who} {stands:?} on {key} {rect:?}"));
                }
            }
        }
    }
    assert!(found.is_empty(), "{}", found.join("\n"));
}

/// The tip button stands clear of the doorway's frame, at every size and
/// table.
#[test]
fn the_tip_button_keeps_clear_of_the_arch() {
    for w in (700..3500).step_by(10) {
        for h in (600..1500).step_by(20) {
            let room = Rect::from_min_size(pos2(0.0, 36.0), vec2(w as f32, h as f32 - 36.0));
            for p in [Places::long(room), Places::friends(room), Places::poker(room)] {
                let frame = p.cx - p.arch - p.pick(24.0, 15.0);
                assert!(p.tip().right() <= frame - 4.0, "{w}x{h}: {:?} against {frame}", p.tip());
                assert!(p.tip().left() >= p.cx - p.rx, "{w}x{h}: {:?} off the table", p.tip());
            }
        }
    }
}

/// Six split hands: no pile, lit edge and all, stands against the outermost bet.
#[test]
fn no_pile_stands_against_a_split_rows_first_bet() {
    for (w, h) in [(960.0, 625.0), (1280.0, 765.0), (1720.0, 1265.0), (1920.0, 1045.0)] {
        let p = Places::long(Rect::from_min_size(Pos2::ZERO, vec2(w, h)));
        for count in 4..=8u8 {
            let k = count.div_ceil(3);
            let at = HandAt { place: Place::Left, h: 0, k, places: 3, count, i: 0 };
            let ring = p.hand_ring(at);
            let near = ring.x - p.r - p.tall_stack().0;
            let kept = p.row_by_the_column(&[at]);
            assert!(near > 8.0 || kept.is_some_and(|r| r.contains(ring) && r.left() < ring.x - p.r - 8.0), "{w}x{h}, {count}: {near}");
        }
    }
}

/// #8 (Thomas; it came back once): three dealt hands, or even three cards in
/// each, don't put the printed rules away, and no hand's number touches them.
#[test]
fn three_ordinary_hands_leave_the_rules_board_up() {
    for (w, h) in [(960.0, 625.0), (960.0, 1265.0), (1280.0, 765.0), (1366.0, 733.0), (1720.0, 1265.0), (1920.0, 1045.0), (3440.0, 1405.0)] {
        let p = Places::long(Rect::from_min_size(Pos2::ZERO, vec2(w, h)));
        for n in [2, 3] {
            // With the number on each: a ten and more.
            let cards = [crate::games::blackjack::Card(9), crate::games::blackjack::Card(3), crate::games::blackjack::Card(2)];
            let hands: Vec<Rect> = (0..3)
                .flat_map(|i| {
                    let fan = p.hand_fan(HandAt::of(&[2, 1, 0], i), n);
                    [fan.rect_all(), crate::shell::games::full_table::labels::badge_room(&p, &fan, &cards[..n])]
                })
                .collect();
            let stands = p.board_clear(&hands);
            let board = stands.unwrap_or_else(|| panic!("{w}x{h}, {n} cards: no rules, {:?} beside {:?}, card box {:?}, felt from {} to {}", p.board_rect(false), &hands[..2], crate::shell::games::full_table::shoe::bounds(&p), p.yb, p.cx + p.rx));
            assert!(hands.iter().all(|h| !h.expand(7.0).intersects(board)), "{w}x{h}: {board:?} by {hands:?}");
            let (foot, size) = p.me(false);
            let me = Rect::from_min_max(foot - vec2(0.5 * size, size), foot + vec2(0.5 * size, 0.0));
            let keys = p.moves(&[Move::Double, Move::Split, Move::Surrender, Move::Hit, Move::Stand]);
            assert!(!me.intersects(board) && !keys.iter().any(|k| k.intersects(board)), "{w}x{h}: {board:?} on {me:?} or {keys:?}");
            for i in 0..3 {
                let ring = p.ring([Place::Left, Place::Middle, Place::Right][i]);
                assert!(!Rect::from_center_size(ring, Vec2::splat(2.0 * p.r)).intersects(board), "{w}x{h}: {board:?} on a bet");
            }
            assert!(board.width() >= 125.0 && board.right() <= p.cx + p.rx, "{w}x{h}: {board:?}");
            assert!(board.top() >= p.yb + 7.5, "{w}x{h}: {board:?} on the table's edge at {}", p.yb);
        }
    }
}

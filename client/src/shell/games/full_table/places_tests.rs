use eframe::egui::{pos2, Rect};

use super::*;

fn rooms() -> impl Iterator<Item = Places> {
    let pages = [
        (940.0, 610.0),
        (960.0, 620.0),
        (1010.0, 764.0),
        (1660.0, 1044.0),
        (1920.0, 1080.0),
        (2560.0, 1400.0),
        (3440.0, 1440.0),
    ];
    let grid = [700.0, 830.0, 1000.0, 1300.0, 1920.0, 2560.0, 3300.0]
        .into_iter()
        .flat_map(|w| {
            [560.0, 660.0, 850.0, 1100.0, 1400.0]
                .into_iter()
                .map(move |h| (w, h))
        });
    pages
        .into_iter()
        .chain(grid)
        .map(|(w, h)| Places::new(Rect::from_min_size(pos2(7.0, 30.0), vec2(w, h))))
}

fn apart(what: &str, p: &Places, things: &[(String, Rect)]) {
    let page = p.page().expand(0.5);
    for (i, (name, a)) in things.iter().enumerate() {
        assert!(
            page.contains_rect(*a),
            "{what}, {}x{}: {name} {a:?} leaves the page {page:?}",
            p.rect.width(),
            p.rect.height()
        );
        for (other, b) in &things[i + 1..] {
            let both = a.intersect(*b);
            assert!(
                !(both.width() > 0.5 && both.height() > 0.5),
                "{what}, {}x{}: {name} {a:?} and {other} {b:?} overlap",
                p.rect.width(),
                p.rect.height()
            );
        }
    }
}

/// A pile's chips: its box, without its shadow's edge.
fn chips_at(p: &Places, at: Pos2, width: Width) -> Rect {
    let d = p.width(width);
    Rect::from_min_max(
        pos2(at.x - d / 2.0, at.y - d * 0.4),
        pos2(at.x + d / 2.0, at.y + d * 0.42),
    )
}

#[test]
fn the_layout_is_the_drawings() {
    let p = Places::new(Rect::from_min_size(Pos2::ZERO, vec2(1920.0, 1080.0)));
    assert!(!p.small);
    assert!(
        p.s == 1.2
            && (p.vw - 1600.0).abs() < 0.01
            && (p.vh - 900.0).abs() < 0.01
            && p.e.abs() < 0.01
    );
    for (got, drawn) in [
        (p.yb, 262.0),
        (p.rx, 660.0),
        (p.cy, 302.0),
        (p.ry, 450.0),
        (p.spot, 657.0),
        (p.act, 808.0),
    ] {
        assert!((got - drawn).abs() < 0.01, "{got} {drawn}");
    }
    let p = Places::new(Rect::from_min_size(Pos2::ZERO, vec2(960.0, 620.0)));
    assert!(p.small && p.s == 1.0);
    assert_eq!(
        (p.cx, p.yb, p.rx, p.spot, p.ring(Place::Left).x),
        (480.0, 152.0, 398.0, 410.0, 290.0)
    );
    assert_eq!(p.vh, 620.0);
    // High and narrow or wide: never more than 1.4 points a unit.
    assert_eq!(
        Places::new(Rect::from_min_size(Pos2::ZERO, vec2(3440.0, 1440.0))).s,
        1.4
    );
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
            for i in 0..3 {
                things.push((
                    format!("chip {i}"),
                    Rect::from_center_size(p.rack_chip(i), Vec2::splat(p.rack_d)),
                ));
            }
            things.push(("coral".into(), p.coral()));
            things.push(("clock".into(), p.bet_clock()));
            for &place in places {
                let c = p.ring(place);
                things.push((
                    format!("{place:?} ring"),
                    Rect::from_center_size(c, vec2(2.0 * p.r, 2.0 * p.r * FLAT)),
                ));
                for i in 0..3 {
                    things.push((
                        format!("{place:?} tab {i}"),
                        Rect::from_center_size(p.tab(place, i), vec2(p.r * 0.9, p.r * 0.5)),
                    ));
                }
            }
            apart(&format!("betting at {count}"), &p, &things);
            // The tabs' own outlines clear the buttons over them.
            for place in [Place::Left, Place::Right] {
                let top = p.ring(place).y - 2.2 * p.r * FLAT;
                for b in p.rack_buttons() {
                    let x = p.ring(place).x;
                    let reach = 2.2 * p.r * 0.475f32.sin();
                    if b.right() > x - reach && b.left() < x + reach {
                        let dx = (b.left() - x).max(x - b.right()).max(0.0);
                        let edge = p.ring(place).y - FLAT * ((2.2 * p.r).powi(2) - dx * dx).sqrt();
                        assert!(
                            edge > b.bottom() - 0.5,
                            "{place:?}: tab top {edge} ({top}) under button {b:?}"
                        );
                    }
                }
            }
        }
    }
}

#[test]
fn hands_of_one_to_six_keep_apart_and_on_the_page() {
    for p in rooms() {
        for of in 1..=6 {
            let cards = if of == 1 { 6 } else { 4 };
            let mut things = Vec::new();
            for hand in 0..of {
                let fan = (0..cards)
                    .map(|i| p.card(hand, of, cards, i))
                    .reduce(|a, b| a.union(b))
                    .unwrap();
                things.push((format!("hand {hand} cards"), fan));
                let pile = p.spot_at(Spot::Hand {
                    hand: hand as u8,
                    of: of as u8,
                });
                things.push((
                    format!("hand {hand} chips"),
                    chips_at(&p, pile, Width::hand(of)),
                ));
            }
            let dealer = (0..5)
                .map(|i| p.dealer_card(5, i))
                .reduce(|a, b| a.union(b))
                .unwrap();
            things.push(("dealer".into(), dealer));
            for (i, r) in p
                .moves(&[
                    Move::Double,
                    Move::Hit,
                    Move::Stand,
                    Move::Split,
                    Move::Surrender,
                ])
                .into_iter()
                .enumerate()
            {
                things.push((format!("move {i}"), r));
            }
            apart(&format!("{of} hands"), &p, &things);
        }
    }
}

#[test]
fn the_side_chips_under_the_places_keep_apart() {
    for p in rooms() {
        // Hands at each place, of up to six, three side bets each.
        for split in [
            [1, 1, 0],
            [1, 1, 1],
            [2, 1, 1],
            [4, 1, 1],
            [2, 2, 2],
            [1, 4, 1],
            [2, 0, 0],
        ] {
            let of: u8 = split.iter().sum();
            let mut things = Vec::new();
            let mut from = 0;
            for hands in split.into_iter().filter(|&h| h > 0) {
                for slot in 0..3 {
                    let at = p.spot_at(Spot::SideUnder {
                        from,
                        hands,
                        of,
                        slot,
                        count: 3,
                    });
                    let d = p.width(Width::UNDER);
                    // Where columns are narrow the chips may touch, not hide each other.
                    things.push((
                        format!("side {from}.{slot}"),
                        Rect::from_center_size(
                            at,
                            vec2(
                                d.min(p.column(of.into()) * f32::from(hands) / 3.0) - 1.0,
                                d * 0.8,
                            ),
                        ),
                    ));
                }
                from += hands;
            }
            for hand in 0..of {
                let pile = p.spot_at(Spot::Hand { hand, of });
                things.push((
                    format!("hand {hand} chips"),
                    chips_at(&p, pile, Width::hand(of.into())),
                ));
            }
            // The words under them stay over the buttons.
            let tag = things[0].1.center().y
                + p.pick(26.0, 17.0) * p.width(Width::UNDER) / p.width(Width::SIDE)
                + p.pick(13.0, 11.5) * 1.25;
            assert!(
                tag <= p.act + 3.0,
                "{}x{} {split:?}: {tag} {}",
                p.rect.width(),
                p.rect.height(),
                p.act
            );
            apart(&format!("{split:?}"), &p, &things);
        }
        // One hand alone keeps the drawn row at its right.
        let side: Vec<_> = (0..3)
            .map(|slot| {
                (
                    format!("side {slot}"),
                    chips_at(&p, p.spot_at(Spot::SideRight { slot }), Width::SIDE),
                )
            })
            .collect();
        let mut things = side;
        things.push((
            "bet".into(),
            chips_at(&p, p.spot_at(Spot::Hand { hand: 0, of: 1 }), Width::BET),
        ));
        apart("one hand", &p, &things);
    }
}

#[test]
fn friends_sit_round_the_table_and_on_the_page() {
    for p in rooms() {
        let mut things = Vec::new();
        for i in 0..4 {
            let (foot, b) = p.seat_buddy(i);
            things.push((
                format!("buddy {i}"),
                Rect::from_min_size(pos2(foot.x - b * 0.4, foot.y - b), vec2(b * 0.8, b)),
            ));
            let cards = (0..5)
                .map(|k| p.seat_card(i, 5, k))
                .reduce(|a, b| a.union(b))
                .unwrap();
            things.push((format!("cards {i}"), cards));
            things.push((
                format!("chips {i}"),
                chips_at(&p, p.spot_at(Spot::Seat(i as u8)), Width::SEAT),
            ));
        }
        // Their own chips lie on their cards' lower edge, as drawn.
        things.retain(|t| !t.0.starts_with("chips"));
        things.push(("coral".into(), p.coral()));
        if let Some((foot, b)) = p.me(1) {
            things.push((
                "me".into(),
                Rect::from_min_size(pos2(foot.x - b * 0.4, foot.y - b), vec2(b * 0.8, b)),
            ));
        }
        apart("friends", &p, &things);
    }
}

#[test]
fn the_book_line_lies_between_his_cards_and_yours() {
    for p in rooms() {
        // One line, at its least readable size where the room is small.
        let tall = p.font(p.pick(17.0, 13.5)) * 1.2 / p.s;
        assert!(
            p.book >= p.dealer_card(2, 0).bottom() && p.book + tall <= p.mine_y + 0.5,
            "{}x{}: {} + {tall}",
            p.rect.width(),
            p.rect.height(),
            p.book
        );
    }
}

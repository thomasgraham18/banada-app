use eframe::egui::{
    self,
    PointerButton::{Middle, Primary, Secondary},
};

use super::*;

/// Blocks the whole island is made of.
const WHOLE: usize = 236;

fn whole() -> Isle {
    let mut isle = Isle::default();
    isle.build(1.0, 0.0, false);
    isle
}

fn blocks(isle: &Isle) -> usize {
    (0..N).flat_map(|y| (0..N).flat_map(move |x| (0..=TOP).map(move |z| (x, y, z)))).filter(|&c| isle.raw(c).is_some()).count()
}

fn take(isle: &mut Isle, kind: Kind) {
    let slot = ROW.iter().position(|r| r.0 == kind).unwrap();
    isle.choose(slot as isize, 0.0);
}

/// A point to click at to fill `cell` (`put`) or to hit it, found the way an
/// eye would: on what is drawn.
fn whereabouts(isle: &Isle, things: &[Thing], cell: Cell, put: bool) -> Option<Pos2> {
    let wanted = |p: Pos2| isle.target(p, things).is_some_and(|a| a.who.is_none() && if put { a.put == Some(cell) } else { a.dig() == Some(cell) });
    // No face that does it is farther from the cell than this.
    let near = Rect::from_center_size(top_of(cell) + vec2(0.0, CH / 2.0), vec2(3.0 * HW, 3.0 * CH)).intersect(BOX);
    let mut y = near.top();
    while y < near.bottom() {
        let mut x = near.left();
        while x < near.right() {
            let p = pos2(x, y);
            if wanted(p) && [vec2(2.0, 0.0), vec2(-2.0, 0.0), vec2(0.0, 2.0), vec2(0.0, -2.0)].into_iter().all(|d| wanted(p + d)) {
                return Some(p);
            }
            x += 3.0;
        }
        y += 3.0;
    }
    None
}

/// One press and let go.
fn click(isle: &mut Isle, button: PointerButton, p: Pos2, things: &[Thing]) -> Option<Heard> {
    let heard = isle.press(button, p, things, 1.0, false);
    isle.hold(None, |_| false, things, 1.0, false);
    heard
}

fn place(isle: &mut Isle, cell: Cell, kind: Kind) {
    take(isle, kind);
    let p = whereabouts(isle, &[], cell, true).unwrap_or_else(|| panic!("no way to {cell:?}"));
    assert!(click(isle, Secondary, p, &[]).is_some(), "{cell:?}");
}

fn standing(x: usize, y: usize) -> Vec<Thing> {
    vec![Thing { who: "Jo".into(), spot: Spot::new(x, y, 92.0, 100.0), model: None }]
}

#[test]
fn built_from_the_middle_out_and_the_bottom_up() {
    assert_eq!(ORDER.len(), WHOLE);
    assert_eq!(ORDER[0], (6, 6, 0));
    for (i, &(x, y, z)) in ORDER.iter().enumerate().filter(|(_, c)| c.2 > 0) {
        assert!(ORDER[..i].contains(&(x, y, z - 1)));
    }
    let mut isle = Isle::default();
    isle.build(0.0, 0.0, false);
    assert_eq!(blocks(&isle), 1);
    isle.build(0.5, 1.0, true);
    assert_eq!((blocks(&isle), isle.falls.len()), (WHOLE.div_ceil(2), 0), "a great leap just stands");
    isle.build(0.53, 2.0, true);
    assert!(!isle.falls.is_empty());
    isle.build(1.0, 3.0, false);
    assert_eq!(blocks(&isle), WHOLE);
    assert!((0..SIDE).all(|y| (0..SIDE).all(|x| isle.tall(x, y) == LAND[y][x])));
    isle.build(0.1, 4.0, false);
    assert!(blocks(&isle) < 40, "the download started over");
}

#[test]
fn what_is_built_stands_on_its_own_land_while_downloading() {
    let mut isle = whole();
    place(&mut isle, (2, 8, 2), Kind::Planks);
    let saved = isle.saved();
    let mut early = Isle::default();
    early.restore(saved.iter().map(|(k, v)| (k.as_str(), v.as_str())));
    early.build(0.02, 0.0, false);
    assert_eq!(early.tall(2, 8), 3);
    assert_eq!(early.block((2, 8, 2)), Some(Block::Plain(Kind::Planks)));
    early.build(1.0, 1.0, false);
    assert_eq!(early.tall(2, 8), 3);
}

#[test]
fn left_breaks_right_places_and_covered_snow_is_earth() {
    let mut isle = whole();
    let p = whereabouts(&isle, &[], (6, 6, 1), false).unwrap();
    let heard = click(&mut isle, Primary, p, &[]).unwrap();
    assert_eq!((heard.dug, heard.kind, isle.tall(6, 6)), (true, Kind::Snow, 1));
    assert_eq!(isle.saved().get("6,6,1").map(String::as_str), Some(""), "the island's own block is dug");
    place(&mut isle, (7, 7, 2), Kind::Snow);
    assert_eq!(isle.block((7, 7, 1)), Some(Block::Plain(Kind::Earth)));
    // Glass lets the snow lie.
    place(&mut isle, (3, 7, 2), Kind::Glass);
    assert_eq!(isle.block((3, 7, 1)), Some(Block::Plain(Kind::Snow)));
    // Breaking a block of your own leaves no trace.
    let p = whereabouts(&isle, &[], (7, 7, 2), false).unwrap();
    click(&mut isle, Primary, p, &[]);
    assert!(!isle.saved().contains_key("7,7,2"));
}

#[test]
fn a_block_hangs_on_the_side_of_another() {
    let mut isle = whole();
    for z in 2..5 {
        place(&mut isle, (5, 8, z), Kind::Stone);
    }
    place(&mut isle, (6, 8, 4), Kind::Stone);
    assert_eq!(isle.raw((6, 8, 3)), None);
    assert_eq!(isle.raw((6, 8, 4)), Some(Block::Plain(Kind::Stone)));
}

/// As the page's `check.js`: walls, gables and a roof over an empty room.
#[test]
fn a_gable_roof_over_an_empty_room_turns_itself_right() {
    let mut isle = whole();
    let (a, b, c, d) = (4, 8, 4, 8);
    for z in 2..5 {
        for y in c..=d {
            for x in a..=b {
                let inside = x > a && x < b && y > c && y < d;
                if inside || (y == d && x == 6 && z < 4) {
                    continue;
                }
                let glass = z == 3 && ((y == d && (x == 5 || x == 7)) || (x == b && y > c && y < d));
                let post = (x == a || x == b) && (y == c || y == d);
                place(&mut isle, (x, y, z), if glass { Kind::Glass } else if post { Kind::Wood } else { Kind::Planks });
            }
        }
    }
    place(&mut isle, (6, d, 2), Kind::Door);
    for y in [c, d] {
        for x in [5, 6, 7] {
            place(&mut isle, (x, y, 5), Kind::Planks);
        }
    }
    for y in [c, d] {
        place(&mut isle, (6, y, 6), Kind::Planks);
    }
    for i in 0..2 {
        for y in c..=d {
            place(&mut isle, (a + i, y, 5 + i), Kind::Roof);
            place(&mut isle, (b - i, y, 5 + i), Kind::Roof);
        }
    }
    for y in c..=d {
        place(&mut isle, (6, y, 7), Kind::Roof);
    }
    let count = |rise| isle.saved().values().filter(|w| **w == Block::Roof(rise).word()).count();
    assert_eq!((count(Rise::Px), count(Rise::Nx), count(Rise::Ry)), (10, 10, 5));
}

#[test]
fn a_door_opens_and_breaks_whole() {
    let mut isle = whole();
    place(&mut isle, (6, 8, 2), Kind::Door);
    assert_eq!(isle.saved().get("6,8,2").map(String::as_str), Some("door:y"));
    assert_eq!(isle.saved().get("6,8,3").map(String::as_str), Some("door:y:top"));
    let p = whereabouts(&isle, &[], (6, 8, 3), false).unwrap();
    let heard = click(&mut isle, Secondary, p, &[]).unwrap();
    assert_eq!((heard.dug, heard.kind), (false, Kind::Wood));
    assert_eq!(isle.saved().get("6,8,2").map(String::as_str), Some("door:y:open"));
    assert_eq!(isle.saved().get("6,8,3").map(String::as_str), Some("door:y:open:top"));
    let p = whereabouts(&isle, &[], (6, 8, 2), false).unwrap();
    take(&mut isle, Kind::Snow);
    click(&mut isle, Middle, p, &[]);
    assert_eq!(isle.hand(), Kind::Door);
    assert_eq!(click(&mut isle, Primary, p, &[]).unwrap().kind, Kind::Door);
    assert_eq!((isle.raw((6, 8, 2)), isle.raw((6, 8, 3))), (None, None));
}

#[test]
fn r_turns_a_roof_and_a_roof_goes_on_up() {
    let mut isle = whole();
    take(&mut isle, Kind::Roof);
    let first = isle.plan((4, 8, 2), &[]);
    isle.turn();
    assert_ne!(isle.plan((4, 8, 2), &[]), first);
    // Taking a slot sets it straight again; other blocks don't turn.
    take(&mut isle, Kind::Roof);
    assert_eq!(isle.plan((4, 8, 2), &[]), first);
    isle.edits.insert((4, 8, 2), Some(Block::Roof(Rise::Px)));
    isle.changed();
    let p = whereabouts(&isle, &[], (5, 8, 3), true).unwrap();
    let aim = isle.target(p, &[]).unwrap();
    assert_eq!((aim.cell, aim.side, aim.put), ((4, 8, 2), Side::Top, Some((5, 8, 3))));
}

#[test]
fn nobody_is_built_over_or_left_without_ground() {
    let mut isle = whole();
    let jo = standing(6, 6);
    take(&mut isle, Kind::Planks);
    // Not in the air over them.
    assert!(isle.plan((6, 6, 3), &jo).is_empty());
    // Under them, they ride up, until their head would leave the picture.
    let mut z = 2;
    while isle.put((6, 6, z), &jo, 1.0, false).is_some() {
        z += 1;
    }
    assert!(z <= TOP && at(6, 6, z as f32 + 1.0).y - jo[0].spot.h - 22.0 < BOX.top());
    // A door needs room for both halves under their head.
    take(&mut isle, Kind::Door);
    assert!(isle.plan((6, 6, z - 1), &jo).is_empty());
    // Their last block stays.
    let ice = standing(0, 9);
    assert_eq!(isle.tall(0, 9), 1);
    assert_eq!(isle.dig((0, 9, 0), &ice, 1.0, true), None);
    assert!(isle.shaken("Jo", 1.1).is_some());
}

#[test]
fn clicking_someone_shakes_them_and_gives_nothing_but_the_middle_button_takes() {
    let mut isle = whole();
    let tree = vec![Thing { who: "great".into(), spot: Spot::new(4, 0, 90.0, 124.0), model: Some(Model::GreatSpruce) }];
    let body = tree[0].spot.body(isle.stand(4, 0)).center();
    assert_eq!(isle.target(body, &tree).unwrap().who, Some(0));
    let heard = click(&mut isle, Primary, body, &tree).unwrap();
    assert_eq!((heard.dug, heard.kind, blocks(&isle)), (true, Kind::Snow, WHOLE));
    assert_eq!(click(&mut isle, Secondary, body, &tree), None);
    click(&mut isle, Middle, body, &tree);
    assert_eq!(isle.hand(), Kind::Wood);
}

#[test]
fn the_wheel_and_the_keys_go_round_the_row() {
    let mut isle = Isle::default();
    assert_eq!(isle.hand(), Kind::Snow);
    isle.roll(50.0, 1.0);
    assert_eq!(isle.hand(), Kind::Stone);
    isle.roll(-50.0, 1.0);
    isle.roll(-50.0, 1.0);
    assert_eq!(isle.hand(), Kind::Lamp);
    // Small steps add up.
    isle.roll(30.0, 1.0);
    assert_eq!(isle.hand(), Kind::Lamp);
    isle.roll(30.0, 1.0);
    assert_eq!(isle.hand(), Kind::Snow);
}

#[test]
fn saved_and_read_back() {
    let mut isle = Isle::default();
    isle.show_example();
    let saved = isle.saved();
    let mut back = Isle::default();
    back.restore(saved.iter().map(|(k, v)| (k.as_str(), v.as_str())));
    assert_eq!(back.saved(), saved);
    assert!(back.has_built() && !back.is_example());
    // What isn't known is left out.
    back.restore([("1,1,2", "cheese"), ("99,1,2", "snow"), ("1,1", "snow"), ("1,1,99", "snow"), ("a,b,c", "snow"), ("1,1,2,3", "snow"), ("2,2,2", "roof:up"), ("2,2,3", "door:y:ajar"), ("3,3,3", "snow")]);
    assert_eq!(back.saved().into_keys().collect::<Vec<_>>(), ["3,3,3"]);
    back.clear();
    assert!(!back.has_built() && back.changes() == 1);
    back.build(1.0, 0.0, false);
    assert_eq!(blocks(&back), WHOLE);
}

#[test]
fn leaving_the_page_keeps_what_was_built() {
    let mut isle = Isle::default();
    isle.visit(10);
    isle.build(1.0, 0.0, false);
    place(&mut isle, (7, 7, 2), Kind::Stone);
    assert!(isle.visit(11));
    assert!(!isle.visit(13));
    assert!(isle.has_built());
    isle.build(1.0, 2.0, true);
    assert_eq!((isle.tall(7, 7), isle.falls.len()), (3, 0));
}

#[test]
fn held_it_repeats_and_sweeping_acts_on_the_next() {
    let mut isle = whole();
    take(&mut isle, Kind::Stone);
    let p = whereabouts(&isle, &[], (7, 7, 2), true).unwrap();
    let next = whereabouts(&isle, &[], (2, 8, 2), true).unwrap();
    isle.press(Secondary, p, &[], 0.0, false);
    let down = |right: bool| right;
    assert_eq!(isle.hold(Some(p), down, &[], 0.05, false), None);
    // The new block has come up under the pointer: that is no sweep.
    assert_eq!(isle.hold(Some(p), down, &[], 0.3, false), None);
    assert!(isle.hold(Some(p), down, &[], 0.43, false).is_some());
    assert_eq!(isle.hold(Some(p), down, &[], 0.55, false), None);
    assert!(isle.hold(Some(p), down, &[], 0.64, false).is_some());
    assert!(isle.hold(Some(next), down, &[], 0.75, false).is_some());
    assert_eq!(isle.tall(2, 8), 3);
    assert_eq!(isle.hold(Some(next), |_| false, &[], 5.0, false), None);
    assert_eq!(isle.again_in(5.0), None);
}

#[test]
fn the_pointer_finds_the_top_the_side_and_the_sea() {
    let isle = whole();
    let c = top_of((6, 10, 1));
    assert_eq!(isle.target(c, &[]).unwrap().put, Some((6, 10, 2)));
    let left = isle.target(c + vec2(-10.0, 22.0), &[]).unwrap();
    assert_eq!((left.cell, left.side, left.put), ((6, 10, 1), Side::Left, Some((6, 11, 1))));
    // Open sea takes a block too.
    let sea = isle.target(top_of((11, 0, -1)), &[]).unwrap();
    assert!(sea.sea && sea.put == Some((11, 0, 0)));
    assert_eq!(isle.target(pos2(100.0, 20.0), &[]), None);
}

#[test]
fn the_outline_goes_round_everything_once() {
    let square = |x: f32, y: f32| vec![pos2(x, y), pos2(x + 10.0, y), pos2(x + 10.0, y + 10.0), pos2(x, y + 10.0)];
    for other in [square(10.0, 0.0), square(5.0, 0.0)] {
        let loops = paint::union(&[square(0.0, 0.0), other]);
        assert_eq!(loops.len(), 1);
        assert_eq!(loops[0].len(), 4, "{loops:?}");
    }
    assert_eq!(paint::union(&[square(0.0, 0.0), square(40.0, 0.0)]).len(), 2);
}

#[test]
fn the_drawing_is_fitted_into_its_place() {
    let view = View::fit(Rect::from_min_size(pos2(100.0, 0.0), vec2(1440.0, 1052.0)));
    assert_eq!(view.k, 2.0);
    assert_eq!(view.pos(BOX.min), pos2(100.0, 0.0));
    assert_eq!(view.back(view.pos(pos2(300.0, 200.0))), pos2(300.0, 200.0));
}

/// Painting a full island with a seven by seven by seven on it, with the
/// pointer on it. `cargo test --release -p banada-ui island::tests::speed -- --ignored --nocapture`
#[test]
#[ignore = "a stopwatch"]
fn speed() {
    let mut isle = whole();
    for x in 3..10 {
        for y in 3..10 {
            for z in 2..9 {
                isle.edits.insert((x, y, z), Some(Block::Plain(Kind::Planks)));
            }
        }
    }
    isle.changed();
    let things: Vec<Thing> = [(Model::GreatSpruce, 4, 0), (Model::Spruce, 0, 4), (Model::Flag, 1, 7), (Model::Fire, 10, 3)]
        .map(|(model, x, y)| Thing { who: format!("{model:?}"), spot: Spot::new(x, y, 90.0, 124.0), model: Some(model) })
        .into();
    let highs = [2.0; 4];
    let ctx = egui::Context::default();
    for what in ["island alone", "with the trees, flag and fire", "the empty island"] {
        if what == "the empty island" {
            isle.clear();
        }
        let shown: &[Thing] = if what == "island alone" { &[] } else { &things };
        let (mut paint, mut whole) = (std::time::Duration::ZERO, std::time::Duration::ZERO);
        for i in 0..201 {
            let start = std::time::Instant::now();
            let mut mine = std::time::Duration::ZERO;
            let out = ctx.run_ui(Default::default(), |ui| {
                let at = std::time::Instant::now();
                isle.paint(ui.painter(), View::fit(ui.max_rect()), 1.0, true, true, Some(pos2(450.0, 300.0)), shown, &highs, |_, _, _| {});
                mine = at.elapsed();
            });
            ctx.tessellate(out.shapes, out.pixels_per_point);
            if i > 0 {
                paint += mine;
                whole += start.elapsed();
            }
        }
        println!("{what}: {:?} to paint, {:?} with egui's tessellation", paint / 200, whole / 200);
    }
}

use std::time::Instant;

use banada_core::shells::Shells;
use banada_ui as kit;
use eframe::egui::{self, epaint::Mesh, pos2, vec2, Pos2, Rect};

use super::{
    atlas,
    board::{Board, Event, MAX},
    brush::Brush,
    draw,
    layout::{Layout, CHIP},
    lights::{Lights, Room},
    logic::{self, Run, Table},
    Plinko,
};
use crate::{
    games::{plinko::{self as rules, PlinkoSave, ROWS}, save::{Igloo, IglooSave}},
    services::{notify::Notifications, settings::SettingsStore},
    shell::games::Desk,
};

const WINDOWS: [(f32, f32); 6] = [(960.0, 660.0), (1280.0, 800.0), (1366.0, 768.0), (1720.0, 1300.0), (1920.0, 1080.0), (3440.0, 1440.0)];

/// Dropped, Best and Tonight in their longest words, against the rim.
#[test]
fn no_number_reaches_the_rim() {
    let ctx = egui::Context::default();
    kit::setup(&ctx);
    let mut longest: Vec<String> = (0..76).flat_map(|n| [1u64, 999].map(|k| format!("\u{2212}{}", Shells::pow10(n).times(k).words()))).collect();
    longest.extend(["\u{2212}999,999".into(), format!("\u{2212}{}", Shells::PURSE.words()), Shells::from(u64::MAX).words()]);
    let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
        for (w, h) in WINDOWS.into_iter().chain([(760.0, 1270.0), (1280.0, 1024.0)]) {
            let lay = Layout::new(Rect::from_min_size(pos2(0.0, 36.0), vec2(w, h - 36.0)));
            let rim = lay.rect(lay.board()).right() - lay.len(14.0);
            let place = lay.rect(lay.stats()[2]);
            for words in &longest {
                let mut tall = lay.len(26.5);
                for (part, size) in words.split(' ').zip([super::rack::stat_size(&lay), super::rack::STAT_NAME]) {
                    let part = ui.painter().layout_no_wrap(part.to_owned(), super::brush::mono(super::brush::font_size(&lay, size)), egui::Color32::WHITE);
                    tall += part.size().y;
                    let right = place.center().x + part.size().x / 2.0;
                    assert!(right + lay.len(14.0) < rim, "{w}x{h}: {words} ends {} from the rim", rim - right);
                }
                assert!(tall <= place.height() + 1.0, "{w}x{h}: {words} is {tall} tall in {}", place.height());
            }
        }
    });
    out.textures_delta.clear();
}

/// The left lamp may point at any slot and never shines on a chip.
#[test]
fn no_chip_is_ever_in_a_beam() {
    for (w, h) in WINDOWS {
        let lay = Layout::new(Rect::from_min_size(pos2(0.0, 36.0), vec2(w, h - 36.0)));
        let lamp = pos2(lay.cx - lay.lamp(), lay.top);
        for k in 0..=ROWS {
            let along = (pos2(lay.slot_x(k), lay.slots) - lamp).normalized();
            for (i, chip) in lay.chips().into_iter().enumerate() {
                let off = (along.x * (chip.y - lamp.y) - along.y * (chip.x - lamp.x)).abs() - CHIP / 2.0;
                assert!(off > 30.0, "{w}x{h}: chip {i} is {off} from the beam to slot {k}");
            }
        }
    }
}

/// Drop held from an empty arch until it pours, after a while on the page: the
/// chips at the side hop faster and higher, and never shake.
#[test]
fn the_chips_at_the_side_hop_and_never_shake() {
    const DT: f32 = 1.0 / 60.0;
    for (since, rich) in [(0.0, true), (1800.0, true), (1800.0, false)] {
        let (mut save, mut board, mut run, lay) = (purse(50_000_000), Board::default(), Run::default(), lay());
        let (mut lights, mut rack) = (Lights::default(), super::rack::Rack::default());
        board.time = since;
        let (mut before, mut way, mut turns) = ([0.0f32; 5], [0.0f32; 5], [Vec::new(), Vec::new(), Vec::new(), Vec::new(), Vec::new()]);
        let (mut quickest, mut most, mut poured) = (0.0f32, 0.0f32, 0);
        table(&mut save, &mut board, &mut run, Shells::ZERO, |t| t.press());
        for frame in 0..60 * 90 {
            table(&mut save, &mut board, &mut run, Shells::ZERO, |t| t.tick(DT));
            board.advance(&lay, DT, true, &mut Vec::new());
            let hot = board.keys.iter().map(|k| k.heat).sum();
            let room = Room { pouring: board.raining(), banner: false, full: (board.fill / rules::FULL as f32).min(1.0), hot, teasing: board.teasing().is_some() };
            lights.step(&lay, room, board.time, DT, true);
            // One chip that can only just be paid comes and goes.
            let off = [false, false, false, false, !rich && frame / 20 % 2 == 0];
            rack.wake(&mut board, &lay, 0, off, lights.wild, DT);
            for i in 0..5 {
                let step = rack.lift[i].0 - before[i];
                before[i] = rack.lift[i].0;
                quickest = quickest.max(step.abs());
                most = most.max(-before[i]);
                if step.abs() > 0.3 && step * way[i] <= 0.0 {
                    way[i] = step;
                    turns[i].push(frame);
                }
            }
            poured += usize::from(room.pouring);
        }
        // A whole hop turns round twice, and there are three a second at most.
        let busiest = turns.iter().flat_map(|t| t.iter().map(|&a| t.iter().filter(|&&b| (a..a + 60).contains(&b)).count())).max().unwrap_or(0);
        println!("since {since}: {quickest:.1} units in a frame, {busiest} turns in a second, {most:.1} high, pours {poured} frames");
        assert!(poured > 60 && most > 12.0, "the arch filled and they hop: {most}");
        assert!(quickest < 4.6, "a chip jumps {quickest} units in one frame");
        assert!(busiest <= 8, "a chip turns round {busiest} times in a second");
    }
}

/// Many chips at once, at every window size: the block that lights up is the
/// one the chip is on, and the slot that pays is the one it is seen to land in.
#[test]
fn what_lights_up_is_what_the_chip_touches() {
    for (w, h) in WINDOWS {
        let lay = Layout::new(Rect::from_min_size(pos2(0.0, 36.0), vec2(w, h - 36.0)));
        let (mut save, mut board, mut run) = (purse(50_000_000), Board::default(), Run::default());
        let mut table = |board: &mut Board, change: &mut dyn FnMut(&mut Table)| change(&mut Table { save: &mut save, board, run: &mut run, lay: &lay, floor: Shells::ZERO, says: Vec::new(), poured: false });
        table(&mut board, &mut |t| t.line_up(900));
        let (mut blocks, mut landed, mut together) = (0, 0, 0);
        for _ in 0..60 * 60 {
            table(&mut board, &mut |t| t.tick(1.0 / 60.0));
            // So that only what is touched now is lit, and heated.
            board.hit = Default::default();
            board.keys.iter_mut().for_each(|k| (k.heat, k.glow, k.down) = (0.0, 0.0, 0.0));
            let mut events = Vec::new();
            board.advance(&lay, 1.0 / 60.0, true, &mut events);
            together = together.max(board.balls.len());
            let mut touched = [[false; ROWS + 2]; ROWS];
            let mut hit = [false; ROWS + 1];
            for event in events {
                match event {
                    Event::Block { row, x, .. } => {
                        // The block nearest to the chip, of those drawn.
                        let away = |i: &usize| (lay.peg(row, *i as i32 - 1).x - x).abs();
                        let near = (0..row + 3).min_by(|a, b| away(a).total_cmp(&away(b))).unwrap();
                        assert!(away(&near) < 28.0, "{w}x{h}: the chip is {} from any block", away(&near));
                        touched[row][near] = true;
                        blocks += 1;
                    }
                    Event::Landed { k, x, .. } => {
                        assert!((lay.slot_x(k) - x).abs() < super::layout::SLOT.x / 2.0, "{w}x{h}: slot {k} pays, the chip is at {x}");
                        hit[k] = true;
                        landed += 1;
                    }
                    Event::Close => {}
                }
            }
            for (r, row) in board.hit.iter().enumerate() {
                assert_eq!(row.map(|b| b.0 > 0.03), touched[r], "{w}x{h}: the lit blocks of row {r}");
            }
            assert_eq!(board.keys.map(|k| k.glow > 0.03), hit, "{w}x{h}: the lit slots");
        }
        println!("{w}x{h}: {blocks} blocks and {landed} landings, up to {together} chips at once");
        assert!(landed > 900 && together > 20);
    }
}

/// Every part of the page is in the window and on nothing else, at each size
/// as it is and as a narrow upright window.
#[test]
fn nothing_overlaps_or_leaves_the_window() {
    for (w, h) in WINDOWS.into_iter().chain([(760.0, 1270.0), (1100.0, 1270.0), (1100.0, 900.0), (1280.0, 1024.0)]) {
        let lay = Layout::new(Rect::from_min_size(pos2(0.0, 36.0), vec2(w, h - 36.0)));
        let window = Rect::from_min_size(Pos2::ZERO, vec2(lay.w, lay.h)).expand(0.5);
        let mut parts: Vec<(String, Rect)> = Vec::new();
        for (i, at) in lay.chips().into_iter().enumerate() {
            parts.push((format!("chip {i}"), Rect::from_center_size(at, vec2(CHIP, CHIP))));
        }
        parts.extend(lay.stats().into_iter().enumerate().map(|(i, r)| (format!("stat {i}"), r)));
        let keys = lay.keys(124.0);
        parts.extend([("line", keys.line), ("drop", keys.drop), ("auto", keys.auto), ("many", keys.many.all()), ("floor", keys.floor.all()), ("ceiling", keys.ceiling.all())].map(|(n, r)| (n.to_owned(), r)));
        parts.push(("arch".into(), lay.arch()));
        for (name, side) in [("left lamp", -1.0), ("right lamp", 1.0)] {
            parts.push((name.into(), Rect::from_center_size(pos2(lay.cx + side * lay.lamp(), lay.top + 7.0), vec2(40.0, 40.0))));
        }
        // The blocks and slots, row by row: the board is a triangle, and the
        // chips and numbers stand in its corners.
        for r in 0..rules::ROWS {
            let (a, b) = (lay.peg(r, -1), lay.peg(r, r as i32 + 1));
            parts.push((format!("row {r}"), Rect::from_min_max(a - vec2(14.0, 8.0), b + vec2(14.0, 9.0))));
        }
        parts.push(("slots".into(), Rect::from_min_max(pos2(lay.slot_x(0) - 36.0, lay.slots), pos2(lay.slot_x(12) + 36.0, lay.slots + 55.0))));
        for (i, (name, a)) in parts.iter().enumerate() {
            assert!(window.contains_rect(*a), "{w}x{h}: {name} at {a:?} leaves {window:?}");
            for (other, b) in &parts[i + 1..] {
                let both = a.intersect(*b);
                let rows = name.starts_with("row") && other.starts_with("row");
                assert!(rows || !both.is_positive() || both.width() < 0.5 || both.height() < 0.5, "{w}x{h}: {name} {a:?} on {other} {b:?}");
            }
        }
        assert!(lay.board().top() > lay.arch().top() && lay.board().bottom() < keys.drop.top());
    }
}

fn purse(shells: u64) -> IglooSave {
    IglooSave { shells: shells.into(), plinko: PlinkoSave::seeded(5), ..Default::default() }
}

fn lay() -> Layout {
    Layout::new(Rect::from_min_size(Pos2::ZERO, vec2(1440.0, 810.0)))
}

/// Run `seconds` of the page without a window. Checks the floor after every
/// frame.
fn play(save: &mut IglooSave, board: &mut Board, run: &mut Run, floor: Shells, seconds: f32) -> Vec<&'static str> {
    let (lay, mut says, mut events) = (lay(), Vec::new(), Vec::<Event>::new());
    for _ in 0..(seconds * 60.0) as u32 {
        board.advance(&lay, 1.0 / 60.0, true, &mut events);
        if Table::due(save, run) {
            let mut t = Table { save, board, run, lay: &lay, floor, says: Vec::new(), poured: false };
            t.tick(1.0 / 60.0);
            says.append(&mut t.says);
        }
        assert!(board.air() <= MAX);
    }
    says
}

fn table<R>(save: &mut IglooSave, board: &mut Board, run: &mut Run, floor: Shells, f: impl FnOnce(&mut Table) -> R) -> R {
    let lay = lay();
    f(&mut Table { save, board, run, lay: &lay, floor, says: Vec::new(), poured: false })
}

/// The purse shown never counts what is still falling, and ends exactly on the
/// igloo's, over pours too.
#[test]
fn the_shown_purse_ends_on_the_real_one() {
    let (mut save, mut board, mut run) = (purse(5_000_000), Board::default(), Run::default());
    table(&mut save, &mut board, &mut run, Shells::ZERO, |t| t.line_up(700));
    assert_eq!(save.plinko.line, 700);
    let mut before = logic::shown(&save, board.held());
    let (lay, mut events) = (lay(), Vec::new());
    while save.plinko.line > 0 || board.air() > 0 {
        board.advance(&lay, 1.0 / 60.0, true, &mut events);
        if Table::due(&save, &run) {
            table(&mut save, &mut board, &mut run, Shells::ZERO, |t| t.tick(1.0 / 60.0));
        }
        let now = logic::shown(&save, board.held());
        assert!(now <= save.shells);
        before = now;
    }
    assert_eq!(before, save.shells);
    assert!(save.plinko.dropped == 700 && !run.running);
    assert_eq!(save.shells + board.lost, Shells::from(5_000_000u64) + board.won);
}

#[test]
fn auto_and_a_line_stop_at_the_floor_as_seen() {
    let (mut save, mut board, mut run) = (purse(100_000), Board::default(), Run::default());
    let floor = Shells::from(99_000u64);
    let chip = |s: &IglooSave| rules::chip(s, 0, Shells::ZERO);
    table(&mut save, &mut board, &mut run, floor, |t| t.auto_key());
    let lay = lay();
    let mut events = Vec::new();
    for _ in 0..60 * 600 {
        board.advance(&lay, 1.0 / 60.0, true, &mut events);
        let drops = save.plinko.dropped;
        table(&mut save, &mut board, &mut run, floor, |t| t.tick(1.0 / 60.0));
        if save.plinko.dropped > drops {
            assert!(logic::shown(&save, board.held()) >= floor, "{:?}", save.shells);
        }
        if run.resting && board.air() == 0 && logic::shown(&save, Shells::ZERO) < floor + chip(&save) {
            break;
        }
    }
    assert!(run.resting && run.auto, "shown {} chip {} dropped {}", logic::shown(&save, board.held()), chip(&save), save.plinko.dropped);
    assert!(logic::shown(&save, Shells::ZERO) < floor + chip(&save));
    // More shells, and it goes on by itself.
    let had = save.plinko.dropped;
    save.shells += Shells::from(5_000u64);
    play(&mut save, &mut board, &mut run, floor, 1.0);
    assert!(save.plinko.dropped > had);
    // A line stops there and is gone; one asked for from below goes on down.
    run.auto = false;
    table(&mut save, &mut board, &mut run, floor, |t| t.line_up(u64::MAX));
    let says = play(&mut save, &mut board, &mut run, floor, 600.0);
    assert!(says.contains(&logic::FLOOR) && save.plinko.line == 0 && !run.running);
    play(&mut save, &mut board, &mut run, floor, 20.0);
    let above = logic::shown(&save, board.held()) + chip(&save);
    table(&mut save, &mut board, &mut run, above, |t| t.line_up(3));
    play(&mut save, &mut board, &mut run, above, 2.0);
    assert_eq!(save.plinko.line, 0);
}

/// Auto goes on and waits again as idle shells come in: waiting is no loss,
/// and Mr. Walrus says nothing about the floor while Auto is on.
#[test]
fn nothing_is_said_of_the_floor_while_auto_is_on() {
    let (mut save, mut board, mut run) = (purse(100_000), Board::default(), Run::default());
    let floor = Shells::from(100_000u64);
    table(&mut save, &mut board, &mut run, floor, |t| t.auto_key());
    let mut says = play(&mut save, &mut board, &mut run, floor, 1.0);
    for _ in 0..5 {
        let had = save.plinko.dropped;
        save.shells = floor + rules::chip(&save, 0, Shells::ZERO);
        says.append(&mut play(&mut save, &mut board, &mut run, floor, 10.0));
        assert!(save.plinko.dropped > had && run.resting && run.auto);
    }
    // A line that stops there under Auto is quiet too.
    save.shells = floor + rules::chip(&save, 0, Shells::ZERO);
    table(&mut save, &mut board, &mut run, floor, |t| t.line_up(50));
    says.append(&mut play(&mut save, &mut board, &mut run, floor, 10.0));
    assert!(save.plinko.line == 0 && !says.contains(&logic::FLOOR), "{says:?}");
}

/// Over the ceiling, by what has landed, Auto is off and stays off; a line
/// goes on. The ceiling is never under the floor.
#[test]
fn auto_turns_off_over_the_ceiling() {
    let (mut save, mut board, mut run) = (purse(100_000), Board::default(), Run::default());
    save.plinko.ceiling = Some(100_000u64.into());
    table(&mut save, &mut board, &mut run, Shells::ZERO, |t| t.auto_key());
    play(&mut save, &mut board, &mut run, Shells::ZERO, 0.1);
    assert!(run.auto && save.plinko.dropped == 1, "at the ceiling is not over it");
    save.shells += Shells::from(50_000u64);
    let had = save.plinko.dropped;
    play(&mut save, &mut board, &mut run, Shells::ZERO, 10.0);
    assert!(!run.auto && !run.resting && save.plinko.dropped == had, "{had} {}", save.plinko.dropped);
    save.shells = Shells::from(90_000u64);
    play(&mut save, &mut board, &mut run, Shells::ZERO, 5.0);
    assert!(!run.auto && save.plinko.dropped == had, "it waits for the player");
    save.shells = Shells::from(150_000u64);
    table(&mut save, &mut board, &mut run, Shells::ZERO, |t| t.line_up(20));
    play(&mut save, &mut board, &mut run, Shells::ZERO, 10.0);
    assert_eq!((save.plinko.line, save.plinko.dropped), (0, had + 20));

    let floor = Shells::from(15_000u64);
    let purse = Shells::from(18_000u64);
    assert_eq!(logic::ceiling_at(Shells::ZERO, floor), None);
    assert_eq!(logic::ceiling_at(10u64.into(), floor), Some(floor));
    assert_eq!(logic::ceiling_step(None, floor, purse, true), Some(25_000u64.into()));
    assert_eq!(logic::ceiling_step(None, floor, purse, false), None);
    assert_eq!(logic::ceiling_step(Some(25_000u64.into()), floor, purse, false), None, "10,000 is under the floor");
}

/// A line left when Banada closed waits for T, and Stop clears it.
#[test]
fn a_saved_line_waits() {
    let (mut save, mut board, mut run) = (purse(100_000), Board::default(), Run::default());
    save.plinko.line = 40;
    assert!(!Table::due(&save, &run));
    table(&mut save, &mut board, &mut run, Shells::ZERO, |t| t.line_up(10));
    assert_eq!((save.plinko.line, run.running), (40, true), "T goes on, it adds nothing");
    play(&mut save, &mut board, &mut run, Shells::ZERO, 3.0);
    assert_eq!((save.plinko.line, save.plinko.dropped), (0, 40));
    save.plinko.line = 40;
    table(&mut save, &mut board, &mut run, Shells::ZERO, |t| t.auto_key());
    assert!(save.plinko.line == 0 && !run.auto);
}

#[test]
fn an_empty_purse_gets_mr_walrus_then_a_word() {
    let (mut save, mut board, mut run) = (purse(3), Board::default(), Run::default());
    let says = |save: &mut IglooSave, board: &mut Board, run: &mut Run| table(save, board, run, Shells::ZERO, |t| {
        t.press();
        std::mem::take(&mut t.says)
    });
    assert_eq!(says(&mut save, &mut board, &mut run), [logic::HOUSE]);
    assert_eq!(save.shells, crate::games::economy::WALRUS_TO);
    save.shells = 3u32.into();
    assert_eq!(says(&mut save, &mut board, &mut run), [logic::SMALLER]);
    save.shells = Shells::ZERO;
    assert_eq!(says(&mut save, &mut board, &mut run), [logic::EMPTY]);
}

#[test]
fn typed_amounts_are_exact() {
    let is = |text: &str, want: &str| assert_eq!(logic::typed(text).map(|s| s.to_string()).as_deref(), Some(want), "{text}");
    is("250000", "250000");
    is("250,000", "250000");
    is("250k", "250000");
    is("1.5m", "1500000");
    is(".5B", "500000000");
    is("3q", "3000000000000000");
    is("3 quadrillion", "3000000000000000");
    is("3Qa", "3000000000000000");
    is("2.5", "2");
    is("123456789012345678901234567", "123456789012345678901234567");
    for bad in ["", "k", "none", "12 pears", "1.2.3k"] {
        assert_eq!(logic::typed(bad), None, "{bad}");
    }
    assert_eq!(logic::floor_words(Shells::ZERO), "None");
    assert_eq!(logic::floor_words(250_000u32.into()), "250,000");
    let huge = logic::typed("3 quadrillion").unwrap();
    assert_eq!(logic::floor_words(huge), "3 quadrillion");
    assert_eq!(logic::typed(&logic::floor_words(Shells::pow10(30))), Some(Shells::pow10(30)));
    assert_eq!([logic::brief(4_035), logic::brief(12_500), logic::brief(1_250_000)], ["4,035", "12K", "1.2M"]);
    assert_eq!([logic::capitals("Drop 18.4Qi"), logic::capitals("40 left")], ["DROP 18.4Qi", "40 LEFT"]);
    assert_eq!([logic::brief(4_000_000_000_000), logic::brief(u64::MAX)], ["4T", "18.4Qi"]);
}

/// What was typed into a field is never wider than the field, up to the most
/// there can be.
#[test]
fn a_field_never_outgrows_itself() {
    let written = |n: &str| logic::field_words(logic::typed(n).unwrap());
    assert_eq!([written("250000000"), written("18446744073709551615"), written("9999999999999999999"), written("5 billion")], ["250,000,000", "18.4Qi", "9.99Qi", "5 billion"]);
    for digits in 1..=78 {
        for n in [Shells::typed(&"9".repeat(digits), 0), Shells::typed(&format!("1{}", "0".repeat(digits - 1)), 0)].into_iter().flatten() {
            assert!(logic::field_words(n).len() <= 14, "{}", logic::field_words(n));
        }
    }
}

/// Drop held with the mouse goes on dropping until it's let go, also when the
/// hand drifts off the button, as Space does.
#[test]
fn drop_held_with_the_mouse_keeps_dropping() {
    let ctx = egui::Context::default();
    kit::setup(&ctx);
    let (mut igloo, mut settings, mut notes) = (Igloo::open(None, "test"), settings(), Notifications::default());
    igloo.update(|s| *s = purse(250_000));
    let mut page = Plinko::default();
    let mut time = 0.0;
    let mut frames = |page: &mut Plinko, igloo: &mut Igloo, mut events: Vec<egui::Event>, count: u32| {
        for _ in 0..count {
            time += 1.0 / 60.0;
            let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1440.0, 810.0))), time: Some(time), focused: true, events: std::mem::take(&mut events), ..Default::default() };
            let mut out = ctx.run_ui(input, |ui| {
                let mut desk = Desk { igloo, settings: &mut settings, notes: &mut notes, moves: true, village: &mut Default::default() };
                page.show(ui, &mut desk);
            });
            out.textures_delta.clear();
        }
        igloo.get().plinko.dropped
    };
    frames(&mut page, &mut igloo, Vec::new(), 2);
    let lay = page.lay.expect("drawn");
    let at = lay.rect(lay.keys(124.0).drop).center();
    let button = |pos, pressed| egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: Default::default() };
    frames(&mut page, &mut igloo, vec![egui::Event::PointerMoved(at)], 2);
    let two = frames(&mut page, &mut igloo, vec![button(at, true)], 120);
    assert!(two > 3, "{two} in two seconds");
    let off = at - vec2(0.0, 200.0);
    let four = frames(&mut page, &mut igloo, vec![egui::Event::PointerMoved(off)], 120);
    assert!(four > two + 3, "{four} after {two}");
    let let_go = frames(&mut page, &mut igloo, vec![button(off, false)], 1);
    assert_eq!(frames(&mut page, &mut igloo, Vec::new(), 120), let_go);
    // A short press is one chip.
    frames(&mut page, &mut igloo, vec![egui::Event::PointerMoved(at)], 2);
    frames(&mut page, &mut igloo, vec![button(at, true)], 3);
    assert_eq!(frames(&mut page, &mut igloo, vec![button(at, false)], 60), let_go + 1);
}

#[test]
fn the_steps_have_no_top() {
    let step = |n: u64, up| logic::floor_step(n.into(), up);
    assert_eq!([step(0, true), step(1_000, true), step(2_500, true), step(5_000, true)].map(|s| s.up_to_u32()), [1_000, 2_500, 5_000, 10_000]);
    assert_eq!([step(1_000, false), step(12_000, false), step(0, false)].map(|s| s.up_to_u32()), [0, 10_000, 0]);
    assert_eq!(logic::floor_step(Shells::pow10(30), true), Shells::pow10(30).times(5).div_rem(2).0);
    assert_eq!([logic::many_step(10, false), logic::many_step(10, true), logic::many_step(70, true), logic::many_step(5_000, false)], [10, 25, 100, 1000]);
}

fn settings() -> SettingsStore {
    crate::shell::games::tests::settings()
}

/// The page itself, frame by frame: Space drops, leaving keeps the money.
#[test]
fn the_page_drops_and_leaves() {
    let ctx = egui::Context::default();
    kit::setup(&ctx);
    let (mut igloo, mut settings, mut notes) = (Igloo::open(None, "test"), settings(), Notifications::default());
    igloo.update(|s| *s = purse(250_000));
    let mut page = Plinko::default();
    let mut time = 0.0;
    let mut frame = |page: &mut Plinko, igloo: &mut Igloo, key: Option<egui::Key>| {
        time += 1.0 / 60.0;
        let events = key.map(|key| egui::Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers: Default::default() });
        let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1440.0, 810.0))), time: Some(time), focused: true, events: events.into_iter().collect(), ..Default::default() };
        let mut out = ctx.run_ui(input, |ui| {
            let mut desk = Desk { igloo, settings: &mut settings, notes: &mut notes, moves: true, village: &mut Default::default() };
            page.show(ui, &mut desk);
        });
        out.textures_delta.clear();
    };
    frame(&mut page, &mut igloo, None);
    frame(&mut page, &mut igloo, Some(egui::Key::Space));
    assert_eq!(igloo.get().plinko.dropped, 1);
    frame(&mut page, &mut igloo, Some(egui::Key::T));
    for _ in 0..90 {
        frame(&mut page, &mut igloo, None);
    }
    assert!(igloo.get().plinko.dropped > 5);
    let real = igloo.get().shells;
    page.left(&mut igloo);
    assert_eq!(igloo.get().shells, real);
    assert!(page.board.held().is_zero() && page.board.air() == 0);
}

/// The keys of the top row stand beside Mr. Walrus's arch, however long the
/// purse is.
#[test]
fn no_key_lies_on_the_arch() {
    let ctx = egui::Context::default();
    kit::setup(&ctx);
    ctx.enable_accesskit();
    let (mut settings, mut notes, mut time) = (settings(), Notifications::default(), 0.0);
    for shells in [250_000u64.into(), 92_600_004u64.into(), 999_999_999_999u64.into(), Shells::pow10(40).times(888)] {
        let mut igloo = Igloo::open(None, "test");
        igloo.update(|s| (*s, s.shells) = (purse(1), shells));
        for (w, h) in WINDOWS.into_iter().chain([(700.0, 1100.0)]) {
            let mut page = Plinko::default();
            let mut keys = Vec::new();
            for _ in 0..3 {
                time += 1.0;
                let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(w, h - 36.0))), time: Some(time), focused: true, ..Default::default() };
                let mut out = ctx.run_ui(input, |ui| {
                    let mut desk = Desk { igloo: &mut igloo, settings: &mut settings, notes: &mut notes, moves: true, village: &mut Default::default() };
                    page.show(ui, &mut desk);
                });
                out.textures_delta.clear();
                keys = out.platform_output.accesskit_update.expect("it is on").nodes.into_iter().filter(|(_, n)| n.label().is_some_and(|l| l == "Sound" || l == "Rules")).filter_map(|(_, n)| n.bounds()).collect();
            }
            assert_eq!(keys.len(), 2);
            let lay = page.lay.expect("drawn");
            let arch = lay.rect(lay.arch());
            let foot = pos2(arch.center().x, arch.bottom());
            for key in keys {
                let near = foot.distance(pos2(key.x0 as f32, key.y1 as f32));
                assert!(near > arch.width() / 2.0 + 2.0, "{w}x{h}, {} shells: a key {} into the arch", shells.words(), arch.width() / 2.0 - near);
                assert!(key.x1 < f64::from(w), "{w}x{h}: {key:?} leaves the window");
            }
        }
    }
}

/// A number typed into "At once" is taken, and its digits and letters pick no
/// chip and start no line while it is being typed.
#[test]
fn a_number_is_typed_in() {
    let ctx = egui::Context::default();
    kit::setup(&ctx);
    let (mut igloo, mut settings, mut notes) = (Igloo::open(None, "test"), settings(), Notifications::default());
    igloo.update(|s| *s = purse(250_000));
    let mut page = Plinko::default();
    let mut time = 0.0;
    let mut frame = |page: &mut Plinko, igloo: &mut Igloo, events: Vec<egui::Event>| {
        time += 1.0 / 60.0;
        let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1440.0, 810.0))), time: Some(time), focused: true, events, ..Default::default() };
        let mut out = ctx.run_ui(input, |ui| {
            let mut desk = Desk { igloo, settings: &mut settings, notes: &mut notes, moves: true, village: &mut Default::default() };
            page.show(ui, &mut desk);
        });
        out.textures_delta.clear();
    };
    let key = |key| egui::Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers: Default::default() };
    for _ in 0..2 {
        frame(&mut page, &mut igloo, Vec::new());
    }
    let lay = page.lay.expect("drawn");
    let at = lay.rect(lay.keys(124.0).many.value).center();
    // The wheel works right on the number, and on the keys beside it.
    let turn = |delta| egui::Event::MouseWheel { unit: egui::MouseWheelUnit::Line, delta: vec2(0.0, delta), phase: egui::TouchPhase::Move, source: egui::MouseWheelSource::Wheel, modifiers: Default::default() };
    for (spot, delta, many) in [(at, 1.0, 25), (lay.rect(lay.keys(124.0).many.more).center(), 1.0, 50), (at, -1.0, 25)] {
        frame(&mut page, &mut igloo, vec![egui::Event::PointerMoved(spot)]);
        for _ in 0..8 {
            frame(&mut page, &mut igloo, Vec::new());
        }
        frame(&mut page, &mut igloo, vec![turn(delta)]);
        frame(&mut page, &mut igloo, Vec::new());
        assert_eq!(igloo.get().plinko.many, many);
    }
    let button = |pressed| egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed, modifiers: Default::default() };
    frame(&mut page, &mut igloo, vec![egui::Event::PointerMoved(at), button(true)]);
    frame(&mut page, &mut igloo, vec![button(false)]);
    frame(&mut page, &mut igloo, Vec::new());
    frame(&mut page, &mut igloo, vec![key(egui::Key::Num5), egui::Event::Text("500".into())]);
    frame(&mut page, &mut igloo, vec![key(egui::Key::Enter)]);
    frame(&mut page, &mut igloo, Vec::new());
    let save = &igloo.get().plinko;
    assert_eq!((save.many, save.chip, save.line, save.dropped), (500, 0, 0, 0));
    // A number too long for the field stays exact, let go with Enter or with a
    // click elsewhere, and when the field is only looked into.
    let away = lay.at(lay.cx, lay.slots - 120.0);
    let click = |pos, pressed| egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: Default::default() };
    for (digits, enter) in [("12345678901234567", true), ("98765432109876543", false), ("", false), ("", true)] {
        let want = if digits.is_empty() { igloo.get().plinko.many } else { digits.parse().unwrap() };
        for events in [
            vec![egui::Event::PointerMoved(at), button(true)],
            vec![button(false)],
            Vec::new(),
            if digits.is_empty() { Vec::new() } else { vec![egui::Event::Text(digits.into())] },
            if enter { vec![key(egui::Key::Enter)] } else { vec![egui::Event::PointerMoved(away), click(away, true)] },
            if enter { Vec::new() } else { vec![click(away, false)] },
            Vec::new(),
            Vec::new(),
        ] {
            frame(&mut page, &mut igloo, events);
        }
        assert_eq!(igloo.get().plinko.many, want, "{digits:?}, Enter: {enter}");
    }
}

/// With nothing falling, only the paced frames of what idles (the buddies, the
/// chips' shine) are asked for, as at Igloo 21.
#[test]
fn at_rest_only_the_idling_asks_for_frames() {
    let ctx = egui::Context::default();
    kit::setup(&ctx);
    let (mut igloo, mut settings, mut notes) = (Igloo::open(None, "test"), settings(), Notifications::default());
    igloo.update(|s| *s = purse(250_000));
    let mut page = Plinko::default();
    for n in 0..240 {
        let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1440.0, 810.0))), time: Some(f64::from(n) / 30.0), focused: true, ..Default::default() };
        let mut out = ctx.run_ui(input, |ui| {
            let mut desk = Desk { igloo: &mut igloo, settings: &mut settings, notes: &mut notes, moves: false, village: &mut Default::default() };
            page.show(ui, &mut desk);
        });
        out.textures_delta.clear();
    }
    let causes = ctx.repaint_causes();
    assert!(causes.iter().all(|c| c.file.ends_with("smooth.rs")), "{causes:?}");
}

#[test]
fn it_fits_every_window() {
    let (mut igloo, mut settings, mut notes) = (Igloo::open(None, "test"), settings(), Notifications::default());
    igloo.update(|s| *s = purse(250_000));
    let mut page = Plinko::default();
    crate::shell::sizes::fits("Plinko", |ui| {
        let mut desk = Desk { igloo: &mut igloo, settings: &mut settings, notes: &mut notes, moves: false, village: &mut Default::default() };
        page.show(ui, &mut desk);
    });
}

/// 420 chips: what a frame of the board costs the processor, shapes to
/// triangles. Run with `--release -- --ignored --nocapture` for the number.
#[test]
#[ignore]
fn how_long_420_chips_take() {
    let ctx = egui::Context::default();
    kit::setup(&ctx);
    let lay = Layout::new(Rect::from_min_size(Pos2::ZERO, vec2(1920.0, 1044.0)));
    let (mut board, mut events) = (Board::default(), Vec::new());
    let mut save = purse(u64::MAX / 2);
    let mut run = Run::default();
    for _ in 0..MAX {
        // No pour: all of them in the air.
        save.plinko.fill = 0;
        Table { save: &mut save, board: &mut board, run: &mut run, lay: &lay, floor: Shells::ZERO, says: Vec::new(), poured: false }.drop_one();
        board.advance(&lay, 0.001, false, &mut events);
    }
    assert_eq!(board.balls.len(), MAX);
    let lights = Lights::default();
    let texture = egui::TextureId::User(1);
    let input = || egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1920.0, 1080.0))), ..Default::default() };
    let (mut chips, mut all, mut vertices) = (0.0, 0.0, 0);
    const N: u32 = 200;
    for _ in 0..N {
        let start = Instant::now();
        let mut mesh = Mesh::with_texture(texture);
        for b in &board.balls {
            let (x, y) = b.place(board.clock, 0.0);
            atlas::add(&mut mesh, lay.at(x, y), lay.len(56.0), usize::from(b.chip), b.angle(board.clock), b.lean);
        }
        chips += start.elapsed().as_secs_f64();
        std::hint::black_box(&mesh);
        let start = Instant::now();
        let mut out = ctx.run_ui(input(), |ui| {
            let brush = Brush { painter: ui.painter(), lay };
            draw::blocks(&brush, &board, &lights);
            draw::slots(&brush, &board, true);
            draw::balls(&brush, &board, Some(texture));
            draw::pops(&brush, &board);
            draw::bits(&brush, &board, Some(texture));
        });
        out.textures_delta.clear();
        let done = ctx.tessellate(out.shapes, out.pixels_per_point);
        all += start.elapsed().as_secs_f64();
        vertices = done.iter().map(|p| if let egui::epaint::Primitive::Mesh(m) = &p.primitive { m.vertices.len() } else { 0 }).sum();
    }
    let per = |s: f64| s * 1000.0 / f64::from(N);
    println!("{} chips: their mesh {:.3} ms, the whole board {:.3} ms a frame ({vertices} vertices)", board.balls.len(), per(chips), per(all));
}

#[test]
#[ignore]
fn how_long_the_chip_pictures_take() {
    for side in [48, 72, 144] {
        let start = Instant::now();
        let picture = atlas::picture(None, None, side);
        println!("{:?} in {:.0} ms", picture.size, start.elapsed().as_secs_f64() * 1000.0);
    }
}

/// The page by ear, as the app itself plays it: chips one by one, Drop held, a
/// long line over a full arch, then a 10x and a 100x. Where what is, it prints.
/// `BANADA_TAPE=out.wav cargo test -p client --bin banada -- a_tape --ignored`
#[test]
#[ignore = "writes a recording to listen to"]
fn a_tape_of_the_page() {
    use crate::services::plinko_sounds::{Cue, Tape};
    let Ok(to) = std::env::var("BANADA_TAPE") else { return };
    let (mut save, mut board, mut run, lay) = (purse(50_000_000), Board::default(), Run::default(), lay());
    let mut tape = Tape::default();
    let (mut lit, mut level, mut poured) = (0, 0.0f32, false);
    let fall = |right: u32| rules::Fall { path: ((1u32 << right) - 1) as u16, chip: 5u32.into(), wins: 5u32.into() };
    for frame in 0..60 * 78 {
        let now = f64::from(frame) / 60.0;
        let mut cues = Vec::new();
        let mut events = Vec::new();
        let at = |s: f64| (s * 60.0) as i32 == frame;
        table(&mut save, &mut board, &mut run, Shells::ZERO, |t| {
            if [0.5, 3.5, 6.5].map(at).contains(&true) || at(10.0) {
                t.press();
            }
            if [0.6, 3.6, 6.6].map(at).contains(&true) || at(20.0) {
                t.run.release();
            }
            if at(25.0) {
                t.line_up(400);
            }
            t.tick(1.0 / 60.0);
            poured = t.poured;
        });
        if poured {
            println!("{now:5.1} the arch pours");
            cues.push((Cue::Pour, 0.0));
        }
        if at(60.0) || at(68.0) {
            board.release(&lay, fall(if at(60.0) { 11 } else { 12 }), 0, false);
        }
        board.advance(&lay, 1.0 / 60.0, true, &mut events);
        level += ((board.fill / rules::FULL as f32).max(board.waiting.len() as f32 / rules::POUR as f32) * 15.0 - level) * (1.0 - (-7.0f32 / 60.0).exp());
        let full = (level + 0.02) as u32;
        if full > lit && board.waiting.is_empty() {
            cues.push((Cue::Arch(full), 0.0));
        }
        lit = full;
        for event in events {
            cues.push((super::happens::cue(&lay, event), event.ago()));
            if let Event::Landed { k, .. } = event {
                if rules::PAYS[k] >= 100 {
                    println!("{now:5.1} lands on {}x", rules::PAYS[k] / 10);
                }
            }
        }
        tape.frame(now, board.balls.len(), &cues);
    }
    let peak = tape.out.iter().fold(0.0f32, |p, s| p.max(s.abs()));
    println!("peak {:.1} dBFS, {} samples over", 20.0 * peak.log10(), tape.out.iter().filter(|s| s.abs() > 1.0).count());
    let floats: Vec<u8> = tape.out.iter().flat_map(|s| s.to_le_bytes()).collect();
    std::fs::write(to, floats).unwrap();
}

/// Mr. Walrus says how many free chips the arch pours.
#[test]
fn the_pour_is_told_right() {
    assert!(logic::POURS.contains(&format!("{} free chips", rules::POUR)));
}

/// While Auto runs its key says what a press does.
#[test]
fn the_auto_key_says_stop_while_it_runs() {
    let said = [(false, false, false), (false, true, false), (false, true, true), (true, false, false)].map(|(line, auto, resting)| super::auto_words(line, auto, resting));
    assert_eq!(said, ["Auto", "Stop", "Waiting", "Stop"]);
}

/// Typing a number and going straight to the Drop key drops that many, not
/// the number that was there before.
#[test]
fn a_typed_number_counts_for_the_click_that_leaves_the_field() {
    let ctx = egui::Context::default();
    kit::setup(&ctx);
    let (mut igloo, mut settings, mut notes) = (Igloo::open(None, "test"), settings(), Notifications::default());
    igloo.update(|s| *s = purse(2_000_000));
    let mut page = Plinko::default();
    let mut time = 0.0;
    let mut frame = |page: &mut Plinko, igloo: &mut Igloo, events: Vec<egui::Event>| {
        time += 1.0 / 60.0;
        let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1440.0, 810.0))), time: Some(time), focused: true, events, ..Default::default() };
        let mut out = ctx.run_ui(input, |ui| {
            let mut desk = Desk { igloo, settings: &mut settings, notes: &mut notes, moves: true, village: &mut Default::default() };
            page.show(ui, &mut desk);
        });
        out.textures_delta.clear();
    };
    for _ in 0..3 {
        frame(&mut page, &mut igloo, Vec::new());
    }
    let lay = page.lay.expect("drawn");
    let keys = lay.keys(124.0);
    let click = |pos, pressed| egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: Default::default() };
    let (field, line) = (lay.rect(keys.many.value).center(), lay.rect(keys.line).center());
    for events in [
        vec![egui::Event::PointerMoved(field), click(field, true)],
        vec![click(field, false)],
        Vec::new(),
        vec![egui::Event::Text("37".into())],
        vec![egui::Event::PointerMoved(line), click(line, true)],
        vec![click(line, false)],
    ] {
        frame(&mut page, &mut igloo, events);
    }
    for _ in 0..600 {
        frame(&mut page, &mut igloo, Vec::new());
    }
    assert_eq!((igloo.get().plinko.many, igloo.get().plinko.dropped), (37, 37));
}

/// With three rows to go a chip that can still reach a 100x has the lamps
/// wait there; they let go when it peels away. Not for a free chip, nor in a
/// long run.
#[test]
fn the_lamps_wait_only_while_a_hundred_times_is_possible() {
    let lay = lay();
    let run = |path: u16, rain: bool, others: usize| {
        let mut board = Board::default();
        let chip = |path: u16| crate::games::plinko::Fall { path, chip: Shells::from(5u64), wins: Shells::ZERO };
        for _ in 0..others {
            board.release(&lay, chip(0b0101_0101_0101), 0, false);
        }
        board.release(&lay, chip(path), 0, rain);
        let (mut events, mut seen) = (Vec::new(), Vec::new());
        while board.air() > 0 {
            board.advance(&lay, 1.0 / 60.0, true, &mut events);
            if seen.last() != Some(&board.teasing()) {
                seen.push(board.teasing());
            }
        }
        assert_eq!(board.teasing(), None);
        seen
    };
    assert_eq!(run(0, false, 0), [None, Some(0), None]);
    assert_eq!(run(0x0fff, false, 0), [None, Some(rules::ROWS), None]);
    // Out on the right in the last two rows.
    assert_eq!(run(0b1100_0000_0000, false, 0), [None, Some(0), None]);
    assert_eq!(run(0b0000_0001_0000, false, 0), [None], "it left the edge before");
    assert_eq!(run(0, true, 0), [None], "a free chip");
    assert_eq!(run(0, false, 30), [None], "a long run");
}

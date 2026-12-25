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
    lights::Lights,
    logic::{self, Run, Table},
    Plinko,
};
use crate::{
    games::{plinko::{self as rules, PlinkoSave}, save::{Igloo, IglooSave}},
    services::{notify::Notifications, settings::SettingsStore},
    shell::games::Desk,
};

const WINDOWS: [(f32, f32); 5] = [(960.0, 660.0), (1366.0, 768.0), (1720.0, 1300.0), (1920.0, 1080.0), (3440.0, 1440.0)];

/// Every part of the page is in the window and on nothing else, at each size
/// as it is and as a narrow upright window.
#[test]
fn nothing_overlaps_or_leaves_the_window() {
    for (w, h) in WINDOWS.into_iter().chain([(760.0, 1270.0), (1100.0, 1270.0)]) {
        let lay = Layout::new(Rect::from_min_size(pos2(0.0, 36.0), vec2(w, h - 36.0)));
        let window = Rect::from_min_size(Pos2::ZERO, vec2(lay.w, lay.h)).expand(0.5);
        let mut parts: Vec<(String, Rect)> = Vec::new();
        for (i, at) in lay.chips().into_iter().enumerate() {
            parts.push((format!("chip {i}"), Rect::from_center_size(at, vec2(CHIP, CHIP))));
        }
        parts.extend(lay.stats().into_iter().enumerate().map(|(i, r)| (format!("stat {i}"), r)));
        let keys = lay.keys(124.0);
        parts.extend([("line", keys.line), ("drop", keys.drop), ("auto", keys.auto), ("many", keys.many.all()), ("floor", keys.floor.all())].map(|(n, r)| (n.to_owned(), r)));
        parts.push(("arch".into(), lay.arch()));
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
    let chip = |s: &IglooSave| rules::chip(s, 0);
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
    let button = |pressed| egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed, modifiers: Default::default() };
    frame(&mut page, &mut igloo, vec![egui::Event::PointerMoved(at), button(true)]);
    frame(&mut page, &mut igloo, vec![button(false)]);
    frame(&mut page, &mut igloo, Vec::new());
    frame(&mut page, &mut igloo, vec![key(egui::Key::Num5), egui::Event::Text("500".into())]);
    frame(&mut page, &mut igloo, vec![key(egui::Key::Enter)]);
    frame(&mut page, &mut igloo, Vec::new());
    let save = &igloo.get().plinko;
    assert_eq!((save.many, save.chip, save.line, save.dropped), (500, 0, 0, 0));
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
        let picture = atlas::picture(None, side);
        println!("{:?} in {:.0} ms", picture.size, start.elapsed().as_secs_f64() * 1000.0);
    }
}

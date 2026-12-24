use super::*;
use eframe::egui::Pos2;

fn frame(ctx: &egui::Context, page: &mut Bricks, desk: (&mut Igloo, &mut SettingsStore), size: egui::Vec2, events: Vec<egui::Event>) -> usize {
    let (igloo, settings) = desk;
    let mut notes = Notifications::default();
    let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)), focused: true, events, ..Default::default() };
    let mut out = ctx.run_ui(input, |ui| {
        let mut desk = Desk { igloo, settings, notes: &mut notes, moves: true, village: &mut Default::default() };
        page.show(ui, &mut desk, &[]);
    });
    out.textures_delta.clear();
    out.shapes.len()
}

fn key(key: egui::Key, pressed: bool, modifiers: egui::Modifiers) -> egui::Event {
    egui::Event::Key { key, physical_key: None, pressed, repeat: false, modifiers }
}

/// A page on a village rich enough for every key.
fn rich() -> (egui::Context, Bricks, Igloo, SettingsStore) {
    let ctx = egui::Context::default();
    kit::setup(&ctx);
    let mut igloo = Igloo::open(None, "test");
    let mut page = Bricks::default();
    page.preview(&["ledger"], &mut igloo, 12);
    igloo.update(|s| (s.shells, s.bricks.named, s.bricks.cheered) = (Shells::pow10(15), 0, 0));
    (ctx, page, igloo, crate::shell::games::tests::settings())
}

/// Space taps the cube, wherever the focus is.
#[test]
fn space_taps_the_cube() {
    let ctx = egui::Context::default();
    kit::setup(&ctx);
    let mut settings = crate::shell::games::tests::settings();
    let mut igloo = Igloo::open(None, "test");
    let mut page = Bricks::default();
    page.preview(&["bricks"], &mut igloo, 12);
    let before = igloo.get().shells;
    // Three columns, and tabs under the ice.
    for (n, size) in [vec2(1920.0, 1080.0), vec2(700.0, 900.0)].into_iter().enumerate() {
        let none = egui::Modifiers::NONE;
        for events in [vec![], vec![key(egui::Key::Space, true, none)], vec![key(egui::Key::Space, false, none)]] {
            frame(&ctx, &mut page, (&mut igloo, &mut settings), size, events);
        }
        assert_eq!(page.taps, n as u32 + 1, "{size:?}");
    }
    assert!(igloo.get().shells > before);
}

#[test]
fn each_key_does_its_thing_and_none_over_a_card() {
    use egui::Key as K;
    let (ctx, mut page, mut igloo, mut settings) = rich();
    let size = vec2(1440.0, 850.0);
    let none = egui::Modifiers::NONE;
    let mut press = |page: &mut Bricks, igloo: &mut Igloo, k, modifiers| {
        frame(&ctx, page, (igloo, &mut settings), size, vec![key(k, true, modifiers)]);
        frame(&ctx, page, (igloo, &mut settings), size, vec![key(k, false, modifiers)]);
    };
    press(&mut page, &mut igloo, K::F1, none);
    for (i, k) in [K::Num1, K::Num2, K::Num3, K::Num4, K::Num5, K::Num6].into_iter().enumerate() {
        let had = igloo.get().bricks.crew[i];
        press(&mut page, &mut igloo, k, none);
        assert_eq!(igloo.get().bricks.crew[i], had + 1, "{k:?}");
    }
    press(&mut page, &mut igloo, K::Q, none);
    assert_eq!(page.many, Many::Ten);
    let built = igloo.get().bricks.standing();
    press(&mut page, &mut igloo, K::E, none);
    assert!(igloo.get().bricks.standing() > built || igloo.get().bricks.guests.len() > 2);
    let pages = igloo.get().bricks.pages;
    press(&mut page, &mut igloo, K::R, none);
    assert_eq!(igloo.get().bricks.pages, pages + 1);
    for (k, tool) in [(K::Z, 0), (K::X, 1)] {
        let had = igloo.get().bricks.tools[tool];
        press(&mut page, &mut igloo, k, none);
        assert_eq!(igloo.get().bricks.tools[tool], had + 1, "{k:?}");
    }
    let before = igloo.get().bricks.clone();
    press(&mut page, &mut igloo, K::Num1, egui::Modifiers::CTRL);
    press(&mut page, &mut igloo, K::Num1, egui::Modifiers::ALT);
    assert_eq!(igloo.get().bricks.crew, before.crew);

    page.showing = Showing::Records;
    let taps = page.taps;
    for k in [K::Num1, K::Q, K::E, K::R, K::Z, K::X, K::W, K::C] {
        press(&mut page, &mut igloo, k, none);
    }
    let after = &igloo.get().bricks;
    assert_eq!((after.crew, after.standing(), after.pages, after.tools), (before.crew, before.standing(), before.pages, before.tools));
    assert_eq!((page.many, page.taps), (Many::Ten, taps));
}

/// One key at most calls for the player: a page before a landmark.
#[test]
fn only_one_key_is_lit() {
    let (_, page, mut igloo, mut settings) = rich();
    let mut notes = Notifications::default();
    for shells in [Shells::ZERO, Shells::from(50_000u32), Shells::pow10(15)] {
        igloo.update(|s| s.shells = shells);
        let desk = Desk { igloo: &mut igloo, settings: &mut settings, notes: &mut notes, moves: true, village: &mut Default::default() };
        let view = page.view(&desk, &[], 0.0);
        let lit = view.lit();
        assert!(matches!(lit, None | Some(Buy::Build) | Some(Buy::Page)));
        if let Some(buy) = lit {
            assert!(view.deal(buy).is_some_and(|d| d.can));
        }
    }
}

#[test]
fn a_tap_over_the_limit_pays_nothing() {
    let (_, mut page, mut igloo, mut settings) = rich();
    let mut notes = Notifications::default();
    let mut desk = Desk { igloo: &mut igloo, settings: &mut settings, notes: &mut notes, moves: true, village: &mut Default::default() };
    for _ in 0..rules::TAPS_A_SECOND {
        page.tap(None, &mut desk, 0.0);
    }
    let had = desk.igloo.get().shells;
    page.tap(None, &mut desk, 0.0);
    assert_eq!((desk.igloo.get().shells, page.taps), (had, rules::TAPS_A_SECOND as u32));
}

#[test]
fn the_button_takes_the_price_it_shows() {
    let mut save = IglooSave { shells: Shells::from(5_000_000u32), ..Default::default() };
    save.bricks.crew = [20, 3, 0, 0, 0, 0];
    for many in Many::ALL {
        for crew in [Crew::Snowman, Crew::Lemmings] {
            let (k, price) = many.batch(&save, crew);
            assert_eq!(price, (0..k).fold((Shells::ZERO, save.bricks.clone()), |(sum, mut b), _| {
                let p = rules::crew_price(&b, crew);
                b.crew[crew as usize] += 1;
                (sum + p, b)
            }).0, "{many:?}");
            let mut after = save.clone();
            assert!(rules::hire(&mut after, crew, k, 1), "{many:?}");
            assert_eq!((after.bricks.count(crew), save.shells.checked_sub(after.shells)), (save.bricks.count(crew) + k, Some(price)));
        }
    }
    assert_eq!(Many::Double.batch(&save, Crew::Snowman).0, 5);
    let (max, _) = Many::Max.batch(&save, Crew::Snowman);
    assert!(!rules::hire(&mut save.clone(), Crew::Snowman, max + 1, 1));
}

/// Every view of the page, empty and full, narrow and wide, lays out.
#[test]
fn every_view_draws() {
    let ctx = egui::Context::default();
    kit::setup(&ctx);
    let mut settings = crate::shell::games::tests::settings();
    let mut notes = Notifications::default();
    let mut igloo = Igloo::open(None, "test");
    for words in [vec![], vec!["bricks"], vec!["bricks-away"], vec!["thaw"], vec!["globes"], vec!["ledger", "walrus-note"], vec!["ledger-full"], vec!["billion"]] {
        let mut page = Bricks::default();
        page.preview(&words, &mut igloo, 12);
        page.poll(&mut igloo, &[], false, true, &mut notes);
        assert_eq!(page.card.is_some(), words == ["bricks-away"]);
        for showing in [page.showing, Showing::Spring { since: None, drips: 0 }, Showing::Memory, Showing::Records] {
            page.showing = showing;
            for (size, tab) in [(vec2(620.0, 500.0), Tab::Village), (vec2(760.0, 1200.0), Tab::Crew), (vec2(960.0, 660.0), Tab::Village), (vec2(1720.0, 1300.0), Tab::Crew), (vec2(3440.0, 1440.0), Tab::Crew)] {
                page.tab = tab;
                let shapes = frame(&ctx, &mut page, (&mut igloo, &mut settings), size, Vec::new());
                assert!(shapes > 10, "{words:?}");
            }
        }
    }
}

/// The page at many window sizes, in points (a Windows scale of 125% or 150%
/// is a smaller size in points): nothing reaches past the sides, and no words
/// lie over other words.
#[test]
fn the_page_fits_every_window() {
    let mut settings = crate::shell::games::tests::settings();
    let mut notes = Notifications::default();
    // A young village, a book of the Walrus's pages with big numbers, and
    // every landmark's and friend's place taken.
    let both: &[Tab] = &[Tab::Crew, Tab::Village];
    for words in [vec!["bricks"], vec!["ledger"], vec!["bricks", "full"]] {
        let mut igloo = Igloo::open(None, "test");
        let mut page = Bricks::default();
        page.preview(&words, &mut igloo, 12);
        page.showing = Showing::Village;
        page.poll(&mut igloo, &[], false, true, &mut notes);
        for &tab in both {
            page.tab = tab;
            crate::shell::sizes::fits("Brick by Brick", |ui| {
                let mut desk = Desk { igloo: &mut igloo, settings: &mut settings, notes: &mut notes, moves: false, village: &mut Default::default() };
                page.show(ui, &mut desk, &[]);
            });
        }
    }
}

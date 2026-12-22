//! The page frame by frame, without a window.

use super::*;
use crate::{games::holdem::ME, services::friends::Friends};

struct Rig {
    ctx: egui::Context,
    page: Holdem,
    igloo: Igloo,
    settings: SettingsStore,
    notes: Notifications,
    friends: Friends,
    time: f64,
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
        Rig { ctx, page, igloo, settings, notes: Notifications::default(), friends, time: 5.0 }
    }

    /// One frame; what it says.
    fn frame(&mut self) -> String {
        self.time += 0.1;
        let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1100.0, 900.0))), time: Some(self.time), ..Default::default() };
        let mut desk = Desk { igloo: &mut self.igloo, settings: &mut self.settings, notes: &mut self.notes, moves: true, village: &mut Default::default() };
        let (page, friends) = (&mut self.page, self.friends.others());
        let mut out = self.ctx.run_ui(input, |ui| {
            page.show(ui, &mut desk, friends);
        });
        out.textures_delta.clear();
        let mut said = String::new();
        out.shapes.iter().for_each(|s| read(&s.shape, &mut said));
        said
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
        ("turn", "What would you do?"),
        ("showdown", "NEXT HAND"),
        ("won", "You win!"),
        ("lost", "You came 2nd"),
        ("locked", "Solo opens in a few days."),
    ] {
        let said = Rig::new(state).frames(30);
        assert!(said.to_lowercase().contains(&want.to_lowercase()), "{state}: {want}: {said}");
    }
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
    assert!(said.contains("Solo opens in a few days.") && !said.to_lowercase().contains("who's playing?"), "{said}");
    // A buddy from before has it all.
    rig.settings.update(|s| s.buddy.gradual = None);
    let said = rig.frames(3);
    assert!(said.to_lowercase().contains("who's playing?"), "{said}");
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
    for i in 0..600 {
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

//! The friends' table against the made-up site, frame by frame, without a
//! window.

use std::path::PathBuf;

use super::*;
use crate::services::friends::Friends;

struct Rig {
    ctx: egui::Context,
    table: FriendsSide,
    igloo: Igloo,
    settings: SettingsStore,
    notes: Notifications,
    friends: Friends,
    time: f64,
    dir: PathBuf,
}

impl Drop for Rig {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

impl Rig {
    /// `name`: its own folder, since a seat is only asked for once it is on disk.
    fn new(state: &str, name: &str) -> Rig {
        let dir = std::env::temp_dir().join(format!("banada-holdem-page-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let ctx = egui::Context::default();
        kit::setup(&ctx);
        let (mut settings, mut friends, mut table) = (super::super::super::tests::settings(), Friends::default(), FriendsSide::default());
        let mut igloo = Igloo::open(Some(dir.clone()), "x");
        table.preview(state, &mut igloo, &mut settings, &mut friends);
        Rig { ctx, table, igloo, settings, notes: Notifications::default(), friends, time: 5.0, dir }
    }

    fn frame(&mut self) -> String {
        self.time += 0.1;
        let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1000.0, 900.0))), time: Some(self.time), ..Default::default() };
        let mut desk = Desk { igloo: &mut self.igloo, settings: &mut self.settings, notes: &mut self.notes, moves: true, village: &mut Default::default() };
        let (table, friends, time) = (&mut self.table, self.friends.others(), self.time);
        let mut out = self.ctx.run_ui(input, |ui| {
            table.poll(ui.ctx(), desk.igloo, desk.notes);
            table.show(ui, &mut desk, friends, time);
        });
        out.textures_delta.clear();
        let mut said = String::new();
        out.shapes.iter().for_each(|s| read(&s.shape, &mut said));
        said
    }

    /// Frames until the site has answered and the cards lie there; what the
    /// last one says.
    fn settle(&mut self) -> String {
        let mut said = String::new();
        for _ in 0..120 {
            said = self.frame();
            std::thread::sleep(Duration::from_millis(3));
        }
        said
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
    for (state, wants) in [
        ("empty", &["Take a seat", "The first to sit picks", "Chips game: free, the Walrus pays", "This month's wins"][..]),
        ("seated", &["Deal", "Deals in 2", "Leave seat", "Chips game: free, the Walrus pays"]),
        ("shells", &["Shell game: 50 shells each, winners take the pot", "Deals in 2"]),
        ("turn", &["Call", "Fold", "Raise", "Nervous sweat", "Plays for its owner"]),
        ("raise", &["Call", "Half pot"]),
        ("waiting", &["Waiting for "]),
        ("runout", &["Nothing left to bet", "No more betting"]),
        ("choosing", &["Show both", "Keep them"]),
        ("showdown", &[" on its way", " win"]),
        ("over", &["You win!", "You take 130", "The Lucky Tusk comes to you", "Next game"]),
        ("late", &["Take a seat", "Next game", "It's early enough to join"]),
        ("full", &["All six seats are taken. You can watch.", "Next game"]),
        ("away", &["I'm back", "Away"]),
        ("off", &["The server is off right now.", "Solo works as always."]),
    ] {
        let mut rig = Rig::new(state, state);
        let said = rig.settle().to_lowercase();
        for want in wants {
            assert!(said.contains(&want.to_lowercase()), "{state}: {want}: {said}");
        }
    }
}

#[test]
fn a_seat_is_saved_before_it_is_asked_for_and_leaving_the_lobby_gives_it_back() {
    let mut rig = Rig::new("empty", "sit");
    rig.settle();
    rig.igloo.update(|s| s.shells = 200);
    let game = rig.table.service.answer().map_or(0, |a| a.game);
    {
        let mut desk = Desk { igloo: &mut rig.igloo, settings: &mut rig.settings, notes: &mut rig.notes, moves: true, village: &mut Default::default() };
        rig.table.sit(&mut desk, game, Kind::Shells(50));
    }
    assert!(!rig.table.free() && rig.table.service.answer().and_then(mine_of).is_none(), "not sent before it is saved");
    let said = rig.settle();
    assert!(rig.table.service.answer().and_then(mine_of).is_some(), "{said}");
    assert_eq!((rig.igloo.get().shells, rig.igloo.get().total(), rig.igloo.get().poker.hold.map(|h| h.shells)), (150, 200, Some(50)));
    rig.table.service.send(Ask::Leave);
    rig.settle();
    assert_eq!((rig.igloo.get().shells, rig.igloo.get().poker.hold), (200, None));
}

#[test]
fn without_a_folder_to_save_in_nothing_is_paid() {
    let mut rig = Rig::new("empty", "nofolder");
    rig.igloo = Igloo::open(None, "x");
    rig.settle();
    rig.igloo.update(|s| s.shells = 200);
    let game = rig.table.service.answer().map_or(0, |a| a.game);
    {
        let mut desk = Desk { igloo: &mut rig.igloo, settings: &mut rig.settings, notes: &mut rig.notes, moves: true, village: &mut Default::default() };
        rig.table.sit(&mut desk, game, Kind::Shells(50));
    }
    rig.settle();
    assert_eq!((rig.igloo.get().shells, rig.igloo.get().poker.hold, rig.table.service.answer().and_then(mine_of)), (200, None, None));
}

#[test]
fn a_finished_game_is_paid_once_and_told() {
    let mut rig = Rig::new("over", "paid");
    rig.settle();
    // 1140, plus the 130 the pot owes; 50 were already held.
    assert_eq!((rig.igloo.get().shells, rig.igloo.get().poker.hold), (1270, None));
    assert!(rig.table.service.answer().is_some_and(|a| a.owed.is_empty()), "the site was told");
    rig.settle();
    assert_eq!(rig.igloo.get().shells, 1270);
    assert!(rig.igloo.get().poker.finished);
}

#[test]
fn a_day_without_the_site_gives_the_buy_in_back() {
    let mut rig = Rig::new("off", "silent");
    rig.igloo.update(|s| {
        s.shells = 100;
        s.poker.hold = Some(crate::games::holdem::Hold { ticket: 9, game: 1, shells: 50, since: now_secs() - money::SILENT_SECS });
    });
    // A PC just woken tries a few times before it gives up.
    rig.settle();
    assert_eq!(rig.igloo.get().shells, 100);
    for _ in 0..TRIES {
        rig.table.service.retry();
        rig.settle();
    }
    assert_eq!((rig.igloo.get().shells, rig.igloo.get().poker.hold), (150, None));
    assert_eq!(rig.notes.newest_first().count(), 1);
}

#[test]
fn leaving_mid_game_says_so_once() {
    let mut rig = Rig::new("turn", "leave");
    rig.settle();
    rig.table.left();
    let poll = |rig: &mut Rig| rig.table.poll(&rig.ctx.clone(), &mut rig.igloo, &mut rig.notes);
    poll(&mut rig);
    assert_eq!(rig.notes.newest_first().count(), 1);
    // Back again: the seat is taken back.
    rig.settle();
    assert!(rig.table.service.answer().and_then(mine_of).is_some_and(|(_, c)| !c.away));
    rig.table.left();
    poll(&mut rig);
    assert_eq!(rig.notes.newest_first().count(), 1);
}

#[test]
fn someone_new_at_the_table_is_asked_about_once() {
    let mut rig = Rig::new("turn", "stranger");
    rig.settle();
    assert!(!rig.table.stranger(rig.friends.others()));
    assert!(rig.table.stranger(&[]));
    assert!(!rig.table.stranger(&[]));
}

#[test]
fn signed_out_says_so_and_asks_nothing() {
    let mut rig = Rig::new("empty", "out");
    rig.settings.update(|s| s.account = None);
    let said = rig.settle();
    assert!(said.contains("Sign in with Discord") && said.contains("Solo works as always."), "{said}");
    assert!(rig.table.service.answer().is_none() && !rig.table.on_screen());
}

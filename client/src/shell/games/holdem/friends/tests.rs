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
        let dir =
            std::env::temp_dir().join(format!("banada-holdem-page-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let ctx = egui::Context::default();
        kit::setup(&ctx);
        let (mut settings, mut friends, mut table) = (
            super::super::super::tests::settings(),
            Friends::default(),
            FriendsSide::default(),
        );
        let mut igloo = Igloo::open(Some(dir.clone()), "x");
        table.preview(state, &mut igloo, &mut settings, &mut friends);
        Rig {
            ctx,
            table,
            igloo,
            settings,
            notes: Notifications::default(),
            friends,
            time: 5.0,
            dir,
        }
    }

    fn frame(&mut self) -> String {
        self.time += 0.1;
        let input = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1500.0, 900.0))),
            time: Some(self.time),
            ..Default::default()
        };
        let mut desk = Desk {
            igloo: &mut self.igloo,
            settings: &mut self.settings,
            notes: &mut self.notes,
            moves: true,
            village: &mut Default::default(),
        };
        let (table, friends, time) = (&mut self.table, self.friends.others(), self.time);
        let mut out = self.ctx.run_ui(input, |ui| {
            table.poll(ui.ctx(), desk.igloo, desk.notes);
            table.show(ui, &mut desk, friends, &mut false, time);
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

    /// Frames until `done`: a busy PC can take longer than [`Rig::settle`] to
    /// save and to hear from the site.
    fn until(&mut self, done: impl Fn(&Rig) -> bool) -> String {
        let mut said = self.settle();
        for _ in 0..40 {
            if done(self) {
                break;
            }
            said = self.settle();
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
        (
            "empty",
            &[
                "Take a seat",
                "The first to sit picks",
                "Chips game: free, the Walrus pays",
                "This month's wins",
            ][..],
        ),
        (
            "seated",
            &[
                "Deal",
                "Deals in 2",
                "Leave seat",
                "Chips game: free, the Walrus pays",
            ],
        ),
        (
            "shells",
            &["Shell game: you bet 50 shells, an evening", "Deals in 2"],
        ),
        ("turn", &["Call", "Fold", "Raise", "React", "stand-in"]),
        ("raise", &["Call", "Half pot"]),
        ("waiting", &["Waiting for "]),
        ("runout", &["Nothing left to bet", "No more betting"]),
        ("choosing", &["Show both", "Keep them"]),
        ("showdown", &[" on its way", " win"]),
        (
            "over",
            &["You win!", "The Lucky Tusk comes to you", "Next game"],
        ),
        (
            "late",
            &["Take a seat", "Next game", "It's early enough to join"],
        ),
        (
            "full",
            &["All six seats are taken. You can watch.", "Next game"],
        ),
        ("away", &["I'm back", "Away"]),
        (
            "off",
            &["The server is off right now.", "Solo works as always."],
        ),
    ] {
        let mut rig = Rig::new(state, state);
        let said = rig.settle().to_lowercase();
        for want in wants {
            assert!(
                said.contains(&want.to_lowercase()),
                "{state}: {want}: {said}"
            );
        }
    }
}

#[test]
fn a_seat_is_saved_before_it_is_asked_for_and_leaving_the_lobby_gives_it_back() {
    let mut rig = Rig::new("empty", "sit");
    rig.until(|r| r.table.service.answer().is_some());
    rig.igloo.update(|s| s.shells = 200u32.into());
    let game = rig.table.service.answer().map_or(0, |a| a.game);
    {
        let mut desk = Desk {
            igloo: &mut rig.igloo,
            settings: &mut rig.settings,
            notes: &mut rig.notes,
            moves: true,
            village: &mut Default::default(),
        };
        rig.table.sit(&mut desk, game, Kind::Shells(50));
    }
    assert!(
        !rig.table.free() && rig.table.service.answer().and_then(mine_of).is_none(),
        "not sent before it is saved"
    );
    let said = rig.until(|r| r.table.service.answer().and_then(mine_of).is_some());
    assert!(
        rig.table.service.answer().and_then(mine_of).is_some(),
        "{said}"
    );
    assert_eq!(
        (
            rig.igloo.get().shells,
            rig.igloo.get().total(),
            rig.igloo.get().poker.hold.map(|h| h.chips)
        ),
        (150u32.into(), 200u32.into(), Some(50))
    );
    rig.table.service.send(Ask::Leave);
    rig.until(|r| r.igloo.get().poker.hold.is_none());
    assert_eq!(
        (rig.igloo.get().shells, rig.igloo.get().poker.hold),
        (200u32.into(), None)
    );
}

#[test]
fn without_a_folder_to_save_in_nothing_is_paid() {
    let mut rig = Rig::new("empty", "nofolder");
    rig.igloo = Igloo::open(None, "x");
    rig.settle();
    rig.igloo.update(|s| s.shells = 200u32.into());
    let game = rig.table.service.answer().map_or(0, |a| a.game);
    {
        let mut desk = Desk {
            igloo: &mut rig.igloo,
            settings: &mut rig.settings,
            notes: &mut rig.notes,
            moves: true,
            village: &mut Default::default(),
        };
        rig.table.sit(&mut desk, game, Kind::Shells(50));
    }
    rig.settle();
    assert_eq!(
        (
            rig.igloo.get().shells,
            rig.igloo.get().poker.hold,
            rig.table.service.answer().and_then(mine_of)
        ),
        (200u32.into(), None, None)
    );
}

#[test]
fn a_finished_game_is_paid_once_and_told() {
    let mut rig = Rig::new("over", "paid");
    rig.until(|r| r.table.service.answer().is_some_and(|a| a.owed.is_empty()));
    // 1140, plus the 130 the pot owes; 50 were already held.
    assert_eq!(
        (rig.igloo.get().shells, rig.igloo.get().poker.hold),
        (1270u32.into(), None)
    );
    assert!(
        rig.table
            .service
            .answer()
            .is_some_and(|a| a.owed.is_empty()),
        "the site was told"
    );
    assert!(
        rig.settle().contains("You won 80 shells."),
        "in shells of one's own"
    );
    rig.settle();
    assert_eq!(rig.igloo.get().shells, 1270);
    assert!(rig.igloo.get().poker.finished);
    // And for the counters, once.
    let results = rig.igloo.get().stats.games["holdem"].friends;
    assert_eq!(results.won + results.lost, 1);
}

#[test]
fn a_hand_that_ended_is_counted_once() {
    let mut rig = Rig::new("showdown", "counted");
    rig.until(|r| r.igloo.get().stats.holdem.friends.hands > 0);
    rig.settle();
    assert_eq!(rig.igloo.get().stats.holdem.friends.hands, 1);
}

#[test]
fn a_day_without_the_site_gives_the_buy_in_back() {
    let mut rig = Rig::new("off", "silent");
    rig.igloo.update(|s| {
        s.shells = 100u32.into();
        s.poker.hold = Some(crate::games::holdem::Hold {
            ticket: 9,
            game: 1,
            chips: 50,
            since: now_secs() - money::SILENT_SECS,
            ..Default::default()
        });
    });
    // A PC just woken tries a few times before it gives up.
    rig.settle();
    assert_eq!(rig.igloo.get().shells, 100);
    for _ in 0..TRIES {
        rig.table.service.retry();
        rig.settle();
    }
    assert_eq!(
        (rig.igloo.get().shells, rig.igloo.get().poker.hold),
        (150u32.into(), None)
    );
    assert_eq!(rig.notes.newest_first().count(), 1);
}

#[test]
fn leaving_mid_game_says_so_once() {
    let mut rig = Rig::new("turn", "leave");
    rig.settle();
    rig.table.left();
    let poll = |rig: &mut Rig| {
        rig.table
            .poll(&rig.ctx.clone(), &mut rig.igloo, &mut rig.notes)
    };
    poll(&mut rig);
    assert_eq!(rig.notes.newest_first().count(), 1);
    // Back again: the seat is taken back.
    rig.settle();
    assert!(rig
        .table
        .service
        .answer()
        .and_then(mine_of)
        .is_some_and(|(_, c)| !c.away));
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
    assert!(
        said.contains("Sign in with Discord") && said.contains("Solo works as always."),
        "{said}"
    );
    assert!(rig.table.service.answer().is_none() && !rig.table.on_screen());
}

#[test]
fn what_is_owed_on_returned_shells_is_asked_for_with_the_page_closed() {
    use crate::games::holdem::Returned;
    use crate::services::holdem::fake::TICKET;
    let mut rig = Rig::new("over", "dues");
    rig.igloo.update(|s| {
        s.shells = 100u32.into();
        s.poker.hold = None;
        s.poker.returned = vec![Returned {
            ticket: TICKET,
            chips: 50,
            at: now_secs(),
            ..Default::default()
        }];
    });
    for _ in 0..200 {
        rig.table
            .poll(&rig.ctx.clone(), &mut rig.igloo, &mut rig.notes);
        std::thread::sleep(Duration::from_millis(3));
    }
    // The pot's 130 less the 50 that had come back.
    assert_eq!(
        (rig.igloo.get().shells, rig.igloo.get().poker.returned.len()),
        (180u32.into(), 0)
    );
    assert!(!rig.table.on_screen());
}

#[test]
fn a_site_that_is_off_is_asked_hourly_while_something_may_be_owed() {
    use crate::games::holdem::Returned;
    let day = 86_400;
    for (age, asks) in [
        (Some(0), true),
        (Some(59 * day), true),
        (Some(61 * day), false),
        (None, false),
    ] {
        let mut rig = Rig::new("off", &format!("seldom-{}", age.map_or(99, |a| a / day)));
        rig.igloo.update(|s| {
            s.poker.returned = age
                .map(|a| Returned {
                    ticket: 9,
                    chips: 50,
                    at: now_secs() - a,
                    ..Default::default()
                })
                .into_iter()
                .collect()
        });
        for _ in 0..100 {
            rig.table
                .poll(&rig.ctx.clone(), &mut rig.igloo, &mut rig.notes);
            std::thread::sleep(Duration::from_millis(3));
        }
        assert_eq!(rig.table.service.sent(), u64::from(asks), "{age:?}");
        if asks {
            assert!(
                rig.table.service.due_in() > Duration::from_secs(3500),
                "{age:?}"
            );
        }
    }
}

#[test]
fn another_pcs_seat_is_not_given_up() {
    let mut rig = Rig::new("turn", "other-pc");
    rig.settle();
    rig.igloo.update(|s| s.poker.hold = None);
    rig.settle();
    rig.table.left();
    for _ in 0..50 {
        rig.table
            .poll(&rig.ctx.clone(), &mut rig.igloo, &mut rig.notes);
        std::thread::sleep(Duration::from_millis(3));
    }
    assert!(rig
        .table
        .service
        .answer()
        .and_then(mine_of)
        .is_some_and(|(_, c)| !c.away));
    assert_eq!(rig.notes.newest_first().count(), 0);
}

#[test]
fn a_leave_that_is_lost_is_sent_again() {
    use crate::services::holdem::{fake, Problem};
    use std::sync::{
        atomic::{AtomicUsize, Ordering},
        Arc,
    };
    let mut rig = Rig::new("turn", "lost-leave");
    let keys: Vec<String> = rig.friends.others().iter().map(|f| f.key.clone()).collect();
    let site = fake::new("turn", &keys, &buddy::key(rig.settings.get()));
    let leaves = Arc::new(AtomicUsize::new(0));
    let count = leaves.clone();
    rig.table.service = Service::fake(Arc::new(move |question| match question {
        Err(Ask::Leave) if count.fetch_add(1, Ordering::SeqCst) == 0 => Err(Problem::SiteOff),
        other => site(other),
    }));
    rig.settle();
    rig.table.left();
    let run = |rig: &mut Rig| {
        for _ in 0..200 {
            rig.table.service.retry();
            rig.table
                .poll(&rig.ctx.clone(), &mut rig.igloo, &mut rig.notes);
            std::thread::sleep(Duration::from_millis(3));
        }
    };
    run(&mut rig);
    // Sent again, and not on and on once the seat shows it.
    let sent = leaves.load(Ordering::SeqCst);
    assert!(sent >= 2, "{sent}");
    run(&mut rig);
    assert_eq!(leaves.load(Ordering::SeqCst), sent);
    assert!(rig
        .table
        .service
        .answer()
        .and_then(mine_of)
        .is_some_and(|(_, c)| c.away));
}

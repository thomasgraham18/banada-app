use banada_core::shells::Shells;

use super::{gate::*, may, PAGES};
use crate::{games::save::IglooSave, services::playtest::Kept, shell::Page};

#[test]
fn only_the_lists_pages_may_be_gone_to() {
    let every = [
        Page::Home,
        Page::Feature(0),
        Page::Feature(1),
        Page::Feature(7),
        Page::Activity,
        Page::CheckPc,
        Page::Space,
        Page::Settings,
        Page::Buddy,
        Page::SnowRun,
        Page::PolarPulse,
        Page::Igloo21,
        Page::Holdem,
        Page::Bricks,
        Page::Plinko,
        Page::Levels,
        Page::GameNight,
        Page::Fair,
        Page::Pantry,
        Page::SnowMarket,
        Page::Hours,
    ];
    let open: Vec<Page> = every.into_iter().filter(|p| may(*p)).collect();
    assert_eq!(open, [Page::Igloo21, Page::Holdem, Page::Plinko, Page::GameNight]);
    assert!(PAGES.into_iter().all(may));
}

/// The window is built from nothing but what the list allows: none of the
/// app's features, tray, Discord, friends, help, media or PC tools is so much
/// as named in it.
#[test]
fn nothing_else_of_banada_is_started() {
    let source = [include_str!("app.rs"), include_str!("screens.rs"), include_str!("tell.rs")].concat();
    for not in [
        "features::", "Feature", "Tray", "Taskbar", "DeskBuddy", "Discord", "presence", "Account", "Friends::", "friends::", "HelpBar", "help::", "Media", "media::", "Jam", "voice::", "pc_watch", "PcCheck", "SpacePage", "GameWatch",
        "Playtime", "Doorbell", "ContentChecks", "Wrapped", "wrapped", "TourUi", "tour::", "signpost", "village::", "poll_room", "poll_table", "poll_holdem", ".poll(settings", "year::", "beat", "notify::toast", "pop_up",
    ] {
        assert!(!source.contains(not), "playtest mode names {not:?}");
    }
}

fn seated() -> Kept {
    Kept { name: "Nova".into(), begun: true, ..Kept::default() }
}

#[test]
fn closed_removed_and_out_of_reach() {
    assert_eq!(door(&Kept::default(), 100, false), Door::Name);
    let mut kept = seated();
    assert_eq!(door(&kept, 100, false), Door::Room);
    kept.closed = true;
    assert_eq!(door(&kept, 100, true), Door::Room, "the hand is finished first");
    assert_eq!(door(&kept, 100, false), Door::Closed);
    kept.closed = false;
    kept.unreachable_since = 1000;
    assert_eq!(door(&kept, 1000 + OFFLINE_AFTER - 1, false), Door::Room);
    assert_eq!(door(&kept, 1000 + OFFLINE_AFTER, false), Door::Offline);
    assert_eq!(door(&kept, 1000 + OFFLINE_AFTER, true), Door::Room);
    kept.removed = true;
    assert_eq!(door(&kept, 100, true), Door::Ended);
    // Each says its own words.
    let line = |door| super::screens::words(door, "Nova").1;
    assert_eq!(line(Door::Closed), "Thanks for playing, Nova. Your buddy and your shells are kept for when it opens again.");
    assert_eq!(line(Door::Ended), "This playtest has ended for you. Thanks for playing.");
    assert_eq!(line(Door::Offline), "Banada can't reach Thomas right now.");
}

#[test]
fn broke_is_no_bet_within_reach_and_none_out() {
    let mut save = IglooSave { shells: Shells::from(5u32), ..IglooSave::default() };
    let unit = Shells::from(1u32);
    assert!(!broke(&save, unit));
    save.shells = Shells::from(4u32);
    assert!(broke(&save, unit));
    // All of it on the table: the hand is not over.
    crate::games::blackjack::set_up(&mut save, banada_core::blackjack::Stake::Shells(5), &[8, 24], &[&[9, 29]]);
    assert!(save.table.playing() && !broke(&save, unit));
}

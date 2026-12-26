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
    // "Get help" uses the help session (`services::help::Help`) and the
    // small window of `help_bar`; the friends' bar, button and history stay
    // out.
    let source = [include_str!("app.rs"), include_str!("screens.rs"), include_str!("tell.rs"), include_str!("get_help.rs")].concat();
    for not in [
        "features::", "Feature", "Tray", "Taskbar", "DeskBuddy", "Discord", "presence", "Account", "Friends::", "friends::", "HelpBar", "help::history", "popup_from", "request(move", "Media", "media::", "Jam", "voice::", "pc_watch", "PcCheck", "SpacePage", "GameWatch",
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
    assert_eq!(line(Door::Ended), "Thanks for playing, Nova.");
    assert_eq!(line(Door::Offline), "Banada tries again by itself.");
    let title = |door| super::screens::words(door, "Nova").0;
    assert_eq!([Door::Closed, Door::Ended, Door::Offline].map(title), ["Closed for now", "That\u{2019}s the playtest", "Can\u{2019}t reach Thomas"]);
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

#[test]
fn the_screens_fit_every_window() {
    use super::{screens, tell};
    use crate::shell::sizes;
    use eframe::egui::{pos2, vec2, Rect};

    let dressed = || banada_ui::buddy::Dressed::plain(banada_core::buddy::Buddy::of("pixel"));
    let asked = Kept { code: "ABCDEFGHJK".into(), ..Kept::default() };
    for (what, said, kept) in [("name", None, &asked), ("name refused", Some("A name is 2 to 14 letters."), &asked), ("name with a code", Some(screens::WRONG_CODE), &Kept::default())] {
        let mut form = screens::Form { name: "Nova".into(), said: said.map(str::to_owned), ..Default::default() };
        sizes::fits(what, |ui| {
            screens::name(ui, &mut form, kept, dressed(), false);
        });
    }
    for (what, door) in [("closed", Door::Closed), ("ended", Door::Ended), ("offline", Door::Offline)] {
        sizes::fits(what, |ui| {
            screens::closed(ui, door, "Wwwwwwwwwwwwww", dressed(), false);
        });
    }
    let mut tell = tell::Tell::opened("Plinko is fun");
    sizes::fits("Tell Thomas", |ui| {
        let title = Rect::from_min_size(pos2(ui.max_rect().left() + 40.0, ui.max_rect().top() + 30.0), vec2(180.0, 50.0));
        tell.show(ui.ctx(), title, banada_core::playtest::Place::Room, true);
    });
}

#[test]
fn two_refusals_a_minute_apart_end_it_and_one_good_answer_undoes_it() {
    let mut kept = seated();
    gone(&mut kept, 1000);
    assert!(!kept.removed && door(&kept, 1000, false) == Door::Room);
    gone(&mut kept, 1030);
    assert!(!kept.removed, "too soon");
    gone(&mut kept, 1060);
    assert_eq!(door(&kept, 1060, false), Door::Ended);
    // The site was rolled back and is itself again.
    here(&mut kept, true);
    assert_eq!(door(&kept, 1120, false), Door::Room);
    gone(&mut kept, 2000);
    here(&mut kept, true);
    gone(&mut kept, 3000);
    assert!(!kept.removed, "a good answer between them starts over");
}

#[test]
fn closed_and_open_again_is_seen_however_it_was_left() {
    // Closed while they play, then opened.
    let mut kept = seated();
    here(&mut kept, false);
    assert_eq!(door(&kept, 100, false), Door::Closed);
    // Banada restarted while closed: what was written down, then a check.
    let mut again: Kept = serde_json::from_slice(&serde_json::to_vec(&kept).unwrap()).unwrap();
    assert_eq!(door(&again, 100, false), Door::Closed);
    here(&mut again, true);
    assert_eq!(door(&again, 200, false), Door::Room);
}

#[test]
fn a_code_may_be_typed_loosely_or_as_the_whole_link() {
    use super::screens::typed_code;
    for text in ["ABCDEFGHJK", " abcde fghjk ", "ABCDE-FGHJK", "https://thomasg.ca/play#ABCDEFGHJK", "thomasg.ca/play#abcdefghjk\n"] {
        assert_eq!(typed_code(text).unwrap().as_str(), "ABCDEFGHJK", "{text:?}");
    }
    for text in ["", "ABCDEFGHJ", "https://thomasg.ca/play", "ABCDEFGHJK#", "ABCDEFGHJ0", "ABCDE_FGHJK"] {
        assert!(typed_code(text).is_none(), "{text:?}");
    }
}

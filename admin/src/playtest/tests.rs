use std::sync::atomic::{AtomicUsize, Ordering};

use banada_core::playtest::{Game, Happened, Last, Played};

use super::*;

const PC: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
const OTHER: &str = "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";
const NOW: u64 = 1_800_000_000;

struct Scratch(PathBuf, Store);

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn scratch() -> Scratch {
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    let dir = std::env::temp_dir().join(format!("banada-playtest-{}-{}", std::process::id(), NEXT.fetch_add(1, Ordering::Relaxed)));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(dir.join("usage")).unwrap();
    let store = Store::new(dir.join("usage"));
    Scratch(dir, store)
}

/// An open playtest and its code.
fn open() -> (Scratch, String) {
    let s = scratch();
    s.1.open().unwrap();
    let code = s.1.view(NOW).unwrap().code.unwrap().as_str().to_owned();
    (s, code)
}

fn id_of(s: &Scratch) -> String {
    s.1.view(NOW).unwrap().people[0].id.clone()
}

#[test]
fn a_guest_never_reaches_the_friends_lists() {
    let (s, code) = open();
    s.1.join(&code, "Dex", PC, NOW).unwrap();
    for file in ["approved.json", "accounts.json", "buddies.json", "village.json", "labels.json"] {
        assert!(!s.0.join("usage").join(file).exists(), "{file}");
    }
}

#[test]
fn one_code_for_good_and_closing_keeps_everything() {
    let s = scratch();
    assert!(s.1.view(NOW).unwrap().code.is_none());
    let (s, code) = open();
    s.1.join(&code, "Dex", PC, NOW).unwrap();
    s.1.close().unwrap();
    let view = s.1.view(NOW).unwrap();
    assert!(!view.open && view.people.len() == 1);
    s.1.open().unwrap();
    assert_eq!(s.1.view(NOW).unwrap().code.unwrap().as_str(), code);
}

#[test]
fn the_token_is_kept_only_as_a_hash_and_a_new_join_replaces_it() {
    let (s, code) = open();
    let (first, _) = s.1.join(&code.to_lowercase(), "Dex", PC, NOW).unwrap();
    assert_eq!(first.len(), 64);
    let kept = fs::read_to_string(s.0.join("usage").join(FILE)).unwrap();
    assert!(!kept.contains(&first) && kept.contains(&hashed(&first)));
    let old = s.1.guest(PC, &first).unwrap();
    let (second, name) = s.1.join(&code, "Somebody", PC, NOW).unwrap();
    assert_eq!(name, "Dex", "the same guest");
    assert_eq!(s.1.view(NOW).unwrap().people.len(), 1);
    assert!(s.1.guest(PC, &first).is_err());
    assert_eq!(s.1.check(&old, NOW), Err(No::Refused));
    assert!(s.1.guest(PC, &second).is_ok());
    assert!(s.1.guest(OTHER, &second).is_err(), "bound to the PC");
}

#[test]
fn the_removed_and_the_wrong_are_refused_alike_and_closed_is_only_for_the_right() {
    let (s, code) = open();
    let (token, _) = s.1.join(&code, "Dex", PC, NOW).unwrap();
    assert_eq!(s.1.join("ZZZZZZZZZZ", "Dex", OTHER, NOW), Err(No::Refused));
    assert!(s.1.remove(&id_of(&s), NOW).unwrap());
    assert_eq!(s.1.join(&code, "Dex", PC, NOW), Err(No::Refused));
    assert!(matches!(s.1.guest(PC, &token), Err(No::Refused)));
    s.1.close().unwrap();
    assert_eq!(s.1.join(&code, "Dex", PC, NOW), Err(No::Refused), "removed never learns");
    assert_eq!(s.1.join("ZZZZZZZZZZ", "Dex", OTHER, NOW), Err(No::Refused), "nor a wrong code");
    assert_eq!(s.1.code_is_open("ZZZZZZZZZZ"), Err(No::Refused));
    assert_eq!(s.1.join(&code, "Dex", OTHER, NOW), Err(No::Closed));
    assert_eq!(s.1.code_is_open(&code), Err(No::Closed));
}

#[test]
fn every_request_of_a_guest_asks_again_whether_it_is_open() {
    let (s, code) = open();
    let (token, _) = s.1.join(&code, "Dex", PC, NOW).unwrap();
    let guest = s.1.guest(PC, &token).unwrap();
    s.1.close().unwrap();
    assert_eq!(s.1.check(&guest, NOW), Ok((false, "Dex".to_owned())));
    assert_eq!(s.1.stats(&guest, Stats::default(), NOW), Err(No::Closed));
    assert_eq!(s.1.note(&guest, Place::Room, "hi", None, NOW), Err(No::Closed));
    s.1.open().unwrap();
    assert_eq!(s.1.rename(&id_of(&s), "Sunny", NOW), Ok(true));
    assert_eq!(s.1.check(&guest, NOW), Ok((true, "Sunny".to_owned())));
}

#[test]
fn a_damaged_file_lets_nobody_in_and_is_left_alone() {
    let (s, code) = open();
    let (token, _) = s.1.join(&code, "Dex", PC, NOW).unwrap();
    let file = s.0.join("usage").join(FILE);
    for damage in ["{ nonsense", "{}", r#"{"code":"x","open":true,"guests":[]}"#] {
        fs::write(&file, damage).unwrap();
        assert_eq!(s.1.join(&code, "Dex", PC, NOW), Err(No::Broken));
        assert!(matches!(s.1.guest(PC, &token), Err(No::Broken)));
        assert_eq!(s.1.code_is_open(&code), Err(No::Broken));
        assert!(matches!(s.1.view(NOW), Err(No::Broken)));
        assert_eq!(s.1.open(), Err(No::Broken));
        assert_eq!(s.1.close(), Err(No::Broken));
        s.1.tidy(NOW);
        assert_eq!(fs::read_to_string(&file).unwrap(), damage);
    }
    fs::remove_file(&file).unwrap();
    assert_eq!(s.1.join(&code, "Dex", PC, NOW), Err(No::Refused), "never opened");
    assert!(matches!(s.1.guest(PC, &token), Err(No::Refused)));
    s.1.close().unwrap();
    assert!(!file.exists());
}

#[test]
fn names_are_checked_and_a_look_alike_is_only_marked_for_the_owner() {
    let (s, code) = open();
    fs::write(s.0.join("usage").join("labels.json"), format!(r#"{{"{OTHER}":"Sunny"}}"#)).unwrap();
    assert!(matches!(s.1.join(&code, "Idiot", PC, NOW), Err(No::Name(_))));
    assert!(matches!(s.1.join(&code, "A", PC, NOW), Err(No::Name(_))));
    assert_eq!(s.1.join(&code, "Sunny", PC, NOW).unwrap().1, "Sunny");
    assert!(s.1.view(NOW).unwrap().people[0].looks_like);
    s.1.rename(&id_of(&s), "Dex", NOW).unwrap();
    assert!(!s.1.view(NOW).unwrap().people[0].looks_like);
    s.1.rename(&id_of(&s), "Thomas", NOW).unwrap();
    assert!(s.1.view(NOW).unwrap().people[0].looks_like);
}

#[test]
fn a_hundred_guests_and_each_one_is_limited() {
    let (s, code) = open();
    for n in 0..wire::GUESTS_MOST {
        s.1.join(&code, "Dex", &format!("{n:032x}"), NOW).unwrap();
    }
    assert_eq!(s.1.join(&code, "Dex", PC, NOW), Err(No::Refused));
    assert!(s.1.view(NOW).unwrap().full);
    let (token, _) = s.1.join(&code, "Dex", &format!("{:032x}", 0), NOW).unwrap();
    let guest = s.1.guest(&format!("{:032x}", 0), &token).unwrap();
    for _ in 0..wire::CHECKS_A_MINUTE {
        s.1.check(&guest, NOW).unwrap();
    }
    assert_eq!(s.1.check(&guest, NOW + 59), Err(No::TooMany));
    assert!(s.1.check(&guest, NOW + 60).is_ok());
    s.1.stats(&guest, Stats::default(), NOW).unwrap();
    assert_eq!(s.1.stats(&guest, Stats::default(), NOW + 9), Err(No::TooMany));
    s.1.stats(&guest, Stats::default(), NOW + 60).unwrap();
    for _ in 0..wire::NOTES_A_DAY {
        s.1.note(&guest, Place::Room, "hi", None, NOW).unwrap();
    }
    assert_eq!(s.1.note(&guest, Place::Room, "hi", None, NOW), Err(No::TooMany));
    assert!(s.1.note(&guest, Place::Room, "hi", None, NOW + DAY).is_ok());
}

fn png(wide: u32, high: u32) -> Vec<u8> {
    let mut bytes = Vec::new();
    image::RgbaImage::new(wide, high).write_to(&mut Cursor::new(&mut bytes), image::ImageFormat::Png).unwrap();
    bytes
}

#[test]
fn a_picture_is_measured_first_made_anew_and_only_so_many_are_kept() {
    let (s, code) = open();
    let (token, _) = s.1.join(&code, "Dex", PC, NOW).unwrap();
    let guest = s.1.guest(PC, &token).unwrap();
    // A header that claims a huge picture, with nothing behind it.
    let mut bomb = png(2, 2);
    bomb[16..24].copy_from_slice(&[0, 0, 200, 0, 0, 0, 200, 0]);
    let too_wide = png(wire::PICTURE_WIDE + 1, 1);
    let too_high = png(1, wire::PICTURE_HIGH + 1);
    let mut too_big = png(2, 2);
    too_big.resize(wire::PICTURE_BYTES + 1, 0);
    for bad in [&bomb[..], &too_wide, &too_high, &too_big, b"GIF89a....", b"<svg/>", &[]] {
        assert_eq!(s.1.note(&guest, Place::Holdem, "look", Some(bad), NOW), Err(No::Bad));
    }
    assert!(s.1.view(NOW).unwrap().notes.is_empty());
    s.1.note(&guest, Place::Holdem, " lo\u{7}ok ", Some(&png(40, 30)), NOW + DAY).unwrap();
    let note = &s.1.view(NOW).unwrap().notes[0];
    assert!(note.picture && note.unread && note.text == "look" && note.from == "Dex");
    let kept = s.1.picture(&note.id).unwrap();
    assert!(kept.starts_with(&[0xff, 0xd8, 0xff]));
    assert!(s.1.picture("nothing").is_none());
    s.1.notes_read(NOW).unwrap();
    assert!(!s.1.view(NOW).unwrap().notes[0].unread);

    let small = png(1, 1);
    for n in 0..PICTURES_MOST as u64 {
        s.1.note(&guest, Place::Room, "more", Some(&small), NOW + DAY * (2 + n / 20)).unwrap();
    }
    assert_eq!(fs::read_dir(s.0.join("usage").join(PICTURES)).unwrap().count(), PICTURES_MOST);
    let view = s.1.view(NOW).unwrap();
    assert!(!view.notes.last().unwrap().picture, "the oldest gave its picture up");
}

#[test]
fn counts_never_go_down_and_numbers_are_clamped() {
    let (s, code) = open();
    let (token, _) = s.1.join(&code, "Dex", PC, NOW).unwrap();
    let guest = s.1.guest(PC, &token).unwrap();
    let mut first = Stats { opened: 3, broke: u64::MAX, usual_bet: 50, last: Some(Last { at: Place::Igloo21, what: Happened::Won }), ..Stats::default() };
    first.games.insert(Game::Plinko, Played { seconds: 100, rounds: 9, won: 4 });
    s.1.stats(&guest, first, NOW).unwrap();
    let later = Stats { opened: 1, usual_bet: 10, ..Stats::default() };
    s.1.stats(&guest, later, NOW + 60).unwrap();
    let kept = &s.1.view(NOW).unwrap().people[0].stats;
    assert_eq!((kept.opened, kept.broke, kept.usual_bet), (3, 1_000_000, 10));
    assert_eq!(kept.games[&Game::Plinko], Played { seconds: 100, rounds: 9, won: 4 });
    assert!(kept.last.is_some());
}

#[test]
fn a_stay_counts_from_where_they_went_and_anew_after_a_silence() {
    let (s, code) = open();
    let (token, _) = s.1.join(&code, "Dex", PC, NOW).unwrap();
    let guest = s.1.guest(PC, &token).unwrap();
    let since = || s.1.view(NOW).unwrap().people[0].since;
    let at = |place, what| Stats { last: Some(Last { at: place, what }), ..Stats::default() };
    assert_eq!(since(), NOW);
    s.1.stats(&guest, at(Place::Igloo21, Happened::Looked), NOW + 20).unwrap();
    s.1.stats(&guest, at(Place::Igloo21, Happened::Won), NOW + 100).unwrap();
    s.1.check(&guest, NOW + 160).unwrap();
    assert_eq!(since(), NOW + 20);
    s.1.check(&guest, NOW + 5000).unwrap();
    assert_eq!(since(), NOW + 5000);
}

#[test]
fn after_ninety_days_only_the_numbers_stay() {
    let (s, code) = open();
    let (token, _) = s.1.join(&code, "Dex", PC, NOW).unwrap();
    let guest = s.1.guest(PC, &token).unwrap();
    s.1.stats(&guest, Stats { opened: 7, ..Stats::default() }, NOW).unwrap();
    s.1.note(&guest, Place::Room, "the secret words", Some(&png(2, 2)), NOW).unwrap();
    s.1.tidy(NOW + FORGET_AFTER - 1);
    assert_eq!(s.1.view(NOW).unwrap().people.len(), 1);
    s.1.tidy(NOW + FORGET_AFTER);
    let kept = fs::read_to_string(s.0.join("usage").join(FILE)).unwrap();
    for gone in ["Dex", PC, &hashed(&token), "the secret words"] {
        assert!(!kept.contains(gone), "{gone}");
    }
    assert!(kept.contains(r#""opened":7"#));
    assert_eq!(fs::read_dir(s.0.join("usage").join(PICTURES)).unwrap().count(), 0);
}

#[test]
fn the_closing_numbers_count_ten_seconds_after_the_last() {
    let (s, code) = open();
    let (token, _) = s.1.join(&code, "Dex", PC, NOW).unwrap();
    let guest = s.1.guest(PC, &token).unwrap();
    let with = |rounds, won| Stats { games: [(Game::Igloo21, Played { seconds: 1, rounds, won })].into(), ..Stats::default() };
    s.1.stats(&guest, with(5, 2), NOW).unwrap();
    assert_eq!(s.1.stats(&guest, with(6, 3), NOW + 9), Err(No::TooMany));
    s.1.stats(&guest, with(7, 4), NOW + 10).unwrap();
    assert_eq!(s.1.view(NOW + 10).unwrap().people[0].stats.games[&Game::Igloo21], Played { seconds: 1, rounds: 7, won: 4 });
    // Won only goes up, and is never more than were played.
    s.1.stats(&guest, with(8, 1), NOW + 30).unwrap();
    assert_eq!(s.1.view(NOW + 30).unwrap().people[0].stats.games[&Game::Igloo21].won, 4);
    s.1.stats(&guest, with(9, 500), NOW + 50).unwrap();
    assert_eq!(s.1.view(NOW + 50).unwrap().people[0].stats.games[&Game::Igloo21].won, 9);
}

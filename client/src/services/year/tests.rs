use super::*;
use crate::{
    games::{blackjack, blackjack::Stake, economy, gift, save::Igloo},
    services::account,
};
use banada_core::buddy::Gift;

struct Data(PathBuf);

impl Data {
    fn new(name: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("banada-year-test-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        Data(dir)
    }

    fn recorder(&self, who: &str) -> Recorder {
        let mut recorder = Recorder::new(Some(self.0.clone()));
        recorder.set_who(who);
        recorder
    }

    fn year(&self, who: &str, year: u16) -> Option<Year> {
        Year::load_from(&self.0, who, year)
    }
}

impl Drop for Data {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn note(day: &str, event: Event) -> Note {
    Note { day: day.into(), event }
}

fn opened(day: &str) -> Note {
    note(day, Event::Opened { hour: 20 })
}

fn together(day: &str, key: &str, name: &str) -> Note {
    note(day, Event::Together { key: key.into(), name: name.into() })
}

#[test]
fn each_event_lands_in_the_year_of_its_date() {
    let data = Data::new("rollover");
    data.recorder("sam").record(&[opened("2027-12-31"), note("2027-12-31", Event::Pet), opened("2028-01-01")]);
    let (old, new) = (data.year("sam", 2027).unwrap(), data.year("sam", 2028).unwrap());
    assert_eq!((old.total_days(), old.pets, new.total_days(), new.pets), (1, 1, 1, 0));
    assert_eq!((old.year, old.schema, old.longest_run(), new.longest_run()), (2027, 1, 1, 1));
    data.recorder("sam").record(&[note("not a date", Event::Pet)]);
    assert_eq!(years_in(&data.0, "sam", "2028-01-01"), [2027, 2028]);
}

#[test]
fn a_clock_set_back_counts_no_day_twice() {
    let data = Data::new("back");
    let mut recorder = data.recorder("sam");
    recorder.record(&[opened("2027-03-05"), opened("2027-03-06")]);
    recorder.record(&[note("2027-03-05", Event::Opened { hour: 8 })]);
    drop(recorder);
    // Also after a restart.
    data.recorder("sam").record(&[opened("2027-03-05"), together("2027-03-05", "k", "Jo")]);
    data.recorder("sam").record(&[together("2027-03-06", "k", "Jo"), together("2027-03-05", "k", "Jo")]);
    let year = data.year("sam", 2027).unwrap();
    assert_eq!((year.total_days(), year.parts), (2, [0, 0, 2, 0]));
    assert_eq!((year.company.len(), year.friends["k"].days.count()), (2, 2));
}

#[test]
fn a_year_from_the_future_stays_hidden() {
    let data = Data::new("future");
    data.recorder("sam").record(&[opened("2027-02-01"), opened("2031-02-01")]);
    assert_eq!(years_in(&data.0, "sam", "2027-02-02"), [2027]);
    assert_eq!(years_in(&data.0, "sam", "2031-02-02"), [2027, 2031]);
    assert_eq!(years_in(&data.0, "nobody", "2031-02-02"), [0u16; 0]);
}

#[test]
fn a_leap_day_is_a_day_like_any_other() {
    let mut year = Year::new(2028);
    for day in ["2028-02-28", "2028-02-29", "2028-03-01", "2028-12-31"] {
        assert!(year.apply(day, &Event::Opened { hour: 9 }));
    }
    assert_eq!((year.longest_run(), year.days_by_month()[1]), (3, 2));
    let mut bits = DayBits::default();
    assert!(bits.insert("02-29") && bits.insert("12-31") && !bits.insert("02-29") && !bits.insert("02-30"));
    assert_eq!(bits.count(), 2);
    // No leap day in 2027: February's end runs into March.
    let mut year = Year::new(2027);
    for day in ["2027-02-28", "2027-03-01"] {
        year.apply(day, &Event::Opened { hour: 9 });
    }
    assert_eq!(year.longest_run(), 2);
}

#[test]
fn the_longest_run_and_the_busiest_month() {
    let mut year = Year::new(2027);
    assert_eq!((year.longest_run(), year.busiest_month(), year.total_days()), (0, None, 0));
    for day in ["01-30", "01-31", "02-01", "02-02", "04-10", "04-12", "04-14", "04-16", "04-18"] {
        year.apply(&format!("2027-{day}"), &Event::Opened { hour: 9 });
    }
    assert_eq!((year.total_days(), year.longest_run(), year.busiest_month()), (9, 4, Some(4)));
    assert_eq!(year.days_by_month()[..4], [2, 2, 0, 5]);
}

#[test]
fn everything_is_capped() {
    let mut year = Year::new(2027);
    let long = "x".repeat(500);
    for i in 0..100u32 {
        for _ in 0..=u32::from(i == 0) {
            year.apply("2027-05-01", &Event::Minute { pack: format!("{i:03}{long}"), sitting: 1 });
        }
        year.apply("2027-05-01", &Event::Together { key: format!("{i:032}"), name: long.clone() });
        year.apply("2027-05-01", &Event::Hat(format!("{i}{long}")));
    }
    assert_eq!((year.packs.len(), year.friends.len(), year.moments.len()), (40, 40, 60));
    assert!(year.packs.keys().all(|k| k.len() == NAME) && year.packs.keys().any(|k| k.starts_with("000")), "the most played stays");
    assert!(year.to_bytes().len() <= MAX_BYTES);
    // Even all the days of a year and the longest names fit, or are trimmed.
    let wide = "\u{1F427}".repeat(500);
    for i in 0..40 {
        year.apply("2027-05-01", &Event::Together { key: format!("{i:032}"), name: wide.clone() });
    }
    year.other.insert("big".into(), Value::String("y".repeat(MAX_BYTES)));
    assert!(year.to_bytes().len() <= MAX_BYTES);
}

#[test]
fn a_damaged_file_is_set_aside() {
    let data = Data::new("damaged");
    let path = file(&data.0, "sam", 2027);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(&path, "{ not json").unwrap();
    assert_eq!(data.year("sam", 2027), None);
    assert!(path.exists(), "only looking changes nothing");
    data.recorder("sam").record(&[opened("2027-01-02")]);
    assert_eq!(data.year("sam", 2027).unwrap().total_days(), 1);
    let kept = fs::read_dir(path.parent().unwrap()).unwrap().filter_map(Result::ok).any(|e| e.file_name().to_string_lossy().contains("damaged"));
    assert!(kept);
    // One bad field costs only itself; unknown ones are kept.
    fs::write(&path, r#"{"schema": 1, "pets": "many", "slides": 4, "later": 7}"#).unwrap();
    data.recorder("sam").record(&[note("2027-01-03", Event::Pet)]);
    let year = data.year("sam", 2027).unwrap();
    assert_eq!((year.pets, year.slides, year.other["later"].as_u64()), (1, 4, Some(7)));
}

#[test]
fn a_newer_file_is_never_written_over() {
    let data = Data::new("newer");
    let path = file(&data.0, "sam", 2026);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    let newer = r#"{"schema": 2, "friends": {"k": {"name": "Jo"}}}"#;
    fs::write(&path, newer).unwrap();
    let mut recorder = data.recorder("sam");
    recorder.record(&[opened("2026-12-30")]);
    recorder.snapshot("2026-12-30", &BuddySave::default(), &IglooSave::default());
    recorder.lineup(std::iter::empty());
    drop(recorder);
    assert_eq!(fs::read_to_string(&path).unwrap(), newer);
    assert_eq!(data.year("sam", 2026), None);
}

#[test]
fn a_folder_that_cant_be_used_disturbs_nothing() {
    let data = Data::new("blocked");
    fs::write(data.0.join("years"), "a file where the folder goes").unwrap();
    let mut recorder = data.recorder("sam");
    recorder.record(&[opened("2027-01-02")]);
    recorder.lineup(std::iter::empty());
    drop(recorder);
    let mut nowhere = Recorder::new(None);
    nowhere.set_who("sam");
    nowhere.record(&[opened("2027-01-02")]);
}

#[test]
fn the_first_sign_in_takes_local_over_and_the_next_one_starts_fresh() {
    let data = Data::new("account");
    let mut settings = Settings::default();
    assert_eq!(who(&settings), "local");
    let mut recorder = data.recorder(&who(&settings));
    recorder.record(&[opened("2027-06-01")]);
    settings.buddy_of = account::somebody("sam").key;
    recorder.set_who(&who(&settings));
    recorder.record(&[opened("2027-06-02")]);
    let sam = who(&settings);
    settings.buddy_of = account::somebody("jo").key;
    recorder.set_who(&who(&settings));
    recorder.record(&[opened("2027-06-03")]);
    let jo = who(&settings);
    drop(recorder);
    assert_eq!(data.year(&sam, 2027).unwrap().total_days(), 2);
    assert_eq!(data.year(&jo, 2027).unwrap().total_days(), 1);
    assert_eq!(data.year("local", 2027), None);
    // Signed in again after the settings were lost: nothing is mixed, and
    // nobody else gets what was counted meanwhile.
    data.recorder("local").record(&[opened("2027-06-04")]);
    drop(data.recorder(&sam));
    assert_eq!(data.year("local", 2027), None);
    assert_eq!(data.year(&sam, 2027).unwrap().total_days(), 2);
    drop(data.recorder("new"));
    assert_eq!(data.year("new", 2027), None);
    assert_eq!(folder_name("../..\\x:y"), "xy");
}

#[test]
fn the_igloo_counts_hands_and_what_was_earned_and_spent() {
    let start = IglooSave { shells: 1000, ..IglooSave::default() };
    let after = |from: &IglooSave, change: &dyn Fn(&mut IglooSave)| {
        let mut save = from.clone();
        change(&mut save);
        (igloo_events(from, &save), save)
    };
    // Shells outside the table.
    assert_eq!(after(&start, &|s| s.shells += 20).0, [Event::Shells { earned: 20, spent: 0 }]);
    assert_eq!(after(&start, &|s| s.shells -= 15).0, [Event::Shells { earned: 0, spent: 15 }]);
    // A gift is neither.
    let gift = Gift { id: "g".into(), shells: 50, ..Gift::default() };
    assert_eq!(after(&start, &|s| drop(gift::apply(s, &gift))).0, []);
    // A hand in the middle, then finished: the stake is neither.
    let mut open = start.clone();
    blackjack::set_up(&mut open, Stake::Shells(10), &[9, 6], &[&[9, 7]]);
    assert_eq!(igloo_events(&start, &open), []);
    let (events, done) = after(&open, &blackjack::stand);
    assert!(matches!(events[..], [Event::Hands { played: 1, .. }]), "{events:?}");
    // Looking at a finished hand again adds nothing.
    assert_eq!(after(&done, &|s| s.muted = true).0, []);
    // A blackjack on the deal is over at once; so is each hand of a real shoe.
    let mut naturals = 0;
    for seed in 1..400u64 {
        let (events, dealt) = after(&start, &|s| blackjack::deal(s, Stake::Shells(10), || seed).unwrap());
        let over = dealt.table.round.as_ref().unwrap().over();
        assert_eq!(events.len(), usize::from(over), "seed {seed}");
        naturals += u32::from(over);
    }
    assert!(naturals > 0);
    // Split hands count one each, and the lost ones as the Walrus's.
    let mut split = start.clone();
    blackjack::set_up(&mut split, Stake::Shells(10), &[9, 9], &[&[9, 8], &[9, 7]]);
    let (events, one) = after(&split, &blackjack::stand);
    assert_eq!(events, []);
    assert_eq!(after(&one, &blackjack::stand).0, [Event::Hands { played: 2, lost: 2 }]);
}

#[test]
fn nights_and_pearls_are_counted_once() {
    let mut before = IglooSave::default();
    before.night_mut(1).pearls[0] = true;
    let mut after = before.clone();
    economy::cleared(&mut after, 1, [true, true, true], false);
    let events = igloo_events(&before, &after);
    assert!(events.contains(&Event::Night(1)) && events.contains(&Event::Pearls(2)), "{events:?}");
    assert!(igloo_events(&after, &after.clone()).is_empty());
    // The igloo queues them with today's date.
    let mut igloo = Igloo::open(None, "x");
    igloo.update(|s| s.night_mut(0).cleared = true);
    let notes = igloo.take_notes();
    assert_eq!((notes.len(), notes[0].event.clone()), (1, Event::Night(0)));
    assert!(year_of(&notes[0].day).is_some() && igloo.take_notes().is_empty());
}

#[test]
fn friends_who_are_gone_lose_their_names_but_not_the_days() {
    let data = Data::new("names");
    let mut recorder = data.recorder("sam");
    recorder.record(&[together("2027-01-01", "a", "Jo"), together("2028-01-01", "a", "Jo"), together("2028-01-01", "b", "Mo")]);
    recorder.lineup(["b"].into_iter());
    recorder.record(&[note("2028-01-02", Event::Together { key: "b".into(), name: String::new() })]);
    drop(recorder);
    let (old, new) = (data.year("sam", 2027).unwrap(), data.year("sam", 2028).unwrap());
    assert_eq!((old.friends["a"].name.as_str(), old.friends["a"].days.count()), ("", 1));
    assert_eq!((new.friends["a"].name.as_str(), new.friends["b"].name.as_str()), ("", "Mo"));
    assert_eq!((new.friends["b"].days.count(), new.company.len()), (2, 2));
}

fn buddy(days: u32, since: &str) -> BuddySave {
    BuddySave { days, since: since.into(), played: 90, ..BuddySave::default() }
}

#[test]
fn the_first_winter_is_kept_up_to_date_through_2026() {
    let data = Data::new("winter");
    let mut recorder = data.recorder("sam");
    let mut igloo = IglooSave::default();
    igloo.night_mut(0).cleared = true;
    recorder.snapshot("2026-12-21", &buddy(2, "2026-12-20"), &igloo);
    recorder.snapshot("2026-12-31", &buddy(9, "2026-12-20"), &igloo);
    recorder.snapshot("2027-01-01", &buddy(10, "2026-12-20"), &igloo);
    drop(recorder);
    let year = data.year("sam", 2026).unwrap();
    let winter = year.first_winter.as_ref().unwrap();
    assert_eq!((winter.days, winter.played, winter.nights_cleared), (9, 90, 1));
    assert!(founding_friend(&buddy(9, "2026-12-20"), None));
    assert!(founding_friend(&buddy(9, ""), Some(&year)));
    assert!(!founding_friend(&buddy(9, ""), None) && !founding_friend(&buddy(9, "2027-01-01"), Some(&year)));
}

#[test]
fn a_first_run_in_january_copies_the_winter_once() {
    let data = Data::new("late");
    let igloo = IglooSave::default();
    data.recorder("sam").snapshot("2027-01-04", &buddy(9, "2026-12-22"), &igloo);
    data.recorder("sam").snapshot("2027-01-05", &buddy(10, "2026-12-22"), &igloo);
    assert_eq!(data.year("sam", 2026).unwrap().first_winter.unwrap().days, 9);
    // Not for a buddy of this January, and not from February on.
    data.recorder("new").snapshot("2027-01-04", &buddy(3, "2027-01-02"), &igloo);
    data.recorder("slow").snapshot("2027-02-01", &buddy(9, "2026-12-22"), &igloo);
    assert_eq!((data.year("new", 2026), data.year("slow", 2026)), (None, None));
}

#[test]
fn a_sitting_ends_with_the_pack_or_the_year() {
    let mut sitting = Sitting::default();
    assert_eq!((sitting.minute("a", 2027), sitting.minute("a", 2027), sitting.minute("b", 2027)), (1, 2, 1));
    assert_eq!(sitting.minute("b", 2028), 1);
    sitting.stop();
    assert_eq!(sitting.minute("b", 2028), 1);
    let mut year = Year::new(2027);
    for (pack, sitting) in [("a", 1), ("a", 2), ("b", 1)] {
        year.apply("2027-04-03", &Event::Minute { pack: pack.into(), sitting });
    }
    assert_eq!(year.longest, Longest { minutes: 2, day: "04-03".into(), pack: "a".into() });
    assert_eq!((year.packs["a"], year.packs["b"]), (2, 1));
}

use banada_core::buddy::{Buddy, Stage};
use banada_ui::{buddy::Dressed, sprite};

use super::{postcard::*, *};
use crate::services::year::Pal;

fn winter() -> FirstWinter {
    FirstWinter {
        days: 9,
        since: "2026-12-21".into(),
        played: 860,
        best: 620,
        nights_cleared: 2,
        pets: 37,
        packs: [("Dirt Town".to_owned(), 500), ("Sky Camp".to_owned(), 100)].into(),
        ..Default::default()
    }
}

fn dressed() -> Dressed {
    Dressed {
        stage: Stage::Grown,
        ..Dressed::plain(Buddy::of("a PC"))
    }
}

fn data(friends: &[&str]) -> Data {
    Data::new(
        &winter(),
        "Biscuit",
        Some("Thomas".into()),
        dressed(),
        friends.iter().map(|f| f.to_string()).collect(),
    )
}

#[test]
fn the_first_winter_is_open_from_release_to_january_31() {
    for day in ["2026-12-18", "2026-12-31", "2027-01-01", "2027-01-31"] {
        assert_eq!(edition(day), Some(2026), "{day}");
    }
    for day in [
        "2026-12-17",
        "2026-06-01",
        "2027-02-01",
        "2027-12-14",
        "2028-01-16",
        "nonsense",
        "",
    ] {
        assert_eq!(edition(day), None, "{day}");
    }
    // Later ones: December 15 to January 15.
    assert_eq!(edition("2027-12-15"), Some(2027));
    assert_eq!(edition("2028-01-15"), Some(2027));
    assert_eq!(edition("2028-12-31"), Some(2028));
}

#[test]
fn metres_read_like_words() {
    assert_eq!(metres(620), "620 m");
    assert_eq!(metres(1840), "1,840 m");
}

#[test]
fn four_cards_with_the_players_own_numbers() {
    let cards = cards(&winter(), "Biscuit");
    let said: Vec<_> = cards
        .iter()
        .map(|c| (c.eyebrow, c.big.as_str(), c.label.as_str()))
        .collect();
    assert_eq!(
        said[0],
        (
            "You were early",
            "Day 4",
            "of Banada, when you first came in"
        )
    );
    assert_eq!(
        said[1],
        ("So far", "9 days", "at the igloo \u{b7} 14 h played")
    );
    assert_eq!(said[2].2, "best slide \u{b7} 2 Nights cleared");
    assert_eq!(
        said[3],
        ("Us", "Biscuit", "hatched Dec 21 \u{b7} petted 37 times")
    );
}

#[test]
fn a_card_or_line_with_nothing_to_say_is_skipped() {
    assert!(cards(&FirstWinter::default(), "Biscuit").is_empty());
    let w = FirstWinter {
        days: 1,
        ..Default::default()
    };
    let only = cards(&w, "Biscuit");
    assert_eq!(only.len(), 1);
    assert_eq!(
        (only[0].big.as_str(), only[0].label.as_str()),
        ("1 day", "at the igloo")
    );
    // Only played, only Nights, only pets.
    let w = FirstWinter {
        played: 40,
        nights_cleared: 1,
        pets: 1,
        ..Default::default()
    };
    let said: Vec<_> = cards(&w, "Biscuit")
        .into_iter()
        .map(|c| format!("{} {}", c.big, c.label))
        .collect();
    assert_eq!(
        said,
        [
            "40 min played",
            "1 Night cleared in Polar Pulse",
            "Biscuit petted 1 time"
        ]
    );
    // A day nobody knows is never made up.
    for since in ["", "soon", "2027-01-02"] {
        let w = FirstWinter {
            since: since.into(),
            days: 2,
            ..Default::default()
        };
        assert_eq!(cards(&w, "Biscuit").len(), 1, "{since}");
    }
}

#[test]
fn friends_are_listed_by_the_alphabet_without_those_who_left() {
    let friends = ["mike", "Sam", "", "Jess"]
        .iter()
        .enumerate()
        .map(|(i, n)| {
            (
                i.to_string(),
                Pal {
                    name: n.to_string(),
                    ..Default::default()
                },
            )
        })
        .collect();
    assert_eq!(
        friends_of(&Year {
            friends,
            ..Default::default()
        }),
        ["Jess", "mike", "Sam"]
    );
}

#[test]
fn names_are_escaped_tidied_and_shortened() {
    assert_eq!(
        sprite::escape("<a & 'b\"\u{1}>"),
        "&lt;a &amp; &apos;b&quot;&gt;"
    );
    assert_eq!(tidy("  Ann\n\u{7}  Lee ", 16), "Ann Lee");
    assert_eq!(tidy("Zo\u{eb} \u{1f600}", 16), "Zo\u{eb}");
    assert_eq!(tidy("\u{1f600}", 16), "");
    let long = tidy(&"W".repeat(60), 16);
    assert_eq!(long.chars().count(), 16);
    assert!(long.ends_with('\u{2026}'));

    let mut w = winter();
    w.packs = [("</text><script>".repeat(5), 9)].into();
    let friends = vec!["<b>&".to_owned(), "\u{1f600}".to_owned()];
    let d = Data::new(&w, "\"><x", Some("&".into()), dressed(), friends);
    assert_eq!(d.friends, ["<b>&"]);
    let lines = Lines {
        friends: true,
        ..Default::default()
    };
    let out = svg(&d, lines);
    assert!(
        !out.contains("<script") && !out.contains("<x") && !out.contains("<b>"),
        "{out}"
    );
    assert!(render(&d, lines).is_some(), "it must still parse");
}

#[test]
fn the_apps_own_fonts_set_the_text() {
    for (family, weight) in [("DM Sans", 400), ("DM Mono", 500), ("Yellowtail", 400)] {
        assert!(
            sprite::text_width("Banada", family, weight, 20.0) > 20.0,
            "{family}"
        );
    }
}

#[test]
fn the_same_input_gives_the_same_pixels() {
    let d = data(&["Jess", "Sam"]);
    let lines = Lines {
        friends: true,
        ..Default::default()
    };
    let first = render(&d, lines).unwrap();
    assert_eq!(first.len(), (SIZE[0] * SIZE[1] * 4) as usize);
    assert!(first == render(&d.clone(), lines).unwrap());
    // All opaque, so the clipboard and the file hold what the preview shows.
    assert!(first.chunks(4).all(|p| p[3] == 255));
    let png = png(&first).unwrap();
    let mut reader = ::png::Decoder::new(std::io::Cursor::new(png))
        .read_info()
        .unwrap();
    let mut back = vec![0; reader.output_buffer_size().unwrap()];
    reader.next_frame(&mut back).unwrap();
    assert!(back == first);
}

#[test]
fn a_line_left_off_is_not_on_it() {
    let d = data(&["Jess", "Sam"]);
    assert!(
        !Lines::default().friends,
        "friends' names are off until asked for"
    );
    let all = Lines {
        friends: true,
        ..Default::default()
    };
    let full = svg(&d, all);
    let has = |out: &str, words: &[&str]| words.iter().map(|w| out.contains(w)).collect::<Vec<_>>();
    let words = [
        "THOMAS",
        "at the igloo.",
        "Dirt Town",
        "BEST SLIDE",
        "PETS",
        "With Jess and Sam",
    ];
    assert_eq!(has(&full, &words), [true; 6]);
    let off = [
        Lines { name: false, ..all },
        Lines { days: false, ..all },
        Lines {
            played: false,
            ..all
        },
        Lines {
            games: false,
            ..all
        },
        Lines { pets: false, ..all },
        Lines {
            friends: false,
            ..all
        },
    ];
    for (i, lines) in off.into_iter().enumerate() {
        let mut expected = [true; 6];
        expected[i] = false;
        assert_eq!(has(&svg(&d, lines), &words), expected, "{lines:?}");
    }
    assert!(!full.to_lowercase().contains("shell"));
}

#[test]
fn many_friends_stay_on_two_lines_without_a_count() {
    let names: Vec<String> = (0..40).map(|i| format!("Friend{i:02}")).collect();
    let d = Data::new(&winter(), "Biscuit", None, dressed(), names);
    let out = svg(
        &d,
        Lines {
            friends: true,
            ..Default::default()
        },
    );
    assert!(out.contains("With Friend00"));
    assert!(out.contains("and others"));
    assert!(!out.contains("Friend39"));
}

#[test]
fn only_the_owners_pc_is_shown_wrapped() {
    let dir = std::env::temp_dir().join(format!("banada-owner-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    assert!(!has_admin(&dir));
    std::fs::create_dir_all(dir.join("banada-admin")).unwrap();
    std::fs::write(dir.join("banada-admin").join("config.json"), "{}").unwrap();
    assert!(has_admin(&dir));
    let _ = std::fs::remove_dir_all(&dir);

    // Nothing of it for anyone else, a founding friend or not.
    let settings = Settings::default();
    let wrapped = Wrapped::default();
    assert!(wrapped.parcel(&settings, "2026-12-22").is_none());
    let shelf = wrapped.shelf(&settings);
    assert!(!shelf.founding && !shelf.winter && shelf.running.is_none());
}

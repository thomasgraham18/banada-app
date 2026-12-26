use banada_core::buddy::{Buddy, Stage};

use super::*;
use crate::{games::visits::Entry, services::settings::SettingsStore};

fn dressed(stage: Stage) -> Dressed {
    Dressed { stage, ..Dressed::plain(Buddy::of("x")) }
}

fn save() -> BuddySave {
    BuddySave { name: "Waffles".into(), ..BuddySave::default() }
}

#[test]
fn what_is_left_today_is_told_in_words() {
    let mut save = save();
    for (extra, words) in [(0, "Ten to go today"), (7, "Three to go today"), (9, "One to go today"), (10, "All done today")] {
        save.today_extra = extra;
        assert_eq!(tiles::title(&save), words);
    }
    assert_eq!(in_words(11), "11");
}

#[test]
fn the_best_one_to_do_shines_and_one_that_wins_comes_first() {
    let mut save = save();
    let mut igloo = IglooSave::default();
    let all = tiles::all(&save, &igloo);
    // Turning up is done; bringing a pack wins "Unpacked".
    assert!(all[0].done);
    assert_eq!(tiles::best(&all, &save), Some(1));
    // With nothing to win, the first of those worth the most.
    save.feats = Feat::ALL.to_vec();
    let all = tiles::all(&save, &igloo);
    assert_eq!(tiles::best(&all, &save), Some(1));
    // One short of an achievement beats more points.
    save.feats.retain(|f| *f != Feat::OutVisiting);
    igloo.visited = (0..crate::games::visits::FRIENDS_FOR_A_HAT - 1).map(|i| i.to_string()).collect();
    let all = tiles::all(&save, &igloo);
    assert_eq!(tiles::best(&all, &save), Some(6));
    save.today_extra = 10;
    assert_eq!(tiles::best(&tiles::all(&save, &igloo), &save), None);
}

#[test]
fn nearly_yours_is_the_nearest_first_and_never_the_won() {
    let mut save = save();
    let igloo = IglooSave::default();
    (save.brought, save.fish, save.days) = (9, 10, 7);
    save.feats = vec![Feat::Regular];
    let near = nearly::all(&save, &igloo, save_species(), false);
    let names: Vec<_> = near.iter().map(|n| n.name.as_str()).collect();
    assert_eq!(names[0], Feat::ParcelService.label());
    assert_eq!(near[0].under, "One more to go");
    assert_eq!(near[0].right, "9 of 10");
    assert!(!names.contains(&Feat::Regular.label()));
    assert!(near.windows(2).all(|w| w[0].near >= w[1].near && w[0].near < 1.0));
    // The next rank only once levels are open.
    let with_rank = nearly::all(&save, &igloo, save_species(), true);
    assert_eq!(with_rank.len(), near.len() + 1);
}

fn save_species() -> banada_core::buddy::Species {
    Buddy::of("x").species
}

#[test]
fn the_stages_behind_and_ahead_follow_the_card() {
    assert!(walk::behind_it(Stage::Hatchling).is_empty());
    assert_eq!(walk::behind_it(Stage::Grown), [Stage::Hatchling, Stage::Fledgling]);
    assert_eq!(walk::behind_it(Stage::Elder).len(), 3);
    // Elder only takes time; the ones before it count points.
    assert_eq!(walk::away(Stage::Elder, 41, 500), "In 139 days");
    assert_eq!(walk::away(Stage::Fledgling, 2, 25), "35 points to go");
    // Points enough, days not yet.
    assert_eq!(walk::away(Stage::Grown, 20, 5_000), "In 1 day");
}

/// What a buddy is called next, and what that brings, stay a surprise.
#[test]
fn no_age_is_named_before_it_comes() {
    assert_eq!(walk::to_come(Stage::Elder, 1, 10)[..2], ["In 179 days", "A surprise"]);
    for &species in Species::ALL {
        for stage in Stage::ALL {
            let d = Dressed { buddy: Buddy { species, ..dressed(stage).buddy }, ..dressed(stage) };
            let (days, points) = (stage.from_day().max(stage.least_days()).max(1), stage.from_points());
            let mut said = vec![walk::walk_words(stage).to_owned(), walk::way(stage, "Biscuit", points)];
            said.extend(d.stage.next().into_iter().flat_map(|next| walk::to_come(next, days, points)));
            let card = banada_core::buddy::Card { name: "Biscuit".into(), buddy: d.buddy, days, hat: None, best: 0, extra: 0, feats: vec![], grown: None, night: None, worn: None, pulse: vec![], deck: None, camo: None };
            said.extend(lineup::facts(&card, &d));
            for later in Stage::ALL.into_iter().filter(|s| *s > stage) {
                for secret in [d.stage_name(later), later.label(), later.brings()] {
                    // One word may be in both: "Grown" and "All grown up".
                    assert!(said.iter().all(|words| !words.to_lowercase().contains(&secret.to_lowercase())), "{species:?} at {stage:?}: {secret} in {said:?}");
                }
            }
        }
    }
}

#[test]
fn the_next_surprise_is_counted_down_to() {
    assert_eq!(walk::next_moment(41, 560), Some(4));
    for (days, points) in [(1, 10), (79, 700), (200, 200), (1, u32::MAX)] {
        assert!(walk::next_moment(days, points).is_none_or(|left| left > 0));
    }
    assert_eq!(walk::next_moment(180, 5_000), None);
}

#[test]
fn a_new_stage_breaks_out_of_the_ice_and_the_next_one_stays_in_it() {
    assert!(matches!(walk::ice(0.5), walk::Ice::Sealed(s) if s > 0.4));
    assert!(matches!(walk::ice(1.2), walk::Ice::Burst(_)));
    assert_eq!(walk::ice(2.1), walk::Ice::Sealed(0.0));
}

#[test]
fn a_visit_is_told_in_a_line() {
    let mut entry = Entry { who: "Kim".into(), ..Entry::default() };
    let said = |entry: &Entry| doors::what_they_left(entry, "penguin");
    assert_eq!(said(&entry), "Kim's penguin left footprints");
    entry.shells = banada_core::shells::Shells::from(5u32);
    assert_eq!(said(&entry), "Kim's penguin brought 5 shells");
    entry.treat = Some(banada_core::visit::Treat::Sardine);
    assert_eq!(said(&entry), "Kim's penguin brought a sardine and 5 shells");
    assert_eq!(doors::when(100, 100 + 3 * 86_400), "3 days ago");
    // Only as many lines as there is room for, and never fewer than three.
    assert_eq!(doors::rows(100.0), 3);
    assert!(doors::rows(1200.0) > 6);
}

#[test]
fn shelves_take_what_does_not_fit_onto_the_next() {
    assert_eq!(shelves::split(1010.0, 4), (4, 1));
    assert_eq!(shelves::split(1010.0, 14), (9, 2));
    assert_eq!(shelves::split(1010.0, 0), (1, 1));
    assert!(shelves::height(1010.0, 14, 140.0, 80.0) > shelves::height(1010.0, 4, 140.0, 80.0));
    assert!(shelves::height(1010.0, 0, 140.0, 80.0) < shelves::height(1010.0, 4, 140.0, 80.0));
}

#[test]
fn no_word_on_a_shelf_is_broken() {
    let thing = |name: &str| shelves::Thing { art: shelves::Art::Ledger, name: name.into(), under: String::new(), words: String::new(), goes: None };
    let things = [thing("Isla's lighthouse"), thing("Mr. Walrus's ledger")];
    crate::shell::sizes::named(egui::vec2(1720.0, 1300.0), |ui| {
        let fit = Fit { origin: egui::Pos2::ZERO, k: 0.9 };
        // The narrowest a thing on a full shelf gets.
        let (per, _) = shelves::split(690.0, 7);
        let each = 690.0 / per as f32;
        let size = shelves::name_size(ui, fit, each, &things);
        let word = ui.painter().layout_no_wrap("lighthouse".into(), fit.font(kit::text_strong, size), egui::Color32::WHITE);
        assert!(word.size().x <= fit.len(each - 8.0), "{} in {}", word.size().x, fit.len(each));
    });
}

/// A full shelf stays easy to read: one short line under each trophy.
#[test]
fn a_full_trophy_shelf_isnt_cramped() {
    let all = ["night_crown", "tusk", "fourinarow", "fourinarow_gold", "board", "chess_bronze", "dice_silver", "every_friend", "every_game", "three_nights"];
    let things = collection::trophy_things(&all.map(str::to_owned));
    assert_eq!(things.len(), all.len());
    crate::shell::sizes::named(egui::vec2(1720.0, 1300.0), |ui| {
        let fit = Fit { origin: egui::Pos2::ZERO, k: 0.9 };
        // The least room one gets.
        let each = shelves::LEAST;
        let size = shelves::name_size(ui, fit, each, &things);
        for one in &things {
            assert_eq!(fit.second_line(ui.painter(), kit::text, 19.0, each - 8.0, &one.under), 0.0, "{}", one.under);
            assert!(fit.second_line(ui.painter(), kit::text_strong, size, each - 8.0, &one.name) < size * 1.9, "{}", one.name);
        }
    });
}

#[test]
fn the_won_shelf_is_filled_with_the_latest_achievements() {
    use won::Won;
    let holds = ["night_crown", "tusk", "wizard", "chess_bronze"].map(str::to_owned);
    let feats = [Feat::Unpacked, Feat::Regular, Feat::Marathon, Feat::IceLegs];
    let trophy = |word: &str| Won::Trophy(word.to_owned());
    // The newest two trophies, then the achievements won last.
    let shown = won::shelved(&holds, &feats, 5);
    assert_eq!(shown, [trophy("night_crown"), trophy("tusk"), Won::Feat(Feat::IceLegs), Won::Feat(Feat::Marathon), Won::Feat(Feat::Regular)]);
    // More trophies where there are few achievements.
    let shown = won::shelved(&holds, &feats[..1], 5);
    assert_eq!(shown, [trophy("night_crown"), trophy("tusk"), trophy("chess_bronze"), Won::Feat(Feat::Unpacked)]);
    assert_eq!(won::shelved(&[], &feats, 3).len(), 3);
    assert!(won::shelved(&[], &[], 5).is_empty());
}

#[test]
fn the_tiles_stand_in_one_row_on_a_wide_screen() {
    // The column of today at 1920 by 1080 and 1720 by 1300, in units.
    assert_eq!(tiles::per_row(1050.0, 7), 7);
    assert_eq!(tiles::per_row(710.0, 7), 4);
    let (mut settings, _) = SettingsStore::open(None);
    let (mut friends, mut igloo) = (Friends::default(), IglooSave::default());
    everything(&mut settings, &mut friends, &mut igloo, "Waffles", 41);
    let mut buddy = BuddyUi { tab: Tab::Today, ..BuddyUi::default() };
    let rects = crate::shell::sizes::named(egui::vec2(1920.0, 1080.0), |ui| {
        let you = lineup::you(settings.get(), &igloo, &[], || None, None, 2_000_000_000);
        buddy.page(ui, &mut settings, &friends, &igloo, WINTER, you, "Tom");
    });
    let tops: Vec<f32> = ["Bring in an update", "Play a pack", "Play for an hour", "Play a buddy game", "Win a hand", "Go visiting"]
        .iter()
        .map(|name| rects.iter().find(|(said, _)| said.starts_with(&format!("{name}:"))).unwrap_or_else(|| panic!("no tile {name}")).1.top())
        .collect();
    assert!(tops.windows(2).all(|w| (w[0] - w[1]).abs() < 0.5), "{tops:?}");
}

const SHEETS: [Tab; 2] = [Tab::Today, Tab::Collection];

/// The page at every window size, on each of `tabs`.
fn fits_everywhere(what: &str, tabs: &[Tab], setup: impl Fn(&mut SettingsStore, &mut Friends, &mut IglooSave) -> Shelf) {
    let (mut settings, _) = SettingsStore::open(None);
    settings.update(|s| s.install_id = "0123456789abcdef0123456789abcdef".into());
    let (mut friends, mut igloo) = (Friends::default(), IglooSave::default());
    let shelf = setup(&mut settings, &mut friends, &mut igloo);
    for &tab in tabs {
        let mut buddy = BuddyUi { tab, ..BuddyUi::default() };
        buddy.talk.holds = if settings.get().buddy.best > 0 {
            ["night_crown", "fourinarow_gold", "board_gold", "chess_bronze", "tusk", "every_game", "dice_bronze"].map(str::to_owned).to_vec()
        } else {
            Vec::new()
        };
        crate::shell::sizes::fits(&format!("{what}, {}", tab.label()), |ui| {
            let you = lineup::you(settings.get(), &igloo, &[], || None, None, 2_000_000_000);
            buddy.page(ui, &mut settings, &friends, &igloo, shelf, you, "Tom");
        });
    }
}

/// A buddy that has done it all, with a long name.
fn everything(settings: &mut SettingsStore, friends: &mut Friends, igloo: &mut IglooSave, name: &str, days: u32) {
    friends.make_up(6);
    settings.update(|s| {
        let b = &mut s.buddy;
        (b.name, b.days, b.extra) = (name.into(), days, days * 10);
        (b.played, b.best, b.fish, b.slides, b.brought) = (260 * 60, 1840, 212, 400, 9);
        b.hats = Hat::ALL[..2].to_vec();
        b.wearing = Some(Hat::ALL[0]);
        b.feats = Feat::ALL[..5].to_vec();
    });
    igloo.visited = vec!["a".into()];
    igloo.bricks.book_closed = Some("2026-12-01".into());
    igloo.village.keepsakes = banada_core::village::Goal::ALL.to_vec();
    for night in 1..=5 {
        igloo.bricks.globes.push(crate::games::bricks::Globe { night, day: 40, landmarks: 14, friends: vec!["Sam".into(), "Jo".into()] });
    }
    for (i, friend) in friends.others().iter().take(4).enumerate() {
        let entry = Entry { who: "Alexandra".into(), pal: friend.card.name.clone(), made: 1_999_900_000 - i as u64 * 90_000, id: format!("v{i}"), shells: banada_core::shells::Shells::from(5u32), ..Entry::default() };
        igloo.guestbook.push(entry);
    }
}

const WINTER: Shelf = Shelf { founding: true, winter: true, running: Some((2027, 41)) };

#[test]
fn a_grown_buddy_with_everything_fits() {
    fits_everywhere("Grown", &SHEETS, |settings, friends, igloo| {
        everything(settings, friends, igloo, "Waffles", 41);
        WINTER
    });
}

#[test]
fn a_hatchling_with_nothing_fits() {
    fits_everywhere("Hatchling", &SHEETS, |settings, _, _| {
        settings.update(|s| (s.buddy.name, s.buddy.days, s.buddy.gradual) = ("Pip".into(), 1, Some(true)));
        Shelf::default()
    });
}

#[test]
fn an_elder_with_a_long_name_and_huge_shells_fits() {
    fits_everywhere("Elder", &SHEETS, |settings, friends, igloo| {
        everything(settings, friends, igloo, "Snickerdoodle Bumble", 400);
        igloo.shells = banada_core::shells::Shells::pow10(18);
        WINTER
    });
}

#[test]
fn the_story_fits_untold_and_told() {
    fits_everywhere("Untold", &[Tab::Story], |settings, _, _| {
        settings.update(|s| s.buddy.name = "Snickerdoodle Bumble".into());
        Shelf::default()
    });
    fits_everywhere("Told", &[Tab::Story], |settings, _, _| {
        settings.update(|s| s.buddy.name = "Snickerdoodle Bumble".into());
        BuddyUi::default().test_tell(settings, usize::MAX);
        Shelf::default()
    });
}

#[test]
fn every_part_of_a_story_fits() {
    for heard in [1, 2, 4] {
        fits_everywhere(&format!("{heard} heard"), &[Tab::Story], |settings, _, _| {
            settings.update(|s| (s.buddy.name, s.buddy.days) = ("Snickerdoodle Bumble".into(), 400));
            BuddyUi::default().test_tell(settings, heard);
            Shelf::default()
        });
    }
}

#[test]
fn every_species_has_its_pictures_and_no_stage_to_come_shows() {
    use story_art::Age;
    for &species in banada_core::buddy::Species::ALL {
        let story = crate::shell::buddy::story::of(species).expect("a story");
        for (i, chapter) in story.chapters.iter().enumerate() {
            for beat in 0..chapter.beats.len() {
                let shot = story_art::of(species, i, beat);
                for stage in Stage::ALL {
                    let shown = story_art::at_age(&dressed(stage), shot.age);
                    assert!(shown.stage <= stage, "{species:?} {i} {beat}");
                    assert!(shot.age != Age::Woke || shown.stage == Stage::Hatchling);
                }
            }
        }
    }
}

/// With the reroll's two buddies under the moods: the most it ever shows.
#[test]
fn the_about_tab_fits() {
    fits_everywhere("Choosing", &[Tab::About], |settings, _, _| {
        settings.update(|s| (s.buddy.name, s.buddy.reroll) = ("Snickerdoodle Bumble".into(), Some(Reroll { offer: banada_core::buddy::Species::Seal, done: false })));
        Shelf::default()
    });
}

/// Before the reroll, with no other animal to try, and with none to have.
#[test]
fn the_other_states_of_the_about_tab_fit() {
    fits_everywhere("Offered", &[Tab::About], |settings, friends, _| {
        friends.make_up(2);
        settings.update(|s| s.buddy.name = "Snickerdoodle Bumble".into());
        Shelf::default()
    });
    fits_everywhere("Chose", &[Tab::About], |settings, _, _| {
        settings.update(|s| (s.buddy.name, s.buddy.chosen) = ("Pip".into(), true));
        Shelf::default()
    });
}

#[test]
fn a_skin_is_a_secret_until_it_is_open() {
    use banada_core::skins::NAMES;
    assert!(about::skin_cards(0).is_empty());
    for open in 1..=3 {
        let cards = about::skin_cards(open);
        for (n, name) in (1..).zip(NAMES) {
            assert_eq!(cards.iter().any(|(_, said)| *said == name), n <= open, "{name}, {open} open");
        }
    }
    let elder = |look, night| Dressed { look, night, ..dressed(Stage::Elder) }.age_name();
    assert_eq!(elder(1, true), elder(0, false), "a skin never names itself");
}

/// Every animal at every age, and what stands beside it, inside its card.
#[test]
fn a_mood_never_cuts_its_buddy_off() {
    let pal = (0.6, 0.4);
    for &species in Species::ALL {
        for stage in Stage::ALL {
            let d = Dressed { buddy: Buddy { species, ..dressed(stage).buddy }, ..dressed(stage) };
            let own = about::drawn_wide(&d);
            for mood in about::MOODS {
                for (wide, high) in [(180.0, 230.0), (250.0, 250.0), (300.0, 324.0)] {
                    let at = about::Placed::new(mood, wide, high, own, pal, d.relative_size().clamp(0.68, 1.0));
                    let said = format!("{species:?} {stage:?} {mood:?} {wide}: {at:?}");
                    assert!(at.foot - at.size * own.0 >= 0.0, "{said}");
                    assert!(at.foot + at.size * own.1 <= wide, "{said}");
                    if at.prop > 0.0 {
                        assert!(at.beside > at.foot && at.beside + at.prop * 0.3 <= wide, "{said}");
                    }
                }
            }
        }
    }
}

/// No tail or wing on the line reaches the one beside it, for any animal.
#[test]
fn the_ages_behind_it_keep_apart() {
    for &species in Species::ALL {
        let all: Vec<_> = [Stage::Hatchling, Stage::Fledgling, Stage::Grown]
            .map(|stage| (about::drawn_wide(&Dressed { buddy: Buddy { species, ..dressed(stage).buddy }, ..dressed(stage) }), 120.0))
            .to_vec();
        for each in [90.0, 110.0, 170.0] {
            let k = walk::apart(&all, each);
            for two in all.windows(2) {
                let ((_, right), (left, _)) = (two[0].0, two[1].0);
                assert!(k <= 1.0 && k * 120.0 * (right + left) <= each - 15.9, "{species:?} at {each}");
            }
        }
    }
}

/// One open and the next for sale, two, and all three.
#[test]
fn the_open_skins_fit() {
    for (bought, guests) in [(false, 0), (true, 0), (true, 9)] {
        fits_everywhere(&format!("Skins {bought} {guests}"), &[Tab::About], |settings, _, _| {
            settings.update(|s| {
                let b = &mut s.buddy;
                (b.name, b.days, b.elder_since, b.skin_bought, b.skin_guests) = ("Snickerdoodle Bumble".into(), 400, Some(1), bought, guests);
            });
            Shelf::default()
        });
    }
}

#[test]
fn the_collection_fits_with_everything_won() {
    fits_everywhere("All won", &SHEETS, |settings, friends, igloo| {
        everything(settings, friends, igloo, "Snickerdoodle Bumble", 400);
        settings.update(|s| (s.buddy.feats, s.buddy.hats) = (Feat::ALL.to_vec(), Hat::ALL.to_vec()));
        WINTER
    });
}

/// The card your own buddy opens on Home.
#[test]
fn your_own_card_fits_over_home() {
    let (mut settings, _) = SettingsStore::open(None);
    let (mut friends, mut igloo) = (Friends::default(), IglooSave::default());
    everything(&mut settings, &mut friends, &mut igloo, "Snickerdoodle Bumble", 400);
    let answers = banada_core::quiz::Answers { pull: 2, banana: 2, hour: 5, grab: banada_core::quiz::Grab::Hand, grab_ms: 1800 };
    settings.update(|s| s.buddy.met = Some(crate::shell::buddy::met("kim", crate::shell::buddy::quiz::Done::Answered(answers), true, &[])));
    let mut buddy = BuddyUi::default();
    crate::shell::sizes::fits("Your card", |ui| {
        lineup::ask_card(ui.ctx(), "");
        let around = crate::shell::buddy::card_over::Around { friends: &friends, igloo: &igloo, owner: "Thomas", song: None };
        assert!(buddy.card_over(ui, &mut settings, &around).is_none());
    });
}

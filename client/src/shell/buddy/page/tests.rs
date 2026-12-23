use banada_core::buddy::{Buddy, Moment, Stage};

use super::*;
use crate::games::visits::Entry;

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
    assert_eq!(tiles::best(&all, &save), Some(7));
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
    assert_eq!(near[0].under, "One more update to go");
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
    assert_eq!(walk::walk_words(&dressed(Stage::Grown)), "The walk to elder");
    assert_eq!(walk::walk_words(&dressed(Stage::Elder)), "All grown up");
    // Elder only takes time; the ones before it count points.
    assert_eq!(walk::away(Stage::Elder, 41, 500), "In 139 days");
    assert_eq!(walk::away(Stage::Fledgling, 2, 25), "35 points to go");
    // Points enough, days not yet.
    assert_eq!(walk::away(Stage::Grown, 20, 5_000), "In 1 day");
}

#[test]
fn a_surprise_is_never_named_before_it_comes() {
    for (days, points) in [(1, 10), (41, 560), (79, 700), (200, 200), (1, u32::MAX)] {
        let coming = walk::coming(days, points);
        for (i, one) in coming.iter().enumerate() {
            let said = format!("{} {}", one.title, one.under.unwrap_or_default());
            assert!(Moment::ALL.iter().all(|m| !said.to_lowercase().contains(&m.label().to_lowercase())), "{said}");
            assert_eq!(one.under.is_some(), i == 0);
            assert!(one.day > days);
        }
    }
    assert_eq!(walk::coming(41, 560)[0].title, "In 4 days");
    assert_eq!(walk::coming(41, 560)[1].title, "Day 80");
    assert!(walk::coming(180, 5_000).is_empty());
}

#[test]
fn a_new_stage_breaks_out_of_the_ice() {
    assert!(matches!(walk::ice(0.5), walk::Ice::Sealed(s) if s > 0.4));
    assert!(matches!(walk::ice(1.2), walk::Ice::Burst(_)));
    assert_eq!(walk::ice(2.0), walk::Ice::Open);
}

#[test]
fn a_visit_is_told_in_a_line() {
    let mut entry = Entry::default();
    assert_eq!(doors::what_they_left(&entry), "Footprints in the snow");
    entry.shells = banada_core::shells::Shells::from(5u32);
    assert_eq!(doors::what_they_left(&entry), "Left 5 shells");
    entry.treat = Some(banada_core::visit::Treat::Sardine);
    assert_eq!(doors::what_they_left(&entry), "A sardine and 5 shells");
    assert_eq!(doors::when(100, 100 + 3 * 86_400), "3 days ago");
    // Only as many lines as there is room for, and never fewer than three.
    assert_eq!(doors::rows(100.0), 3);
    assert!(doors::rows(1200.0) > 6);
}

#[test]
fn shelves_take_what_does_not_fit_onto_the_next() {
    assert_eq!(shelves::split(1010.0, 4), (4, 1));
    assert_eq!(shelves::split(1010.0, 14), (6, 3));
    assert_eq!(shelves::split(1010.0, 0), (1, 1));
    assert!(shelves::height(1010.0, 14) > shelves::height(1010.0, 4));
}

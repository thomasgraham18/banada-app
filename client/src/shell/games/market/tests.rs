use banada_core::{
    manifest::Sha256,
    stall::{Picture, Place},
    village::{Goal, Project},
};
use banada_ui::{camos::Camo, chip_sets::ChipSet, decks::Deck};

use super::{told::{Act, Deed}, *};
use crate::{
    games::stall as own_things,
    services::{notify::Notifications, settings::SettingsStore, stall::Entry, village::Village},
};

thread_local! {
    /// What stood over Pip's words (`stage`), since a test last looked.
    pub(super) static COVERED: std::cell::RefCell<Vec<String>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// A name as long as a buddy may have.
const LONG: &str = "Bartholomew Snowdrop";

struct Rig {
    settings: SettingsStore,
    igloo: Igloo,
    notes: Notifications,
    village: Village,
    shelf: Shelf,
}

impl Rig {
    fn new(set: impl Fn(&mut IglooSave)) -> Rig {
        let mut settings = crate::shell::games::tests::settings();
        settings.update(|s| (s.buddy.name, s.buddy.days) = (LONG.into(), 40));
        let mut igloo = Igloo::open(None, "x");
        igloo.update(|s| set(s));
        Rig { settings, igloo, notes: Notifications::default(), village: Village::default(), shelf: Shelf::default() }
    }

    fn desk(&mut self) -> (Desk<'_>, &Shelf) {
        (Desk { igloo: &mut self.igloo, settings: &mut self.settings, notes: &mut self.notes, moves: true, village: &mut self.village }, &self.shelf)
    }

    fn fits(&mut self, what: &str, mut market: Market) {
        crate::shell::sizes::fits(what, |ui| {
            let (mut desk, shelf) = self.desk();
            market.show(ui, &mut desk, shelf);
        });
    }
}

fn at(tab: Tab, pick: Option<Pick>, month: &str) -> Market {
    Market { tab, pick, month: Some(month.into()), ..Default::default() }
}

/// Everything there is, and shells for the rest.
fn everything(s: &mut IglooSave) {
    s.shells = Shells::PURSE;
    s.owned = Item::ALL.to_vec();
    s.out = Item::ALL.to_vec();
    (s.decks, s.deck) = (Deck::ALL.to_vec(), Some(Deck::Campfire));
    (s.chip_sets, s.chip_set) = (ChipSet::ALL.to_vec(), Some(ChipSet::Campfire));
    crate::games::village::test_everything(&mut s.village);
    // Master: every camo is open, one of them on the cards and one on the chips.
    s.rank.prestige = crate::games::levels::PRESTIGES;
    (s.card_camo, s.chip_camo) = (Some(Camo::Kraken), Some(Camo::Walrus));
    s.village.built = Project::ALL.to_vec();
    s.village.raised = Goal::ALL.to_vec();
    s.today.wished = true;
    s.village.last_wish = Some(0);
    for thing in Thing::all() {
        s.finishes.insert(thing.key(), finishes::Finished { best: 2, shown: 1 });
    }
}

#[test]
fn every_tab_fits_every_window_with_nothing_bought() {
    for tab in Tab::ALL {
        Rig::new(|s| s.shells = 0u32.into()).fits(&format!("{tab:?} with nothing"), at(tab, None, "2027-03"));
    }
}

#[test]
fn every_tab_fits_every_window_with_everything_bought() {
    for tab in Tab::ALL {
        Rig::new(everything).fits(&format!("{tab:?} with everything"), at(tab, None, "2027-03"));
    }
}

#[test]
fn what_is_looked_at_fits_every_window() {
    let owned = [
        ("something worn", Tab::Wear, Pick::Item(Item::Earmuffs)),
        ("a name tag", Tab::Wear, Pick::Item(Item::FrameDragon)),
        ("the floe's colours", Tab::Games, Pick::Item(Item::FloeColours)),
        ("the wish of today", Tab::Together, Pick::Project(Project::Wish)),
        ("a camo on the cards", Tab::Camos, Pick::CardCamo(Some(Camo::Kraken))),
        ("a camo on the chips", Tab::Camos, Pick::ChipCamo(Some(Camo::Walrus))),
    ];
    for (what, tab, pick) in owned {
        Rig::new(everything).fits(what, at(tab, Some(pick), "2027-03"));
    }
    Rig::new(everything).fits("a finish tried on", Market { trying: Some(3), ..at(Tab::Corner, Some(Pick::Item(Item::Snowman)), "2026-12") });
    let poor = [
        ("a deck", Tab::Games, Pick::Deck(Some(Deck::BuddyCourt))),
        ("a set of chips", Tab::Games, Pick::Chips(Some(ChipSet::Tactical))),
        ("a pot", Tab::Together, Pick::Project(Project::GreatSpruce)),
        ("a firework", Tab::Together, Pick::Once(banada_core::village::Once::Firework)),
        ("a camo not reached", Tab::Camos, Pick::CardCamo(Some(Camo::Walrus))),
    ];
    for (what, tab, pick) in poor {
        Rig::new(|s| s.shells = 3u32.into()).fits(what, at(tab, Some(pick), "2027-03"));
    }
}

/// One of the owner's own things, with as many words as it may have.
fn sleigh() -> Entry {
    let mut thing = own_things::tests::thing("sleigh", Place::Ground, 1);
    thing.name = "The Extremely Long Sleigh Of Sams".into();
    thing.about = "So long that it has to be parked in two goes, and the back half still says it was never told where the front half went. Ask Sam. Sam knows.".into();
    thing.price = Shells::from(4_000_000_000u32);
    thing.sha256 = Sha256::of_bytes(b"sleigh");
    Entry { thing, picture: Some(std::sync::Arc::new(Picture { width: 64, height: 24, rgba: vec![255; 64 * 24 * 4] })) }
}

/// Whatever is looked at, at every window size: nothing over the words, with
/// room for the longest thing Pip says.
#[test]
fn nothing_stands_over_what_pip_says() {
    let shelf = Shelf::default();
    let mut rig = Rig::new(everything);
    let now = Now { today: "2027-03-10", week: rules::week_of("2027-03-10") };
    let picks: Vec<(Tab, Pick)> = Tab::ALL.iter().flat_map(|t| pick::rows(*t, &rig.desk().0, &shelf, now).into_iter().flat_map(|r| r.picks).map(|p| (*t, p)).collect::<Vec<_>>()).collect();
    assert!(picks.len() > 60);
    let ctx = egui::Context::default();
    kit::setup(&ctx);
    let mut wrong = Vec::new();
    for size in [vec2(960.0, 660.0), vec2(1280.0, 800.0), vec2(1366.0, 768.0), vec2(1720.0, 1300.0), vec2(1920.0, 1080.0), vec2(3440.0, 1440.0)] {
        for (tab, pick) in &picks {
            let mut market = at(*tab, Some(pick.clone()), "2027-03");
            // The page as the app shows it: the signpost's room is gone.
            let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size - vec2(size.x * 0.16, 36.0))), ..Default::default() };
            COVERED.with_borrow_mut(Vec::clear);
            ctx.run_ui(input, |ui| {
                let (mut desk, shelf) = rig.desk();
                market.show(ui, &mut desk, shelf);
            })
            .textures_delta
            .clear();
            wrong.extend(COVERED.take().into_iter().map(|c| format!("{pick:?} at {size:?}: {c}")));
        }
    }
    assert!(wrong.is_empty(), "{} of them: {:#?}", wrong.len(), &wrong[..wrong.len().min(12)]);
}

#[test]
fn the_owners_own_things_fit_every_window() {
    for shells in [0u32, u32::MAX] {
        let mut rig = Rig::new(|s| s.shells = shells.into());
        rig.shelf.entries.push(sleigh());
        rig.fits("a long name and many words", at(Tab::New, Some(Pick::Stall("sleigh".into())), "2027-03"));
    }
}

#[test]
fn every_tab_has_two_rows_and_nothing_stands_in_two_slots() {
    let mut rig = Rig::new(everything);
    let shelf = Shelf::default();
    let now = Now { today: "2027-03-10", week: rules::week_of("2027-03-10") };
    let (desk, _) = rig.desk();
    for tab in Tab::ALL {
        let rows = pick::rows(tab, &desk, &shelf, now);
        let all: Vec<&Pick> = rows.iter().flat_map(|r| &r.picks).collect();
        assert!(rows.iter().all(|r| !r.picks.is_empty()) || tab == Tab::New, "{tab:?}");
        for (i, pick) in all.iter().enumerate() {
            assert!(!all[i + 1..].contains(pick), "{tab:?}: {pick:?} twice");
        }
    }
    // All that is sold or kept has a tab of its own, besides New.
    let everywhere: Vec<Pick> = Tab::ALL[1..].iter().flat_map(|t| pick::rows(*t, &desk, &shelf, now)).flat_map(|r| r.picks).collect();
    for item in Item::ALL.iter().filter(|i| rules::released(**i, now.today)) {
        assert!(everywhere.contains(&Pick::Item(*item)), "{item:?} can't be found by whoever has it");
    }
}

#[test]
fn what_left_the_shop_is_only_there_for_whoever_has_it() {
    let kept = [Item::TagFrame, Item::CardBacks, Item::IceChips, Item::FloeColours, Item::RunTrail];
    let shelf = Shelf::default();
    let now = Now { today: "2027-03-10", week: rules::week_of("2027-03-10") };
    let there = |rig: &mut Rig| -> Vec<Pick> {
        let (desk, _) = rig.desk();
        Tab::ALL.iter().flat_map(|t| pick::rows(*t, &desk, &shelf, now)).flat_map(|r| r.picks).collect()
    };
    let without = there(&mut Rig::new(|_| {}));
    assert!(kept.iter().all(|i| !without.contains(&Pick::Item(*i))));
    let mut rig = Rig::new(|s| s.owned = kept.to_vec());
    let with = there(&mut rig);
    for item in kept {
        let pick = Pick::Item(item);
        assert!(with.contains(&pick));
        let (mut desk, _) = rig.desk();
        let told = told::of(&pick, &desk, &shelf, now, None, 0);
        assert!(matches!(told.deed, Deed::Key { act: Act::Toggle, on: false, .. }), "{item:?} can be used");
        Act::Toggle.go(&pick, &mut desk, &shelf, now);
        assert!(desk.igloo.get().uses(item));
    }
}

/// Pressing the button does what it says, for each kind of thing.
#[test]
fn the_button_buys_uses_and_puts_away() {
    let mut rig = Rig::new(|s| s.shells = Shells::PURSE);
    rig.shelf.entries.push(sleigh());
    let shelf = rig.shelf.clone();
    let today = "2027-03-10";
    let kinds = [
        Pick::Item(Item::Earmuffs),
        Pick::Item(Item::Snowman),
        Pick::Item(Item::FrameNightOps),
        Pick::Decor(banada_core::village::Decor::Chair),
        Pick::Deck(Some(Deck::Campfire)),
        Pick::Chips(Some(ChipSet::Campfire)),
        Pick::Stall("sleigh".into()),
    ];
    for pick in kinds {
        let (mut desk, _) = rig.desk();
        // A week it isn't resting.
        let week = (0..4).map(|w| rules::week_of(today) + w).find(|week| pick.has(&desk, &shelf, Now { today, week: *week }) == pick::Has::No).unwrap();
        let now = Now { today, week };
        for (expected, after) in [(Act::Buy, pick::Has::InUse), (Act::Toggle, pick::Has::Yours), (Act::Toggle, pick::Has::InUse)] {
            let act = match told::of(&pick, &desk, &shelf, now, None, 0).deed {
                Deed::Go { act, enabled: true, .. } | Deed::Key { act, .. } => act,
                _ => panic!("{pick:?} has no button"),
            };
            assert_eq!(act, expected, "{pick:?}");
            act.go(&pick, &mut desk, &shelf, now);
            assert_eq!(pick.has(&desk, &shelf, now), after, "{pick:?} after {expected:?}");
        }
    }
}

/// Never for sale: what opens it, then it is used and taken off like a deck.
#[test]
fn a_camo_is_earned_and_put_on() {
    let shelf = Shelf::default();
    let now = Now { today: "2027-03-10", week: rules::week_of("2027-03-10") };
    let mut rig = Rig::new(|s| (s.shells, s.rank.prestige) = (Shells::PURSE, 2));
    let (mut desk, _) = rig.desk();
    let locked = Pick::ChipCamo(Some(Camo::Minotaur));
    let told = told::of(&locked, &desk, &shelf, now, None, 0);
    assert!(matches!(told.deed, Deed::Nothing) && told.under.0.starts_with("Prestige 3 opens it"), "{}", told.under.0);
    Act::Toggle.go(&locked, &mut desk, &shelf, now);
    assert_eq!(desk.igloo.get().chip_camo, None);
    for pick in [Pick::CardCamo(Some(Camo::Yeti)), Pick::ChipCamo(Some(Camo::Mothman))] {
        Act::Toggle.go(&pick, &mut desk, &shelf, now);
        assert!(pick.has(&desk, &shelf, now) == pick::Has::InUse, "{pick:?}");
    }
    assert_eq!((desk.igloo.get().card_camo, desk.igloo.get().chip_camo), (Some(Camo::Yeti), Some(Camo::Mothman)));
    Act::Toggle.go(&Pick::CardCamo(Some(Camo::Yeti)), &mut desk, &shelf, now);
    assert_eq!((desk.igloo.get().card_camo, desk.igloo.get().chip_camo), (None, Some(Camo::Mothman)));
    assert_eq!(desk.igloo.get().shells, Shells::PURSE, "nothing is paid");
}

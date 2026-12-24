use super::*;
use crate::services::{notify::Notifications, village::Village};

fn fits(what: &str, tab: Tab, item: Option<Item>, trying: Option<u8>, month: &str, set: impl Fn(&mut IglooSave)) {
    let mut settings = crate::shell::games::tests::settings();
    settings.update(|s| (s.buddy.name, s.buddy.days) = ("Bartholomew Snowdrop".into(), 40));
    let mut igloo = Igloo::open(None, "x");
    igloo.update(|s| set(s));
    let (mut notes, mut village) = (Notifications::default(), Village::default());
    let mut market = Market { tab, looking_at: item, trying, month: Some(month.into()), ..Default::default() };
    crate::shell::sizes::fits(what, |ui| {
        let mut desk = Desk { igloo: &mut igloo, settings: &mut settings, notes: &mut notes, moves: true, village: &mut village };
        market.show(ui, &mut desk, &Default::default());
    });
}

fn everything(s: &mut IglooSave) {
    s.shells = Shells::PURSE;
    s.owned = Item::ALL.to_vec();
    s.out = Item::ALL.to_vec();
}

#[test]
fn what_is_for_sale_fits_every_window() {
    for tab in Tab::ALL {
        fits(&format!("{} with nothing", tab.label()), tab, None, None, "2027-03", |s| s.shells = 0u32.into());
    }
}

#[test]
fn what_is_owned_fits_every_window() {
    fits("a finish tried on", Tab::Corner, Some(Item::Snowman), Some(1), "2026-12", everything);
    fits("the floe's colours", Tab::Games, Some(Item::FloeColours), None, "2027-03", everything);
    fits("something worn", Tab::Wear, Some(Item::Earmuffs), None, "2027-03", everything);
}

#[test]
fn the_card_decks_fit_every_window() {
    use banada_ui::decks::Deck;

    for (what, deck, have) in [("a deck to buy", Some(Deck::BuddyCourt), false), ("a deck in use", Some(Deck::Campfire), true), ("the plain cards", None, false)] {
        let mut settings = crate::shell::games::tests::settings();
        settings.update(|s| (s.buddy.name, s.buddy.days) = ("Bartholomew Snowdrop".into(), 40));
        let mut igloo = Igloo::open(None, "x");
        if have {
            igloo.update(|s| (s.shells, s.decks, s.deck) = (Shells::PURSE, Deck::ALL.to_vec(), deck));
        }
        let (mut notes, mut village) = (Notifications::default(), Village::default());
        let mut market = Market { on_cards: true, deck, ..Default::default() };
        crate::shell::sizes::fits(what, |ui| {
            let mut desk = Desk { igloo: &mut igloo, settings: &mut settings, notes: &mut notes, moves: true, village: &mut village };
            market.show(ui, &mut desk, &Default::default());
        });
    }
}

#[test]
fn the_chip_sets_fit_every_window() {
    use banada_ui::chip_sets::ChipSet;

    for (what, set, have) in [("a set to buy", Some(ChipSet::Tactical), false), ("a set in use", Some(ChipSet::Campfire), true), ("the plain chips", None, false)] {
        let mut settings = crate::shell::games::tests::settings();
        settings.update(|s| (s.buddy.name, s.buddy.days) = ("Bartholomew Snowdrop".into(), 40));
        let mut igloo = Igloo::open(None, "x");
        if have {
            igloo.update(|s| (s.shells, s.chip_sets, s.chip_set) = (Shells::PURSE, ChipSet::ALL.to_vec(), set));
        }
        let (mut notes, mut village) = (Notifications::default(), Village::default());
        let mut market = Market { on_chips: true, chip_set: set, ..Default::default() };
        crate::shell::sizes::fits(what, |ui| {
            let mut desk = Desk { igloo: &mut igloo, settings: &mut settings, notes: &mut notes, moves: true, village: &mut village };
            market.show(ui, &mut desk, &Default::default());
        });
    }
}

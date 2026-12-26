//! What can stand in a slot, and the two rows of each tab.

use banada_core::village::{Decor, Goal, Once, Project};
use banada_ui::{camos::Camo, chip_sets::ChipSet, decks::Deck};

use super::*;
use crate::{
    games::{camos, decks, market as items, village},
    services::stall::Entry,
};

#[derive(Clone, PartialEq, Debug)]
pub(super) enum Pick {
    Item(Item),
    Decor(Decor),
    /// `None`: the plain cards everybody has.
    Deck(Option<Deck>),
    Chips(Option<ChipSet>),
    /// The camo on the cards or on the chips; `None`: without one.
    CardCamo(Option<Camo>),
    ChipCamo(Option<Camo>),
    Once(Once),
    Project(Project),
    Goal(Goal),
    /// One of the owner's own things, by its id.
    Stall(String),
}

/// How a thing stands with the player.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Has {
    No,
    /// Not for sale until Monday.
    Rests,
    Yours,
    InUse,
}

/// One row of slots, and what is said when its name is pointed at.
pub(super) struct Row {
    pub label: &'static str,
    pub tip: String,
    pub picks: Vec<Pick>,
}

fn row(label: &'static str, tip: impl Into<String>, picks: impl IntoIterator<Item = Pick>) -> Row {
    Row { label, tip: tip.into(), picks: picks.into_iter().collect() }
}

/// The two rows of `tab`: always two, so nothing jumps from tab to tab.
pub(super) fn rows(tab: Tab, desk: &Desk, shelf: &Shelf, now: Now) -> [Row; 2] {
    let save = desk.igloo.get();
    let listed = |tab: items::Tab| {
        // What is no longer sold stands last.
        let (kept, sold): (Vec<Item>, Vec<Item>) = tab.listed(save, now.today).into_iter().partition(|i| items::retired(*i));
        sold.into_iter().chain(kept)
    };
    match tab {
        Tab::New => {
            // The monthly thing stands here all its month, bought or not.
            let month = items::this_month(now.today).into_iter().map(Pick::Item);
            let stall = super::super::stall::listed(save, shelf, now.today).into_iter().map(|e| Pick::Stall(e.thing.id.clone()));
            let next = if items::next_month(now.today) { "Next month: Mr. Walrus is carving something." } else { "" };
            let back = Item::ALL.iter().copied().filter(|i| !i.is_frame() && items::just_in(*i, now.week, now.today)).map(Pick::Item);
            let decor = [true, false].into_iter().flat_map(village::section).filter(|d| village::just_in(*d, now.week)).map(Pick::Decor);
            [row("Just in", next, month.chain(stall)), row("Back this week", mondays(now.today), back.chain(decor))]
        }
        Tab::Wear => [row("Clothes", "", listed(items::Tab::Wear).map(Pick::Item)), row("Name tags", "Your buddy's name on the sign and at Home.", listed(items::Tab::Tags).map(Pick::Item))],
        Tab::Corner => {
            let (lights, yard): (Vec<Item>, Vec<Item>) = listed(items::Tab::Corner).partition(|i| i.is_dome_light());
            [row("By the igloo", "Everything you put out stands in your yard.", yard.into_iter().map(Pick::Item)), row("Lights", "One set at a time.", lights.into_iter().map(Pick::Item))]
        }
        Tab::Games => {
            let kept = |of: [Item; 2]| of.into_iter().filter(|i| save.owned.contains(i)).map(Pick::Item);
            let decks = [None].into_iter().chain(Deck::ALL.map(Some)).map(Pick::Deck);
            let chips = [None].into_iter().chain(ChipSet::ALL.map(Some)).map(Pick::Chips);
            [
                row("Cards", "Your deck is used in Igloo 21, Igloo Hold'em and the hands of the day.", decks.chain(kept([Item::CardBacks, Item::RunTrail]))),
                row("Chips", "Your chips are used in Igloo 21.", chips.chain(kept([Item::IceChips, Item::FloeColours]))),
            ]
        }
        Tab::Camos => {
            let all = || [None].into_iter().chain(Camo::ALL.map(Some));
            [
                row("Cards", "A camo takes the back of your cards and the edge of their faces. Each prestige opens one.", all().map(Pick::CardCamo)),
                row("Chips", "A camo takes the rim and side of your chips, in each value's colour. Never sold.", all().map(Pick::ChipCamo)),
            ]
        }
        Tab::Village => [
            row("Your spot", "Friends see the two you put out last.", village::section(true).map(Pick::Decor)),
            row("Sky and path", "", village::section(false).map(Pick::Decor)),
        ],
        Tab::Together => {
            let current = desk.village.goal().map(|(goal, _)| goal);
            let raised = save.village.raised.iter().copied().filter(|g| Some(*g) != current);
            let goals = current.into_iter().chain(raised).map(Pick::Goal);
            [
                row("Build", "Everybody's shells together.", goals.chain(Project::ALL.iter().copied().map(Pick::Project))),
                row("Use once", "", Once::ALL.iter().copied().map(Pick::Once)),
            ]
        }
    }
}

/// When the stall changes. Weeks turn on Mondays; 1970 began on a Thursday.
fn mondays(today: &str) -> String {
    let left = days_since_1970(today).map_or(7, |d| 7 - (d + 3) % 7);
    let when = if left == 1 { "tomorrow".to_owned() } else { format!("in {left} days") };
    format!("Some things change every Monday ({when}). Nothing is ever gone for good, and shells can't be bought with real money.")
}

impl Pick {
    pub(super) fn entry<'a>(&self, shelf: &'a Shelf) -> Option<&'a Entry> {
        match self {
            Pick::Stall(id) => shelf.entry(id),
            _ => None,
        }
    }

    pub(super) fn name<'a>(&'a self, shelf: &'a Shelf) -> &'a str {
        match self {
            Pick::Item(Item::TagFrame) => Item::TagFrame.label(),
            // The row already says what they are.
            Pick::Item(item) if item.is_frame() => item.label().trim_end_matches(" name tag"),
            Pick::Item(item) => item.label(),
            Pick::Decor(thing) => thing.label(),
            Pick::Deck(deck) => deck.map_or("Plain cards", Deck::label),
            Pick::Chips(set) => set.map_or("Plain chips", ChipSet::label),
            Pick::CardCamo(camo) => camo.map_or("No card camo", Camo::label),
            Pick::ChipCamo(camo) => camo.map_or("No chip camo", Camo::label),
            Pick::Once(once) => once.label(),
            Pick::Project(project) => project.label(),
            Pick::Goal(goal) => goal.label(),
            Pick::Stall(id) => self.entry(shelf).map_or(id.as_str(), |e| e.thing.name.as_str()),
        }
    }

    pub(super) fn about<'a>(&'a self, shelf: &'a Shelf) -> &'a str {
        match self {
            Pick::Item(item) => items::about(*item),
            Pick::Decor(thing) => village::about(*thing),
            Pick::Deck(deck) => deck.map_or("The ones everybody starts with.", Deck::about),
            Pick::Chips(set) => set.map_or("The ones everybody starts with.", ChipSet::about),
            Pick::CardCamo(camo) => camo.map_or("Your cards as their deck has them.", Camo::about),
            Pick::ChipCamo(camo) => camo.map_or("Your chips as their set has them.", Camo::about),
            Pick::Once(once) => village::about_once(*once),
            Pick::Project(project) => village::about_project(*project),
            Pick::Goal(goal) => village::about_goal(*goal),
            Pick::Stall(_) => self.entry(shelf).map_or("", |e| e.thing.about.as_str()),
        }
    }

    /// What it costs. Nothing for the plain cards and what is built together.
    pub(super) fn price(&self, shelf: &Shelf) -> Shells {
        match self {
            Pick::Item(item) => items::price(*item).into(),
            Pick::Decor(thing) => village::price(*thing).into(),
            Pick::Deck(deck) => deck.map_or(Shells::ZERO, decks::price),
            Pick::Chips(set) => set.map_or(Shells::ZERO, decks::chips_price),
            Pick::Once(once) => once.price().into(),
            Pick::Project(_) | Pick::Goal(_) | Pick::CardCamo(_) | Pick::ChipCamo(_) => Shells::ZERO,
            Pick::Stall(_) => self.entry(shelf).map_or(Shells::ZERO, |e| e.thing.price),
        }
    }

    /// Has the player got it? For what is bought once and kept.
    pub(super) fn has(&self, desk: &Desk, shelf: &Shelf, now: Now) -> Has {
        let save = desk.igloo.get();
        let (owned, used, sold) = match self {
            Pick::Item(item) => {
                let used = if item.is_worn() { desk.settings.get().buddy.wear == Some(*item) } else { save.uses(*item) };
                (save.owned.contains(item), used, items::on_the_stall(*item, now.week, now.today))
            }
            Pick::Decor(thing) => (save.village.owned.contains(thing), save.village.uses(*thing), village::on_the_stall(*thing, now.week)),
            Pick::Deck(deck) => (deck.is_none_or(|d| decks::owns(save, d)), save.deck == *deck, true),
            Pick::Chips(set) => (set.is_none_or(|s| decks::owns_chips(save, s)), save.chip_set == *set, true),
            Pick::CardCamo(camo) => (camo.is_none_or(|c| camos::earned(save, c)), camos::cards(save) == *camo, true),
            Pick::ChipCamo(camo) => (camo.is_none_or(|c| camos::earned(save, c)), camos::chips(save) == *camo, true),
            Pick::Stall(id) => {
                let used = crate::games::stall::shown(save, &super::super::stall::on_hand(shelf)).iter().any(|(out, _)| out == id);
                (crate::games::stall::has(save, id), used, true)
            }
            Pick::Once(_) | Pick::Project(_) | Pick::Goal(_) => (false, false, true),
        };
        match (owned, used, sold) {
            (true, true, _) => Has::InUse,
            (true, false, _) => Has::Yours,
            (false, _, false) => Has::Rests,
            (false, _, true) => Has::No,
        }
    }

    /// The camo this is, on cards or on chips.
    pub(super) fn camo(&self) -> Option<Camo> {
        match self {
            Pick::CardCamo(camo) | Pick::ChipCamo(camo) => *camo,
            _ => None,
        }
    }

    /// What opens a camo, in a slot's few words.
    pub(super) fn opens(camo: Camo) -> String {
        match camo.prestige() {
            n if n >= crate::games::levels::PRESTIGES => "Master".to_owned(),
            n => format!("Prestige {n}"),
        }
    }

    /// What can have a finish.
    pub(super) fn thing(&self) -> Option<Thing> {
        match self {
            Pick::Item(item) => Some(Thing::Item(*item)),
            Pick::Decor(thing) => Some(Thing::Decor(*thing)),
            _ => None,
        }
        .filter(|t| t.can())
    }
}

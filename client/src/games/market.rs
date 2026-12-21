//! The Snow Market: prices, what is on the stall this week, and buying.

use banada_core::pc::days_since_1970;
use banada_ui::Item;

use super::save::IglooSave;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Tab {
    #[default]
    Wear,
    Corner,
    Games,
}

impl Tab {
    pub const ALL: [Tab; 3] = [Tab::Wear, Tab::Corner, Tab::Games];

    pub fn label(self) -> &'static str {
        match self {
            Tab::Wear => "Wear",
            Tab::Corner => "Buddy corner",
            Tab::Games => "Games",
        }
    }

    pub fn items(self) -> impl Iterator<Item = Item> {
        Item::ALL.iter().copied().filter(move |i| tab(*i) == self)
    }
}

pub fn tab(item: Item) -> Tab {
    match item {
        Item::AuroraScarf | Item::Earmuffs | Item::SnowShades | Item::BowTie => Tab::Wear,
        Item::Sled | Item::Snowman | Item::StringLights | Item::FishingHole => Tab::Corner,
        Item::FloeColours | Item::CardBacks | Item::RunTrail | Item::TagFrame => Tab::Games,
    }
}

pub fn price(item: Item) -> u32 {
    match item {
        Item::AuroraScarf => 450,
        Item::Earmuffs => 250,
        Item::SnowShades => 300,
        Item::BowTie => 200,
        Item::Sled => 600,
        Item::Snowman => 350,
        Item::StringLights => 500,
        Item::FishingHole => 900,
        Item::FloeColours => 400,
        Item::CardBacks => 300,
        Item::RunTrail => 400,
        Item::TagFrame => 250,
    }
}

pub fn about(item: Item) -> &'static str {
    match item {
        Item::AuroraScarf => "Knitted from a bit of northern light. Mint at one end, violet at the other.",
        Item::Earmuffs => "Warm ears, and an excuse for not having heard you.",
        Item::SnowShades => "For bright snow, and for looking like nothing happened.",
        Item::BowTie => "For the blackjack table, or a very formal update.",
        Item::Sled => "Leans against the igloo, ready for a hill nobody has found yet.",
        Item::Snowman => "Smaller than your buddy, which is the point.",
        Item::StringLights => "A row of little lamps over the igloo.",
        Item::FishingHole => "A quiet spot by the igloo, with a rod and no hurry at all.",
        Item::FloeColours => "Your floe in Polar Pulse in any of the four glows.",
        Item::CardBacks => "Igloo 21 with aurora backs on the cards.",
        Item::RunTrail => "Your buddy leaves a glowing trail on the ice in Snow Run.",
        Item::TagFrame => "A neon frame around your buddy's name in the sidebar.",
    }
}

/// Weeks since 1970, turning over on Mondays, for a "YYYY-MM-DD" day.
pub fn week_of(day: &str) -> u64 {
    // 1970-01-01 was a Thursday.
    days_since_1970(day).map_or(0, |d| (d + 3) / 7)
}

/// The three things (one of each tab) that rest this week. Next Monday they
/// come back and three others rest, so nothing is ever gone for good.
fn rests(item: Item, week: u64) -> bool {
    let place = tab(item).items().position(|i| i == item).unwrap_or(0) as u64;
    place == week % 4
}

pub fn on_the_stall(item: Item, week: u64) -> bool {
    !rests(item, week)
}

/// Came back this Monday.
pub fn just_in(item: Item, week: u64) -> bool {
    week > 0 && rests(item, week - 1)
}

/// Buy it, if it is on the stall, not here yet and there are shells for it.
/// It goes into use right away.
pub fn buy(save: &mut IglooSave, item: Item, week: u64) -> bool {
    if save.owned.contains(&item) || !on_the_stall(item, week) || save.shells < price(item) {
        return false;
    }
    save.shells -= price(item);
    save.owned.push(item);
    if !item.is_worn() {
        save.out.push(item);
    }
    true
}

/// Set a bought thing out, or put it away.
pub fn toggle(save: &mut IglooSave, item: Item) {
    if save.out.contains(&item) {
        save.out.retain(|i| *i != item);
    } else if save.owned.contains(&item) {
        save.out.push(item);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn three_come_in_each_monday_and_nothing_is_gone_for_good() {
        // 2026-12-20 is a Sunday.
        assert_eq!(week_of("2026-12-20") + 1, week_of("2026-12-21"));
        assert_eq!(week_of("2026-12-21"), week_of("2026-12-27"));
        for week in 100..110 {
            let of = |f: fn(Item, u64) -> bool| Item::ALL.iter().filter(|i| f(**i, week)).count();
            assert_eq!((of(on_the_stall), of(just_in)), (9, 3));
            assert!(Item::ALL.iter().all(|i| on_the_stall(*i, week) || on_the_stall(*i, week + 1)));
            assert!(Tab::ALL.iter().all(|t| t.items().filter(|i| on_the_stall(*i, week)).count() == 3));
        }
    }

    #[test]
    fn buying_takes_shells_once() {
        let week = (0..4).find(|w| on_the_stall(Item::BowTie, *w) && on_the_stall(Item::Sled, *w)).unwrap();
        let mut s = IglooSave { shells: 450, ..Default::default() };
        assert!(buy(&mut s, Item::BowTie, week));
        assert!(!buy(&mut s, Item::BowTie, week), "already here");
        assert!(!buy(&mut s, Item::Sled, week), "too dear");
        assert_eq!((s.shells, s.owned.as_slice()), (250, [Item::BowTie].as_slice()));
        let away = (0..4).find(|w| !on_the_stall(Item::TagFrame, *w)).unwrap();
        assert!(!buy(&mut s, Item::TagFrame, away), "it rests this week");
        assert!(buy(&mut s, Item::TagFrame, away + 1));
        assert!(s.uses(Item::TagFrame));
        toggle(&mut s, Item::TagFrame);
        assert!(!s.uses(Item::TagFrame));
        toggle(&mut s, Item::Sled);
        assert!(!s.uses(Item::Sled), "not bought");
    }
}

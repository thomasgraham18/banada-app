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
        Item::Sled
        | Item::Snowman
        | Item::StringLights
        | Item::LanternRow
        | Item::AuroraLights
        | Item::IcicleLights
        | Item::PathLamps
        | Item::FishingHole => Tab::Corner,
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
        Item::LanternRow => 600,
        Item::AuroraLights => 700,
        Item::IcicleLights => 550,
        Item::PathLamps => 400,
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
        Item::LanternRow => "Fewer, bigger, warmer. Paper lanterns over the igloo.",
        Item::AuroraLights => "A string that borrowed its colours from the sky.",
        Item::IcicleLights => "Cold little drips of light along the roof.",
        Item::PathLamps => "Two little lamps to find the door by.",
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

/// Every fourth thing of each tab rests this week (from one to three a tab,
/// by how many it has). Each rests one week in four and comes back the next
/// Monday, so nothing is ever gone for good.
fn rests(item: Item, week: u64) -> bool {
    let place = tab(item).items().position(|i| i == item).unwrap_or(0) as u64;
    place % 4 == week % 4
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
        set_out(save, item);
    }
    true
}

/// A set of dome lights puts the others away.
fn set_out(save: &mut IglooSave, item: Item) {
    if item.is_dome_light() {
        save.out.retain(|i| !i.is_dome_light());
    }
    save.out.push(item);
}

/// Set a bought thing out, or put it away.
pub fn toggle(save: &mut IglooSave, item: Item) {
    if save.uses(item) {
        save.out.retain(|i| *i != item);
    } else if save.owned.contains(&item) {
        save.out.retain(|i| *i != item);
        set_out(save, item);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn some_come_in_each_monday_and_nothing_is_gone_for_good() {
        // 2026-12-20 is a Sunday.
        assert_eq!(week_of("2026-12-20") + 1, week_of("2026-12-21"));
        assert_eq!(week_of("2026-12-21"), week_of("2026-12-27"));
        for week in 100..110 {
            for tab in Tab::ALL {
                let count = |f: fn(Item, u64) -> bool| tab.items().filter(|i| f(*i, week)).count();
                assert!(count(just_in) >= 1, "something comes back on every tab");
                assert!(count(on_the_stall) >= 3, "and most of it is there");
            }
            assert!(Item::ALL.iter().all(|i| on_the_stall(*i, week) || on_the_stall(*i, week + 1)));
        }
        for item in Item::ALL {
            let here = (100..104).filter(|w| on_the_stall(*item, *w)).count();
            assert_eq!(here, 3, "{item:?}: three weeks on the stall, one away");
        }
    }

    fn lit(save: &IglooSave) -> Vec<Item> {
        Item::ALL.iter().copied().filter(|i| save.uses(*i)).collect()
    }

    #[test]
    fn one_set_of_dome_lights_at_a_time() {
        let mut s = IglooSave { shells: 5000, ..Default::default() };
        let buy_it = |s: &mut IglooSave, item| {
            let week = (0..4).find(|w| on_the_stall(item, *w)).unwrap();
            assert!(buy(s, item, week));
        };
        buy_it(&mut s, Item::PathLamps);
        for item in [Item::StringLights, Item::LanternRow, Item::AuroraLights, Item::IcicleLights] {
            buy_it(&mut s, item);
            assert_eq!(lit(&s), [item, Item::PathLamps], "buying one puts the others away");
        }
        toggle(&mut s, Item::LanternRow);
        assert_eq!(lit(&s), [Item::LanternRow, Item::PathLamps]);
        toggle(&mut s, Item::LanternRow);
        assert_eq!(lit(&s), [Item::PathLamps]);
        toggle(&mut s, Item::StringLights);
        toggle(&mut s, Item::PathLamps);
        assert_eq!(lit(&s), [Item::StringLights], "the path lamps are on their own");
        toggle(&mut s, Item::PathLamps);
        assert_eq!(lit(&s), [Item::StringLights, Item::PathLamps]);
    }

    #[test]
    fn a_save_with_several_sets_out_shows_the_last_one() {
        let owned = vec![Item::StringLights, Item::IcicleLights, Item::LanternRow];
        let mut s = IglooSave { owned: owned.clone(), out: owned, ..Default::default() };
        assert_eq!(lit(&s), [Item::LanternRow]);
        // Setting out one that was hidden shows it, rather than putting it away.
        toggle(&mut s, Item::StringLights);
        assert_eq!((lit(&s), s.out.as_slice()), (vec![Item::StringLights], [Item::StringLights].as_slice()));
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

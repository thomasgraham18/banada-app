//! The Snow Market: prices, what is on the stall this week, and buying.

use banada_core::pc::days_since_1970;
use banada_ui::Item;

use super::save::IglooSave;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Tab {
    #[default]
    Wear,
    /// Frames for the buddy's name.
    Tags,
    Corner,
    /// For the card tables and the arcade: no longer sold, but whoever has one
    /// keeps it.
    Games,
}

impl Tab {
    /// Everything that goes on this tab, whenever it arrives. A thing's
    /// place in here never changes: new things go at the end.
    pub fn items(self) -> impl Iterator<Item = Item> {
        Item::ALL.iter().copied().filter(move |i| tab(*i) == self)
    }

    /// What is on it on `today`. This month's thing has its own card, and
    /// joins the tab once bought.
    pub fn listed(self, save: &IglooSave, today: &str) -> Vec<Item> {
        self.items().filter(|i| save.owned.contains(i) || released(*i, today) && !arrives_in(*i, today) && !retired(*i)).collect()
    }
}

/// No longer sold. Whoever has one keeps it, and can go on using it.
pub fn retired(item: Item) -> bool {
    matches!(item, Item::TagFrame | Item::CardBacks | Item::IceChips | Item::FloeColours | Item::RunTrail)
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
        Item::PaperStar | Item::IceRink | Item::Mailbox | Item::Kite | Item::Snowdrops | Item::Campfire => Tab::Corner,
        Item::FloeColours | Item::CardBacks | Item::RunTrail | Item::IceChips => Tab::Games,
        // The first frame, no longer sold, and the twelve.
        _ => Tab::Tags,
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
        Item::PaperStar => 800,
        Item::IceRink => 900,
        Item::Mailbox => 700,
        Item::Kite => 850,
        Item::Snowdrops => 600,
        Item::Campfire => 1200,
        Item::IceChips => 350,
        _ => 250,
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
        Item::CardBacks => "Aurora backs on the cards, in Igloo 21 and in Igloo Hold'em.",
        Item::RunTrail => "Your buddy leaves a glowing trail on the ice in Snow Run.",
        Item::TagFrame => "The first frame there was. Still yours.",
        Item::PaperStar => "Folded from the brightest paper in the igloo. It goes on top. It insists.",
        Item::IceRink => "A patch of perfect ice. Your buddy has opinions about its skating.",
        Item::Mailbox => "For letters. None yet. The flag is up anyway, out of hope.",
        Item::Kite => "It flies whether or not there's wind. Nobody has asked how.",
        Item::Snowdrops => "The first flowers of the year, a little early, like they couldn't wait.",
        Item::Campfire => "A small fire that never melts anything. Good for sitting next to.",
        Item::IceChips => "The chips used at the Igloo Hold'em table, cut from ice. They don't melt.",
        Item::FrameTactical => "Matte black plate, red corners. No talking.",
        Item::FrameNightOps => "Seen through the green goggles.",
        Item::FrameCampfire => "Logs all round and a fire that never goes out.",
        Item::FrameEightBit => "Insert coin. Player one is ready.",
        Item::FrameNightDrive => "A sunset that keeps up with you.",
        Item::FrameDragon => "Castle stone, with one eye open.",
        Item::FrameHighRoller => "Ivory, gold and four small diamonds.",
        Item::FrameBuddyCourt => "A crown and a gold rope. Bowing is optional.",
        Item::FrameKraken => "It is only holding on. Probably.",
        Item::FrameAurora => "Northern light that will not sit still.",
        Item::FrameIce => "Cut from the lake, still dripping.",
        Item::FrameSnow => "A square of the village, snow and all.",
    }
}

/// Weeks since 1970, turning over on Mondays, for a "YYYY-MM-DD" day.
pub fn week_of(day: &str) -> u64 {
    // 1970-01-01 was a Thursday.
    days_since_1970(day).map_or(0, |d| (d + 3) / 7)
}

/// The year and month of a "YYYY-MM-DD" day.
fn month_of(day: &str) -> (u16, u8) {
    let mut parts = day.split('-').map(|p| p.parse().unwrap_or(0));
    let year = parts.next().unwrap_or(0);
    (year, parts.next().and_then(|m| u8::try_from(m).ok()).unwrap_or(0))
}

/// Is it here yet? A thing that hasn't arrived doesn't exist for the player
/// (only the owner's gift can bring one early).
pub fn released(item: Item, today: &str) -> bool {
    item.arrives().is_none_or(|at| month_of(today) >= at)
}

/// Is this the month it arrives?
pub fn arrives_in(item: Item, today: &str) -> bool {
    item.arrives() == Some(month_of(today))
}

/// The thing that arrived this month, if one did.
pub fn this_month(today: &str) -> Option<Item> {
    Item::ALL.iter().copied().find(|i| arrives_in(*i, today))
}

/// Is there a thing for next month?
pub fn next_month(today: &str) -> bool {
    let (year, month) = month_of(today);
    let next = if month >= 12 { (year + 1, 1) } else { (year, month + 1) };
    Item::ALL.iter().any(|i| i.arrives() == Some(next))
}

/// Every fourth thing of each tab rests in a week. Next Monday they come back
/// and others rest, so nothing is ever gone for good. A thing never rests in
/// the month it arrives.
fn rests(item: Item, week: u64, today: &str) -> bool {
    let place = tab(item).items().filter(|i| !retired(*i)).position(|i| i == item).unwrap_or(0) as u64;
    place % 4 == week % 4 && !arrives_in(item, today)
}

pub fn on_the_stall(item: Item, week: u64, today: &str) -> bool {
    released(item, today) && !retired(item) && !rests(item, week, today)
}

/// Came back this Monday.
pub fn just_in(item: Item, week: u64, today: &str) -> bool {
    week > 0 && rests(item, week - 1, today) && on_the_stall(item, week, today)
}

/// Buy it, if it is on the stall, not here yet and there are shells for it.
/// It goes into use right away.
pub fn buy(save: &mut IglooSave, item: Item, week: u64, today: &str) -> bool {
    if save.owned.contains(&item) || !on_the_stall(item, week, today) || !save.shells.pay(price(item)) {
        return false;
    }
    save.owned.push(item);
    note_got(save, item, today);
    if !item.is_worn() {
        set_out(save, item);
    }
    true
}

/// Remember the day a monthly thing came, for its card.
pub fn note_got(save: &mut IglooSave, item: Item, today: &str) {
    if item.arrives().is_some() {
        save.got_on.retain(|(i, _)| *i != item);
        save.got_on.push((item, today.to_owned()));
    }
}

/// Set it out. A set of dome lights puts the others away, and so does a frame.
fn set_out(save: &mut IglooSave, item: Item) {
    save.out.retain(|i| *i != item && !(item.is_dome_light() && i.is_dome_light()) && !(item.is_frame() && i.is_frame()));
    save.out.push(item);
}

/// Set a bought thing out, or put it away.
pub fn toggle(save: &mut IglooSave, item: Item) {
    if save.uses(item) {
        save.out.retain(|i| *i != item);
    } else if save.owned.contains(&item) {
        set_out(save, item);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// After the whole first batch has arrived.
    const LATER: &str = "2027-08-10";

    #[test]
    fn things_rest_in_turn_and_nothing_is_gone_for_good() {
        // 2026-12-20 is a Sunday.
        assert_eq!(week_of("2026-12-20") + 1, week_of("2026-12-21"));
        assert_eq!(week_of("2026-12-21"), week_of("2026-12-27"));
        for week in 100..110 {
            let stall = |i: &Item| on_the_stall(*i, week, LATER);
            assert!(sold().all(|i| stall(&i) || on_the_stall(i, week + 1, LATER)));
            for tab in [Tab::Wear, Tab::Tags, Tab::Corner] {
                let count = |f: fn(Item, u64, &str) -> bool| tab.items().filter(|i| f(*i, week, LATER)).count();
                assert!(count(just_in) >= 1, "something comes back on every tab");
                assert!(count(on_the_stall) >= 3, "and most of it is there");
                for (place, item) in tab.items().filter(|i| !retired(*i)).enumerate() {
                    assert_eq!(!stall(&item), place as u64 % 4 == week % 4, "{item:?}");
                    assert_eq!(just_in(item, week, LATER), place as u64 % 4 == (week - 1) % 4, "{item:?}");
                }
            }
        }
        for item in sold() {
            let here = (100..104).filter(|w| on_the_stall(item, *w, LATER)).count();
            assert_eq!(here, 3, "{item:?}: three weeks on the stall, one away");
        }
        // 4 worn, 12 frames, 14 for the corner.
        let resting = |week| sold().filter(|i| !on_the_stall(*i, week, LATER)).count();
        assert_eq!([resting(100), resting(101), resting(102), resting(103)], [8, 8, 7, 7]);
    }

    fn sold() -> impl Iterator<Item = Item> {
        Item::ALL.iter().copied().filter(|i| !retired(*i))
    }

    #[test]
    fn what_left_the_shop_is_never_sold_and_stays_with_whoever_has_it() {
        for item in Item::ALL.iter().copied().filter(|i| retired(*i)) {
            let mut s = IglooSave { shells: 5000u32.into(), ..Default::default() };
            assert!((100..104).all(|week| !buy(&mut s, item, week, LATER)), "{item:?}");
            assert!(!tab(item).listed(&s, LATER).contains(&item), "{item:?} is not shown to somebody without it");
            s.owned.push(item);
            assert!(tab(item).listed(&s, LATER).contains(&item));
            toggle(&mut s, item);
            assert!(s.uses(item), "{item:?} still works");
        }
    }

    #[test]
    fn one_frame_around_the_name_at_a_time() {
        let mut s = IglooSave { owned: vec![Item::TagFrame, Item::FrameKraken, Item::FrameIce], ..Default::default() };
        for frame in [Item::TagFrame, Item::FrameKraken, Item::FrameIce, Item::TagFrame] {
            toggle(&mut s, frame);
            assert_eq!((s.frame(), s.out.len()), (Some(frame), 1));
        }
        toggle(&mut s, Item::TagFrame);
        assert_eq!(s.frame(), None);
        assert!(banada_ui::tag_frame::ALL.iter().all(|f| price(*f) == 250 && tab(*f) == Tab::Tags));
    }

    #[test]
    fn one_new_thing_a_month_and_none_before_its_time() {
        assert_eq!(this_month("2026-11-30"), None);
        assert!(next_month("2026-11-30"));
        let months = ["2026-12", "2027-01", "2027-02", "2027-03", "2027-04", "2027-05"];
        let things = [Item::PaperStar, Item::IceRink, Item::Mailbox, Item::Kite, Item::Snowdrops, Item::Campfire];
        for (n, (month, thing)) in months.into_iter().zip(things).enumerate() {
            let today = format!("{month}-01");
            assert_eq!(this_month(&today), Some(thing));
            assert_eq!(next_month(&today), n + 1 < things.len());
            for (m, other) in things.into_iter().enumerate() {
                assert_eq!(released(other, &today), m <= n);
                // Never resting in its own month, and never there before it.
                for week in 0..4 {
                    assert!(m != n || on_the_stall(other, week, &today));
                    assert!(m <= n || !on_the_stall(other, week, &today));
                }
            }
            let listed = Tab::Corner.listed(&IglooSave::default(), &today);
            assert_eq!(listed.len(), 8 + n, "the earlier ones, not this month's");
        }
        assert_eq!((this_month("2027-06-01"), next_month("2027-06-01")), (None, false));
        assert_eq!(Tab::Corner.listed(&IglooSave::default(), "2027-06-01").len(), 14);
        // Bought, or a gift from early: it is on its tab to set out.
        let mine = IglooSave { owned: vec![Item::Campfire], ..Default::default() };
        assert!(Tab::Corner.listed(&mine, "2026-12-22").contains(&Item::Campfire));
    }

    fn lit(save: &IglooSave) -> Vec<Item> {
        Item::ALL.iter().copied().filter(|i| save.uses(*i)).collect()
    }

    #[test]
    fn one_set_of_dome_lights_at_a_time() {
        let mut s = IglooSave { shells: 5000u32.into(), ..Default::default() };
        let buy_it = |s: &mut IglooSave, item| {
            let week = (0..4).find(|w| on_the_stall(item, *w, LATER)).unwrap();
            assert!(buy(s, item, week, LATER));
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
        let week = (0..4).find(|w| on_the_stall(Item::BowTie, *w, LATER) && on_the_stall(Item::Sled, *w, LATER)).unwrap();
        let mut s = IglooSave { shells: 450u32.into(), ..Default::default() };
        assert!(buy(&mut s, Item::BowTie, week, LATER));
        assert!(!buy(&mut s, Item::BowTie, week, LATER), "already here");
        assert!(!buy(&mut s, Item::Sled, week, LATER), "too dear");
        assert_eq!((s.shells, s.owned.as_slice()), (250u32.into(), [Item::BowTie].as_slice()));
        let away = (0..4).find(|w| !on_the_stall(Item::FrameTactical, *w, LATER)).unwrap();
        assert!(!buy(&mut s, Item::FrameTactical, away, LATER), "it rests this week");
        assert!(buy(&mut s, Item::FrameTactical, away + 1, LATER));
        assert!(s.uses(Item::FrameTactical) && s.got_on.is_empty());
        toggle(&mut s, Item::FrameTactical);
        assert!(!s.uses(Item::FrameTactical));
        toggle(&mut s, Item::Sled);
        assert!(!s.uses(Item::Sled), "not bought");
        s.shells = 2000u32.into();
        assert!(!buy(&mut s, Item::PaperStar, 0, "2026-11-30"), "not here yet");
        assert!(buy(&mut s, Item::PaperStar, 0, "2026-12-22"));
        assert_eq!(s.got_on, [(Item::PaperStar, "2026-12-22".to_owned())]);
    }
}

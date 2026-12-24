//! The village decorations bought with shells: prices, words, and the rules
//! for buying, setting out and the wishing hole. No drawing here. Kept apart
//! from the Snow Market's `Item`s, which change month by month.

use banada_core::{
    shells::Shells,
    village::{Act, Decor, Goal, Once, Place, Project, Raised, SPOT_MOST},
};
use serde::{Deserialize, Serialize};

use super::save::{known, IglooSave};

/// Shells a toss into the wishing hole costs, once a day.
pub const WISH_PRICE: u32 = 5;

pub const WISHES: [&str; 24] = [
    "May your downloads finish before your tea goes cold.",
    "A quiet evening and a full jar.",
    "May the Walrus deal you an ace.",
    "Warm paws, all winter.",
    "A friend at the door before the week is out.",
    "May nothing need restarting.",
    "Fresh snow and nowhere to be.",
    "May your buddy remember where it put the fish.",
    "An easy win when you need one.",
    "Soft landings.",
    "May the kettle always be nearly ready.",
    "A good song at the right moment.",
    "May every update be a small one.",
    "Somebody is glad you came inside today.",
    "Long naps. Short queues.",
    "May the ice hold and the lights stay on.",
    "A shell found where you didn't look.",
    "May tomorrow start slowly.",
    "Clear skies for whoever is travelling.",
    "One more level, and then bed. Probably.",
    "May the hard part already be behind you.",
    "Good neighbours on both sides.",
    "The hole says thank you. It doesn't say much else.",
    "Something small and nice, soon.",
];

/// The village part of `igloo.json`.
#[derive(Clone, PartialEq, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct VillageSave {
    #[serde(deserialize_with = "known")]
    pub owned: Vec<Decor>,
    #[serde(deserialize_with = "known")]
    pub out: Vec<Decor>,
    /// The village's projects, as this PC knows them.
    #[serde(deserialize_with = "known")]
    pub built: Vec<Project>,
    /// The goals the group has raised, as this PC knows them.
    #[serde(deserialize_with = "known")]
    pub raised: Vec<Goal>,
    /// Those this player gave to: a keepsake each.
    #[serde(deserialize_with = "known")]
    pub keepsakes: Vec<Goal>,
    /// The wish last heard, a place in `WISHES`.
    pub last_wish: Option<u8>,
    /// Shells set aside while the site is asked: one asking at a time.
    #[serde(deserialize_with = "known_pending")]
    pub pending: Option<Pending>,
}

/// An asking that isn't settled (`services::village`). The shells are out of
/// the purse, and neither spent nor back until the site has said.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub struct Pending {
    pub id: String,
    pub act: Act,
    /// The word of the thing or project.
    pub thing: String,
    pub held: Shells,
    /// It went out to the site.
    #[serde(default)]
    pub asked: bool,
}

/// A pending asking this Banada understands; anything else is none (and its
/// shells go back: `orphaned_hold`).
fn known_pending<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Option<Pending>, D::Error> {
    let value = serde_json::Value::deserialize(d)?;
    Ok(serde_json::from_value::<Pending>(value)
        .ok()
        .filter(|p| match p.act {
            Act::Use => banada_core::village::once(&p.thing).is_some(),
            Act::Chip => banada_core::village::project(&p.thing).is_some(),
            Act::Share => banada_core::village::goal(&p.thing).is_some(),
        }))
}

/// The shells held by a pending asking in `igloo.json` that was dropped.
pub(super) fn orphaned_hold(save: &IglooSave, body: &[u8]) -> Shells {
    if save.village.pending.is_some() {
        return Shells::ZERO;
    }
    let file: serde_json::Value = serde_json::from_slice(body).unwrap_or_default();
    Shells::deserialize(&file["village"]["pending"]["held"]).unwrap_or_default()
}

/// How many of a use-once thing are left today: the lower of this PC's count
/// and what the site says (`None`: it didn't).
pub fn left_today(save: &IglooSave, once: Once, site: Option<u8>) -> u8 {
    let here = once
        .a_day()
        .saturating_sub(save.today.used.get(once.word()).copied().unwrap_or(0));
    site.map_or(here, |s| here.min(s))
}

/// Set the price of `once` aside under `id`. False if something is already
/// set aside, or there aren't the shells.
pub fn hold(save: &mut IglooSave, id: String, once: Once) -> bool {
    if save.village.pending.is_some() || !save.shells.pay(once.price()) {
        return false;
    }
    save.village.pending = Some(Pending {
        id,
        act: Act::Use,
        thing: once.word().to_owned(),
        held: once.price().into(),
        asked: false,
    });
    true
}

/// Set `shells` aside for `project`'s pot under `id`. False if something is
/// already set aside, it is built, or there aren't the shells.
pub fn hold_chip(save: &mut IglooSave, id: String, project: Project, shells: u32) -> bool {
    if save.village.pending.is_some()
        || save.village.built(project)
        || shells == 0
        || !save.shells.pay(shells)
    {
        return false;
    }
    save.village.pending = Some(Pending {
        id,
        act: Act::Chip,
        thing: project.word().to_owned(),
        held: shells.into(),
        asked: false,
    });
    true
}

/// What a goal is, under its drawing.
pub fn about_goal(goal: Goal) -> &'static str {
    match goal {
        Goal::Lighthouse => "Isla's lighthouse, so nobody comes home in the dark. It stands for everyone once it's raised.",
        Goal::LongTable => "One table long enough for the whole village. It stands for everyone once it's raised.",
        Goal::Harbour => "The old harbour, with a boat in it again. It stands for everyone once it's raised.",
    }
}

/// A share costs 24 hours of the player's own village income, so a newcomer's
/// counts the same as a veteran's.
pub const SHARE_MINUTES: u64 = 24 * 60;
/// And never less than this.
pub const SHARE_LEAST: u32 = 100;

/// What one share costs this player now.
pub fn share_price(save: &IglooSave) -> Shells {
    crate::games::economy::worth(save, SHARE_MINUTES, SHARE_LEAST)
}

/// Set a share's price aside for `goal` under `id`. False if something is
/// already set aside, it stands already, or there aren't the shells.
pub fn hold_share(save: &mut IglooSave, id: String, goal: Goal) -> bool {
    let price = share_price(save);
    if save.village.pending.is_some()
        || save.village.raised.contains(&goal)
        || !save.shells.pay(price)
    {
        return false;
    }
    save.village.pending = Some(Pending {
        id,
        act: Act::Share,
        thing: goal.word().to_owned(),
        held: price,
        asked: false,
    });
    true
}

/// The goals the site says stand, and which of them this player gave to.
/// Nothing is ever taken out.
pub fn add_raised(village: &mut VillageSave, raised: &[Raised]) {
    for done in raised {
        let Some(goal) = banada_core::village::goal(&done.goal) else {
            continue;
        };
        if !village.raised.contains(&goal) {
            village.raised.push(goal);
        }
        if done.mine && !village.keepsakes.contains(&goal) {
            village.keepsakes.push(goal);
        }
    }
}

/// What the site says is built joins what this PC knows of. Nothing is ever
/// taken out.
pub fn add_built(village: &mut VillageSave, built: &[Project]) {
    for project in built {
        if !village.built(*project) {
            village.built.push(*project);
        }
    }
}

/// The site has said what it `took` for `id`: that much of the hold is spent
/// and the rest comes back. False for an id that isn't the one set aside.
pub fn settle(save: &mut IglooSave, id: &str, took: u32) -> bool {
    if save.village.pending.as_ref().is_none_or(|p| p.id != id) {
        return false;
    }
    let Some(pending) = save.village.pending.take() else {
        return false;
    };
    // A share's `took` is how many shares counted, not shells: all of the
    // hold goes, or all of it comes back.
    save.shells += match pending.act {
        Act::Share if took > 0 => Shells::ZERO,
        Act::Share => pending.held,
        Act::Use | Act::Chip => pending.held.saturating_sub(took),
    };
    if took > 0 && pending.act == Act::Use {
        let used = save.today.used.entry(pending.thing).or_default();
        *used = used.saturating_add(1);
    }
    true
}

impl VillageSave {
    /// What is out at the spot, the longest out first, each once.
    pub fn spot(&self) -> Vec<Decor> {
        let at_spot = |(n, d): &(usize, &Decor)| {
            d.place() == Place::Spot && self.owned.contains(d) && !self.out[..*n].contains(d)
        };
        self.out
            .iter()
            .enumerate()
            .filter(at_spot)
            .map(|(_, d)| *d)
            .collect()
    }

    /// What friends see of them: the two put out most recently.
    pub fn for_friends(&self) -> Vec<Decor> {
        let mut spot = self.spot();
        spot.drain(..spot.len().saturating_sub(SPOT_MOST));
        spot
    }

    /// The path that is out: the last one, should a file have more.
    pub fn path(&self) -> Option<Decor> {
        self.out
            .iter()
            .rev()
            .copied()
            .find(|d| d.place() == Place::Path && self.owned.contains(d))
    }

    pub fn uses(&self, thing: Decor) -> bool {
        match thing.place() {
            Place::Spot => self.spot().contains(&thing),
            Place::Path => self.path() == Some(thing),
            Place::Sky => self.owned.contains(&thing) && self.out.contains(&thing),
        }
    }

    pub fn built(&self, project: Project) -> bool {
        self.built.contains(&project)
    }
}

pub fn price(thing: Decor) -> u32 {
    use Decor::*;
    match thing {
        Flag => 250,
        Spruce | Stones | Window => 300,
        SnowLantern | Chair | Paws => 350,
        Chimney | FishRack => 400,
        Vane | Terns => 450,
        Fort | Moon | Boardwalk => 500,
        Snowfall => 600,
        Balloon => 900,
        Bunting => 700,
    }
}

pub fn about(thing: Decor) -> &'static str {
    use Decor::*;
    match thing {
        Flag => "A pennant in your buddy's own glow. It says somebody lives here.",
        Spruce => "Knee high and very serious about it.",
        SnowLantern => "A heap of snowballs with a light tucked inside.",
        Chimney => "A curl of smoke, so friends know the kettle is on.",
        Vane => "Points wherever the wind goes. The fish has opinions.",
        Stones => "Five stones, balanced. Nobody breathe.",
        Chair => "For watching the others work.",
        FishRack => "Three fish out to dry. Counted daily.",
        Window => "A round window that glows when you are in.",
        Fort => "A low wall and a flag. Ready for anything.",
        Moon => "Hung a little crooked, on purpose.",
        Snowfall => "A few slow flakes. Never enough to shovel.",
        Balloon => "Drifts over now and then. Nobody knows whose it is.",
        Terns => "Five of them, always going somewhere.",
        Boardwalk => "Planks from igloo to igloo. Dry feet for all.",
        Paws => "Somebody walked through. Recently.",
        Bunting => "Little flags strung from one igloo to the next.",
    }
}

pub fn about_project(project: Project) -> &'static str {
    match project {
        Project::Arch => "An arch at the end of the path, with the village's name on a board.",
        Project::GreatSpruce => {
            "One big tree in the middle. Each friend hangs one bauble in their glow."
        }
        Project::Bell => "Swings once when a friend comes inside.",
        Project::Bandstand => "Lights up when somebody is playing music.",
        Project::Walrus => "Mr. Walrus, in snow. He says it looks nothing like him.",
        Project::Wish => "Once built: toss in 5 shells a day and get a wish back.",
    }
}

pub fn about_once(once: Once) -> &'static str {
    match once {
        Once::Firework => "Bursts over the village for everyone inside right now.",
        Once::SkyLantern => "Floats up from your igloo and stays out until midnight.",
        Once::Sparkler => "Your buddy holds it for an hour and feels important.",
        Once::Cocoa => "A warm mug by every friend's door for the evening, from you.",
    }
}

/// The things sold in the same section as this one: the spot's, or the sky's
/// and the path's together.
pub fn section(spot: bool) -> impl Iterator<Item = Decor> {
    Decor::ALL
        .iter()
        .copied()
        .filter(move |d| (d.place() == Place::Spot) == spot)
}

/// Like the rest of the stall: every fourth thing of a section rests this
/// week, and comes back the next Monday.
fn rests(thing: Decor, week: u64) -> bool {
    let place = section(thing.place() == Place::Spot)
        .position(|d| d == thing)
        .unwrap_or(0) as u64;
    place % 4 == week % 4
}

pub fn on_the_stall(thing: Decor, week: u64) -> bool {
    !rests(thing, week)
}

/// Came back this Monday.
pub fn just_in(thing: Decor, week: u64) -> bool {
    week > 0 && rests(thing, week - 1)
}

/// Buy it, if it is on the stall, not here yet and there are shells for it.
/// It goes into use right away.
pub fn buy(save: &mut IglooSave, thing: Decor, week: u64) -> bool {
    if save.village.owned.contains(&thing)
        || !on_the_stall(thing, week)
        || !save.shells.pay(price(thing))
    {
        return false;
    }
    save.village.owned.push(thing);
    set_out(&mut save.village, thing);
    true
}

/// Set out a bought thing. A path puts the other one away.
fn set_out(village: &mut VillageSave, thing: Decor) {
    village
        .out
        .retain(|d| *d != thing && !(thing.place() == Place::Path && d.place() == Place::Path));
    village.out.push(thing);
}

/// Set a bought thing out, or put it away. False if nothing changed.
pub fn toggle(save: &mut IglooSave, thing: Decor) -> bool {
    if save.village.uses(thing) {
        save.village.out.retain(|d| *d != thing);
    } else if save.village.owned.contains(&thing) {
        set_out(&mut save.village, thing);
    } else {
        return false;
    }
    true
}

/// Toss shells into the wishing hole and get a wish back: once a Banada day,
/// only once it is built, never the same line twice running. `roll`: any
/// number, for which one.
pub fn wish(save: &mut IglooSave, roll: u64) -> Option<usize> {
    if !save.village.built(Project::Wish) || save.today.wished || save.shells < WISH_PRICE {
        return None;
    }
    let many = WISHES.len() as u64;
    let line = match save
        .village
        .last_wish
        .map(u64::from)
        .filter(|last| *last < many)
    {
        // One of the others.
        Some(last) => {
            let pick = roll % (many - 1);
            pick + u64::from(pick >= last)
        }
        None => roll % many,
    };
    if !save.shells.pay(WISH_PRICE) {
        return None;
    }
    save.today.wished = true;
    save.village.last_wish = Some(line as u8);
    Some(line as usize)
}

// ------------------------------------------------- Pictures and testing ---

/// Is this a word of `BANADA_BUDDY_PREVIEW` for the village: `village`, or one
/// of the twenty-seven?
#[cfg(any(debug_assertions, feature = "ui-testing"))]
pub fn preview_word(word: &str) -> bool {
    word == "village"
        || word == "goal"
        || word == "goal-built"
        || Decor::ALL.iter().any(|d| d.word() == word)
        || Project::ALL.iter().any(|p| p.word() == word)
        || Once::ALL.iter().any(|o| o.word() == word)
}

/// Own `thing` and set it out, for a picture.
#[cfg(any(debug_assertions, feature = "ui-testing"))]
pub fn test_set_out(village: &mut VillageSave, thing: Decor) {
    if !village.owned.contains(&thing) {
        village.owned.push(thing);
    }
    if !village.uses(thing) {
        set_out(village, thing);
    }
}

/// Everything owned, and out as far as the rules let it be.
#[cfg(any(debug_assertions, feature = "ui-testing"))]
pub fn test_everything(village: &mut VillageSave) {
    village.owned = Decor::ALL.to_vec();
    village.out.clear();
    for thing in Decor::ALL
        .iter()
        .filter(|d| **d != Decor::Boardwalk && **d != Decor::Paws)
    {
        set_out(village, *thing);
    }
}

/// The preview words, in order: `village` puts everything out and builds every
/// project, a single word sets out or builds that one.
#[cfg(debug_assertions)]
pub fn preview(words: &[&str], village: &mut VillageSave) {
    for word in words {
        if *word == "goal-built" {
            village.raised = Goal::ALL.to_vec();
            village.keepsakes = Goal::ALL.to_vec();
        }
        if *word == "village" {
            test_everything(village);
            village.built = Project::ALL.to_vec();
        }
        if let Some(thing) = Decor::ALL.iter().find(|d| d.word() == *word) {
            test_set_out(village, *thing);
        }
        if let Some(project) = Project::ALL
            .iter()
            .find(|p| p.word() == *word)
            .filter(|p| !village.built(**p))
        {
            village.built.push(*project);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use Decor::*;

    fn week_for(things: &[Decor]) -> u64 {
        (0..4)
            .find(|w| things.iter().all(|t| on_the_stall(*t, *w)))
            .unwrap()
    }

    fn rich(things: &[Decor]) -> IglooSave {
        let mut s = IglooSave {
            shells: 9000u32.into(),
            ..Default::default()
        };
        for t in things {
            assert!(buy(&mut s, *t, week_for(&[*t])), "{t:?}");
        }
        s
    }

    #[test]
    fn a_hold_is_neither_spent_nor_back_until_settled() {
        let mut s = IglooSave {
            shells: 100u32.into(),
            ..Default::default()
        };
        assert!(hold(&mut s, "p1".into(), Once::Cocoa));
        assert!(!hold(&mut s, "p2".into(), Once::Sparkler), "one at a time");
        assert_eq!((s.shells, s.total()), (20u32.into(), 100u32.into()));
        assert!(
            crate::services::year::igloo_events(
                &IglooSave {
                    shells: 100u32.into(),
                    ..Default::default()
                },
                &s
            )
            .is_empty(),
            "holding isn't spending"
        );
        assert!(
            !crate::games::economy::walrus_would_help(&s),
            "held shells are still theirs"
        );
        assert_eq!(crate::games::gift::purse(&s).shells, 100);
        assert!(!settle(&mut s, "p2", 0), "not that one");
        // It took less than was held: the rest comes back.
        assert!(settle(&mut s, "p1", 30));
        assert_eq!((s.shells, s.today.used["cocoa"]), (70u32.into(), 1));
        assert!(!settle(&mut s, "p1", 30), "once");
        assert_eq!(left_today(&s, Once::Cocoa, None), 0);
    }

    #[test]
    fn a_chip_holds_and_an_overshoot_comes_back() {
        let mut s = IglooSave {
            shells: 120u32.into(),
            ..Default::default()
        };
        assert!(!hold_chip(&mut s, "p0".into(), Project::Bell, 121));
        assert!(!hold_chip(&mut s, "p0".into(), Project::Bell, 0));
        assert!(hold_chip(&mut s, "p1".into(), Project::Bell, 100));
        assert!(
            !hold_chip(&mut s, "p2".into(), Project::Bell, 10)
                && !hold(&mut s, "p3".into(), Once::Sparkler),
            "one at a time"
        );
        assert_eq!((s.shells, s.total()), (20u32.into(), 120u32.into()));
        // The pot needed 30: seventy come back.
        assert!(settle(&mut s, "p1", 30));
        assert_eq!((s.shells, s.total()), (90u32.into(), 90u32.into()));
        assert!(s.today.used.is_empty(), "a chip is not a use");
        // And never more than was held, whatever the site says.
        assert!(hold_chip(&mut s, "p4".into(), Project::Bell, 50));
        assert!(settle(&mut s, "p4", 5000));
        assert_eq!(s.shells, 40);
        add_built(&mut s.village, &[Project::Bell, Project::Wish]);
        add_built(&mut s.village, &[Project::Wish]);
        add_built(&mut s.village, &[]);
        assert_eq!(s.village.built, [Project::Bell, Project::Wish]);
        assert!(!hold_chip(&mut s, "p5".into(), Project::Bell, 10), "built");
    }

    #[test]
    fn all_can_be_out_and_friends_see_the_two_put_out_last() {
        let mut s = rich(&[Flag, Spruce, Chimney]);
        assert_eq!(s.village.spot(), [Flag, Spruce, Chimney]);
        assert_eq!(s.village.for_friends(), [Spruce, Chimney]);
        assert!(toggle(&mut s, Flag) && toggle(&mut s, Flag));
        assert_eq!(s.village.for_friends(), [Chimney, Flag]);
        // A file that was edited to hold one twice has it once.
        s.village.out = vec![Flag, Flag, Fort];
        assert_eq!(s.village.spot(), [Flag], "not owned isn't out");
    }

    #[test]
    fn one_path_at_a_time_and_the_sky_all_together() {
        let mut s = rich(&[Moon, Snowfall, Balloon, Terns, Boardwalk]);
        assert!([Moon, Snowfall, Balloon, Terns, Boardwalk]
            .iter()
            .all(|t| s.village.uses(*t)));
        assert!(buy(&mut s, Paws, week_for(&[Paws])));
        assert_eq!(s.village.path(), Some(Paws));
        assert!(!s.village.uses(Boardwalk));
        assert!(toggle(&mut s, Boardwalk));
        assert_eq!(
            (s.village.path(), s.village.uses(Paws)),
            (Some(Boardwalk), false)
        );
        assert!(toggle(&mut s, Boardwalk));
        assert_eq!(s.village.path(), None);
        assert!(!toggle(&mut s, Bunting), "not bought");
    }

    #[test]
    fn buying_takes_shells_once_and_things_rest() {
        let week = week_for(&[Flag]);
        let mut s = IglooSave {
            shells: 300u32.into(),
            ..Default::default()
        };
        assert!(buy(&mut s, Flag, week));
        assert!(!buy(&mut s, Flag, week), "already here");
        assert!(!buy(&mut s, Spruce, week_for(&[Spruce])), "too dear");
        assert_eq!(
            (s.shells, s.village.owned.as_slice()),
            (50u32.into(), [Flag].as_slice())
        );
        s.shells = 9000u32.into();
        let away = (0..4).find(|w| !on_the_stall(Spruce, *w)).unwrap();
        assert!(!buy(&mut s, Spruce, away), "it rests this week");
        assert!(just_in(Spruce, away + 1) && buy(&mut s, Spruce, away + 1));
        for thing in Decor::ALL {
            assert_eq!(
                (100..104).filter(|w| on_the_stall(*thing, *w)).count(),
                3,
                "{thing:?}"
            );
        }
        // By position in the section: the sky and path count together.
        assert!(!on_the_stall(Flag, 0) && !on_the_stall(Moon, 0) && !on_the_stall(Window, 0));
        assert!(!on_the_stall(Boardwalk, 0), "fifth of its section");
    }

    #[test]
    fn a_wish_a_day_once_built_and_never_the_same_twice() {
        let mut s = IglooSave {
            shells: 100u32.into(),
            ..Default::default()
        };
        assert_eq!(wish(&mut s, 7), None, "not built");
        s.village.built.push(Project::Wish);
        assert_eq!(wish(&mut s, 7), Some(7));
        assert_eq!(
            (s.shells, s.today.wished, s.village.last_wish),
            (95u32.into(), true, Some(7))
        );
        assert_eq!(wish(&mut s, 8), None, "once a day");
        for roll in 0..200 {
            s.today.wished = false;
            s.shells = 5u32.into();
            let last = s.village.last_wish.map(usize::from);
            let heard = wish(&mut s, roll).unwrap();
            assert!(heard < WISHES.len() && Some(heard) != last);
            assert_eq!(s.shells, 0);
        }
        s.today.wished = false;
        s.shells = 4u32.into();
        assert_eq!(wish(&mut s, 1), None, "too few shells");
        assert_eq!(WISHES.len(), 24);
    }
}

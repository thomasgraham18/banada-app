//! Where shells and treats come from and what treats do. Every source is
//! paid once or capped per day, and "a day" is Banada's own count of days it
//! was opened (`BuddySave::days`), which a clock turned back can't push.

use banada_core::buddy::{Buddy, Stage};

use super::save::{IglooSave, Today};

pub const DAILY: u32 = 20;
/// Instead of `DAILY` on a new buddy's first day.
pub const WELCOME: u32 = 100;
pub const PEARL: u32 = 25;
pub const REPLAY: u32 = 10;
pub const REPLAYS_A_DAY: u32 = 50;
/// The first clear of each Night.
pub const FIRST_CLEAR: [u32; 6] = [100, 150, 200, 250, 325, 400];
pub const FISH_A_SARDINE: u32 = 25;
pub const SARDINES_A_DAY: u32 = 3;
/// The Old Walrus helps out below this, once a day.
pub const WALRUS_BELOW: u32 = 25;
/// And tops the purse up to this.
pub const WALRUS_TO: u32 = 50;
/// Brick by Brick: the first away haul or tap of a day, the day's order, and
/// the first Thaw. Its landmarks' shells are in `bricks::Landmark`.
pub const BRICKS_DAY: u32 = 15;
pub const BRICKS_ORDER: u32 = 25;
pub const FIRST_THAW: u32 = 200;
/// Sardines from the village's fishing hut.
pub const HUT_SARDINES_A_WEEK: u32 = 3;
/// This many treats in a week make the buddy a day older.
pub const TREATS_A_WEEK: u32 = 5;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Treat {
    Sardine,
    Salmon,
    Jelly,
}

impl Treat {
    pub const ALL: [Treat; 3] = [Treat::Sardine, Treat::Salmon, Treat::Jelly];

    pub fn label(self) -> &'static str {
        match self {
            Treat::Sardine => "Sardine",
            Treat::Salmon => "Salmon",
            Treat::Jelly => "Aurora jelly",
        }
    }

    /// In shells. `None`: it can only be found.
    pub fn price(self) -> Option<u32> {
        match self {
            Treat::Sardine => Some(15),
            Treat::Salmon => Some(60),
            Treat::Jelly => None,
        }
    }

    /// How much it fills the treat jar.
    pub fn jar(self) -> u32 {
        match self {
            Treat::Sardine => 1,
            Treat::Salmon => 3,
            Treat::Jelly => 5,
        }
    }

    pub fn count(self, save: &IglooSave) -> u32 {
        match self {
            Treat::Sardine => save.sardines,
            Treat::Salmon => save.salmon,
            Treat::Jelly => save.jellies,
        }
    }

    pub fn count_mut(self, save: &mut IglooSave) -> &mut u32 {
        match self {
            Treat::Sardine => &mut save.sardines,
            Treat::Salmon => &mut save.salmon,
            Treat::Jelly => &mut save.jellies,
        }
    }
}

/// What a full jar teaches.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Trick {
    Twirl,
    Backflip,
    Moonslide,
}

impl Trick {
    pub const ALL: [Trick; 3] = [Trick::Twirl, Trick::Backflip, Trick::Moonslide];

    pub fn label(self) -> &'static str {
        match self {
            Trick::Twirl => "Twirl",
            Trick::Backflip => "Backflip",
            Trick::Moonslide => "Moonslide",
        }
    }

    /// Treats in the jar when it learns this.
    pub fn at(self) -> u32 {
        match self {
            Trick::Twirl => 10,
            Trick::Backflip => 40,
            Trick::Moonslide => 100,
        }
    }

    pub fn known(jar: u32) -> impl Iterator<Item = Trick> {
        Trick::ALL.into_iter().filter(move |t| jar >= t.at())
    }
}

/// Banada is open on this day: clear yesterday's counts and give the day's
/// shells. Returns what was given now.
pub fn opened(save: &mut IglooSave, days: u32) -> u32 {
    if save.day != days {
        save.day = days;
        save.today = Today::default();
    }
    let week = days.saturating_sub(1) / 7 + 1;
    if save.week != week {
        (save.week, save.fed, save.bonus, save.hut_sardines) = (week, 0, false, 0);
    }
    if std::mem::replace(&mut save.today.opened, true) {
        return 0;
    }
    earn(save, if days == 1 { WELCOME } else { DAILY })
}

pub fn earn(save: &mut IglooSave, shells: u32) -> u32 {
    save.shells = save.shells.saturating_add(shells);
    shells
}

/// Brick by Brick's first away haul or tap of the day. Returns the shells.
pub fn brick_day(save: &mut IglooSave) -> u32 {
    if std::mem::replace(&mut save.today.brick_first, true) { 0 } else { earn(save, BRICKS_DAY) }
}

/// Today's order is delivered.
pub fn brick_order(save: &mut IglooSave) -> u32 {
    if std::mem::replace(&mut save.today.brick_order, true) { 0 } else { earn(save, BRICKS_ORDER) }
}

/// The fishing hut, asked once on each day's first opening: a sardine, a few
/// times a week. True when one came.
pub fn hut_sardine(save: &mut IglooSave, has_hut: bool) -> bool {
    if std::mem::replace(&mut save.today.brick_hut, true) || !has_hut || save.hut_sardines >= HUT_SARDINES_A_WEEK {
        return false;
    }
    save.hut_sardines += 1;
    save.sardines = save.sardines.saturating_add(1);
    true
}

/// The hands of the day on the site's day `day` are finished: the same shells
/// for everyone, once a day. Returns what was given now.
pub fn hands(save: &mut IglooSave, day: u32) -> u32 {
    if day <= save.hands_paid {
        return 0;
    }
    save.hands_paid = day;
    earn(save, banada_core::hands::REWARD_SHELLS)
}

/// Pay for growing up, once per stage: shells and an aurora jelly each.
/// Returns the shells.
pub fn grew_up(save: &mut IglooSave, stage: Stage) -> u32 {
    let mut paid = 0;
    for (i, shells) in [250, 1000, 2500].into_iter().enumerate() {
        let i = i as u32 + 1;
        if stage as u32 >= i && save.stages_paid < i {
            save.stages_paid = i;
            save.jellies = save.jellies.saturating_add(1);
            paid += earn(save, shells);
        }
    }
    paid
}

/// Fish caught in Snow Run. Returns the sardines they came to.
pub fn fished(save: &mut IglooSave, fish: u32) -> u32 {
    save.fish = save.fish.saturating_add(fish);
    let got = (save.fish / FISH_A_SARDINE).min(SARDINES_A_DAY.saturating_sub(save.today.sardines));
    // What is over the day's limit swims away.
    save.fish = (save.fish - got * FISH_A_SARDINE).min(FISH_A_SARDINE - 1);
    save.today.sardines += got;
    save.sardines = save.sardines.saturating_add(got);
    got
}

/// The Old Walrus slides over some shells: once a day, to somebody who is
/// out of them and has nothing on the table.
pub fn walrus_would_help(save: &IglooSave) -> bool {
    save.total() < WALRUS_BELOW && !save.today.walrus && !save.table.playing()
}

pub fn walrus(save: &mut IglooSave) -> bool {
    let helps = walrus_would_help(save);
    if helps {
        save.today.walrus = true;
        earn(save, WALRUS_TO.saturating_sub(save.total()));
    }
    helps
}

/// Buy one treat, if there are shells for it.
pub fn buy_treat(save: &mut IglooSave, treat: Treat) -> bool {
    let Some(price) = treat.price().filter(|p| *p <= save.shells) else { return false };
    save.shells -= price;
    *treat.count_mut(save) += 1;
    true
}

/// `who`: anything that stays the same for a buddy.
pub fn favourite(who: &str) -> Treat {
    Treat::ALL[Buddy::favourite(who, Treat::ALL.len())]
}

/// What feeding a treat did.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Fed {
    /// It was the week's fifth: a bonus day.
    pub bonus: bool,
    /// Its favourite, found just now.
    pub found_favourite: bool,
    pub learned: Option<Trick>,
}

pub fn feed(save: &mut IglooSave, treat: Treat, favourite: Treat) -> Option<Fed> {
    let left = treat.count_mut(save);
    *left = left.checked_sub(1)?;
    let before = save.jar;
    save.jar = save.jar.saturating_add(treat.jar());
    save.fed = save.fed.saturating_add(1);
    let mut fed = Fed { learned: Trick::known(save.jar).filter(|t| before < t.at()).last(), ..Fed::default() };
    if save.fed >= TREATS_A_WEEK && !save.bonus {
        save.bonus = true;
        fed.bonus = true;
    }
    if treat == favourite && !save.favourite_known {
        save.favourite_known = true;
        fed.found_favourite = true;
    }
    Some(fed)
}

/// What clearing a Night brought home.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Haul {
    pub shells: u32,
    pub first: bool,
    /// Pearls that weren't here yet.
    pub pearls: u32,
    /// The first Aurora clear of this Night: an aurora jelly.
    pub jelly: bool,
}

/// A Night was cleared (never in practice).
pub fn cleared(save: &mut IglooSave, night: usize, pearls: [bool; 3], aurora: bool) -> Haul {
    let had = save.night(night);
    let mut haul = Haul { first: !had.cleared, jelly: aurora && !had.aurora, ..Haul::default() };
    haul.shells = if haul.first {
        FIRST_CLEAR.get(night).copied().unwrap_or(0)
    } else {
        let paid = REPLAY.min(REPLAYS_A_DAY.saturating_sub(save.today.replays));
        save.today.replays += paid;
        paid
    };
    let kept = save.night_mut(night);
    kept.cleared = true;
    kept.aurora |= aurora;
    for (have, got) in kept.pearls.iter_mut().zip(pearls) {
        haul.pearls += u32::from(got && !*have);
        *have |= got;
    }
    haul.shells += haul.pearls * PEARL;
    save.jellies = save.jellies.saturating_add(u32::from(haul.jelly));
    earn(save, haul.shells);
    haul
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_walrus_counts_what_is_held() {
        let mut s = IglooSave { shells: 14, ..Default::default() };
        assert!(crate::games::village::hold_chip(&mut s, "p1".into(), banada_core::village::Project::Bell, 10));
        assert!(walrus(&mut s));
        // Topped up to `WALRUS_TO` counting the ten set aside, not on top of them.
        assert_eq!((s.shells, s.total()), (WALRUS_TO - 10, WALRUS_TO));
    }
    use crate::games::blackjack;

    #[test]
    fn the_day_pays_once_and_a_clock_turned_back_changes_nothing() {
        let mut s = IglooSave::default();
        assert_eq!([opened(&mut s, 1), opened(&mut s, 1), opened(&mut s, 1)], [WELCOME, 0, 0]);
        s.today.walrus = true;
        fished(&mut s, 500);
        // The counter stands still while the clock is behind: all caps stay.
        assert_eq!(opened(&mut s, 1), 0);
        assert!(s.today.walrus && s.today.sardines == SARDINES_A_DAY);
        assert_eq!(opened(&mut s, 2), DAILY);
        assert_eq!((s.shells, &s.today), (WELCOME + DAILY, &Today { opened: true, ..Today::default() }));
    }

    #[test]
    fn the_hands_of_the_day_pay_once_for_each_day() {
        let mut s = IglooSave::default();
        let pay = banada_core::hands::REWARD_SHELLS;
        assert_eq!([hands(&mut s, 20), hands(&mut s, 20), hands(&mut s, 19), hands(&mut s, 21)], [pay, 0, 0, pay]);
        assert_eq!(s.shells, 2 * pay);
    }

    #[test]
    fn growing_up_pays_once_per_stage() {
        let mut s = IglooSave::default();
        assert_eq!(grew_up(&mut s, Stage::Hatchling), 0);
        assert_eq!([grew_up(&mut s, Stage::Fledgling), grew_up(&mut s, Stage::Fledgling)], [250, 0]);
        // Two at once still pay both.
        assert_eq!(grew_up(&mut s, Stage::Elder), 3500);
        assert_eq!((s.shells, s.jellies), (3750, 3));
    }

    #[test]
    fn fish_become_sardines_up_to_three_a_day() {
        let mut s = IglooSave::default();
        assert_eq!([fished(&mut s, 24), fished(&mut s, 1), fished(&mut s, 30)], [0, 1, 1]);
        assert_eq!(s.fish, 5, "the rest counts next time");
        assert_eq!([fished(&mut s, 900), fished(&mut s, 900)], [1, 0]);
        assert_eq!((s.sardines, s.fish), (3, 24), "nothing is saved up past the limit");
        opened(&mut s, 5);
        assert_eq!(fished(&mut s, 1), 1);
    }

    #[test]
    fn the_walrus_helps_once_a_day_and_not_while_a_bet_lies_there() {
        let mut s = IglooSave { shells: 25, ..Default::default() };
        assert!(!walrus(&mut s));
        s.shells = 24;
        assert!(walrus(&mut s));
        assert_eq!(s.shells, WALRUS_TO);
        s.shells = 0;
        assert!(!walrus(&mut s));
        opened(&mut s, 2);
        s.shells = 0;
        blackjack::set_up(&mut s, blackjack::Stake::Shells(5), &[5, 6], &[&[4, 5]]);
        assert!(!walrus(&mut s), "the last shells are only on the table");
        blackjack::stand(&mut s);
        s.shells = 0;
        assert!(walrus(&mut s));
    }

    #[test]
    fn nights_pay_first_then_a_little_up_to_a_limit() {
        let mut s = IglooSave::default();
        let first = cleared(&mut s, 0, [true, false, false], false);
        assert_eq!(first, Haul { shells: 125, first: true, pearls: 1, jelly: false });
        let again = cleared(&mut s, 0, [true, true, false], true);
        assert_eq!(again, Haul { shells: 35, first: false, pearls: 1, jelly: true });
        assert_eq!(cleared(&mut s, 0, [true, true, false], true), Haul { shells: 10, ..Haul::default() });
        for _ in 0..20 {
            cleared(&mut s, 0, [false; 3], false);
        }
        assert_eq!((s.today.replays, s.shells, s.jellies), (50, 100 + 50 + 50, 1));
        // Another Night's first clear doesn't care about that limit.
        assert_eq!(cleared(&mut s, 5, [false; 3], false).shells, 400);
        opened(&mut s, 2);
        assert_eq!(cleared(&mut s, 0, [false; 3], false).shells, 10);
    }

    #[test]
    fn every_pearl_together_is_eighteen() {
        let mut s = IglooSave::default();
        let total: u32 = (0..6).map(|n| cleared(&mut s, n, [true; 3], false).pearls).sum();
        assert_eq!(total, 18);
        assert_eq!(s.shells, FIRST_CLEAR.iter().sum::<u32>() + 18 * PEARL);
    }

    #[test]
    fn five_treats_make_one_bonus_day_a_week() {
        let mut s = IglooSave { sardines: 40, ..Default::default() };
        opened(&mut s, 1);
        let week = |s: &mut IglooSave, n| (0..n).filter(|_| feed(s, Treat::Sardine, Treat::Jelly).unwrap().bonus).count();
        assert_eq!(week(&mut s, 4), 0);
        assert_eq!(week(&mut s, 12), 1);
        opened(&mut s, 7);
        assert_eq!(week(&mut s, 6), 0, "still the same week");
        opened(&mut s, 8);
        assert_eq!(week(&mut s, 6), 1);
        assert_eq!(s.sardines, 40 - 28);
    }

    #[test]
    fn treats_fill_the_jar_and_teach_tricks() {
        let mut s = IglooSave { sardines: 1, salmon: 4, jellies: 1, ..Default::default() };
        let fed: Vec<Fed> = (0..4).map(|_| feed(&mut s, Treat::Salmon, Treat::Sardine).unwrap()).collect();
        assert_eq!(fed.iter().map(|f| f.learned).collect::<Vec<_>>(), [None, None, None, Some(Trick::Twirl)]);
        assert_eq!(feed(&mut s, Treat::Salmon, Treat::Sardine), None, "none left");
        assert!(feed(&mut s, Treat::Sardine, Treat::Sardine).unwrap().found_favourite);
        feed(&mut s, Treat::Jelly, Treat::Sardine).unwrap();
        assert_eq!((s.jar, s.favourite_known), (18, true));
    }

    #[test]
    fn treats_cost_shells_and_jelly_is_never_sold() {
        let mut s = IglooSave { shells: 80, ..Default::default() };
        assert!(buy_treat(&mut s, Treat::Salmon));
        assert!(!buy_treat(&mut s, Treat::Salmon));
        assert!(buy_treat(&mut s, Treat::Sardine));
        s.shells = 9999;
        assert!(!buy_treat(&mut s, Treat::Jelly));
        assert_eq!((s.shells, s.sardines, s.salmon, s.jellies), (9999, 1, 1, 0));
    }

    #[test]
    fn favourites_differ_and_stay() {
        let all: Vec<Treat> = (0..60).map(|i| favourite(&format!("{i:032x}"))).collect();
        assert!(Treat::ALL.iter().all(|t| all.contains(t)));
        assert_eq!(favourite("a"), favourite("a"));
    }
}

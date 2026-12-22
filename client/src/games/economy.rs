//! Where shells and treats come from and what treats do. Every source is
//! paid once or capped per day, and "a day" is Banada's own count of days it
//! was opened (`BuddySave::days`), which a clock turned back can't push.

use banada_core::gamenight::{Due, MOST_GAME_DUE, MOST_NIGHT_DUE};
use banada_core::{
    buddy::{Buddy, Stage},
    shells::Shells,
    table::{Answer, Phase, Settled, BONUS_A_DAY, BONUS_SHELLS},
};

use super::save::{Held, IglooSave, Today};

pub mod holdem;
pub mod pot;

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
/// Mr. Walrus helps out below this, once a day.
pub const WALRUS_BELOW: u32 = 25;
/// And tops the purse up to this.
pub const WALRUS_TO: u32 = 50;
/// Brick by Brick: the first away haul or tap of a day, the day's order, and
/// the first Thaw. Its landmarks' shells are in `bricks::Landmark`.
/// The first game against buddies each day, won or only played.
pub const SOLO_WON: u32 = 10;
pub const SOLO_PLAYED: u32 = 5;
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
    earn_small(save, if days == 1 { WELCOME } else { DAILY })
}

/// The one way shells come in. A purse stops at `Shells::PURSE`: returns
/// what was given.
pub fn earn(save: &mut IglooSave, shells: impl Into<Shells>) -> Shells {
    let given = shells.into().min(Shells::PURSE.saturating_sub(save.shells));
    save.shells += given;
    given
}

/// `earn` for the Walrus's small sums: what was given is never more than what
/// was asked for, so it fits.
pub fn earn_small(save: &mut IglooSave, shells: u32) -> u32 {
    earn(save, shells).up_to_u32()
}

/// Brick by Brick's first away haul or tap of the day. Returns the shells.
pub fn brick_day(save: &mut IglooSave) -> Shells {
    if std::mem::replace(&mut save.today.brick_first, true) { Shells::ZERO } else { earn(save, BRICKS_DAY) }
}

/// Today's order is delivered.
pub fn brick_order(save: &mut IglooSave) -> Shells {
    if std::mem::replace(&mut save.today.brick_order, true) { Shells::ZERO } else { earn(save, BRICKS_ORDER) }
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
    earn_small(save, banada_core::hands::REWARD_SHELLS)
}

/// The friends' table: put a bet on `round`, out of the purse and into
/// `held`, which must be on disk before the site hears of it. A bet for fun
/// holds nothing, so that its bonus is known to be ours. False: it can't be.
pub fn table_bet(save: &mut IglooSave, round: u64, amount: u32, fun: bool) -> bool {
    let shells = if fun { 0 } else { amount };
    if save.held.is_some() || !save.shells.pay(shells) {
        return false;
    }
    save.held = Some(Held { round, shells });
    true
}

/// Double, split or insurance: more on a bet of shells this PC holds.
pub fn table_more(save: &mut IglooSave, round: u64, more: u32) -> bool {
    let Some(held) = save.held.as_mut().filter(|h| h.round == round && h.shells > 0) else { return false };
    if !save.shells.pay(more) {
        return false;
    }
    held.shells = held.shells.saturating_add(more);
    true
}

/// What was just put down never left: it couldn't be saved.
pub fn table_undo(save: &mut IglooSave, more: u32, bet: bool) {
    let Some(held) = save.held.as_mut() else { return };
    let back = more.min(held.shells);
    held.shells -= back;
    save.shells += back;
    if bet {
        save.held = None;
    }
}

/// A round of mine is over: what was held, less what was put down, plus what
/// comes back.
fn table_pay(save: &mut IglooSave, held: Held, over: &Settled) {
    let left = (u64::from(held.shells) + u64::from(over.back)).saturating_sub(u64::from(over.staked));
    // Paid out, so never clamped to `PURSE`.
    save.shells += Shells::from(left);
    if over.bonus {
        table_bonus(save);
    }
    (save.held, save.last_paid) = (None, over.round);
}

/// Everyone who bet ended ahead: a few shells, a few times a day. Returns what
/// was given now.
pub fn table_bonus(save: &mut IglooSave) -> u32 {
    if save.today.table_bonuses >= BONUS_A_DAY {
        return 0;
    }
    save.today.table_bonuses += 1;
    earn_small(save, BONUS_SHELLS)
}

/// The site has answered. `sure`: a bet the answer doesn't show isn't there.
/// Pays or gives back what is held, and returns the rounds to tell the site
/// `got` for (once all this is on disk). A round that is neither held here nor
/// was the last one settled is another PC's, and left alone.
pub fn table_heard(save: &mut IglooSave, answer: &Answer, sure: bool) -> Vec<u64> {
    let mut got = Vec::new();
    for over in &answer.owed {
        if let Some(held) = save.held.filter(|h| h.round == over.round) {
            table_pay(save, held, over);
            got.push(over.round);
        } else if over.round == save.last_paid {
            got.push(over.round);
        }
    }
    let Some(held) = save.held.filter(|_| sure && answer.phase != Phase::Unknown) else { return got };
    let on_table = answer.round == held.round
        && answer.mine().is_some_and(|c| {
            // Before the deal what is held is exactly the bet: anything else
            // is another PC's, which the site took first.
            c.bet > 0 && (answer.phase != Phase::Betting || held.shells == if c.fun { 0 } else { c.bet })
        });
    if !on_table {
        save.shells += held.shells;
        save.held = None;
    }
    got
}

/// Nothing from the site for a long while: what is held comes back, and the
/// round counts as settled, so it is never paid as well.
pub fn table_give_up(save: &mut IglooSave) -> u32 {
    let Some(held) = save.held.take() else { return 0 };
    save.shells += held.shells;
    save.last_paid = held.round;
    held.shells
}

/// A finished game against buddies pays the first of the day, once.
/// Returns the shells.
pub fn solo_game(save: &mut IglooSave, id: u64, won: bool) -> u32 {
    if save.room_paid.contains(&id) {
        return 0;
    }
    save.room_paid.push(id);
    let over = save.room_paid.len().saturating_sub(200);
    save.room_paid.drain(..over);
    if std::mem::replace(&mut save.today.solo_game, true) {
        0
    } else {
        earn_small(save, if won { SOLO_WON } else { SOLO_PLAYED })
    }
}

/// Pay a due of Game Night or the game room, once. Returns the shells paid;
/// a sum the Walrus never pays is not.
pub fn room_due(save: &mut IglooSave, due: &Due) -> u32 {
    let most = if due.night { MOST_NIGHT_DUE } else { MOST_GAME_DUE };
    if save.room_paid.contains(&due.id) || due.pay > most {
        return 0;
    }
    save.room_paid.push(due.id);
    let over = save.room_paid.len().saturating_sub(200);
    save.room_paid.drain(..over);
    earn_small(save, due.pay)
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
            paid += earn_small(save, shells);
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

/// Mr. Walrus slides over some shells: once a day, to somebody who is
/// out of them and has nothing on the table.
pub fn walrus_would_help(save: &IglooSave) -> bool {
    save.total() < WALRUS_BELOW && !save.today.walrus && !save.table.playing()
        && save.held.is_none_or(|h| h.shells == 0)
        && save.poker.hold.is_none_or(|h| h.shells == 0)
}

pub fn walrus(save: &mut IglooSave) -> bool {
    let helps = walrus_would_help(save);
    if helps {
        save.today.walrus = true;
        // His shells are no way to buy in until they are spent (`helped`).
        let given = earn_small(save, Shells::from(WALRUS_TO).saturating_sub(save.total()).up_to_u32());
        save.helped = save.helped.saturating_add(given);
    }
    helps
}

/// Buy one treat, if there are shells for it.
pub fn buy_treat(save: &mut IglooSave, treat: Treat) -> bool {
    let Some(price) = treat.price() else { return false };
    if !save.shells.pay(price) {
        return false;
    }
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
    haul.shells = earn_small(save, haul.shells);
    haul
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_first_game_against_buddies_pays_once_a_day() {
        let mut save = super::IglooSave::default();
        assert_eq!(super::solo_game(&mut save, 1, true), super::SOLO_WON);
        assert_eq!((super::solo_game(&mut save, 1, true), super::solo_game(&mut save, 2, true)), (0, 0));
        save.today = Default::default();
        assert_eq!((super::solo_game(&mut save, 1, true), super::solo_game(&mut save, 3, false)), (0, super::SOLO_PLAYED));
    }

    use super::*;

    #[test]
    fn the_walrus_counts_what_is_held() {
        let mut s = IglooSave { shells: 14u32.into(), ..Default::default() };
        assert!(crate::games::village::hold_chip(&mut s, "p1".into(), banada_core::village::Project::Bell, 10));
        assert!(walrus(&mut s));
        // Topped up to `WALRUS_TO` counting the ten set aside, not on top of them.
        assert_eq!((s.shells, s.total()), ((WALRUS_TO - 10).into(), WALRUS_TO.into()));
    }
    use crate::games::blackjack;
    use banada_core::table::Chair;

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
        assert_eq!((s.shells, &s.today), ((WELCOME + DAILY).into(), &Today { opened: true, ..Today::default() }));
    }

    #[test]
    fn the_hands_of_the_day_pay_once_for_each_day() {
        let mut s = IglooSave::default();
        let pay = banada_core::hands::REWARD_SHELLS;
        assert_eq!([hands(&mut s, 20), hands(&mut s, 20), hands(&mut s, 19), hands(&mut s, 21)], [pay, 0, 0, pay]);
        assert_eq!(s.shells, 2 * pay);
    }

    /// The site's answer: round 7 with my bet on it, or betting for `round`.
    fn answer(phase: Phase, round: u64, mine: Option<(u32, bool)>, owed: &[(u64, u32, u32, bool)]) -> Answer {
        let chair = mine.map(|(bet, fun)| Chair { key: "a".into(), bet, fun, ..Chair::default() });
        Answer {
            phase,
            round,
            me: chair.as_ref().map(|_| 0),
            seats: vec![chair.unwrap_or_default()],
            owed: owed.iter().map(|&(round, staked, back, bonus)| Settled { round, staked, back, bonus, at: 0 }).collect(),
            ..Answer::default()
        }
    }

    fn holding(shells: u32, held: u32) -> IglooSave {
        IglooSave { shells: shells.into(), held: Some(Held { round: 7, shells: held }), ..IglooSave::default() }
    }

    fn money(s: &IglooSave) -> (u32, Option<u32>, u64) {
        (s.shells.up_to_u32(), s.held.map(|h| h.shells), s.last_paid)
    }

    #[test]
    fn a_bet_leaves_the_purse_for_held() {
        let mut s = IglooSave { shells: 100u32.into(), ..IglooSave::default() };
        assert!(!table_bet(&mut s, 7, 101, false), "can't afford it");
        assert!(!table_more(&mut s, 7, 5), "nothing held");
        let before = s.clone();
        assert!(table_bet(&mut s, 7, 50, false));
        assert_eq!(money(&s), (50, Some(50), 0));
        // Held shells aren't spent ones: the year's count waits for the end.
        assert!(crate::services::year::igloo_events(&before, &s).is_empty());
        assert!(!table_bet(&mut s, 8, 5, false), "one at a time");
        // Double: the extra goes first. Not for another round, or too much.
        assert!(!table_more(&mut s, 8, 5) && !table_more(&mut s, 7, 51));
        assert!(table_more(&mut s, 7, 50));
        assert_eq!(money(&s), (0, Some(100), 0));
        table_undo(&mut s, 50, false);
        assert_eq!(money(&s), (50, Some(50), 0));
        table_undo(&mut s, 50, true);
        assert_eq!(money(&s), (100, None, 0));
        // For fun: always affordable, nothing held, nothing to double with.
        s.shells = 0u32.into();
        assert!(table_bet(&mut s, 7, 200, true));
        assert!(!table_more(&mut s, 7, 5));
        assert_eq!(money(&s), (0, Some(0), 0));
    }

    #[test]
    fn a_table_bet_and_a_village_hold_are_both_still_the_players() {
        use crate::services::year::{igloo_events, Event};
        use crate::games::{gift, village};
        let start = IglooSave { shells: 40u32.into(), ..IglooSave::default() };
        let mut s = start.clone();
        assert!(table_bet(&mut s, 7, 20, false));
        assert!(village::hold_chip(&mut s, "p1".into(), banada_core::village::Project::Bell, 15));
        assert_eq!((s.shells, s.total(), gift::purse(&s).shells), (5u32.into(), 40u32.into(), 20u32.into()));
        assert!(igloo_events(&start, &s).is_empty(), "holding isn't spending");
        // Out of shells to spend, but not out of shells.
        assert!(!walrus_would_help(&s));

        // The village's answer first: the bet stays as it was.
        let both = s.clone();
        assert!(village::settle(&mut s, "p1", 15));
        assert_eq!((money(&s), s.total()), ((5, Some(20), 0), 25u32.into()));
        assert_eq!(igloo_events(&both, &s), [Event::Shells { earned: 0u32.into(), spent: 15u32.into() }]);
        // Or the table's first: the village's hold stays as it was.
        let mut s = both.clone();
        table_heard(&mut s, &answer(Phase::Betting, 8, None, &[(7, 20, 0, false)]), true);
        assert_eq!((money(&s), s.village.pending.as_ref().map(|p| p.held), s.total()), ((5, None, 7), Some(15u32.into()), 20u32.into()));
        assert_eq!(igloo_events(&both, &s), [Event::Shells { earned: 0u32.into(), spent: 20u32.into() }]);
        assert!(walrus(&mut s));
        assert_eq!((s.total(), s.village.pending.as_ref().map(|p| p.held)), (WALRUS_TO.into(), Some(15u32.into())));

        // Either one given back changes no total.
        for village_first in [true, false] {
            let mut s = both.clone();
            if village_first {
                village::settle(&mut s, "p1", 0);
                assert_eq!((money(&s), s.total()), ((20, Some(20), 0), 40u32.into()));
                table_give_up(&mut s);
            } else {
                table_give_up(&mut s);
                assert_eq!((s.shells, s.village.pending.as_ref().map(|p| p.held), s.total()), (25u32.into(), Some(15u32.into()), 40u32.into()));
                village::settle(&mut s, "p1", 0);
            }
            assert_eq!((s.shells, s.total()), (40u32.into(), 40u32.into()));
        }

        // The owner's editor saves the purse it was shown (without the table's
        // bet, as before the village): nothing counts twice.
        let mut s = both.clone();
        let edit = banada_core::buddy::Edit { purse: Some(gift::purse(&s)), ..Default::default() };
        gift::apply(&mut s, &banada_core::buddy::Gift { id: "e".into(), edit: Some(edit), ..Default::default() });
        assert_eq!((money(&s), s.total()), ((20, Some(20), 0), 40u32.into()));
        table_give_up(&mut s);
        village::settle(&mut s, "p1", 0);
        assert_eq!((s.shells, s.total()), (40u32.into(), 40u32.into()));
    }

    #[test]
    fn an_owed_round_is_paid_once() {
        // Won a doubled bet; and a split half lost; and everything lost.
        for (held, staked, back, after) in [(50, 50, 100, 150), (100, 100, 200, 250), (100, 100, 50, 100), (50, 50, 0, 50), (60, 50, 100, 160), (50, 80, 0, 50)] {
            let mut s = holding(50, held);
            let over = answer(Phase::Betting, 8, None, &[(7, staked, back, false)]);
            assert_eq!(table_heard(&mut s, &over, true), [7]);
            assert_eq!(money(&s), (after, None, 7), "{held} {staked} {back}");
            // The site hasn't heard `got`: said again, nothing paid again.
            assert_eq!(table_heard(&mut s, &over, true), [7]);
            assert_eq!(money(&s), (after, None, 7));
        }
        let mut s = holding(u32::MAX, 5);
        table_heard(&mut s, &answer(Phase::Betting, 8, None, &[(7, 5, u32::MAX, true)]), true);
        // Paid out in full, past what a u32 counts, and the bonus on top.
        assert_eq!(s.shells, Shells::from(u64::from(u32::MAX) * 2 + u64::from(BONUS_SHELLS)));
    }

    #[test]
    fn another_pcs_round_is_left_alone() {
        let mut s = IglooSave { shells: 100u32.into(), last_paid: 3, ..IglooSave::default() };
        assert!(table_heard(&mut s, &answer(Phase::Betting, 9, None, &[(7, 50, 100, true)]), true).is_empty());
        assert_eq!(money(&s), (100, None, 3));
        // Nor paid for by a PC that holds another round: that one comes back.
        let mut s = holding(100, 20);
        assert!(table_heard(&mut s, &answer(Phase::Betting, 9, None, &[(5, 50, 100, false)]), true).is_empty());
        assert_eq!(money(&s), (120, None, 0));
    }

    #[test]
    fn a_bet_that_is_not_there_comes_back() {
        let back = |phase, round, mine, sure| {
            let mut s = holding(10, 25);
            table_heard(&mut s, &answer(phase, round, mine, &[]), sure);
            (s.shells, s.held.is_some())
        };
        for phase in [Phase::Betting, Phase::Asking, Phase::Picking] {
            assert_eq!(back(phase, 7, Some((25, false)), true), (10u32.into(), true), "on the table");
        }
        // The site started over, the round went on without me, or I was too late.
        assert_eq!(back(Phase::Betting, 9, None, true), (35u32.into(), false));
        assert_eq!(back(Phase::Picking, 9, Some((25, false)), true), (35u32.into(), false));
        assert_eq!(back(Phase::Betting, 7, Some((0, false)), true), (35u32.into(), false));
        // Another PC's bet was there first.
        assert_eq!(back(Phase::Betting, 7, Some((5, false)), true), (35u32.into(), false));
        assert_eq!(back(Phase::Betting, 7, Some((25, true)), true), (35u32.into(), false));
        // Not while the bet may still be on its way.
        assert_eq!(back(Phase::Betting, 7, Some((0, false)), false), (10u32.into(), true));
        assert_eq!(back(Phase::Unknown, 9, None, true), (10u32.into(), true));
    }

    #[test]
    fn nothing_from_the_site_gives_it_back_and_never_pays_as_well() {
        let mut s = holding(10, 25);
        assert_eq!(table_give_up(&mut s), 25);
        assert_eq!(money(&s), (35, None, 7));
        assert_eq!(table_give_up(&mut s), 0);
        // The site comes back with the round: only told `got`.
        assert_eq!(table_heard(&mut s, &answer(Phase::Betting, 9, None, &[(7, 25, 50, true)]), true), [7]);
        assert_eq!(money(&s), (35, None, 7));
    }

    #[test]
    fn the_tables_bonus_is_three_a_day() {
        let mut s = IglooSave::default();
        opened(&mut s, 1);
        s.shells = 0u32.into();
        assert_eq!([0; 4].map(|_| table_bonus(&mut s)), [BONUS_SHELLS, BONUS_SHELLS, BONUS_SHELLS, 0]);
        opened(&mut s, 2);
        s.shells = 0u32.into();
        assert_eq!(table_bonus(&mut s), BONUS_SHELLS);
        // With the round it came with, also a bet for fun.
        let mut s = holding(0, 0);
        table_heard(&mut s, &answer(Phase::Betting, 9, None, &[(7, 0, 0, true)]), true);
        assert_eq!((money(&s), s.today.table_bonuses), ((BONUS_SHELLS, None, 7), 1));
    }

    #[test]
    fn the_walrus_leaves_someone_with_shells_on_the_friends_table() {
        assert!(!walrus_would_help(&holding(0, 25)));
        assert!(walrus_would_help(&holding(0, 0)));
    }

    #[test]
    fn growing_up_pays_once_per_stage() {
        let mut s = IglooSave::default();
        assert_eq!(grew_up(&mut s, Stage::Hatchling), 0);
        assert_eq!([grew_up(&mut s, Stage::Fledgling), grew_up(&mut s, Stage::Fledgling)], [250, 0]);
        // Two at once still pay both.
        assert_eq!(grew_up(&mut s, Stage::Elder), 3500);
        assert_eq!((s.shells, s.jellies), (3750u32.into(), 3));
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
        let mut s = IglooSave { shells: 25u32.into(), ..Default::default() };
        assert!(!walrus(&mut s));
        s.shells = 24u32.into();
        assert!(walrus(&mut s));
        assert_eq!(s.shells, WALRUS_TO);
        s.shells = 0u32.into();
        assert!(!walrus(&mut s));
        opened(&mut s, 2);
        s.shells = 0u32.into();
        blackjack::set_up(&mut s, blackjack::Stake::Shells(5), &[5, 6], &[&[4, 5]]);
        assert!(!walrus(&mut s), "the last shells are only on the table");
        blackjack::stand(&mut s);
        s.shells = 0u32.into();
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
        assert_eq!((s.today.replays, s.shells, s.jellies), (50, (100u32 + 50 + 50).into(), 1));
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
        let mut s = IglooSave { shells: 80u32.into(), ..Default::default() };
        assert!(buy_treat(&mut s, Treat::Salmon));
        assert!(!buy_treat(&mut s, Treat::Salmon));
        assert!(buy_treat(&mut s, Treat::Sardine));
        s.shells = 9999u32.into();
        assert!(!buy_treat(&mut s, Treat::Jelly));
        assert_eq!((s.shells, s.sardines, s.salmon, s.jellies), (9999u32.into(), 1, 1, 0));
    }

    #[test]
    fn favourites_differ_and_stay() {
        let all: Vec<Treat> = (0..60).map(|i| favourite(&format!("{i:032x}"))).collect();
        assert!(Treat::ALL.iter().all(|t| all.contains(t)));
        assert_eq!(favourite("a"), favourite("a"));
    }
}

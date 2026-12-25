//! Where shells and treats come from and what treats do. Every source is
//! paid once or capped per day, and "a day" is Banada's own count of days it
//! was opened (`BuddySave::days`), which a clock turned back can't push.
//!
//! What Mr. Walrus pays grows with the village (`worth`): so many minutes of
//! its work, and never less than the flat sum it used to be. Pots, table bets,
//! gifts and his help are flat.

use banada_core::gamenight::{Due, MOST_GAME_DUE, MOST_NIGHT_DUE};
use banada_core::{
    blackjack::{half_chip, in_shells, MAX_BET},
    buddy::{Buddy, Stage},
    shells::Shells,
    table::{Answer, Phase, Settled, BONUS_A_DAY, BONUS_SHELLS},
};

use super::{
    bricks,
    save::{Held, IglooSave, Late, Today},
};

pub mod holdem;
pub mod pot;

pub const DAILY: u32 = 20;
/// Instead of `DAILY` on a new buddy's first day.
pub const WELCOME: u32 = 100;
pub const PEARL: u32 = 25;
pub const REPLAY: u32 = 10;
/// Paid replays a day.
pub const REPLAYS_A_DAY: u32 = 5;
/// The first clear of each Night.
pub const FIRST_CLEAR: [u32; 6] = [100, 150, 200, 250, 325, 400];
pub const FISH_A_SARDINE: u32 = 25;
pub const SARDINES_A_DAY: u32 = 3;
/// Mr. Walrus helps out below this, once a day.
pub const WALRUS_BELOW: u32 = 25;
/// And tops the purse up to this.
pub const WALRUS_TO: u32 = 50;
/// Brick by Brick: the first away haul or tap of a day, the day's order, and
/// the first Thaw. Landmarks pay no shells: each speeds the crew up.
/// The first game against buddies each day, won or only played.
pub const SOLO_WON: u32 = 10;
pub const SOLO_PLAYED: u32 = 5;
pub const BRICKS_DAY: u32 = 15;
pub const BRICKS_ORDER: u32 = 25;
pub const FIRST_THAW: u32 = 200;
/// Sardines from the village's fishing hut.
pub const HUT_SARDINES_A_WEEK: u32 = 3;
/// How many minutes of the village's work each payout is worth.
pub const OPENED_MINUTES: u64 = 10;
pub const HANDS_MINUTES: u64 = 10;
pub const BRICKS_DAY_MINUTES: u64 = 10;
pub const BRICKS_ORDER_MINUTES: u64 = 30;
pub const REPLAY_MINUTES: u64 = 5;
pub const PEARL_MINUTES: u64 = 10;
pub const FIRST_CLEAR_MINUTES: u64 = 60;
pub const SOLO_WON_MINUTES: u64 = 10;
pub const SOLO_PLAYED_MINUTES: u64 = 5;
pub const TABLE_BONUS_MINUTES: u64 = 5;
pub const VISIT_MINUTES: u64 = 5;
pub const GREW_MINUTES: u64 = 24 * 60;
pub const FIRST_THAW_MINUTES: u64 = 24 * 60;
const GAME_DUE_MINUTES: u64 = 15;
const NIGHT_DUE_MINUTES: u64 = 20;
const BIG_DUE_MINUTES: u64 = 60;
/// A night's due above this is for more than turning up.
const SMALL_NIGHT_DUE: u32 = 10;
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

/// What a payout comes to: the village's base rate (no flurry, no visitors)
/// for `minutes`, and never less than `at_least`.
pub fn worth(save: &IglooSave, minutes: u64, at_least: u32) -> Shells {
    bricks::minutes_of_work(save, minutes).max(Shells::from(at_least))
}

/// `earn` what `worth` says: returns what was given.
fn earn_worth(save: &mut IglooSave, minutes: u64, at_least: u32) -> Shells {
    let shells = worth(save, minutes, at_least);
    earn(save, shells)
}

/// Banada is open on this day: clear yesterday's counts and give the day's
/// shells. Returns what was given now.
pub fn opened(save: &mut IglooSave, days: u32) -> Shells {
    if save.day != days {
        save.day = days;
        save.today = Today::default();
    }
    let week = days.saturating_sub(1) / 7 + 1;
    if save.week != week {
        (save.week, save.fed, save.bonus, save.hut_sardines) = (week, 0, false, 0);
    }
    if std::mem::replace(&mut save.today.opened, true) {
        return Shells::ZERO;
    }
    earn_worth(save, OPENED_MINUTES, if days == 1 { WELCOME } else { DAILY })
}

/// The one way shells come in. What a lost seat still costs (`PokerSave::owes`)
/// is paid from them first. A purse stops at `Shells::PURSE`: returns what was
/// given, that part included.
pub fn earn(save: &mut IglooSave, shells: impl Into<Shells>) -> Shells {
    let shells = shells.into();
    let owed = shells.min(save.poker.owes);
    save.poker.owes = save.poker.owes.saturating_sub(owed);
    owed + top_up(save, shells.saturating_sub(owed))
}

/// Into the purse as far as it goes.
fn top_up(save: &mut IglooSave, shells: Shells) -> Shells {
    let given = shells.min(Shells::PURSE.saturating_sub(save.shells));
    save.shells += given;
    given
}

/// Brick by Brick's first away haul or tap of the day. Returns the shells.
pub fn brick_day(save: &mut IglooSave) -> Shells {
    if std::mem::replace(&mut save.today.brick_first, true) { Shells::ZERO } else { earn_worth(save, BRICKS_DAY_MINUTES, BRICKS_DAY) }
}

/// Today's order is delivered.
pub fn brick_order(save: &mut IglooSave) -> Shells {
    if std::mem::replace(&mut save.today.brick_order, true) { Shells::ZERO } else { earn_worth(save, BRICKS_ORDER_MINUTES, BRICKS_ORDER) }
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
pub fn hands(save: &mut IglooSave, day: u32) -> Shells {
    if day <= save.hands_paid {
        return Shells::ZERO;
    }
    save.hands_paid = day;
    earn_worth(save, HANDS_MINUTES, banada_core::hands::REWARD_SHELLS)
}

/// UI testing (`do unit <n>`): a chip is worth this, whatever the village, so
/// that large bets can be seen.
#[cfg(feature = "ui-testing")]
pub static TEST_UNIT: std::sync::Mutex<Option<Shells>> = std::sync::Mutex::new(None);

/// The top bet's share of the purse, in percent.
const BET_SHARE: u64 = 5;

/// Shells a chip at Igloo 21 against Mr. Walrus: the top bet (`MAX_BET`
/// chips) is one hour of the village's own work (two figures kept, rounded
/// down) or about `BET_SHARE` percent of the purse, whichever is more, and
/// never under 200 shells. Asked between rounds only: a round keeps the chip
/// it was dealt with.
pub fn bet_unit(save: &IglooSave) -> Shells {
    unit_with(save, save.shells)
}

/// The same, were `purse` what there is: Plinko's winnings still in the air
/// don't count yet, or the chips would give them away.
pub fn unit_with(save: &IglooSave, purse: Shells) -> Shells {
    #[cfg(feature = "ui-testing")]
    if let Some(unit) = *TEST_UNIT.lock().unwrap_or_else(|e| e.into_inner()) {
        return unit;
    }
    let village = two_figures(bricks::minutes_of_work(save, 60).div_rem(u64::from(MAX_BET)).0);
    village.min(affordable(purse, save.last_chip)).max(purse_chip(purse, save.last_chip))
}

/// The most the village may make a chip: a hundredth of the purse, so that it
/// always covers twenty of the smallest bets (5 chips), and never under 1.
/// Stepped like `purse_chip`, and `last` is kept until the purse is a fifth
/// under what it asks for.
fn affordable(purse: Shells, last: Shells) -> Shells {
    let step = chip_step(purse.part(1, 100));
    if last > step && last <= purse.part(5, 400) { last } else { step }
}

/// The chip that follows the purse. It goes up in clear steps, and comes down
/// from `last` only once the top bet would be a quarter over its share, so
/// that chips don't change after every round.
fn purse_chip(purse: Shells, last: Shells) -> Shells {
    // Winnings may go past a full purse; the bets don't grow with that.
    let own = purse.min(Shells::PURSE).part(BET_SHARE, 100 * u64::from(MAX_BET));
    let step = chip_step(own);
    if last > step && last <= own.part(5, 4) { last } else { step }
}

/// 1, 1.5, 2, 3, 5 or 7.5 with noughts behind it: the largest up to `most`,
/// and never under 1.
fn chip_step(most: Shells) -> Shells {
    let tens = most.to_string().len() as u32 - 1;
    let steps = [75u32, 50, 30, 20, 15, 10].map(|n| Shells::pow10(tens).times(n.into()).div_rem(10).0);
    steps.into_iter().find(|s| *s <= most).unwrap_or_default().max(Shells::from(1u32))
}

/// Two figures kept, rounded down, and never under 1.
pub(crate) fn two_figures(mut unit: Shells) -> Shells {
    let mut tens = 0;
    while unit >= 100u32 {
        unit = unit.div_rem(10).0;
        tens += 1;
    }
    for _ in 0..tens {
        unit = unit.times(10);
    }
    unit.max(Shells::from(1u32))
}

/// Friends playing each other: the time a buy-in of `chips` is worth, as
/// minutes of one's own village work and in words. The buy-ins stay 25, 50 and
/// 100 to the site and the rules.
pub fn stake_time(chips: u32) -> (u64, &'static str) {
    match chips {
        0..=25 => (10, "a coffee"),
        26..=50 => (60, "an evening"),
        _ => (240, "a day's work"),
    }
}

/// Shells a chip of such a buy-in, from this village, and never over a
/// hundredth of the purse, so that a small purse can still sit down. 1 for a
/// chips game, and for a little village or purse, which so pays the flat 25, 50
/// or 100.
pub fn pot_unit(save: &IglooSave, chips: u32) -> Shells {
    if chips == 0 {
        return Shells::from(1u32);
    }
    let village = two_figures(bricks::minutes_of_work(save, stake_time(chips).0).div_rem(u64::from(chips)).0);
    village.min(two_figures(save.shells.part(1, 100)))
}

/// The friends' table: put a bet on `round`, out of the purse and into
/// `held`, which must be on disk before the site hears of it. A bet for fun
/// holds nothing, so that its bonus is known to be ours. False: it can't be.
pub fn table_bet(save: &mut IglooSave, round: u64, amount: u32, fun: bool) -> bool {
    let shells = if fun { 0 } else { amount };
    let unit = if fun { Shells::from(1u32) } else { bet_unit(save) };
    if save.held.is_some() || !save.shells.pay(in_shells(shells.into(), unit)) {
        return false;
    }
    if !fun {
        save.last_chip = unit;
    }
    save.held = Some(Held { round, shells, unit, halves: 0 });
    true
}

/// Double, split or insurance: more on a bet of shells this PC holds.
/// `halves`: the half chips insurance on an odd bet takes besides.
pub fn table_more(save: &mut IglooSave, round: u64, more: u32, halves: u32) -> bool {
    let Some(held) = save.held.as_mut().filter(|h| h.round == round && h.shells > 0) else { return false };
    if !save.shells.pay(in_shells(more.into(), held.unit) + half_chip(held.unit).times(halves.into())) {
        return false;
    }
    held.shells = held.shells.saturating_add(more);
    held.halves = held.halves.saturating_add(halves);
    true
}

/// A tip for Mr. Walrus: shells spent, never more than there are. No card, bet
/// or odds is touched.
pub fn tip(save: &mut IglooSave, shells: Shells) -> bool {
    save.shells.pay(shells)
}

/// What was just put down never left: it couldn't be saved.
pub fn table_undo(save: &mut IglooSave, more: u32, halves: u32, bet: bool) {
    let Some(held) = save.held.as_mut() else { return };
    let back = more.min(held.shells);
    held.shells -= back;
    let halves = halves.min(held.halves);
    held.halves -= halves;
    save.shells += in_shells(back.into(), held.unit) + half_chip(held.unit).times(halves.into());
    if bet {
        save.held = None;
    }
}

/// A round of mine is over: what was held, less what was put down, plus what
/// comes back.
fn table_pay(save: &mut IglooSave, held: Held, over: &Settled) {
    let out = held.out();
    let left = (out + over.back_in(held.unit)).saturating_sub(over.staked_in(held.unit));
    // Paid out, so never clamped to `PURSE`.
    save.shells += left;
    // A bet for fun holds nothing.
    if held.shells > 0 {
        let up = left >= out;
        crate::games::stats::tonight(save, (up, if up { left.saturating_sub(out) } else { out.saturating_sub(left) }));
    }
    if over.bonus {
        table_bonus(save);
    }
    (save.held, save.last_paid) = (None, over.round);
    // A round given up on can be bet on again, if the first bet never reached
    // the site. It is settled once.
    save.gave_up.retain(|h| h.round != over.round);
}

/// Everyone who bet ended ahead: a few shells, a few times a day. Returns what
/// was given now.
pub fn table_bonus(save: &mut IglooSave) -> Shells {
    if save.today.table_bonuses >= BONUS_A_DAY {
        return Shells::ZERO;
    }
    save.today.table_bonuses += 1;
    earn_worth(save, TABLE_BONUS_MINUTES, BONUS_SHELLS)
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
        } else if let Some(at) = save.gave_up.iter().position(|h| h.round == over.round) {
            table_pay_late(save, save.gave_up[at], over);
            save.gave_up.remove(at);
            got.push(over.round);
        } else if over.round == save.last_paid {
            got.push(over.round);
        }
    }
    // A round given up on that still takes bets and shows none of this
    // account's: that bet never arrived, so its ending is another bet's.
    if sure && answer.phase == Phase::Betting && answer.mine().is_none_or(|c| c.bet == 0) {
        save.gave_up.retain(|h| h.round != answer.round);
    }
    let Some(held) = save.held.filter(|_| sure && answer.phase != Phase::Unknown) else { return got };
    let on_table = answer.round == held.round
        && answer.mine().is_some_and(|c| {
            // Before the deal what is held is exactly the bet: anything else
            // is another PC's, which the site took first.
            c.bet > 0
                && (answer.phase != Phase::Betting
                    || held.shells == if c.fun { 0 } else { c.bet + c.sides.iter().map(|s| s.chips).sum::<u32>() } && (c.unit.is_zero() || c.unit == held.unit.max(Shells::from(1u32))))
        });
    if !on_table {
        save.shells += held.out();
        save.held = None;
    }
    got
}

/// Given-up rounds remembered. More than one is rare: each takes ten minutes
/// of silence.
const GAVE_UP_KEPT: usize = 8;

/// Nothing from the site for a long while: what is held comes back. The round
/// is remembered (`IglooSave::gave_up`), so that if the site tells how it
/// ended after all, a win is still paid and a loss still taken, once.
pub fn table_give_up(save: &mut IglooSave) -> Shells {
    let Some(held) = save.held.take() else { return Shells::ZERO };
    let back = held.out();
    save.shells += back;
    save.gave_up.retain(|h| h.round != held.round);
    save.gave_up.push(held);
    let extra = save.gave_up.len().saturating_sub(GAVE_UP_KEPT);
    save.gave_up.drain(..extra);
    back
}

/// A round that was given up has ended after all. Its bet is back in the
/// purse already, so only the difference moves: what came back over what was
/// put down is paid, and what was lost is taken (no further than an empty purse).
fn table_pay_late(save: &mut IglooSave, held: Held, over: &Settled) {
    let (back, staked) = (over.back_in(held.unit), over.staked_in(held.unit));
    let up = back >= staked;
    let amount = if up { back.saturating_sub(staked) } else { staked.saturating_sub(back) };
    let mut late = Late::default();
    if up {
        // Paid out, so never clamped to `PURSE`.
        save.shells += amount;
        late.won = amount;
    } else {
        late.lost = amount.min(save.shells);
        save.shells = save.shells.checked_sub(late.lost).unwrap_or(Shells::ZERO);
    }
    if held.shells > 0 {
        crate::games::stats::tonight(save, (up, amount));
    }
    if over.bonus {
        late.won += table_bonus(save);
    }
    // A round played for fun has nothing to tell of.
    if held.shells > 0 || late != Late::default() {
        save.late.push(late);
    }
    save.last_paid = over.round;
}

/// A finished game against buddies pays the first of the day, once.
/// Returns the shells.
pub fn solo_game(save: &mut IglooSave, id: u64, won: bool) -> Shells {
    if save.room_paid.contains(&id) {
        return Shells::ZERO;
    }
    save.room_paid.push(id);
    let over = save.room_paid.len().saturating_sub(200);
    save.room_paid.drain(..over);
    if std::mem::replace(&mut save.today.solo_game, true) {
        Shells::ZERO
    } else if won {
        earn_worth(save, SOLO_WON_MINUTES, SOLO_WON)
    } else {
        earn_worth(save, SOLO_PLAYED_MINUTES, SOLO_PLAYED)
    }
}

/// Pay a due of Game Night or the game room, once. Returns the shells paid.
/// The site's sum says what it was for and is the least paid; a sum the Walrus
/// never pays is not.
pub fn room_due(save: &mut IglooSave, due: &Due) -> Shells {
    let most = if due.night { MOST_NIGHT_DUE } else { MOST_GAME_DUE };
    if save.room_paid.contains(&due.id) || due.pay > most {
        return Shells::ZERO;
    }
    save.room_paid.push(due.id);
    let over = save.room_paid.len().saturating_sub(200);
    save.room_paid.drain(..over);
    if due.pay == 0 {
        return Shells::ZERO;
    }
    let minutes = match (due.night, due.pay > SMALL_NIGHT_DUE) {
        (false, _) => GAME_DUE_MINUTES,
        (true, false) => NIGHT_DUE_MINUTES,
        (true, true) => BIG_DUE_MINUTES,
    };
    earn_worth(save, minutes, due.pay)
}

/// Pay for growing up, once per stage: shells and an aurora jelly each.
/// Returns the shells.
pub fn grew_up(save: &mut IglooSave, stage: Stage) -> Shells {
    let mut paid = Shells::ZERO;
    for (i, shells) in [250, 1000, 2500].into_iter().enumerate() {
        let i = i as u32 + 1;
        if stage as u32 >= i && save.stages_paid < i {
            save.stages_paid = i;
            save.jellies = save.jellies.saturating_add(1);
            paid += earn_worth(save, GREW_MINUTES, shells);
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
        && save.poker.hold.is_none_or(|h| h.put().is_zero())
}

pub fn walrus(save: &mut IglooSave) -> bool {
    let helps = walrus_would_help(save);
    if helps {
        save.today.walrus = true;
        // His shells are no way to buy in until they are spent (`helped`).
        // Nor do they pay for a lost one: he helps somebody who has nothing.
        let given = top_up(save, Shells::from(WALRUS_TO).saturating_sub(save.total())).up_to_u32();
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
    pub shells: Shells,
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
    let clear = if haul.first {
        FIRST_CLEAR.get(night).map_or(Shells::ZERO, |least| worth(save, FIRST_CLEAR_MINUTES, *least))
    } else if save.today.replays < REPLAYS_A_DAY {
        save.today.replays += 1;
        worth(save, REPLAY_MINUTES, REPLAY)
    } else {
        Shells::ZERO
    };
    let kept = save.night_mut(night);
    kept.cleared = true;
    kept.aurora |= aurora;
    for (have, got) in kept.pearls.iter_mut().zip(pearls) {
        haul.pearls += u32::from(got && !*have);
        *have |= got;
    }
    let shells = clear + worth(save, PEARL_MINUTES, PEARL).times(u64::from(haul.pearls));
    save.jellies = save.jellies.saturating_add(u32::from(haul.jelly));
    haul.shells = earn(save, shells);
    haul
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_first_game_against_buddies_pays_once_a_day() {
        let mut save = super::IglooSave::default();
        assert_eq!(super::solo_game(&mut save, 1, true), super::SOLO_WON);
        assert_eq!((super::solo_game(&mut save, 1, true), super::solo_game(&mut save, 2, true)), (0u32.into(), 0u32.into()));
        save.today = Default::default();
        assert_eq!((super::solo_game(&mut save, 1, true), super::solo_game(&mut save, 3, false)), (0u32.into(), super::SOLO_PLAYED.into()));
    }

    use super::*;
    use banada_core::table::Ask;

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
            owed: owed.iter().map(|&(round, staked, back, bonus)| Settled { round, staked, back, bonus, at: 0, staked_halves: 0, back_halves: 0 }).collect(),
            ..Answer::default()
        }
    }

    fn holding(shells: u32, held: u32) -> IglooSave {
        IglooSave { shells: shells.into(), held: Some(Held { round: 7, shells: held, unit: Default::default(), halves: 0 }), ..IglooSave::default() }
    }

    fn money(s: &IglooSave) -> (u32, Option<u32>, u64) {
        (s.shells.up_to_u32(), s.held.map(|h| h.shells), s.last_paid)
    }

    #[test]
    fn a_bet_leaves_the_purse_for_held() {
        let mut s = IglooSave { shells: 100u32.into(), ..IglooSave::default() };
        assert!(!table_bet(&mut s, 7, 101, false), "can't afford it");
        assert!(!table_more(&mut s, 7, 5, 0), "nothing held");
        let before = s.clone();
        assert!(table_bet(&mut s, 7, 50, false));
        assert_eq!(money(&s), (50, Some(50), 0));
        // Held shells aren't spent ones: the year's count waits for the end.
        assert!(crate::services::year::igloo_events(&before, &s).is_empty());
        assert!(!table_bet(&mut s, 8, 5, false), "one at a time");
        // Double: the extra goes first. Not for another round, or too much.
        assert!(!table_more(&mut s, 8, 5, 0) && !table_more(&mut s, 7, 51, 0));
        assert!(table_more(&mut s, 7, 50, 0));
        assert_eq!(money(&s), (0, Some(100), 0));
        table_undo(&mut s, 50, 0, false);
        assert_eq!(money(&s), (50, Some(50), 0));
        table_undo(&mut s, 50, 0, true);
        assert_eq!(money(&s), (100, None, 0));
        // For fun: always affordable, nothing held, nothing to double with.
        s.shells = 0u32.into();
        assert!(table_bet(&mut s, 7, 200, true));
        assert!(!table_more(&mut s, 7, 5, 0));
        assert_eq!(money(&s), (0, Some(0), 0));
    }

    /// A bet that never reached the site leaves its round open. Bet on again
    /// after it was given back, that round is paid once, however often the
    /// site says how it went before it hears `got`.
    #[test]
    fn a_given_up_round_bet_on_again_is_paid_once() {
        for (staked, back) in [(50, 100), (25, 50), (25, 0)] {
            let mut s = holding(75, 25);
            table_give_up(&mut s);
            assert!(table_bet(&mut s, 7, staked, false));
            let told = answer(Phase::Betting, 8, None, &[(7, staked, back, false)]);
            assert_eq!(table_heard(&mut s, &told, true), [7]);
            let paid = 100 - staked + back;
            assert_eq!((money(&s), s.gave_up.len(), s.late.len()), ((paid, None, 7), 0, 0), "{staked} {back}");
            table_heard(&mut s, &told, true);
            assert_eq!((money(&s), s.late.len()), ((paid, None, 7), 0), "{staked} {back}");
        }
    }

    /// The money check's seed 0: a round everyone won, told after the bet was
    /// given back, pays the table's bonus, and says what it paid.
    #[test]
    fn a_late_ending_says_what_it_paid_bonus_and_all() {
        let mut s = holding(75, 25);
        table_give_up(&mut s);
        let told = answer(Phase::Betting, 8, None, &[(7, 25, 25, true)]);
        table_heard(&mut s, &told, true);
        let paid = s.shells.checked_sub(100u32).unwrap();
        assert!(paid > Shells::ZERO);
        assert_eq!(s.late, [Late { won: paid, lost: Shells::ZERO }]);

        let mut s = holding(0, 25);
        table_give_up(&mut s);
        let told = answer(Phase::Betting, 8, None, &[(7, 25, 0, false)]);
        table_heard(&mut s, &told, true);
        assert_eq!((money(&s).0, s.late.as_slice()), (0, &[Late { won: Shells::ZERO, lost: 25u32.into() }][..]));
    }

    #[test]
    fn a_given_up_bet_that_never_arrived_is_forgotten() {
        let mut s = holding(75, 25);
        table_give_up(&mut s);
        // Not while it isn't sure, or once the round is under way.
        table_heard(&mut s, &answer(Phase::Betting, 7, None, &[]), false);
        table_heard(&mut s, &answer(Phase::Picking, 7, None, &[]), true);
        assert_eq!(s.gave_up.len(), 1);
        table_heard(&mut s, &answer(Phase::Betting, 7, None, &[]), true);
        assert_eq!(s.gave_up.len(), 0);
        // Another PC's bet on it, told to this one too, moves nothing here.
        table_heard(&mut s, &answer(Phase::Betting, 8, None, &[(7, 25, 50, false)]), true);
        assert_eq!((money(&s).0, s.late.len()), (100, 0));
    }

    #[test]
    fn the_top_bet_follows_the_purse_in_steps() {
        let top = |s: &IglooSave| in_shells(MAX_BET.into(), bet_unit(s));
        // Under 4,000 shells it is the least there is; then a twentieth.
        let mut s = IglooSave { shells: 5_999u32.into(), ..IglooSave::default() };
        assert_eq!(top(&s), 200u32);
        s.shells = 1_000_000u32.into();
        assert_eq!(top(&s), 40_000u32);
        // Kept while the purse sinks a little, and never more than a sixteenth of it.
        s.last_chip = bet_unit(&s);
        s.shells = 700_000u32.into();
        assert_eq!(top(&s), 40_000u32);
        s.shells = 630_000u32.into();
        assert_eq!(top(&s), 30_000u32);
        // A chip from a richer day doesn't stay.
        s.last_chip = Shells::pow10(9);
        assert_eq!(top(&s), 30_000u32);
        // The village's hour still counts when it is more.
        s.bricks.crew = [100; 6];
        let hour = bricks::minutes_of_work(&s, 60);
        assert!(top(&s) > 30_000u32 && top(&s) <= hour);
        // Every purse: the share is kept to, and never less than half of it.
        for tens in 4..74 {
            for part in 1..=10u32 {
                let purse = Shells::pow10(tens).times(part.into());
                let (chip, most) = (purse_chip(purse, Shells::ZERO), purse.part(BET_SHARE, 100));
                assert!(chip.times(200) <= most.max(200u32.into()) && chip.times(400) >= most, "{purse}: {chip}");
                for last in [chip.times(2), chip.times(3), Shells::MAX] {
                    assert!(purse_chip(purse, last).times(160) <= most.max(200u32.into()), "{purse}: {last}");
                }
            }
        }
    }

    #[test]
    fn a_win_raises_the_next_rounds_chip_not_this_ones() {
        let mut s = IglooSave { shells: 1_000_000u32.into(), ..IglooSave::default() };
        assert!(table_bet(&mut s, 7, 200, false));
        let held = s.held.unwrap();
        assert_eq!((held.unit, s.last_chip), (200u32.into(), 200u32.into()));
        s.shells = 9_000_000u32.into();
        assert!(table_more(&mut s, 7, 200, 0));
        assert_eq!(s.shells, 9_000_000u32 - 40_000, "doubled in the round's own chips");
        assert_eq!(bet_unit(&s), 2_000u32);
        // A bet for fun leaves it alone.
        s.held = None;
        assert!(table_bet(&mut s, 8, 200, true) && s.last_chip == 200u32);
    }

    #[test]
    fn a_small_purse_bets_small_whatever_the_village_earns() {
        let mut s = IglooSave::default();
        s.bricks.crew = [100; 6];
        for (purse, chip) in [(0u32, 1u32), (100, 1), (1_000, 10), (10_000, 100)] {
            s.shells = purse.into();
            assert_eq!(bet_unit(&s), chip, "{purse}");
            for chips in [25u32, 50, 100] {
                assert!(pot_unit(&s, chips) <= Shells::from(chip), "{purse}");
            }
        }
        // Kept while the purse sinks a little, dropped once it is a fifth under.
        (s.shells, s.last_chip) = (850u32.into(), 10u32.into());
        assert_eq!(bet_unit(&s), 10u32);
        s.shells = 790u32.into();
        assert_eq!(bet_unit(&s), 7u32);
    }

    #[test]
    fn the_top_bet_grows_to_an_hour_of_the_village() {
        let poor = IglooSave::default();
        assert_eq!(bet_unit(&poor), 1u32);
        let mut s = IglooSave::default();
        s.bricks.crew = [100; 6];
        let hour = bricks::minutes_of_work(&s, 60);
        s.shells = hour;
        let unit = bet_unit(&s);
        assert!(unit > 1u32);
        let top = unit.times(u64::from(MAX_BET));
        assert!(top <= hour && top.times(10) >= hour.times(9), "{top:?} of {hour:?}");
        // Held, doubled, paid: all in the same chips.
        (s.shells, s.last_chip) = (unit.times(100), unit);
        assert!(table_bet(&mut s, 7, 50, false) && table_more(&mut s, 7, 50, 0));
        assert_eq!((s.shells, s.total()), (Shells::ZERO, unit.times(100)));
        let held = s.held.unwrap();
        table_pay(&mut s, held, &Settled { round: 7, staked: 100, back: 200, bonus: false, at: 0, staked_halves: 0, back_halves: 0 });
        assert_eq!((s.shells, s.held), (unit.times(200), None));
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
    fn nothing_from_the_site_gives_it_back_and_a_late_ending_still_counts_once() {
        // Won: the bet came back at the give-up, the winnings when the site told.
        let mut s = holding(10, 25);
        assert_eq!(table_give_up(&mut s), 25);
        assert_eq!((money(&s), s.gave_up.len()), ((35, None, 0), 1));
        assert_eq!(table_give_up(&mut s), 0);
        let told = answer(Phase::Betting, 9, None, &[(7, 25, 50, false)]);
        assert_eq!(table_heard(&mut s, &told, true), [7]);
        assert_eq!((money(&s), s.gave_up.len()), ((60, None, 7), 0));
        // Told again (the `got` was lost on the way): nothing more.
        assert_eq!(table_heard(&mut s, &told, true), [7]);
        assert_eq!(money(&s), (60, None, 7));

        // Lost: silence doesn't undo it.
        let mut s = holding(10, 25);
        table_give_up(&mut s);
        assert_eq!(table_heard(&mut s, &answer(Phase::Betting, 9, None, &[(7, 25, 0, false)]), true), [7]);
        assert_eq!(money(&s), (10, None, 7));
        // Spent meanwhile: no further than empty.
        let mut s = holding(0, 25);
        table_give_up(&mut s);
        s.shells = 5u32.into();
        table_heard(&mut s, &answer(Phase::Betting, 9, None, &[(7, 25, 0, false)]), true);
        assert_eq!(money(&s), (0, None, 7));
        // A push, and a doubled hand that won: by the site's sums, not what was held.
        let mut s = holding(10, 25);
        table_give_up(&mut s);
        table_heard(&mut s, &answer(Phase::Betting, 9, None, &[(7, 25, 25, false)]), true);
        assert_eq!(money(&s), (35, None, 7));
        let mut s = holding(10, 25);
        table_give_up(&mut s);
        table_heard(&mut s, &answer(Phase::Betting, 9, None, &[(7, 50, 100, false)]), true);
        assert_eq!(money(&s), (85, None, 7));
        // A new bet meanwhile is left alone by the old round's ending.
        let mut s = holding(100, 25);
        table_give_up(&mut s);
        assert!(table_bet(&mut s, 9, 40, false));
        table_heard(&mut s, &answer(Phase::Unknown, 9, None, &[(7, 25, 50, false)]), false);
        assert_eq!(money(&s), (110, Some(40), 7));
        // An old save has no such list and reads as before.
        assert!(serde_json::to_string(&IglooSave::default()).unwrap().find("gave_up").is_none());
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
        assert_eq!(first, Haul { shells: 125u32.into(), first: true, pearls: 1, jelly: false });
        let again = cleared(&mut s, 0, [true, true, false], true);
        assert_eq!(again, Haul { shells: 35u32.into(), first: false, pearls: 1, jelly: true });
        assert_eq!(cleared(&mut s, 0, [true, true, false], true), Haul { shells: 10u32.into(), ..Haul::default() });
        for _ in 0..20 {
            cleared(&mut s, 0, [false; 3], false);
        }
        assert_eq!((s.today.replays, s.shells, s.jellies), (5, (100u32 + 50 + 50).into(), 1));
        // Another Night's first clear doesn't care about that limit.
        assert_eq!(cleared(&mut s, 5, [false; 3], false).shells, 400);
        opened(&mut s, 2);
        assert_eq!(cleared(&mut s, 0, [false; 3], false).shells, 10);
    }

    /// A snowman crew making `rate` shells a minute.
    fn village(rate: u32) -> IglooSave {
        let mut s = IglooSave::default();
        s.bricks.crew[bricks::Crew::Snowman as usize] = 10;
        s.bricks.stars = (rate / 6 - 10) as _;
        assert_eq!(bricks::base_rate(&s), rate);
        s
    }

    #[test]
    fn payouts_are_minutes_of_the_village_and_never_less_than_before() {
        let mut s = village(600);
        assert_eq!((worth(&s, 10, 20), worth(&s, 10, 9_000)), (6_000u32.into(), 9_000u32.into()));
        assert_eq!(opened(&mut s, 1), 6_000u32);
        assert_eq!(opened(&mut s, 2), 6_000u32);
        assert_eq!(hands(&mut s, 1), 6_000u32);
        assert_eq!(brick_day(&mut s), 6_000u32);
        assert_eq!(brick_order(&mut s), 18_000u32);
        assert_eq!(solo_game(&mut s, 1, true), 6_000u32);
        assert_eq!(table_bonus(&mut s), 3_000u32);
        assert_eq!(holdem::solo_prize(&mut s, 1), Some(6_000u32.into()));
        assert_eq!(cleared(&mut s, 0, [true, false, false], false).shells, 36_000u32 + 6_000);
        assert_eq!(cleared(&mut s, 0, [false; 3], false).shells, 3_000u32);
        // Once a stage, a day of work each.
        assert_eq!(grew_up(&mut s, Stage::Fledgling), 864_000u32);
        assert_eq!(grew_up(&mut s, Stage::Fledgling), 0u32);
        // A due says what it was for; the site's sum is the least.
        let mut due = |id, night, pay| room_due(&mut s, &Due { id, night, pay, won: false });
        assert_eq!([due(2, false, 5), due(3, true, 10), due(4, true, 35), due(5, true, 0)], [9_000u32, 12_000, 36_000, 0].map(Shells::from));
        assert_eq!([due(2, false, 5), due(6, false, MOST_GAME_DUE + 1)], [Shells::ZERO; 2]);
    }

    #[test]
    fn five_replays_are_paid_a_day() {
        let mut s = village(6_000);
        opened(&mut s, 1);
        cleared(&mut s, 0, [false; 3], false);
        let paid: Vec<u32> = (0..7).map(|_| cleared(&mut s, 0, [false; 3], false).shells.up_to_u32()).collect();
        assert_eq!(paid, [30_000, 30_000, 30_000, 30_000, 30_000, 0, 0]);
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

    /// Chips worth 10 shells; 25 on the table.
    fn odd() -> IglooSave {
        let mut s = IglooSave { shells: 1000u32.into(), ..IglooSave::default() };
        assert!(table_bet(&mut s, 7, 25, false));
        s.held.as_mut().unwrap().unit = 10u32.into();
        s.shells = 750u32.into();
        s
    }

    fn halved(round: u64, staked: u32, staked_halves: u32, back: u32, back_halves: u32) -> Answer {
        let mut a = answer(Phase::Betting, round, None, &[]);
        a.owed = vec![Settled { round: 7, staked, staked_halves, back, back_halves, bonus: false, at: 0 }];
        a
    }

    #[test]
    fn the_half_chip_is_paid_and_taken_at_the_friends_table() {
        // Blackjack: 25 down, 62 and a half back.
        let mut s = odd();
        table_heard(&mut s, &halved(8, 25, 0, 62, 1), true);
        assert_eq!(money(&s), (750 + 625, None, 7));
        // Insurance he has: 12 and a half more down, all of 37 and a half back.
        let mut s = odd();
        assert!(table_more(&mut s, 7, 12, 1));
        assert_eq!(s.shells.up_to_u32(), 625);
        table_heard(&mut s, &halved(8, 37, 1, 37, 1), true);
        assert_eq!(money(&s), (1000, None, 7));
        // Surrender: 12 and a half back.
        let mut s = odd();
        table_heard(&mut s, &halved(8, 25, 1, 13, 0), true);
        assert_eq!(money(&s), (750 + 125, None, 7));
    }

    #[test]
    fn a_chip_of_an_odd_many_shells_loses_nothing_twice() {
        // 11 shells a chip: half of one is 5, going out and coming back.
        let mut s = odd();
        s.held.as_mut().unwrap().unit = 11u32.into();
        assert!(table_more(&mut s, 7, 12, 1));
        assert_eq!(s.shells.up_to_u32(), 750 - 137);
        table_heard(&mut s, &answer(Phase::Betting, 9, None, &[]), true);
        assert_eq!(s.shells.up_to_u32(), 750 + 275, "all that was out comes back");
        let mut s = odd();
        s.held.as_mut().unwrap().unit = 11u32.into();
        assert!(table_more(&mut s, 7, 12, 1));
        // As the site sends it: three times 12, and three halves.
        table_heard(&mut s, &halved(8, 37, 1, 36, 3), true);
        assert_eq!(s.shells.up_to_u32(), 750 + 275, "25 and 12\u{bd} down, the same back");
    }

    /// Half a shell is never paid: it rounds the player's way.
    #[test]
    fn the_friends_table_rounds_half_shells_up() {
        for (unit, blackjack, surrender) in [(1u32, 63, 13), (11, 688, 138)] {
            // 25 chips: paid 62 and a half; given up, 12 and a half come back.
            for (answer, back) in [(halved(8, 25, 0, 62, 1), blackjack), (halved(8, 25, 1, 13, 0), surrender)] {
                let mut s = odd();
                s.held.as_mut().unwrap().unit = unit.into();
                table_heard(&mut s, &answer, true);
                assert_eq!(s.shells.up_to_u32(), 750 + back, "{unit} a chip");
            }
        }
    }

    #[test]
    fn a_site_that_restarted_mid_round_gives_the_half_back_too() {
        let mut s = odd();
        assert!(table_more(&mut s, 7, 12, 1));
        // The new one has no such round, and takes bets.
        table_heard(&mut s, &answer(Phase::Betting, 9, None, &[]), true);
        assert_eq!(money(&s), (1000, None, 0));
        // Refused insurance comes back whole as well.
        let mut s = odd();
        assert!(table_more(&mut s, 7, 12, 1));
        table_undo(&mut s, 12, 1, false);
        assert_eq!((s.shells.up_to_u32(), s.held.unwrap().halves), (750, 0));
        // And given up on after silence.
        let mut s = odd();
        assert!(table_more(&mut s, 7, 12, 1));
        assert_eq!(table_give_up(&mut s), Shells::from(375u32));
        table_heard(&mut s, &halved(8, 37, 1, 37, 1), false);
        assert_eq!(s.shells.up_to_u32(), 1000);
    }

    /// A save, a site and an app from before half chips: what is missing is none.
    #[test]
    fn what_was_written_before_half_chips_still_reads() {
        let held: Held = serde_json::from_str(r#"{"round":7,"shells":25,"unit":10}"#).unwrap();
        assert_eq!((held.halves, held.out()), (0, Shells::from(250u32)));
        let owed: Settled = serde_json::from_str(r#"{"round":7,"staked":25,"back":62,"bonus":false,"at":0}"#).unwrap();
        assert_eq!((owed.staked_halves, owed.back_halves), (0, 0));
        // An app from before sends no `halves`: the same words as ours without.
        let sent = Ask::Bet { round: 1, amount: 25, fun: false, salt: 0, unit: 1u32.into(), sides: [0; 3], third: None, halves: false };
        let text = serde_json::to_string(&sent).unwrap();
        assert!(!text.contains("\"h\""), "an old site reads it as ever: {text}");
        assert_eq!(serde_json::from_str::<Ask>(&text).unwrap(), sent);
        let text = serde_json::to_string(&Chair::default()).unwrap();
        assert!(!text.contains("half") && !text.contains("halves"), "{text}");
    }
}

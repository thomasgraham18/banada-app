//! The shells put down to sit down with friends: at Hold'em's table and in
//! the game room's pot games (`banada_core::pot`). This PC has ONE hold at a
//! time over all of them. It carries this PC's own random ticket, is saved
//! before the site hears of it, and is settled once, by that ticket, by an
//! answer of its own kind (`Whose`). Shells held here are still the player's
//! (`IglooSave::total`).

use banada_core::{
    blackjack::in_shells,
    pot::{shares, Due, MOST_SEATS},
    shells::Shells,
};

use super::{bricks, earn, pot_unit, stake_time};
use crate::games::{
    holdem::{put, Hold, Returned},
    save::IglooSave,
};

/// Nothing from the site for this long, and what is held comes back.
pub const SILENT_SECS: u64 = 86_400;
/// For this long after a seat's shells came back, the site may still owe on it
/// (it keeps what it owes as long).
pub const OWING_SECS: u64 = 60 * 86_400;
/// Settled tickets kept, for saying `got` again.
const DONE_KEPT: usize = 16;
/// Given-back tickets kept. Every refused or lapsed seat leaves one, and one
/// forgotten is a seat whose game is never counted here.
const RETURNED_KEPT: usize = 64;
/// The most won from friends in a day, over the stakes: this much of one's own
/// village work, and never under `LEAST_LIMIT` shells.
const LIMIT_MINUTES: u64 = 240;
const LEAST_LIMIT: u32 = 400;

/// What a day's winnings may come to.
pub fn limit(save: &IglooSave) -> Shells {
    bricks::minutes_of_work(save, LIMIT_MINUTES).max(Shells::from(LEAST_LIMIT))
}

/// How much more may be won today. Nothing left: a new seat is for the trophy.
pub fn room_left(save: &IglooSave) -> Shells {
    limit(save).saturating_sub(save.today.pot_won)
}

/// What may still be won from a seat already down: by today's village or by
/// the one it was bought in, whichever allows more.
pub fn room_for(save: &IglooSave, chips: u32, unit: Shells) -> Shells {
    limit(save)
        .max(limit_when_bought(chips, unit))
        .saturating_sub(save.today.pot_won)
}

/// What a seat of `chips` bought now would be: the shells a chip, and whether
/// it is only for the trophy. Also when less than half the bet could still be
/// won: a day's work is not risked for a few minutes' worth.
pub fn terms(save: &IglooSave, chips: u32) -> (Shells, bool) {
    let unit = pot_unit(save, chips);
    (
        unit,
        chips > 0 && room_left(save).times(2) < in_shells(chips.into(), unit),
    )
}

/// The four hours a seat was bought against, read back from what it put down
/// (rounded down, as the unit is), so that a Thaw while it is out doesn't take
/// the win away.
fn limit_when_bought(chips: u32, unit: Shells) -> Shells {
    if unit <= 1u32 {
        return Shells::ZERO;
    }
    let times = match chips {
        25 => 24,
        50 => 4,
        _ => 1,
    };
    in_shells(u64::from(chips) * times, unit)
}

/// The shells a seat of `chips` bought now would put down.
pub fn price(save: &IglooSave, chips: u32) -> Shells {
    let (unit, free) = terms(save, chips);
    put(chips, unit, free)
}

/// Said once today's limit is won.
pub const TROPHY: &str =
    "Too little of today's winnings limit is left. This one is for the trophy.";

/// What a seat puts down, for people: "1.2 million shells, an evening".
pub fn bet_words(chips: u32, unit: Shells, free: bool) -> String {
    if free {
        return "for the trophy".to_owned();
    }
    format!(
        "{} shells, {}",
        put(chips, unit, free).words(),
        stake_time(chips).1
    )
}

/// What can be won from a seat on these terms at a table of `paid` seats, and
/// when. `all_in`: nobody else can join any more.
pub fn win_words(
    save: &IglooSave,
    chips: u32,
    unit: Shells,
    free: bool,
    paid: usize,
    all_in: bool,
) -> String {
    if free {
        return TROPHY.to_owned();
    }
    let bet = put(chips, unit, free);
    let room = room_for(save, chips, unit);
    let shares = shares(chips, paid.clamp(2, MOST_SEATS));
    // My own shells back for a share of `chips`, as `come_to` will pay it.
    let back = |share: u32| {
        let full = in_shells(share.into(), unit);
        if share <= chips {
            full
        } else {
            bet + full.saturating_sub(bet).min(room)
        }
    };
    let words = match (paid >= 4, all_in) {
        (false, false) => "Winner takes all: your bet back, and as much again for each friend you beat. With four or more, first gets 65% and second 35%.".to_owned(),
        (false, true) => format!("Winner takes all: win and you get {} shells back.", back(shares[0]).words()),
        (true, false) => "First gets 65% of the pot, second 35%.".to_owned(),
        (true, true) => format!("Come first and you get {} shells back, second {}.", back(shares[0]).words(), back(shares[1]).words()),
    };
    // While others can still sit down, look at a full table.
    let most = if all_in {
        shares[0]
    } else {
        self::shares(chips, MOST_SEATS)[0]
    };
    let short = in_shells(most.into(), unit).saturating_sub(bet) > room;
    let limit = if short {
        format!(
            " Today's limit: at most {} shells more than your bet.",
            room.words()
        )
    } else {
        String::new()
    };
    format!("{words} Paid when the game ends.{limit}")
}

/// What a finished game did to the player's purse.
pub fn came_to(sum: &Sum) -> String {
    let won = sum.pay.saturating_sub(sum.stake);
    match () {
        _ if sum.free => "Played for the trophy.".to_owned(),
        _ if sum.cut && won.is_zero() => format!(
            "You've won today's limit. Your {} shells are back.",
            sum.stake.words()
        ),
        _ if sum.cut => format!("You won {} shells. That's today's limit.", won.words()),
        _ if sum.pay > sum.stake => format!("You won {} shells.", won.words()),
        _ if sum.pay < sum.stake => format!(
            "You lost {} shells.",
            sum.stake.saturating_sub(sum.pay).words()
        ),
        _ => format!("Your {} shells are back.", sum.stake.words()),
    }
}

/// What a finished game came to for this player, in their own shells.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Sum {
    pub ticket: u64,
    pub stake: Shells,
    pub pay: Shells,
    /// Today's limit cut the winnings short.
    pub cut: bool,
    /// Played for the trophy.
    pub free: bool,
}

/// What a seat is paid for `pay` chips, counted against today's limit. A chips
/// game's pay is the Walrus's, flat and apart from it.
fn come_to(
    save: &mut IglooSave,
    ticket: u64,
    chips: u32,
    unit: Shells,
    free: bool,
    pay: u32,
) -> Sum {
    if chips == 0 {
        return Sum {
            ticket,
            pay: pay.into(),
            ..Sum::default()
        };
    }
    if free {
        return Sum {
            ticket,
            free,
            ..Sum::default()
        };
    }
    let (stake, full) = (in_shells(chips.into(), unit), in_shells(pay.into(), unit));
    if pay <= chips {
        return Sum {
            ticket,
            stake,
            pay: full,
            ..Sum::default()
        };
    }
    let won = full.saturating_sub(stake);
    let gain = won.min(room_for(save, chips, unit));
    save.today.pot_won += gain;
    Sum {
        ticket,
        stake,
        pay: stake + gain,
        cut: gain < won,
        free,
    }
}

/// Whose answers settle a hold.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Whose {
    /// `/holdem`'s.
    Holdem,
    /// `/room`'s.
    Room,
}

impl Whose {
    fn is_room(self) -> bool {
        self == Whose::Room
    }
}

/// What the site owes for one seat.
pub trait Owes {
    fn ticket(&self) -> u64;
    fn stake(&self) -> u32;
    fn pay(&self) -> u32;
    /// Could the site's rules have come to this, for a seat that cost `held`?
    fn possible(&self, held: u32) -> bool;
    /// The game counted: what else it earned.
    fn counted(&self, _save: &mut IglooSave) {}
}

impl Owes for Due {
    fn ticket(&self) -> u64 {
        self.ticket
    }
    fn stake(&self) -> u32 {
        self.stake
    }
    fn pay(&self) -> u32 {
        self.pay
    }
    fn possible(&self, held: u32) -> bool {
        Due::possible(self, held)
    }
}

/// What an answer did to the purse.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct Heard {
    /// The tickets to say `got` for, once all this is on disk.
    pub got: Vec<u64>,
    /// Those of them counted just now.
    pub counted: Vec<u64>,
    /// Shells that came back because the seat isn't there.
    pub back: Shells,
    /// What those counted just now came to.
    pub sums: Vec<Sum>,
}

/// May a seat of `chips` be bought? Not while another hold is out, and not
/// with what is left of the Walrus's help.
pub fn can_pay(save: &IglooSave, chips: u32) -> bool {
    let stake = price(save, chips);
    let kept = if stake.is_zero() { 0 } else { save.helped };
    save.poker.hold.is_none() && save.shells >= stake + kept
}

/// Put the shells of a seat down. The site may only hear of it once this is
/// on disk (`Igloo::on_disk`); if that fails, `undo`.
pub fn buy(
    save: &mut IglooSave,
    whose: Whose,
    ticket: u64,
    game: u64,
    chips: u32,
    now: u64,
) -> bool {
    let (unit, free) = terms(save, chips);
    // A flat seat is written as none, as before there were units.
    let unit = if unit > 1u32 { unit } else { Shells::ZERO };
    if ticket == 0 || !can_pay(save, chips) || !save.shells.pay(put(chips, unit, free)) {
        return false;
    }
    save.poker.hold = Some(Hold {
        ticket,
        game,
        chips,
        unit,
        free,
        since: now,
        room: whose.is_room(),
    });
    true
}

/// The buy never left this PC.
pub fn undo(save: &mut IglooSave, ticket: u64) {
    if let Some(hold) = save.poker.hold.take_if(|h| h.ticket == ticket) {
        save.shells += hold.put();
    }
}

/// The hold, if it is one of `whose`.
pub fn held(save: &IglooSave, whose: Whose) -> Option<Hold> {
    save.poker.hold.filter(|h| h.room == whose.is_room())
}

fn keep<T>(list: &mut Vec<T>, entry: T, most: usize) {
    list.push(entry);
    list.drain(..list.len().saturating_sub(most));
}

/// The hold comes back, and its ticket is remembered in case the site counted
/// that game after all.
fn give_back(save: &mut IglooSave, hold: Hold, now: u64) {
    save.shells += hold.put();
    save.poker.hold = None;
    let Hold {
        ticket,
        chips,
        unit,
        free,
        room,
        ..
    } = hold;
    keep(
        &mut save.poker.returned,
        Returned {
            ticket,
            chips,
            unit,
            free,
            at: now,
            room,
        },
        RETURNED_KEPT,
    );
}

/// May the site still owe on a seat of `whose` whose shells came back?
pub fn owing(save: &IglooSave, whose: Whose, now: u64) -> bool {
    save.poker
        .returned
        .iter()
        .any(|r| r.room == whose.is_room() && now.saturating_sub(r.at) < OWING_SECS)
}

/// Entries that don't say when they came back count from now.
pub fn date_returned(save: &mut IglooSave, now: u64) {
    save.poker
        .returned
        .iter_mut()
        .filter(|r| r.at == 0)
        .for_each(|r| r.at = now);
}

/// The site has answered for `whose`. `owed`: what it owes this player.
/// `tickets`: the seats it shows as paid for and not settled. `sure`: a seat
/// the answer doesn't show isn't there. `game`: what a hold that goes down
/// again is for. A due for a ticket this PC doesn't know is another PC's, and
/// left alone.
#[allow(clippy::too_many_arguments)]
pub fn settle<D: Owes>(
    save: &mut IglooSave,
    whose: Whose,
    game: u64,
    owed: &[D],
    tickets: &[u64],
    sure: bool,
    now: u64,
) -> Heard {
    let room = whose.is_room();
    let mut heard = Heard::default();
    for due in owed {
        let ticket = due.ticket();
        if let Some(hold) = held(save, whose).filter(|h| h.ticket == ticket) {
            if due.possible(hold.chips) {
                // The prize is earned; the buy-in just comes back into it.
                let sum = come_to(save, ticket, due.stake(), hold.unit, hold.free, due.pay());
                save.shells = (save.shells + hold.put()).saturating_sub(sum.stake);
                // The player's own shells go back even into a full purse.
                let own = if save.poker.owes.is_zero() {
                    sum.pay.min(sum.stake)
                } else {
                    Shells::ZERO
                };
                save.shells += own;
                earn(save, sum.pay.saturating_sub(own));
                heard.sums.push(sum);
                due.counted(save);
                heard.counted.push(ticket);
            } else {
                crate::services::log::info(format!(
                    "{whose:?}: the server's sum for a game can't be right; the buy-in is back"
                ));
                save.shells += hold.put();
            }
            save.poker.hold = None;
            keep(&mut save.poker.done, ticket, DONE_KEPT);
            heard.got.push(ticket);
        } else if save.poker.done.contains(&ticket) {
            heard.got.push(ticket);
        } else if let Some(at) = save
            .poker
            .returned
            .iter()
            .position(|r| r.ticket == ticket && r.room == room)
        {
            // Given back, but the game counted: take the stake again.
            let seat = save.poker.returned.remove(at);
            if due.possible(seat.chips) {
                let sum = come_to(save, ticket, due.stake(), seat.unit, seat.free, due.pay());
                let has = save.shells + sum.pay;
                // Spent meanwhile: the rest comes out of what is earned next.
                save.poker.owes += sum.stake.saturating_sub(has);
                save.shells = has.saturating_sub(sum.stake);
                heard.sums.push(sum);
                due.counted(save);
                heard.counted.push(ticket);
            }
            keep(&mut save.poker.done, ticket, DONE_KEPT);
            heard.got.push(ticket);
        }
    }
    // The site has a seat whose shells had come back: they go down again.
    if save.poker.hold.is_none() {
        let seated = tickets.iter().find_map(|t| {
            save.poker
                .returned
                .iter()
                .position(|r| r.ticket == *t && r.room == room && save.shells >= r.put())
        });
        if let Some(at) = seated.filter(|at| save.shells.pay(save.poker.returned[*at].put())) {
            let Returned {
                ticket,
                chips,
                unit,
                free,
                ..
            } = save.poker.returned.remove(at);
            save.poker.hold = Some(Hold {
                ticket,
                game,
                chips,
                unit,
                free,
                since: now,
                room,
            });
        }
    }
    let Some(hold) = held(save, whose) else {
        return heard;
    };
    if tickets.contains(&hold.ticket) || owed.iter().any(|d| d.ticket() == hold.ticket) {
        // Still there: the silence is counted from now (saved hourly at most).
        if now.saturating_sub(hold.since) >= 3600 {
            save.poker.hold = Some(Hold { since: now, ..hold });
        }
    } else if sure {
        give_back(save, hold, now);
        heard.back = hold.put();
    }
    heard
}

/// Nothing from the site for a day: what is held comes back. Returns the
/// shells. The caller has tried the site a few times first, or can't try.
pub fn give_up(save: &mut IglooSave, whose: Whose, now: u64) -> Shells {
    let Some(hold) = held(save, whose).filter(|h| now.saturating_sub(h.since) >= SILENT_SECS)
    else {
        return Shells::ZERO;
    };
    give_back(save, hold, now);
    hold.put()
}

#[cfg(test)]
mod tests;

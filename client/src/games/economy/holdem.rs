//! Igloo Hold'em's shells: every one that goes in or out.
//!
//! Solo: the Old Walrus pays the first two places of the day's first finished
//! game. At the friends' table a seat is paid for with a `Hold` that carries
//! this PC's own random ticket (a chips game's holds no shells), saved before
//! the site hears of it; the site's answer then settles it by that ticket,
//! once. Shells held here are still the player's (`IglooSave::total`).
//!
//! **Shell games** move shells between friends, on purpose: the owner's one
//! exception to "shells never move between friends".

use banada_core::{
    hands::Word,
    holdem::{Answer, Due, Kind, Mark, Phase},
};

use super::{earn, WALRUS_TO};
use crate::games::{
    holdem::{Hold, Returned},
    save::IglooSave,
};

/// First and second place.
pub const SOLO_PRIZE: [u32; 2] = [15, 5];
/// The buy-ins of a shell game.
pub const BUY_INS: [u32; 3] = [25, 50, 100];
/// The most a chips game pays one friend: first place and five knockouts.
const MOST_CHIPS: u32 = 65;
/// Nothing from the site for this long, and what is held comes back.
pub const SILENT_SECS: u64 = 86_400;
/// For this long after a seat's shells came back, the site may still owe on it
/// (it keeps what it owes as long).
pub const OWING_SECS: u64 = 60 * 86_400;
/// Settled and given-back tickets kept.
const KEPT: usize = 16;

/// A solo game ended with the player at `place` (1 won; giving up is last).
/// `None`: today's game was counted already, so this one pays nothing.
pub fn solo_prize(save: &mut IglooSave, place: usize) -> Option<u32> {
    if std::mem::replace(&mut save.today.poker_solo, true) {
        return None;
    }
    let shells = place.checked_sub(1).and_then(|i| SOLO_PRIZE.get(i)).copied().unwrap_or(0);
    Some(earn(save, shells))
}

/// The shells a seat costs.
pub fn stake(kind: Kind) -> u32 {
    match kind {
        Kind::Chips => 0,
        Kind::Shells(n) => n,
    }
}

/// May a seat be bought? Not while another is held, and not with the
/// Walrus's help: after it, a buy-in needs what he topped up to on top.
pub fn can_buy(save: &IglooSave, kind: Kind) -> bool {
    let stake = stake(kind);
    let walrus = stake > 0 && save.today.walrus && save.shells < WALRUS_TO.saturating_add(stake);
    save.poker.hold.is_none() && kind.allowed() && save.shells >= stake && !walrus
}

/// Put the shells of a seat down. The site may only hear of it once this is
/// on disk (`Igloo::on_disk`); if that fails, `undo`.
pub fn buy(save: &mut IglooSave, ticket: u64, game: u64, kind: Kind, now: u64) -> bool {
    if ticket == 0 || !can_buy(save, kind) {
        return false;
    }
    let shells = stake(kind);
    save.shells -= shells;
    save.poker.hold = Some(Hold { ticket, game, shells, since: now });
    true
}

/// The buy never left this PC.
pub fn undo(save: &mut IglooSave, ticket: u64) {
    if let Some(hold) = save.poker.hold.take_if(|h| h.ticket == ticket) {
        save.shells = save.shells.saturating_add(hold.shells);
    }
}

fn keep<T>(list: &mut Vec<T>, entry: T) {
    list.push(entry);
    list.drain(..list.len().saturating_sub(KEPT));
}

/// The hold comes back, and its ticket is remembered in case the site counted
/// that game after all.
fn give_back(save: &mut IglooSave, hold: Hold, now: u64) {
    save.shells = save.shells.saturating_add(hold.shells);
    save.poker.hold = None;
    keep(&mut save.poker.returned, Returned { ticket: hold.ticket, shells: hold.shells, at: now });
}

/// May the site still owe on a seat whose shells came back?
pub fn owing(save: &IglooSave, now: u64) -> bool {
    save.poker.returned.iter().any(|r| now.saturating_sub(r.at) < OWING_SECS)
}

/// Entries that don't say when they came back count from now.
pub fn date_returned(save: &mut IglooSave, now: u64) {
    save.poker.returned.iter_mut().filter(|r| r.at == 0).for_each(|r| r.at = now);
}

/// Could the site's rules have come to this, for a seat that cost `held`?
fn possible(due: &Due, held: u32) -> bool {
    let most = match due.kind {
        Kind::Chips => MOST_CHIPS,
        Kind::Shells(_) => held.saturating_mul(6),
    };
    due.kind.allowed() && due.stake == held && stake(due.kind) == held && due.pay <= most
}

/// A game counted: the feats it earned.
fn earned(save: &mut IglooSave, due: &Due) {
    let p = &mut save.poker;
    p.finished = true;
    p.shark |= due.place == 1 && due.real >= 3;
    p.stone_face |= due.marks.contains(&Mark::StoneFace);
    p.northern |= due.marks.contains(&Mark::NorthernLights);
}

/// The site has answered. `sure`: a seat the answer doesn't show isn't there.
/// Returns the tickets to say `got` for, once all this is on disk. A due for a
/// ticket this PC doesn't know is another PC's, and left alone.
pub fn heard(save: &mut IglooSave, answer: &Answer, sure: bool, now: u64) -> Vec<u64> {
    let mut got = Vec::new();
    if answer.word != Word::Ok || answer.phase == Phase::Unknown {
        return got;
    }
    for due in &answer.owed {
        if let Some(hold) = save.poker.hold.filter(|h| h.ticket == due.ticket) {
            if possible(due, hold.shells) {
                // The prize is earned; the buy-in just comes back into it.
                save.shells = save.shells.saturating_add(hold.shells).saturating_sub(due.stake);
                earn(save, due.pay);
                earned(save, due);
            } else {
                crate::services::log::info("hold'em: the server's sum for a game can't be right; the buy-in is back");
                save.shells = save.shells.saturating_add(hold.shells);
            }
            save.poker.hold = None;
            keep(&mut save.poker.done, due.ticket);
            got.push(due.ticket);
        } else if save.poker.done.contains(&due.ticket) {
            got.push(due.ticket);
        } else if let Some(at) = save.poker.returned.iter().position(|r| r.ticket == due.ticket) {
            // Given back, but the game counted: take the stake again.
            let held = save.poker.returned.remove(at).shells;
            if possible(due, held) {
                save.shells = save.shells.saturating_add(due.pay).saturating_sub(due.stake);
                earned(save, due);
            }
            keep(&mut save.poker.done, due.ticket);
            got.push(due.ticket);
        }
    }
    // The site has a seat whose shells had come back: they go down again.
    if save.poker.hold.is_none() {
        let seated = answer.ticket.and_then(|t| save.poker.returned.iter().position(|r| r.ticket == t && r.shells <= save.shells));
        if let Some(at) = seated {
            let Returned { ticket, shells, .. } = save.poker.returned.remove(at);
            save.shells -= shells;
            save.poker.hold = Some(Hold { ticket, game: answer.game, shells, since: now });
        }
    }
    let Some(hold) = save.poker.hold else { return got };
    if answer.ticket == Some(hold.ticket) || answer.owed.iter().any(|d| d.ticket == hold.ticket) {
        // Still there: the silence is counted from now (saved hourly at most).
        if now.saturating_sub(hold.since) >= 3600 {
            save.poker.hold = Some(Hold { since: now, ..hold });
        }
    } else if sure {
        give_back(save, hold, now);
    }
    got
}

/// Nothing from the site for a day: what is held comes back. Returns the
/// shells. The caller has tried the site a few times first.
pub fn give_up(save: &mut IglooSave, now: u64) -> u32 {
    let Some(hold) = save.poker.hold.filter(|h| now.saturating_sub(h.since) >= SILENT_SECS) else { return 0 };
    give_back(save, hold, now);
    hold.shells
}

#[cfg(test)]
mod tests;

//! The shells put down to sit down with friends: at Hold'em's table and in
//! the game room's pot games (`banada_core::pot`). This PC has ONE hold at a
//! time over all of them. It carries this PC's own random ticket, is saved
//! before the site hears of it, and is settled once, by that ticket, by an
//! answer of its own kind (`Whose`). Shells held here are still the player's
//! (`IglooSave::total`).

use banada_core::{pot::Due, shells::Shells};

use super::earn;
use crate::games::{
    holdem::{Hold, Returned},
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
    pub back: u32,
}

/// May `stake` shells be put down? Not while another hold is out, and not
/// with what is left of the Walrus's help.
pub fn can_pay(save: &IglooSave, stake: u32) -> bool {
    let kept = if stake == 0 { 0 } else { save.helped };
    save.poker.hold.is_none() && stake.checked_add(kept).is_some_and(|need| save.shells >= need)
}

/// Put the shells of a seat down. The site may only hear of it once this is
/// on disk (`Igloo::on_disk`); if that fails, `undo`.
pub fn buy(save: &mut IglooSave, whose: Whose, ticket: u64, game: u64, stake: u32, now: u64) -> bool {
    if ticket == 0 || !can_pay(save, stake) || !save.shells.pay(stake) {
        return false;
    }
    save.poker.hold = Some(Hold { ticket, game, shells: stake, since: now, room: whose.is_room() });
    true
}

/// The buy never left this PC.
pub fn undo(save: &mut IglooSave, ticket: u64) {
    if let Some(hold) = save.poker.hold.take_if(|h| h.ticket == ticket) {
        save.shells += hold.shells;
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
    save.shells += hold.shells;
    save.poker.hold = None;
    keep(&mut save.poker.returned, Returned { ticket: hold.ticket, shells: hold.shells, at: now, room: hold.room }, RETURNED_KEPT);
}

/// May the site still owe on a seat of `whose` whose shells came back?
pub fn owing(save: &IglooSave, whose: Whose, now: u64) -> bool {
    save.poker.returned.iter().any(|r| r.room == whose.is_room() && now.saturating_sub(r.at) < OWING_SECS)
}

/// Entries that don't say when they came back count from now.
pub fn date_returned(save: &mut IglooSave, now: u64) {
    save.poker.returned.iter_mut().filter(|r| r.at == 0).for_each(|r| r.at = now);
}

/// The site has answered for `whose`. `owed`: what it owes this player.
/// `tickets`: the seats it shows as paid for and not settled. `sure`: a seat
/// the answer doesn't show isn't there. `game`: what a hold that goes down
/// again is for. A due for a ticket this PC doesn't know is another PC's, and
/// left alone.
#[allow(clippy::too_many_arguments)]
pub fn settle<D: Owes>(save: &mut IglooSave, whose: Whose, game: u64, owed: &[D], tickets: &[u64], sure: bool, now: u64) -> Heard {
    let room = whose.is_room();
    let mut heard = Heard::default();
    for due in owed {
        let ticket = due.ticket();
        if let Some(hold) = held(save, whose).filter(|h| h.ticket == ticket) {
            if due.possible(hold.shells) {
                // The prize is earned; the buy-in just comes back into it.
                save.shells = (save.shells + hold.shells).saturating_sub(due.stake());
                earn(save, due.pay());
                due.counted(save);
                heard.counted.push(ticket);
            } else {
                crate::services::log::info(format!("{whose:?}: the server's sum for a game can't be right; the buy-in is back"));
                save.shells += hold.shells;
            }
            save.poker.hold = None;
            keep(&mut save.poker.done, ticket, DONE_KEPT);
            heard.got.push(ticket);
        } else if save.poker.done.contains(&ticket) {
            heard.got.push(ticket);
        } else if let Some(at) = save.poker.returned.iter().position(|r| r.ticket == ticket && r.room == room) {
            // Given back, but the game counted: take the stake again.
            let paid = save.poker.returned.remove(at).shells;
            if due.possible(paid) {
                let has = save.shells + due.pay();
                // Spent meanwhile: the rest comes out of what is earned next.
                save.poker.owes = save.poker.owes.saturating_add(Shells::from(due.stake()).saturating_sub(has).up_to_u32());
                save.shells = has.saturating_sub(due.stake());
                due.counted(save);
                heard.counted.push(ticket);
            }
            keep(&mut save.poker.done, ticket, DONE_KEPT);
            heard.got.push(ticket);
        }
    }
    // The site has a seat whose shells had come back: they go down again.
    if save.poker.hold.is_none() {
        let seated = tickets.iter().find_map(|t| save.poker.returned.iter().position(|r| r.ticket == *t && r.room == room && save.shells >= r.shells));
        if let Some(at) = seated.filter(|at| save.shells.pay(save.poker.returned[*at].shells)) {
            let Returned { ticket, shells, .. } = save.poker.returned.remove(at);
            save.poker.hold = Some(Hold { ticket, game, shells, since: now, room });
        }
    }
    let Some(hold) = held(save, whose) else { return heard };
    if tickets.contains(&hold.ticket) || owed.iter().any(|d| d.ticket() == hold.ticket) {
        // Still there: the silence is counted from now (saved hourly at most).
        if now.saturating_sub(hold.since) >= 3600 {
            save.poker.hold = Some(Hold { since: now, ..hold });
        }
    } else if sure {
        give_back(save, hold, now);
        heard.back = hold.shells;
    }
    heard
}

/// Nothing from the site for a day: what is held comes back. Returns the
/// shells. The caller has tried the site a few times first, or can't try.
pub fn give_up(save: &mut IglooSave, whose: Whose, now: u64) -> u32 {
    let Some(hold) = held(save, whose).filter(|h| now.saturating_sub(h.since) >= SILENT_SECS) else { return 0 };
    give_back(save, hold, now);
    hold.shells
}

#[cfg(test)]
mod tests;

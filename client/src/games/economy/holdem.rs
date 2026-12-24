//! Igloo Hold'em's shells: every one that goes in or out.
//!
//! Solo: Mr. Walrus pays the first two places of the day's first finished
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

use banada_core::shells::Shells;

pub use super::pot::{date_returned, undo};
use super::{
    earn,
    pot::{self, Owes, Whose},
    worth, SOLO_PLAYED_MINUTES, SOLO_WON_MINUTES,
};
use crate::games::{holdem::Hold, save::IglooSave};
// What the tests look at.
#[cfg(test)]
pub use super::pot::{OWING_SECS, SILENT_SECS};
#[cfg(test)]
use {super::WALRUS_TO, crate::games::holdem::Returned};

/// First and second place.
pub const SOLO_PRIZE: [u32; 2] = [15, 5];
/// The buy-ins of a shell game.
pub const BUY_INS: [u32; 3] = [25, 50, 100];
/// The most a chips game pays one friend: first place and five knockouts.
const MOST_CHIPS: u32 = 65;

/// A solo game ended with the player at `place` (1 won; giving up is last).
/// `None`: today's game was counted already, so this one pays nothing.
pub fn solo_prize(save: &mut IglooSave, place: usize) -> Option<Shells> {
    if std::mem::replace(&mut save.today.poker_solo, true) {
        return None;
    }
    let shells = solo_worth(save, place);
    Some(earn(save, shells))
}

/// What a place in the day's first game pays.
pub fn solo_worth(save: &IglooSave, place: usize) -> Shells {
    match place {
        1 => worth(save, SOLO_WON_MINUTES, SOLO_PRIZE[0]),
        2 => worth(save, SOLO_PLAYED_MINUTES, SOLO_PRIZE[1]),
        _ => Shells::ZERO,
    }
}

/// A seat's buy-in as the site counts it; 0 for chips.
pub fn stake(kind: Kind) -> u32 {
    match kind {
        Kind::Chips => 0,
        Kind::Shells(n) => n,
    }
}

/// May a seat be bought? Not while another is held, and not with what is
/// left of the Walrus's help (`pot::can_pay`).
pub fn can_buy(save: &IglooSave, kind: Kind) -> bool {
    kind.allowed() && pot::can_pay(save, stake(kind))
}

/// Put the shells of a seat down. The site may only hear of it once this is
/// on disk (`Igloo::on_disk`); if that fails, `undo`.
pub fn buy(save: &mut IglooSave, ticket: u64, game: u64, kind: Kind, now: u64) -> bool {
    kind.allowed() && pot::buy(save, Whose::Holdem, ticket, game, stake(kind), now)
}

/// The hold, if it is a seat at this table.
pub fn held(save: &IglooSave) -> Option<Hold> {
    pot::held(save, Whose::Holdem)
}

/// May the site still owe on a seat whose shells came back?
pub fn owing(save: &IglooSave, now: u64) -> bool {
    pot::owing(save, Whose::Holdem, now)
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
    /// Could the site's rules have come to this, for a seat that cost `held`?
    fn possible(&self, held: u32) -> bool {
        let most = match self.kind {
            Kind::Chips => MOST_CHIPS,
            Kind::Shells(_) => held.saturating_mul(6),
        };
        self.kind.allowed() && self.stake == held && stake(self.kind) == held && self.pay <= most
    }
    /// A game counted: the feats it earned.
    fn counted(&self, save: &mut IglooSave) {
        crate::games::stats::holdem_result(save, false, self.place == 1);
        let p = &mut save.poker;
        p.finished = true;
        p.shark |= self.place == 1 && self.real >= 3;
        p.stone_face |= self.marks.contains(&Mark::StoneFace);
        p.northern |= self.marks.contains(&Mark::NorthernLights);
    }
}

/// The site has answered. `sure`: a seat the answer doesn't show isn't there.
/// Its `got` tickets are to be said once all this is on disk. A due for a
/// ticket this PC doesn't know is another PC's, and left alone.
pub fn heard(save: &mut IglooSave, answer: &Answer, sure: bool, now: u64) -> pot::Heard {
    if answer.word != Word::Ok || answer.phase == Phase::Unknown {
        return pot::Heard::default();
    }
    pot::settle(
        save,
        Whose::Holdem,
        answer.game,
        &answer.owed,
        answer.ticket.as_slice(),
        sure,
        now,
    )
}

/// Nothing from the site for a day: what is held comes back. Returns the
/// shells. The caller has tried the site a few times first.
pub fn give_up(save: &mut IglooSave, now: u64) -> Shells {
    pot::give_up(save, Whose::Holdem, now)
}

#[cfg(test)]
mod tests;

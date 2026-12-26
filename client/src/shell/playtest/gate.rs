//! What a guest sees now, and when their shells come back.

use std::time::Duration;

use banada_core::shells::Shells;

use crate::{
    games::{plinko::CHIPS, save::IglooSave},
    services::playtest::Kept,
};

/// Without the site for this long and the games wait for it.
pub const OFFLINE_AFTER: u64 = 60 * 60;
/// A site that says it doesn't know them is asked again this much later (a
/// check comes every minute) before the playtest is over for them: a site that
/// was rolled back for a while answers so to everybody.
const GONE_AFTER: u64 = 55;

/// The site answered a check or took a join.
pub fn here(kept: &mut Kept, open: bool) {
    (kept.closed, kept.removed) = (!open, false);
    (kept.gone_since, kept.unreachable_since) = (0, 0);
}

/// The site doesn't know them. `now`: seconds since 1970.
pub fn gone(kept: &mut Kept, now: u64) {
    kept.unreachable_since = 0;
    if kept.gone_since == 0 || kept.gone_since > now {
        kept.gone_since = now;
    } else if now - kept.gone_since >= GONE_AFTER {
        kept.removed = true;
    }
}

/// What a guest starts with, and is given again.
pub const START: u32 = 1_000;
/// Closing waits this long after a hand, so that its end is seen; so does the
/// refill.
pub const SEEN: Duration = Duration::from_secs(4);
/// The smallest bet at Igloo 21 and at Plinko, in chips. (Hold'em alone costs
/// nothing.)
const SMALLEST: u32 = 5;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Door {
    /// "Who's playing?"
    Name,
    Room,
    Closed,
    /// Removed by Thomas.
    Ended,
    Offline,
}

/// `now`: seconds since 1970. `busy`: a hand is being played, or has only just
/// ended.
pub fn door(kept: &Kept, now: u64, busy: bool) -> Door {
    match () {
        _ if kept.removed => Door::Ended,
        _ if !kept.begun || kept.name.is_empty() => Door::Name,
        _ if busy => Door::Room,
        _ if kept.closed => Door::Closed,
        _ if kept.unreachable_since > 0 && now.saturating_sub(kept.unreachable_since) >= OFFLINE_AFTER => Door::Offline,
        _ => Door::Room,
    }
}

/// Can they pay no bet, with none out? `unit`: what a chip is worth.
pub fn broke(save: &IglooSave, unit: Shells) -> bool {
    debug_assert!(CHIPS[0] >= SMALLEST);
    !save.table.playing() && save.held.is_none() && save.shells < unit.times(SMALLEST.into())
}

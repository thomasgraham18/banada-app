//! When buddies become Starborn: a host with enough friends' buddies over in
//! one evening, all of them Elders for a while. Only the site decides it.

use banada_core::buddy::{growth, Card, Stage};

/// Different friends' buddies that must be over at the host's.
pub const VISITORS: usize = 3;
/// Their visits and now must all lie within this.
pub const WINDOW_SECS: u64 = 3 * 60 * 60;
/// Growth points past Elder that each one needs.
pub const EACH_PAST: u32 = 100;
/// The most of one buddy's points past Elder that count towards the sum.
pub const CAP_PAST: u32 = 600;
/// What the host and `VISITORS` friends need together.
pub const SUM_PAST: u32 = 1200;

/// What this buddy brings, if it is ready: its points past Elder, capped. One
/// that is Starborn already is always ready. A stage set by hand adds nothing.
pub fn brings(card: &Card, starborn: bool) -> Option<u32> {
    if starborn {
        return Some(CAP_PAST);
    }
    let past = growth(card.days, card.extra).checked_sub(Stage::Elder.from_points())?;
    (past >= EACH_PAST).then_some(past.min(CAP_PAST))
}

/// Is it enough? `host` and the ready `visitors`, as `brings` gave them.
pub fn enough(host: u32, visitors: &[u32]) -> bool {
    if visitors.len() < VISITORS {
        return false;
    }
    let mut best = visitors.to_vec();
    best.sort_unstable_by(|a, b| b.cmp(a));
    host + best[..VISITORS].iter().sum::<u32>() >= SUM_PAST
}

//! Igloo Hold'em's shells. Solo only so far: the Old Walrus pays the first two
//! places of the day's first finished game.

use super::earn;
use crate::games::save::IglooSave;

/// First and second place.
pub const SOLO_PRIZE: [u32; 2] = [15, 5];

/// A solo game ended with the player at `place` (1 won; giving up is last).
/// `None`: today's game was counted already, so this one pays nothing.
pub fn solo_prize(save: &mut IglooSave, place: usize) -> Option<u32> {
    if std::mem::replace(&mut save.today.poker_solo, true) {
        return None;
    }
    let shells = place.checked_sub(1).and_then(|i| SOLO_PRIZE.get(i)).copied().unwrap_or(0);
    Some(earn(save, shells))
}

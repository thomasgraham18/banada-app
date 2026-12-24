//! The three special skins an elder can wear instead of its own colours. They
//! open in order, each its own way: the first by time as an Elder, the second
//! is bought with shells, the third takes friends' visits. The wearer switches
//! between plain (0) and any open one. The site says since when it is an Elder
//! and who has visited since (`elder_since`, `skin_guests` in the lineup's
//! answer).

/// Days as an Elder before the first opens.
pub const FIRST_AFTER_DAYS: u32 = 60;

/// The second costs this many minutes of the village's own work, and never
/// less than `LEAST_PRICE`.
pub const PRICE_MINUTES: u64 = 3 * 24 * 60;
pub const LEAST_PRICE: u32 = 50_000;

/// Different friends whose buddies must have visited for the third.
pub const GUESTS: u32 = 3;

/// What they are called, in the order they open.
pub const NAMES: [&str; 3] = ["Northern Lights", "Black and White", "Star Skeleton"];

/// How many are open at `now`. `since`: when it became an Elder (seconds since
/// 1970; `None`: not yet). `bought`: the second was paid for. `guests`: the
/// friends who have visited since.
pub fn open(since: Option<u64>, now: u64, bought: bool, guests: u32) -> u8 {
    let Some(since) = since else { return 0 };
    if now.saturating_sub(since) / 86_400 < u64::from(FIRST_AFTER_DAYS) {
        0
    } else if !bought {
        1
    } else if guests < GUESTS {
        2
    } else {
        3
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_opens_its_own_way_and_in_order() {
        let day = 86_400;
        let at = |days: u64, bought, guests| open(Some(day), day + days * day, bought, guests);
        assert_eq!(open(None, 1000 * day, true, 9), 0);
        assert_eq!((at(59, true, 9), at(60, false, 9), at(60, true, 2), at(60, true, 3)), (0, 1, 2, 3));
    }
}

//! Levels and prestige: the shell sink that shows. Levels give nothing but
//! themselves; each prestige makes the village earn a tenth more. Level 50 is
//! the last of a climb; after the tenth prestige every level costs the same
//! and `master` counts them.

use banada_core::{buddy::Standing, ranks::Envelope, shells::Shells};
use serde::{Deserialize, Serialize};

use super::{bricks, finishes, save::IglooSave};

/// The last level of a climb.
pub const TOP: u32 = Standing::TOP;
/// How often one can prestige.
pub const PRESTIGES: u32 = Standing::PRESTIGES;
/// Each climb's price of a first level, how much in a hundred each level is
/// dearer than the last, and the power of ten on top. Set for a daily player
/// to prestige on about day 3, 7, 14, 35, 65, 105, 150, 215, 285 and 365
/// (`cargo economy`). A climb starts near where the one before ended, so no
/// prestige opens on a long wait. Never dearer than `80, 139, 7 * prestige`, which saves
/// from before were climbing.
const CLIMBS: [(u64, u32, u32); PRESTIGES as usize] = [(80, 110, 0), (300, 139, 0), (430, 139, 3), (137, 139, 9), (137, 139, 14), (684, 139, 20), (50, 147, 28), (63, 163, 36), (100, 174, 46), (31, 180, 58)];
/// What every level costs after the last prestige: 10 to this.
const MASTER: u32 = 72;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Rank {
    /// From 1.
    pub level: u32,
    pub prestige: u32,
    /// Levels bought after the last prestige.
    pub master: u32,
}

impl Default for Rank {
    fn default() -> Self {
        Rank { level: 1, prestige: 0, master: 0 }
    }
}

impl Rank {
    pub fn level(&self) -> u32 {
        self.level.clamp(1, TOP)
    }

    pub fn prestige(&self) -> u32 {
        self.prestige.min(PRESTIGES)
    }

    /// Past the last prestige: only `master` goes up.
    pub fn is_master(&self) -> bool {
        self.prestige >= PRESTIGES
    }
}

/// The kinds of Snow Market things owned and village decorations built,
/// each once, and every finish bought for one. What is used up by using it is never kept, so never counts.
pub fn things(save: &IglooSave) -> u32 {
    fn kinds<T: PartialEq>(of: &[T]) -> usize {
        of.iter().enumerate().filter(|(i, t)| !of[..*i].contains(t)).count()
    }
    let village = &save.village;
    // The stall's are each once already (`games::stall`).
    u32::try_from(kinds(&save.owned) + save.bought.len() + kinds(&village.owned) + kinds(&village.built)).unwrap_or(u32::MAX).saturating_add(finishes::bought(save))
}

/// What friends are told: the card's post carries it.
pub fn standing(save: &IglooSave) -> Standing {
    let r = &save.rank;
    Standing { level: r.level(), prestige: r.prestige(), master: r.master, purse: save.shown(), things: things(save), envelope: save.envelope.filter(|_| r.is_master()), winter: save.bricks.night(), landmarks: u32::try_from(save.bricks.boosts()).unwrap_or(u32::MAX), pages: save.bricks.pages }
}

/// A Master opens one of the two envelopes, once: it is never swapped. All of
/// that moment goes through here, so that a scene can be hung on it.
pub fn open_envelope(save: &mut IglooSave, pick: Envelope) -> bool {
    if !save.rank.is_master() || save.envelope.is_some() {
        return false;
    }
    save.envelope = Some(pick);
    true
}

/// What level `l` of a climb costs to leave.
fn step_price(level: u32, prestige: u32) -> Shells {
    let (base, up, tens) = CLIMBS[prestige.min(PRESTIGES - 1) as usize];
    bricks::grown(base, up, level - 1, tens)
}

/// What the next level costs. `None`: at the top, prestige first.
pub fn next_price(save: &IglooSave) -> Option<Shells> {
    price_for(save, 1)
}

/// What the next `k` cost together. `None`: there aren't that many to buy.
pub fn price_for(save: &IglooSave, k: u32) -> Option<Shells> {
    let r = &save.rank;
    if r.is_master() {
        return Some(Shells::pow10(MASTER).times(u64::from(k)));
    }
    let (from, prestige) = (r.level(), r.prestige());
    (k <= TOP - from).then(|| (from..from + k).map(|l| step_price(l, prestige)).sum())
}

/// What buying as many as the purse can (`most`, be it one level or many)
/// leaves in it, when that takes more than half: whoever offers it asks first.
/// `None`: nothing to ask.
pub fn left_after_most(save: &IglooSave) -> Option<Shells> {
    let most = most(save);
    let price = price_for(save, most).filter(|_| most > 0)?;
    save.shells.checked_sub(price).filter(|left| price > *left)
}

/// How many levels the purse affords in one go.
pub fn most(save: &IglooSave) -> u32 {
    let r = &save.rank;
    if r.is_master() {
        // Divided, never counted one by one. 10^72 is past `u64`, so in two.
        let many = save.shells.div_rem(10u64.pow(18)).0.div_rem(10u64.pow(18)).0.div_rem(10u64.pow(18)).0.div_rem(10u64.pow(18)).0;
        return many.up_to_u32().min(u32::MAX - r.master);
    }
    let (mut left, prestige) = (save.shells, r.prestige());
    (r.level()..TOP).take_while(|l| left.pay(step_price(*l, prestige))).count() as u32
}

/// Buy `k` levels, all or none.
pub fn buy(save: &mut IglooSave, k: u32) -> bool {
    let Some(price) = price_for(save, k).filter(|_| k > 0) else { return false };
    if !save.shells.pay(price) {
        return false;
    }
    let r = &mut save.rank;
    if r.is_master() {
        r.master = r.master.saturating_add(k);
    } else {
        r.level = r.level() + k;
    }
    true
}

pub fn can_prestige(save: &IglooSave) -> bool {
    !save.rank.is_master() && save.rank.level() >= TOP
}

/// From level 50 back to 1, one prestige up. Free.
pub fn prestige(save: &mut IglooSave) -> bool {
    if !can_prestige(save) {
        return false;
    }
    save.rank.prestige += 1;
    save.rank.level = 1;
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::games::bricks::Crew;

    fn rich(shells: Shells, level: u32, prestige: u32) -> IglooSave {
        IglooSave { shells, rank: Rank { level, prestige, master: 0 }, ..Default::default() }
    }

    #[test]
    fn a_buy_of_one_level_or_many_is_asked_about_past_half_the_shells() {
        let left = |shells: u32| left_after_most(&rich(Shells::from(shells), 1, 0));
        // One level for 80: asked while that is more than half.
        assert_eq!(left(80), Some(Shells::ZERO));
        assert_eq!(left(159), Some(Shells::from(79_u32)));
        assert_eq!(left(160), None);
        assert_eq!(left(79), None);
    }

    #[test]
    fn levels_cost_more_each_level_and_each_prestige() {
        let price = |l, p| next_price(&rich(Shells::ZERO, l, p)).unwrap();
        assert_eq!([1, 2, 3, 4].map(|l| price(l, 0)), [80u32, 88, 97, 107].map(Shells::from));
        assert_eq!(price(1, 1), Shells::from(300u32));
        assert_eq!(price(1, 9), Shells::pow10(58).times(31));
        for p in 1..PRESTIGES {
            assert!((1..TOP).all(|l| price(l, p) > price(l, p - 1)), "{p}");
            assert!(price(1, p) <= price(TOP - 1, p - 1).times(2), "a long wait after prestige {p}");
        }
        let last = price(49, 9);
        assert!(last > Shells::pow10(71) && last < Shells::pow10(72), "{last}");
        assert_eq!(next_price(&rich(Shells::ZERO, 50, 3)), None, "prestige first");
    }

    #[test]
    fn no_level_costs_more_than_it_did_before() {
        for p in 0..PRESTIGES {
            for l in 1..TOP {
                let before = bricks::grown(80, 139, l - 1, 7 * p);
                assert!(step_price(l, p) <= before, "level {l}, prestige {p}");
            }
        }
    }

    #[test]
    fn buying_many_is_buying_them_one_by_one() {
        let start = rich(Shells::from(20_000u32), 1, 0);
        let k = most(&start);
        assert!(k > 10 && k < 49, "{k}");
        let (mut at_once, mut one) = (start.clone(), start.clone());
        assert!(!buy(&mut at_once, k + 1) && !buy(&mut at_once, 0));
        assert!(buy(&mut at_once, k));
        for _ in 0..k {
            assert!(buy(&mut one, 1));
        }
        assert!(!buy(&mut one, 1));
        assert_eq!(at_once, one);
        assert_eq!(at_once.rank.level, k + 1);
        // Never past the last level.
        let mut top = rich(Shells::PURSE, 45, 0);
        assert_eq!(most(&top), 5);
        assert!(!buy(&mut top, 6) && buy(&mut top, 5));
        assert_eq!((top.rank.level, most(&top)), (50, 0));
    }

    #[test]
    fn ten_prestiges_then_flat_levels_for_ever() {
        let mut s = rich(Shells::PURSE, 1, 0);
        assert!(!prestige(&mut s));
        for p in 1..=PRESTIGES {
            s.shells = Shells::PURSE;
            let k = most(&s);
            assert!(buy(&mut s, k) && can_prestige(&s), "{p}");
            assert!(prestige(&mut s));
            assert_eq!((s.rank.level, s.rank.prestige), (1, p));
        }
        assert!(!can_prestige(&s));
        s.shells = Shells::PURSE;
        assert_eq!((next_price(&s), most(&s)), (Some(Shells::pow10(72)), 1_000));
        assert!(buy(&mut s, 999));
        assert_eq!((s.rank.master, s.rank.level, s.shells), (999, 1, Shells::pow10(72)));
        assert!(!buy(&mut s, 2) && buy(&mut s, 1) && !buy(&mut s, 1));
        (s.shells, s.rank.master) = (Shells::MAX, u32::MAX - 3);
        assert_eq!(most(&s), 3);
    }

    #[test]
    fn an_envelope_is_a_masters_and_is_opened_once() {
        let mut s = rich(Shells::ZERO, 50, 9);
        assert!(!open_envelope(&mut s, Envelope::Eagle) && standing(&s).envelope.is_none());
        s.rank.prestige = PRESTIGES;
        assert!(open_envelope(&mut s, Envelope::Maple));
        assert!(!open_envelope(&mut s, Envelope::Eagle));
        assert_eq!(standing(&s).envelope, Some(Envelope::Maple));
    }

    #[test]
    fn prestige_adds_a_tenth_each_to_the_village_and_no_more_than_double() {
        let mut s = rich(Shells::ZERO, 50, 0);
        s.bricks.crew[Crew::Snowman as usize] = 10;
        let at = |s: &mut IglooSave, p| {
            s.rank.prestige = p;
            bricks::base_rate(s)
        };
        assert_eq!([0, 1, 5, 10, u32::MAX].map(|p| at(&mut s, p)), [60u32, 66, 90, 120, 120].map(Shells::from));
    }
}

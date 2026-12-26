//! Plinko: a chip falls through twelve rows of igloo blocks, an even left or
//! right at each, and pays by the slot it lands in. Every drop also puts a
//! tenth of its chip aside; 300 drops fill Mr. Walrus's arch, and what is
//! aside then falls as 90 free chips.
//!
//! The path is drawn first, from the saved seed, and the page only acts it
//! out. A drop is settled in one change of the save: the chip out of the purse
//! and what it wins back in. So nothing is ever in the air on disk: closing
//! Banada mid-fall neither loses a chip nor pays it twice, and starting it
//! again can't draw another path. A line of drops takes nothing in advance.

use banada_core::{plinko, shells::Shells};
pub use banada_core::plinko::{PAYS, ROWS};
use serde::{Deserialize, Serialize};

use super::{economy, save::IglooSave};

/// The chips, as at Igloo 21: times what a chip is worth (`economy::bet_unit`).
/// Each is a multiple of 5, so that every slot pays whole shells.
pub const CHIPS: [u32; 5] = [5, 10, 25, 50, 100];
/// The arch: its blocks, and the drops that fill one.
pub const BLOCKS: u32 = 15;
pub const PER_BLOCK: u32 = 20;
pub const FULL: u32 = BLOCKS * PER_BLOCK;
/// The free chips of a full arch, which share one part in `ASIDE` of all that
/// was dropped.
pub const POUR: u32 = 90;
const ASIDE: u64 = 10;

/// What `igloo.json` keeps of it.
#[derive(Clone, PartialEq, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct PlinkoSave {
    /// Every path comes from this and how many were drawn. 0: not yet.
    seed: u64,
    drawn: u64,
    /// Drops towards the arch. Left alone it sinks (`sink`).
    pub fill: u32,
    /// Everything dropped since it last poured. This never sinks, so no
    /// friend loses what they put in.
    pool: Shells,
    /// Drops still to come of a line.
    pub line: u64,
    /// Drops in all, and the most one chip has won.
    pub dropped: u64,
    pub best: Shells,
    /// Drops that paid more than their chip (the free chips aside).
    pub paid_more: u64,
    /// As last picked: the chip, how many at once, and where a line and Auto
    /// stop. `None`: about half the purse, until the player says.
    pub chip: u8,
    pub many: u64,
    pub floor: Option<Shells>,
    /// Auto turns off once the purse is over this. `None`: no ceiling.
    pub ceiling: Option<Shells>,
}

/// One chip's fall, settled already.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Fall {
    /// A bit a row, the first row lowest. 1: to the right.
    pub path: u16,
    pub chip: Shells,
    pub wins: Shells,
}

impl Fall {
    /// 0 at the far left.
    pub fn slot(&self) -> usize {
        self.path.count_ones() as usize
    }
}

/// What one drop brought.
#[derive(Clone, PartialEq, Debug)]
pub struct Drop {
    pub fall: Fall,
    /// The free chips, if this one filled the arch.
    pub pour: Vec<Fall>,
}

impl PlinkoSave {
    fn path(&mut self) -> u16 {
        if self.seed == 0 {
            self.seed = banada_core::blackjack::fresh_seed().max(1);
        }
        self.drawn = self.drawn.wrapping_add(1);
        plinko::path(self.seed, self.drawn)
    }

    fn fall(&mut self, chip: Shells) -> Fall {
        let path = self.path();
        let wins = chip.part(PAYS[path.count_ones() as usize], 10);
        self.best = self.best.max(wins);
        Fall { path, chip, wins }
    }

    /// Nobody has dropped anything for a while: the arch is down to `fill`.
    pub fn sink(&mut self, fill: u32) {
        self.fill = self.fill.min(fill);
    }

    #[cfg(test)]
    pub fn seeded(seed: u64) -> Self {
        PlinkoSave { seed, ..Default::default() }
    }
}

/// Shells of chip `which` just now. `held`: what is in the purse already but
/// still falls on screen; it makes no chip larger until it lands.
pub fn chip(save: &IglooSave, which: usize, held: Shells) -> Shells {
    unit(save, held).times(CHIPS[which.min(CHIPS.len() - 1)].into())
}

fn unit(save: &IglooSave, held: Shells) -> Shells {
    economy::unit_with(save, save.shells.saturating_sub(held))
}

/// Would the purse still be at the floor after chip `which`, by what is seen?
pub fn over_floor(save: &IglooSave, which: usize, floor: Shells, held: Shells) -> bool {
    let seen = save.shells.saturating_sub(held);
    seen.checked_sub(chip(save, which, held)).is_some_and(|left| left >= floor)
}

/// Drop chip `which`. `None`: the purse doesn't hold it, `held` aside.
pub fn drop(save: &mut IglooSave, which: usize, held: Shells) -> Option<Drop> {
    let unit = unit(save, held);
    let chip = unit.times(CHIPS[which.min(CHIPS.len() - 1)].into());
    if save.shells.saturating_sub(held) < chip || !save.shells.pay(chip) {
        return None;
    }
    save.last_chip = unit;
    let p = &mut save.plinko;
    (p.dropped, p.fill) = (p.dropped + 1, p.fill + 1);
    p.pool += chip;
    let fall = p.fall(chip);
    p.paid_more += u64::from(fall.wins > chip);
    let mut pour = Vec::new();
    if p.fill >= FULL {
        let all = std::mem::take(&mut p.pool).div_rem(ASIDE).0;
        p.fill = 0;
        // Shared out in fives, so that every slot pays whole shells; what
        // doesn't divide goes with the first chip, which rounds down.
        let (fives, _) = all.div_rem(5 * u64::from(POUR));
        let each = fives.times(5);
        let rest = all.saturating_sub(each.times(POUR.into()));
        pour = (0..POUR).map(|i| p.fall(if i == 0 { each + rest } else { each })).collect();
    }
    for won in std::iter::once(&fall).chain(&pour) {
        save.shells += won.wins;
    }
    Some(Drop { fall, pour })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn purse(shells: u32) -> IglooSave {
        IglooSave { shells: shells.into(), plinko: PlinkoSave::seeded(7), ..Default::default() }
    }

    /// All 4,096 paths counted: 89.3% back, and 98.2% with the arch.
    #[test]
    fn the_odds_are_what_we_say() {
        let back: u64 = (0u32..1 << ROWS).map(|p| PAYS[p.count_ones() as usize]).sum();
        let one = back as f64 / 10.0 / 4096.0;
        assert!((one - 0.8927).abs() < 0.0001, "{one}");
        assert!((one * (1.0 + 1.0 / ASIDE as f64) - 0.9819).abs() < 0.0002);
        assert!(PAYS.iter().eq(PAYS.iter().rev()));
        assert!(CHIPS.iter().all(|c| PAYS.iter().all(|p| (u64::from(*c) * p).is_multiple_of(10))));
    }

    /// The real draw over a million drops: every slot as often as it should.
    #[test]
    fn the_draw_is_even() {
        let mut p = PlinkoSave::seeded(99);
        let mut seen = [0u32; ROWS + 1];
        let mut right = [0u32; ROWS];
        const N: u32 = 1_000_000;
        for _ in 0..N {
            let path = p.path();
            seen[path.count_ones() as usize] += 1;
            (0..ROWS).for_each(|r| right[r] += u32::from(path >> r & 1));
        }
        for (k, seen) in seen.into_iter().enumerate() {
            let ways = (1..=k as u64).fold(1u64, |c, i| c * (ROWS as u64 + 1 - i) / i) as f64;
            let want = f64::from(N) * ways / 4096.0;
            assert!((f64::from(seen) - want).abs() < 5.0 * want.sqrt(), "slot {k}: {seen}, {want}");
        }
        assert!(right.iter().all(|r| r.abs_diff(N / 2) < 2_500), "{right:?}");
    }

    /// Every shell is accounted for, drop by drop.
    #[test]
    fn the_books_add_up() {
        let mut s = purse(5_000_000);
        for n in 1..=3 * FULL {
            let before = s.shells;
            let pool = s.plinko.pool;
            let paid = s.plinko.paid_more;
            let d = drop(&mut s, n as usize % 5, Shells::ZERO).unwrap();
            assert_eq!(s.plinko.paid_more - paid, u64::from(d.fall.wins > d.fall.chip));
            let won = d.pour.iter().fold(d.fall.wins, |sum, f| sum + f.wins);
            assert_eq!(s.shells + d.fall.chip, before + won);
            assert_eq!(d.fall.wins.times(10), d.fall.chip.times(PAYS[d.fall.slot()]));
            assert_eq!(d.pour.len() as u32, if n % FULL == 0 { POUR } else { 0 });
            if !d.pour.is_empty() {
                let free = d.pour.iter().fold(Shells::ZERO, |sum, f| sum + f.chip);
                assert_eq!(free, (pool + d.fall.chip).div_rem(ASIDE).0);
                assert!(s.plinko.pool.is_zero());
            }
        }
        assert_eq!(s.plinko.dropped, u64::from(3 * FULL));
    }

    /// Closing Banada in the middle and opening it again changes nothing.
    #[test]
    fn a_restart_goes_on_with_the_same_falls() {
        let (mut straight, mut stopped) = (purse(1_000_000), purse(1_000_000));
        for _ in 0..700 {
            let a = drop(&mut straight, 1, Shells::ZERO);
            stopped = serde_json::from_str(&serde_json::to_string(&stopped).unwrap()).unwrap();
            assert_eq!(a, drop(&mut stopped, 1, Shells::ZERO));
        }
        assert_eq!(straight, stopped);
    }

    #[test]
    fn an_empty_purse_drops_nothing() {
        let mut s = purse(4);
        let before = s.clone();
        assert!(drop(&mut s, 0, Shells::ZERO).is_none() && s == before);
    }

    #[test]
    fn the_floor_holds() {
        let mut s = purse(100_000);
        let floor = Shells::from(90_000u32);
        while s.plinko.dropped < 20_000 && over_floor(&s, 4, floor, Shells::ZERO) {
            drop(&mut s, 4, Shells::ZERO).unwrap();
            assert!(s.shells >= floor);
        }
        // Sinking keeps what was put aside.
        let pool = s.plinko.pool;
        s.plinko.sink(0);
        assert_eq!((s.plinko.fill, s.plinko.pool), (0, pool));
    }

    /// A 100x on its way down neither makes the chips larger nor can be
    /// dropped again before it lands.
    #[test]
    fn what_still_falls_does_not_count_yet() {
        let mut s = purse(100_000);
        let before = chip(&s, 4, Shells::ZERO);
        let won = Shells::from(10_000_000u32);
        s.shells += won;
        assert_eq!(chip(&s, 4, won), before);
        assert!(chip(&s, 4, Shells::ZERO) > before);
        assert!(!over_floor(&s, 4, Shells::from(99_999u32), won));
        assert_eq!(drop(&mut s, 4, won).unwrap().fall.chip, before);
        let mut poor = purse(3);
        poor.shells += won;
        assert!(drop(&mut poor, 0, won).is_none());
    }
}

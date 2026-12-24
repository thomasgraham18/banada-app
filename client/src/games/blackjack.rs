//! Igloo 21's rules are `banada_core::blackjack`; here is the igloo's side of
//! them: its table, its shells and its treats.

pub use banada_core::blackjack::*;

/// `deal_with` as the app does it: what a chip is worth is settled for the hand.
pub fn deal_at_home(save: &mut IglooSave, stake: Stake, sides: [u32; 3], seed: impl FnOnce() -> u64) -> Result<(), &'static str> {
    let had = save.table_unit;
    if !save.table.playing() {
        save.table_unit = super::economy::bet_unit(save);
    }
    let dealt = deal_with(save, stake, sides, seed);
    if dealt.is_err() {
        save.table_unit = had;
    }
    dealt
}

use super::save::IglooSave;

impl Bank for IglooSave {
    fn table(&self) -> &Table {
        &self.table
    }

    fn table_mut(&mut self) -> &mut Table {
        &mut self.table
    }

    fn affords(&self, stake: Stake) -> bool {
        match stake {
            Stake::Shells(n) => self.shells >= in_shells(n.into(), self.table_unit),
            Stake::Sardine => self.sardines > 0,
            Stake::Salmon => self.salmon > 0,
        }
    }

    fn take(&mut self, stake: Stake) {
        match stake {
            Stake::Shells(n) => {
                let paid = self.shells.pay(in_shells(n.into(), self.table_unit));
                debug_assert!(paid, "only after `affords`");
            }
            Stake::Sardine => self.sardines -= 1,
            Stake::Salmon => self.salmon -= 1,
        }
    }

    fn give(&mut self, stake: Stake, times: u32) {
        match stake {
            Stake::Shells(n) => self.shells += in_shells(n.into(), self.table_unit).times(times.into()),
            Stake::Sardine => self.sardines += times,
            Stake::Salmon => self.salmon += times,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_igloo_pays_from_its_own_purse() {
        let mut s = IglooSave { shells: 100u32.into(), sardines: 1, salmon: 1, jellies: 5, ..Default::default() };
        for stake in [Stake::Shells(100), Stake::Sardine, Stake::Salmon] {
            assert!(s.affords(stake));
            s.take(stake);
        }
        assert!(!s.affords(Stake::Shells(1)) && !s.affords(Stake::Sardine) && !s.affords(Stake::Salmon));
        s.give(Stake::Shells(25), 2);
        s.give(Stake::Sardine, 2);
        s.give(Stake::Salmon, 3);
        assert_eq!((s.shells, s.sardines, s.salmon, s.jellies), (50u32.into(), 2, 3, 5));
    }

    /// `igloo.json` keeps the table as it was before the rules moved to core.
    #[test]
    fn the_table_is_saved_as_before() {
        let mut s = IglooSave { shells: 100u32.into(), ..Default::default() };
        set_up(&mut s, Stake::Shells(25), &[8, 24], &[&[9, 29]]);
        let text = serde_json::to_string(&s.table).unwrap();
        let hand = r#"{"cards":[9,29],"doubled":false,"done":false,"outcome":null}"#;
        let round = format!(r#"{{"stake":{{"shells":25}},"dealer":[8,24],"hands":[{hand}],"asks":false,"insured":0}}"#);
        assert_eq!(text, format!(r#"{{"seed":1,"gone":0,"round":{round}}}"#));
        assert_eq!(serde_json::from_str::<Table>(&text).unwrap(), s.table);
    }
}

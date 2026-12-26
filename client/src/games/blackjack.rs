//! Igloo 21's rules are `banada_core::blackjack`; here is the igloo's side of
//! them: its table, its shells and its treats.

pub use banada_core::blackjack::*;

/// `deal_with` as the app does it: what a chip is worth is settled for the hand.
#[cfg(test)]
pub fn deal_at_home(save: &mut IglooSave, stake: Stake, sides: [u32; 3], third: SideKind, seed: impl FnOnce() -> u64) -> Result<(), &'static str> {
    at_todays_chip(save, |s| deal_with(s, stake, sides, third, seed))
}

/// The same for one to three places (`deal_places`), shells only.
pub fn deal_at_home_places(save: &mut IglooSave, places: &[(u32, [u32; 3])], spots: &[u8], third: SideKind, seed: impl FnOnce() -> u64) -> Result<(), &'static str> {
    at_todays_chip(save, |s| deal_places(s, places, spots, third, seed))
}

fn at_todays_chip(save: &mut IglooSave, deal: impl FnOnce(&mut IglooSave) -> Result<(), &'static str>) -> Result<(), &'static str> {
    let had = save.table_unit;
    if !save.table.playing() {
        save.table_unit = super::economy::bet_unit(save);
    }
    let dealt = deal(save);
    if dealt.is_err() {
        save.table_unit = had;
    } else {
        save.last_chip = save.table_unit;
        super::by_book::dealt(save);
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

    // A chip is many shells here, so half of one can be paid.
    fn pays_halves(&self) -> bool {
        true
    }

    fn give_halves(&mut self, n: u32) {
        self.shells += halves_paid(n, self.table_unit);
    }

    fn take_halves(&mut self, n: u32) {
        self.shells = self.shells.saturating_sub(half_chip(self.table_unit).times(n.into()));
    }

    fn affords_insurance(&self, chips: u32, halves: u32) -> bool {
        self.shells >= in_shells(chips.into(), self.table_unit) + half_chip(self.table_unit).times(halves.into())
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

    /// Several places at home: the chip is settled for all of them, the shells
    /// leave together, and a refused deal changes nothing.
    #[test]
    fn places_at_home_are_paid_in_todays_chips() {
        let mut s = IglooSave { shells: 1000u32.into(), ..Default::default() };
        let unit = super::super::economy::bet_unit(&s);
        let before = s.clone();
        let too_much = [(MAX_BET, [0; 3]); 3];
        assert!(chips_in(s.shells, unit) >= 3 * MAX_BET || deal_at_home_places(&mut s, &too_much, &[2, 1, 0], SideKind::Bounty, || 1).is_err() && s == before);
        let mut s = before.clone();
        deal_at_home_places(&mut s, &[(5, [0; 3]), (10, [5, 0, 0])], &[2, 1], SideKind::Bounty, || 7).unwrap();
        assert_eq!((s.table_unit, s.table.rounds().count()), (unit, 2));
        while s.table.playing() {
            decline(&mut s);
            stand(&mut s);
        }
        let net = s.table.gain().shells;
        let chips = in_shells(net.unsigned_abs(), unit);
        let want = if net < 0 { before.shells.saturating_sub(chips) } else { before.shells + chips };
        assert_eq!(s.shells, want);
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

    /// A table of one hand of `bet` chips at chips of `unit` shells, the stake
    /// already paid, dealt to the half chip or (an old save) not.
    fn laid(unit: u32, bet: u32, half: bool, dealer: &[u8], hand: &[u8]) -> IglooSave {
        let mut s = IglooSave { shells: 1_000_000u32.into(), table_unit: unit.into(), ..Default::default() };
        set_up(&mut s, Stake::Shells(bet), dealer, &[hand]);
        s.table.round.as_mut().unwrap().half = half;
        s
    }

    fn moved(before: u32, s: &IglooSave) -> i64 {
        i64::try_from(u64::try_from(s.shells).unwrap()).unwrap() - i64::from(before)
    }

    #[test]
    fn three_to_two_surrender_and_insurance_round_the_players_way() {
        const HAD: u32 = 1_000_000;
        // unit, then what 25 chips bring back on a blackjack and on giving up,
        // and what insurance takes.
        for (unit, blackjack, surrender, insurance) in [(1000, 62_500, 12_500, 12_500), (2, 125, 25, 25), (7, 438, 88, 87), (1, 63, 13, 12)] {
            // Ace and ten against seventeen.
            let mut s = laid(unit, 25, true, &[8, 7], &[0, 9]);
            stand(&mut s);
            assert_eq!(moved(HAD, &s), blackjack, "blackjack at {unit}");
            let (up, net) = s.table.gain().at(s.table_unit);
            assert_eq!((up, net + 25 * unit), (true, blackjack_shells(blackjack)), "gain at {unit}");

            let mut s = laid(unit, 25, true, &[8, 7], &[9, 5]);
            surrender_hand(&mut s);
            assert_eq!(moved(HAD, &s), surrender, "surrender at {unit}");

            // The Walrus shows an ace: insured, he has it (2 to 1 and the
            // insurance back) or he hasn't.
            // Insurance wins exactly the bet: what was paid comes back with it.
            for (dealer, won) in [([0u8, 9], 25 * i64::from(unit)), ([0, 5], -insurance)] {
                let mut s = laid(unit, 25, true, &dealer, &[9, 8]);
                s.table.round.as_mut().unwrap().asks = true;
                insure(&mut s);
                assert_eq!(moved(HAD, &s), won, "insurance at {unit}, dealer {dealer:?}");
                if dealer[1] == 9 {
                    let (up, net) = s.table.gain().at(s.table_unit);
                    // Even: the hand lost what insurance won.
                    assert_eq!((up, net), (true, blackjack_shells(0)), "insured gain at {unit}");
                }
            }
        }
    }

    /// Each place rounds its own half shell, and the sum said is what was paid.
    #[test]
    fn three_blackjacks_are_said_as_they_were_paid() {
        let mut s = IglooSave { shells: 1_000u32.into(), table_unit: 1u32.into(), ..Default::default() };
        let places = [(25, [0; 3]); 3];
        deal_places(&mut s, &places, &[0, 1, 2], SideKind::Bounty, || 1).unwrap();
        let round = s.table.round.clone().unwrap();
        let naturals: Vec<Round> = (0..3).map(|_| Round { hands: vec![Hand { cards: vec![Card(0), Card(9)], doubled: false, done: true, outcome: Some(Outcome::Blackjack) }], dealer: vec![Card(8), Card(7)], asks: false, ..round.clone() }).collect();
        let said: Gain = naturals.iter().map(Round::gain).sum();
        assert_eq!(said.at(1u32.into()), (true, blackjack_shells(3 * 38)));
    }

    fn blackjack_shells(n: i64) -> banada_core::shells::Shells {
        u32::try_from(n).unwrap().into()
    }

    fn surrender_hand(s: &mut IglooSave) {
        surrender(s);
    }

    #[test]
    fn a_round_saved_before_rounds_as_it_was_dealt() {
        const HAD: u32 = 1_000_000;
        let mut s = laid(1000, 25, false, &[8, 7], &[0, 9]);
        let saved = serde_json::to_string(&s.table.round).unwrap();
        assert!(!saved.contains("half"), "{saved}");
        stand(&mut s);
        assert_eq!(moved(HAD, &s), 62_000);
        // Insured before: no half was taken, and none is paid.
        let mut s = laid(1000, 25, false, &[0, 9], &[9, 8]);
        s.table.round.as_mut().unwrap().asks = true;
        insure(&mut s);
        assert_eq!(moved(HAD, &s), 3 * 12_000 - 12_000);
    }

    #[test]
    fn insurance_one_shell_short_takes_nothing() {
        let mut s = laid(1000, 25, true, &[0, 5], &[9, 8]);
        s.table.round.as_mut().unwrap().asks = true;
        s.shells = 12_499u32.into();
        insure(&mut s);
        assert_eq!((s.shells, s.table.asking()), (12_499u32.into(), true));
    }
}

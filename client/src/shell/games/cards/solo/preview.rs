//! Debug builds and tests: the `do solo` states that have several places.

use super::super::*;
use super::PlaceBet;

impl Cards {
    /// `bets`, `places`, `places-over`, or `reshuffle`: bets on a shoe whose
    /// cut card is out.
    pub(in crate::shell::games) fn preview_places(&mut self, word: &str, igloo: &mut Igloo) {
        if word == "reshuffle" {
            self.preview_places("bets", igloo);
            igloo.update(|s| {
                if let Ok(table) = serde_json::from_str(r#"{"seed":7,"gone":320,"round":null}"#) {
                    s.table = table;
                }
            });
            return;
        }
        if word == "bets" {
            igloo.update(|s| s.table.round = None);
            igloo.update(|s| (s.table.beside, s.table.spots) = Default::default());
            self.solo.bets.on = [
                PlaceBet { main: 10, sides: [0, 5, 0] },
                PlaceBet { main: 30, sides: [5, 10, 25] },
                PlaceBet { main: 100, sides: [0; 3] },
            ];
            // As chosen at this chip, so that it is kept.
            let unit = economy::bet_unit(igloo.get());
            self.solo.bets.keep(unit);
            return;
        }
        let over = word == "places-over";
        igloo.update(|s| {
            // Right to left, as they are played: two eights to split, a
            // natural, and a ten and a four.
            rules::set_up(s, Stake::Shells(25), &[5, 24], &[&[7, 28]]);
            let Some(first) = s.table.round.clone() else { return };
            let beside = |cards: [u8; 2]| {
                let mut round = first.clone();
                round.hands[0].cards = cards.map(rules::Card).to_vec();
                round.hands[0].done = rules::total(&round.hands[0].cards).0 == 21;
                round
            };
            s.table.beside = vec![beside([0, 12]), beside([9, 29])];
            s.table.spots = vec![2, 1, 0];
            rules::set_sides(s, [0, 10, 0], super::super::third_now());
            if over {
                while s.table.playing() {
                    rules::stand(s);
                }
            }
        });
    }
}

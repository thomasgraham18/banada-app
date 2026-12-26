//! Debug builds and tests: the `do solo` states that have several places.

use super::super::*;
use super::{show::Step, PlaceBet, Show};
use banada_core::blackjack::{Outcome, Table};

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

    /// The page's scene buttons: `win-good`, `win-big`, `win-huge` and
    /// `win-flip` (his card turned slowly) lie there as his turn begins,
    /// `win-rare` (three sevens) and `win-cold` (a rare blackjack among three
    /// hands, small enough for the card) too, `win-blackjack` and `win-side` (a pair on the side) from the deal.
    pub(in crate::shell::games) fn preview_win(&mut self, word: &str, igloo: &mut Igloo) {
        // (Cards are a rank from 0, the ace, and 13 more a suit.)
        type Scene<'a> = (&'a [(u8, u32)], &'a [u8], &'a [&'a [u8]]);
        let (bets, dealer, hands): Scene = match word {
            "win-good" => (&[(1, 100)], &[35, 6], &[&[9, 34]]),
            "win-big" => (&[(2, 75), (1, 200)], &[31, 22], &[&[38, 21], &[9, 33]]),
            "win-huge" => (&[(2, 200), (1, 200), (0, 150)], &[31, 22], &[&[38, 21], &[36, 22], &[7, 48]]),
            "win-flip" => (&[(2, 200), (1, 200), (0, 200)], &[31, 22], &[&[38, 21], &[36, 22], &[7, 48]]),
            "win-blackjack" => (&[(1, 200)], &[34, 7], &[&[13, 51]]),
            "win-side" => (&[(1, 50)], &[34, 5], &[&[7, 20]]),
            "win-cold" => (&[(2, 20), (1, 10), (0, 15)], &[31, 22], &[&[0, 12], &[36, 22], &[7, 48]]),
            "win-rare" => (&[(1, 200)], &[9, 8], &[&[6, 19, 45]]),
            _ => return,
        };
        self.solo.reveal.sure = word == "win-flip";
        let dealt = word == "win-blackjack" || word == "win-side";
        // A shoe from which he ends as the scene wants him: busting where he
        // has to draw.
        let lay = |s: &mut IglooSave, seed: u64| {
            s.table = Table::shuffled(seed);
            rules::set_up(s, Stake::Shells(bets[0].1), dealer, &hands[..1]);
            let Some(first) = s.table.round.clone() else { return };
            s.table.beside = bets[1..]
                .iter()
                .zip(&hands[1..])
                .map(|(bet, cards)| {
                    let mut round = first.clone();
                    round.stake = Stake::Shells(bet.1);
                    round.hands[0].cards = cards.iter().map(|c| rules::Card(*c)).collect();
                    round
                })
                .collect();
            s.table.spots = bets.iter().map(|b| b.0).collect();
            if word == "win-side" {
                rules::set_sides(s, [25, 0, 0], super::super::third_now());
            }
        };
        let wins = |table: &Table| table.over() && table.rounds().flat_map(|r| &r.hands).all(|h| matches!(h.outcome, Some(Outcome::Win | Outcome::Blackjack)));
        let seed = (1..500)
            .find(|&seed| {
                let mut tried = igloo.get().clone();
                lay(&mut tried, seed);
                while tried.table.playing() {
                    rules::stand(&mut tried);
                }
                wins(&tried.table)
            })
            .unwrap_or(1);
        igloo.update(|s| {
            s.shells = s.shells.max(Shells::from(100_000u32));
            lay(s, seed);
            // A pair is still to be played; the others are one Stand away.
            while word != "win-side" && s.table.playing() {
                rules::stand(s);
            }
            rare::note(s, &rare::on(&s.table));
        });
        self.solo.changed(false);
        let mut show = Show::counting();
        if !dealt {
            show.forward(&igloo.get().table, Some(Step::Walrus));
            self.solo.scene.settle();
        }
        self.solo.show = Some(show);
    }
}

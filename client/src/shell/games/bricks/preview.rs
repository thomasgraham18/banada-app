//! A village for a picture, for `BANADA_BUDDY_PREVIEW`.

use banada_core::shells::Shells;

use super::{now_secs, Bricks, Showing};
use crate::games::{
    bricks::{self as rules, Globe, Landmark},
    economy,
    save::Igloo,
};

impl Bricks {
    /// `bricks`, `bricks-away`, `thaw` and `globes` in `BANADA_BUDDY_PREVIEW`:
    /// a village for a picture. They change the data of the copy they run in.
    pub fn preview(&mut self, words: &[&str], igloo: &mut Igloo, days: u32) -> bool {
        use crate::games::bricks::{BrickSave, Guest};
        let has = |w: &str| words.contains(&w);
        if !["bricks", "bricks-away", "thaw", "globes", "ledger", "ledger-full", "walrus-note", "billion"].iter().any(|w| has(w)) {
            return false;
        }
        let tower = has("thaw") || has("globes");
        // Keys and names of `Friends`' own made-up lineup.
        let guests = [("Pixel", "Sam"), ("Bolt", "Alex"), ("Moose", "Jo"), ("Comet", "Kim")];
        igloo.update(|s| {
            economy::opened(s, days);
            (s.today.brick_first, s.today.loads, s.today.load_made) = (!has("bricks-away"), 1, Shells::from(2_000u32));
            s.shells = Shells::from(41_820u32);
            let mut b = BrickSave { crew: [8, 4, 1, 0, 0, 0], tools: [2, 0], ..Default::default() };
            b.guests = guests.iter().map(|(key, name)| Guest { key: (*key).into(), name: (*name).into() }).collect();
            b.guests.truncate(if tower { 4 } else { 2 });
            (b.guests_paid, b.last) = (b.guests.len() as u32, now_secs());
            b.built = vec![Landmark::Igloo, Landmark::Lanterns, Landmark::Hut];
            if tower {
                b.built.extend([Landmark::Depot, Landmark::Cocoa, Landmark::Lighthouse, Landmark::Tower]);
                (s.shells, b.crew) = (Shells::from(184_500_000u32), [31, 24, 18, 12, 7, 3]);
            }
            b.paid = b.built.clone();
            if has("globes") {
                (b.night, b.stars, b.built) = (3, 17, vec![Landmark::Igloo]);
                b.globes = (1..=2).map(|n| Globe { night: n, day: 30 * n, landmarks: 7 + n, friends: vec!["Sam".into(), "Alex".into(), "Jo".into()] }).collect();
            }
            if has("bricks-away") {
                b.last -= 6 * 3600 + 12 * 60;
            }
            if has("ledger") {
                (b.pages, b.read_ms, s.shells) = (4, u64::MAX / 2, Shells::from(20_000_000_000u64));
                b.crew = [120, 60, 30, 10, 2, 0];
            }
            if has("full") {
                b.night = 3;
                b.built = Landmark::ALL.into_iter().filter(|l| *l != Landmark::Guests).collect();
                (b.paid, b.guests_paid) = (b.built.clone(), 10);
                let names = ["Sam", "Alex", "Jo", "Kim", "Waffle", "Christopher", "Max", "Riley", "Noor", "Bo"];
                b.guests = names.iter().enumerate().map(|(i, name)| Guest { key: guests.get(i).map_or_else(|| (*name).to_owned(), |g| g.0.into()), name: (*name).into() }).collect();
            }
            if has("ledger-full") {
                b.pages = rules::PAGES;
            }
            if has("walrus-note") {
                b.walrus_bought = Shells::from(1_284_300u32);
            }
            if has("billion") {
                (b.names_counted, b.named) = (true, 2);
                b.names = vec![rules::Named { step: 2, day: "2026-12-23".into() }];
                s.shells = Shells::pow10(9);
            }
            s.bricks = b;
        });
        if has("thaw") {
            self.showing = Showing::Confirm;
        }
        if has("globes") {
            self.showing = Showing::Records;
        }
        true
    }
}

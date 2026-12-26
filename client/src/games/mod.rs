//! The buddy's games and what they earn, without any drawing: the igloo's
//! own save file, the shells and treats, blackjack's rules, Polar Pulse's
//! levels and physics, and Brick by Brick's village. The pages are in `shell::games`.
//!
//! Shells are play money: they can't be bought, cashed out, traded or given
//! away, and no other friend ever sees how many there are. Only the owner
//! does, on Banada Admin's Buddies page (`gift`), and can give or take some.
//! A visiting buddy leaves a few (`visits`; the site picks, nothing is taken
//! from anyone).

pub mod blackjack;
pub mod bricks;
pub mod by_book;
pub mod camos;
pub mod decks;
pub mod economy;
pub mod finishes;
pub mod gift;
pub mod holdem;
pub mod levels;
pub mod market;
pub mod plinko;
pub mod pulse;
pub mod save;
#[cfg(test)]
mod simulate;
pub mod stall;
pub mod stats;
pub mod village;
pub mod visits;
pub mod yard;

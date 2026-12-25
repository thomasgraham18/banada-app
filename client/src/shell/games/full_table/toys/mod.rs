//! Things to play with at the table. None of them touches a bet, a move or a
//! card's face.

mod burst;
mod heap;
mod juggle;
mod physics;
mod show;
mod stack;

pub(super) use burst::burst;
pub(super) use heap::Heap;
pub(super) use juggle::Juggles;
#[allow(unused_imports)] // Poker's drawer.
pub(in crate::shell::games) use show::{poker_stack, stack};
pub(super) use show::loose;

//! Things to play with at the table. None of them touches a bet, a move or a
//! card's face.

// The juggling is not hooked in yet.
#![allow(dead_code)]

mod burst;
mod heap;
mod physics;
mod show;
mod stack;

pub(super) use burst::burst;
pub(super) use heap::Heap;
pub(in crate::shell::games) use show::stack;

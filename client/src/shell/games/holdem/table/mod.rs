//! The drawn table's logic, with no egui in it: what lies where step by step
//! (`show`), sizing a raise with chips (`raise`) and the words (`says`). It
//! only knows `TableView` and `Mine`.

// Nothing calls it until the table's drawer is written.
#![allow(dead_code, unused_imports)]

mod raise;
mod says;
mod show;

#[cfg(test)]
mod tests;

pub use raise::{Raise, Refusal, Size};
pub use show::{Event, Show, Stage, Tag, What};

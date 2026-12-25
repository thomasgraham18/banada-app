//! The drawn table. Its logic has no egui in it: what lies where step by step
//! (`show`), sizing a raise with chips (`raise`) and the words (`says`);
//! `draw` paints it. It only knows `TableView` and `Mine`.

pub mod draw;
mod raise;
pub mod says;
mod show;

#[cfg(test)]
mod tests;

pub use draw::{Chair, Input, Phase, Pressed, Table, Who};
// Friends' tables fill these in.
#[allow(unused_imports)]
pub use draw::{ModeKey, Turn};
pub use raise::{Raise, Size};
pub use show::Stage;
#[cfg(test)]
pub use {raise::Refusal, show::{Show, Tag, What}};

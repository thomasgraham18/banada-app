//! The drawn table. Its logic has no egui in it: what lies where step by step
//! (`show`), sizing a raise with chips (`raise`) and the words (`says`);
//! `draw` paints it. It only knows `TableView` and `Mine`.

pub mod draw;
mod raise;
pub mod says;
mod show;

#[cfg(test)]
mod tests;

pub use draw::{Chair, Go, Input, Lobby, ModeKey, Phase, Pressed, Table, Turn, Who, Winner};
pub use raise::{Raise, Size};
pub use show::Stage;
#[cfg(test)]
pub use {raise::{Comes, Refusal}, show::{Show, Tag, What}};

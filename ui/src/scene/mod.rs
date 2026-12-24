//! The village as one place: ground, paths and water that everything on Home
//! stands on, and the rules for where and how large things are drawn.
//!
//! To draw it: lay it out (`Layout::new`), paint the ground (`Backdrop`), then
//! put on a `Stage` whatever there is (`home`, `yard`, `neighbour`, `project`,
//! `goal`, ...) and paint that.

mod backdrop;
mod curve;
mod dressing;
mod front;
mod ground;
mod layout;
mod light;
mod mesh;
mod palette;
mod places;
mod plate;
mod plots;
mod props;
mod rng;
mod stand;
#[cfg(test)]
mod tests;
pub mod spots;
mod walks;

pub use backdrop::Backdrop;
pub use dressing::{goal_sticker, project_sticker, Neighbour};
pub use ground::{Built, Growth};
pub use layout::{depth, Group, Layout, Place, Strip};
pub use light::Lights;
pub use palette::Palette;
pub use places::{goal, project, spot, HOME, MOON, PAL, PATH_LAMPS, SECOND_IGLOO};
pub use plate::{bounds as plate_bounds, plate, Plate};
pub use plots::{Plot, MOST_PLOTS};
pub use stand::{Shown, Stage};

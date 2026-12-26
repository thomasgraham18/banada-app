//! The village as one place: ground, paths and water that everything on Home
//! stands on, and the rules for where and how large things are drawn.
//!
//! To draw it: lay it out (`Layout::new`), paint the ground (`Backdrop`), then
//! put on a `Stage` whatever there is (`home`, `yard`, `neighbour`, `project`,
//! `goal`, ...) and paint that.

mod alive;
mod backdrop;
mod curve;
mod dressing;
mod front;
mod ground;
mod layout;
mod light;
mod marker;
mod mesh;
pub use mesh::soft_ellipse;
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

use std::sync::atomic::{AtomicU8, Ordering};

use banada_core::village::Scenery;

pub use alive::{Air, Alive, Daytime, Depth, Dust, Dusting, Frame, Light, Weather};
pub use backdrop::Backdrop;
pub use dressing::{goal_sticker, keepsake_of, project_sticker, Lively, Neighbour, SecondIgloo};
pub use ground::{Built, Growth};
pub use layout::{depth, Group, Layout, Place};
pub use light::Lights;
pub use marker::{marker_rect, paint_marker, Mark};
pub use palette::Palette;
pub use places::{goal, project, spot, HOME, LANTERN, OLDER_BUDDY, PAL, PATH_LAMPS, SECOND_IGLOO};
pub use plate::{plate, Placed, Plate, PLATE_NAME};
pub use plots::{Plot, MOST_PLOTS};
pub use stand::{Shown, Stage};

static SCENERY: AtomicU8 = AtomicU8::new(Scenery::Sunset as u8);

/// What Home's village lies in from now on.
pub fn set_scenery(scenery: Scenery) {
    SCENERY.store(scenery as u8, Ordering::Relaxed);
}

pub fn scenery() -> Scenery {
    Scenery::ALL.get(usize::from(SCENERY.load(Ordering::Relaxed))).copied().unwrap_or_default()
}

/// Where the moon hangs, in map units.
pub fn moon(layout: &Layout) -> eframe::egui::Pos2 {
    ground::aurora::moon(scenery(), layout.map.x)
}

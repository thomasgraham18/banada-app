//! Where the village's own things stand: the group's projects and goals, and
//! what belongs to the player's igloo and sky. The yard's places for bought
//! things are `spots`; the friends' are `plots`.

use banada_core::village::{Goal, Project};
use eframe::egui::{pos2, Pos2};

use super::{
    layout::{Group, Layout, Place},
    spots::Spot,
};

const fn village(x: f32, y: f32, width: f32) -> Place {
    Place::new(Group::Village, x, y, width)
}

const fn yard(x: f32, y: f32, width: f32) -> Place {
    Place::new(Group::Yard, x, y, width)
}

pub fn project(project: Project) -> Place {
    match project {
        Project::GreatSpruce => village(1790.0, 812.0, 400.0),
        Project::Wish => village(2172.0, 1120.0, 280.0),
        Project::Arch => village(1790.0, 1240.0, 430.0),
        Project::Bandstand => village(1410.0, 915.0, 350.0),
        Project::Bell => village(2150.0, 875.0, 290.0),
        Project::Walrus => village(2305.0, 975.0, 205.0),
    }
}

pub fn goal(goal: Goal) -> Place {
    match goal {
        Goal::Lighthouse => Place::new(Group::Shore, 3130.0, 628.0, 430.0),
        Goal::LongTable => Place::new(Group::Table, 1385.0, 1200.0, 370.0),
        Goal::Harbour => Place::new(Group::Shore, 2985.0, 965.0, 560.0),
    }
}

/// The player's igloo, the Sleepy Bear.
pub const HOME: Place = yard(640.0, 1025.0, 660.0);
/// Where the player's buddy stands, beside it. A buddy's place has how tall it
/// is for its width.
pub const PAL: Place = yard(968.0, 1085.0, 270.0);
/// Where the village's one lantern burns when nobody is being waited for, on
/// the square. Its width is how tall who could stand under it is.
pub const LANTERN: Place = village(1880.0, 905.0, 190.0);
/// The igloo older buddies live in.
pub const SECOND_IGLOO: Place = yard(318.0, 868.0, 330.0);
/// Where one of those buddies stands.
pub const OLDER_BUDDY: Place = yard(222.0, 912.0, 125.0);
/// The bit of path before the player's door with a lamp at each side of it.
pub const PATH_LAMPS: Place = yard(612.0, 1118.0, 290.0);

/// A place in the yard for something bought.
pub fn spot(spot: Spot) -> Place {
    let (x, y) = spot.at();
    yard(x, y, spot.width())
}

impl Layout {
    /// The top of the kite, whose picture is `KITE_WIDTH` wide, in map units.
    pub fn kite_at(&self) -> Pos2 {
        // Among many friends it gives up its corner to the far plots.
        let crowd = self.crowded() && self.aspect > 1.5;
        let right = if crowd && self.aspect < 2.1 { 205.0 } else { 0.0 };
        // The thirteenth has the last of them, right where it would hang.
        let right = if self.plots.len() > 12 { right + 100.0 } else { right };
        let up = if crowd { 60.0 } else { 0.0 };
        self.in_map(Group::Yard, (self.kite.x + right).round(), (self.kite.y - up).round() - 60.0)
    }

    /// The top middle of the balloon, in map units. It and the terns are only
    /// out while the sky isn't crowded.
    pub fn balloon_at(&self) -> Pos2 {
        pos2(self.map.x * 0.6, 70.0)
    }

    /// The top middle of each tern, in map units.
    pub fn terns_at(&self) -> [Pos2; 3] {
        let right = self.offset(Group::Village).x * 0.8;
        [(1330.0, 300.0), (1385.0, 280.0), (1440.0, 292.0)].map(|(x, y)| pos2(x + right, y + self.lift))
    }
}

/// Where the crescent moon's middle is, in map units.
pub const MOON: Pos2 = pos2(1090.0, 205.0);

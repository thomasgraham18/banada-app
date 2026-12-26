//! The places in the player's own yard on Home, in the village's own units
//! (`scene::layout` turns them into the screen's). A thing keeps its own width
//! wherever it stands; how large it is drawn comes only from how near it is.

use serde::{Deserialize, Serialize};

/// How much room a place has, and how much a thing needs.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum Room {
    Small,
    Medium,
    Large,
    /// Only the rink's own place on the pond.
    Rink,
}

macro_rules! spots {
    ($($spot:ident = $x:literal, $y:literal, $width:literal, $room:ident;)+) => {
        /// A place in the yard. Its word is saved: never rename one.
        #[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Serialize, Deserialize)]
        #[serde(rename_all = "snake_case")]
        pub enum Spot { $($spot),+ }

        impl Spot {
            pub const ALL: &'static [Spot] = &[$(Spot::$spot),+];

            /// Where the foot of what stands here is, in the yard's units.
            pub fn at(self) -> (f32, f32) {
                match self { $(Spot::$spot => ($x, $y)),+ }
            }

            /// How wide the thing this place is named after is, where the
            /// scale is 1. The free places have the width of a usual thing.
            pub fn width(self) -> f32 {
                match self { $(Spot::$spot => $width),+ }
            }

            pub fn room(self) -> Room {
                match self { $(Spot::$spot => Room::$room),+ }
            }
        }
    };
}

spots! {
    Spruce = 100.0, 858.0, 235.0, Large;
    FishRack = 125.0, 1062.0, 230.0, Large;
    Snowman = 1295.0, 1185.0, 180.0, Medium;
    Stones = 70.0, 1205.0, 150.0, Small;
    Sled = 745.0, 1212.0, 190.0, Medium;
    Chair = 235.0, 1212.0, 175.0, Medium;
    Campfire = 425.0, 1190.0, 180.0, Medium;
    Snowdrops = 1000.0, 1230.0, 130.0, Small;
    SnowLantern = 95.0, 1385.0, 175.0, Medium;
    Mailbox = 1135.0, 1178.0, 135.0, Small;
    Flag = 1150.0, 1000.0, 150.0, Small;
    Fort = 1200.0, 1412.0, 265.0, Large;
    IceRink = 465.0, 1428.0, 440.0, Rink;
    FishingHole = 890.0, 1428.0, 250.0, Large;
    // Kept free, for what the owner adds to the Snow Market.
    Free1 = 1290.0, 975.0, 165.0, Medium;
    Free2 = 1415.0, 985.0, 150.0, Small;
    Free3 = 1430.0, 1275.0, 150.0, Small;
    Free4 = 588.0, 1222.0, 150.0, Small;
    Free5 = 1395.0, 1362.0, 150.0, Small;
    Free6 = 1395.0, 1190.0, 150.0, Small;
}

impl Spot {
    /// In the order they are filled.
    pub const FREE: [Spot; 6] = [Spot::Free1, Spot::Free2, Spot::Free3, Spot::Free4, Spot::Free5, Spot::Free6];

    pub fn is_free(self) -> bool {
        Self::FREE.contains(&self)
    }

    /// Does what belongs at `home` also fit here?
    pub fn holds(self, home: Spot) -> bool {
        home.room() <= self.room()
    }
}

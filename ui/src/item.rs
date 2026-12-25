//! What the Snow Market sells. The drawings are in `igloo_art`; prices and
//! rules are the client's (`games::market`).

use serde::{Deserialize, Serialize};

macro_rules! items {
    ($($variant:ident = $label:literal;)+) => {
        /// Bought with shells, never needed for anything.
        #[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Serialize, Deserialize)]
        #[serde(rename_all = "snake_case")]
        pub enum Item { $($variant),+ }

        impl Item {
            pub const ALL: &'static [Item] = &[$(Item::$variant),+];

            pub fn label(self) -> &'static str {
                match self { $(Item::$variant => $label),+ }
            }
        }
    };
}

items! {
    AuroraScarf = "Aurora scarf";
    Earmuffs = "Earmuffs";
    SnowShades = "Snow shades";
    BowTie = "Bow tie";
    Sled = "Little sled";
    Snowman = "Tiny snowman";
    StringLights = "String lights";
    LanternRow = "Paper lanterns";
    AuroraLights = "Aurora lights";
    IcicleLights = "Icicle lights";
    PathLamps = "Path lamps";
    FishingHole = "Fishing hole";
    FloeColours = "Floe colours";
    CardBacks = "Card backs";
    RunTrail = "Snow Run trail";
    TagFrame = "Neon name tag";
    // The monthly things (`Item::arrives`).
    PaperStar = "Paper star";
    IceRink = "Little ice rink";
    Mailbox = "Snow mailbox";
    Kite = "Kite";
    Snowdrops = "Snowdrops";
    Campfire = "Campfire";
    IceChips = "Ice chips";
    // Frames for the buddy's name (`tag_frame`).
    FrameTactical = "Tactical name tag";
    FrameNightOps = "Night Ops name tag";
    FrameCampfire = "Campfire Nights name tag";
    FrameEightBit = "8-Bit name tag";
    FrameNightDrive = "Night Drive name tag";
    FrameDragon = "Dragon Keep name tag";
    FrameHighRoller = "High Roller name tag";
    FrameBuddyCourt = "Buddy Court name tag";
    FrameKraken = "Under the Kraken name tag";
    FrameAurora = "Aurora name tag";
    FrameIce = "Ice Blocks name tag";
    FrameSnow = "Snow Block name tag";
}

impl Item {
    /// Lights over the igloo's dome: one set at a time.
    pub fn is_dome_light(self) -> bool {
        matches!(self, Item::StringLights | Item::LanternRow | Item::AuroraLights | Item::IcicleLights)
    }

    /// A frame around the buddy's name: one at a time.
    pub fn is_frame(self) -> bool {
        self == Item::TagFrame || crate::tag_frame::ALL.contains(&self)
    }

    /// Something the buddy wears.
    pub fn is_worn(self) -> bool {
        matches!(self, Item::AuroraScarf | Item::Earmuffs | Item::SnowShades | Item::BowTie)
    }

    /// The year and month the Snow Market first has it; `None`: from the start.
    pub fn arrives(self) -> Option<(u16, u8)> {
        match self {
            Item::PaperStar => Some((2026, 12)),
            Item::IceRink => Some((2027, 1)),
            Item::Mailbox => Some((2027, 2)),
            Item::Kite => Some((2027, 3)),
            Item::Snowdrops => Some((2027, 4)),
            Item::Campfire => Some((2027, 5)),
            _ => None,
        }
    }

    /// It takes one of the places on the ground by the igloo.
    pub fn on_the_ground(self) -> bool {
        matches!(self, Item::FishingHole | Item::Snowman | Item::Sled | Item::IceRink | Item::Mailbox | Item::Snowdrops | Item::Campfire)
    }
}

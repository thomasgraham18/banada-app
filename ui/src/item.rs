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
    TagFrame = "Name tag frame";
}

impl Item {
    /// Lights over the igloo's dome: one set at a time.
    pub fn is_dome_light(self) -> bool {
        matches!(self, Item::StringLights | Item::LanternRow | Item::AuroraLights | Item::IcicleLights)
    }

    /// Something the buddy wears.
    pub fn is_worn(self) -> bool {
        matches!(self, Item::AuroraScarf | Item::Earmuffs | Item::SnowShades | Item::BowTie)
    }
}

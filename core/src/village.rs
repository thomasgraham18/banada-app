//! The village decorations friends buy with shells: which there are, shared by
//! everything that names them. Cosmetic only: none gives growth, shells or any
//! advantage. The words are the drawings' keys and what files hold.

use serde::{Deserialize, Serialize};

/// An enum whose variants each have a fixed word (also in files) and a name.
macro_rules! things {
    ($(#[$doc:meta])* $name:ident: $($variant:ident = $word:literal, $label:literal;)+) => {
        $(#[$doc])*
        #[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Serialize, Deserialize)]
        pub enum $name {
            $(#[serde(rename = $word)] $variant,)+
        }

        impl $name {
            pub const ALL: &'static [$name] = &[$($name::$variant),+];

            /// The word used in files.
            pub fn word(self) -> &'static str {
                match self {
                    $($name::$variant => $word,)+
                }
            }

            pub fn label(self) -> &'static str {
                match self {
                    $($name::$variant => $label,)+
                }
            }
        }
    };
}

things! {
    /// Bought once, and set out or put away.
    Decor:
    Flag = "flag", "Door flag";
    Spruce = "spruce", "Little spruce";
    SnowLantern = "snowlantern", "Snow lantern";
    Chimney = "chimney", "Stovepipe";
    Vane = "vane", "Fish vane";
    Stones = "stones", "Stone stack";
    Chair = "chair", "Deck chair";
    FishRack = "fishrack", "Fish rack";
    Window = "window", "Ice window";
    Fort = "fort", "Snow fort";
    Moon = "moon", "Crescent moon";
    Snowfall = "snowfall", "Soft snowfall";
    Balloon = "balloon", "Passing balloon";
    Terns = "terns", "Line of terns";
    Boardwalk = "boardwalk", "Boardwalk";
    Paws = "paws", "Paw trail";
    Bunting = "bunting", "Bunting";
}

/// Where a decoration goes.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Place {
    /// Beside the owner's little igloo; friends see it too.
    Spot,
    /// Over the village, on the owner's screen only.
    Sky,
    /// The ground line, on the owner's screen only. One at a time.
    Path,
}

/// The most things out at a spot.
pub const SPOT_MOST: usize = 2;

impl Decor {
    pub fn place(self) -> Place {
        use Decor::*;
        match self {
            Flag | Spruce | SnowLantern | Chimney | Vane | Stones | Chair | FishRack | Window | Fort => Place::Spot,
            Moon | Snowfall | Balloon | Terns => Place::Sky,
            Boardwalk | Paws | Bunting => Place::Path,
        }
    }

    /// Drawn on the little igloo rather than beside it.
    pub fn on_igloo(self) -> bool {
        matches!(self, Decor::Chimney | Decor::Vane | Decor::Window)
    }
}

things! {
    /// Built once for the whole village, from one pot everybody chips into.
    Project:
    Arch = "arch", "Village gate";
    GreatSpruce = "greatspruce", "The great spruce";
    Bell = "bell", "Village bell";
    Bandstand = "bandstand", "Bandstand";
    Walrus = "walrus", "Snow Walrus";
    Wish = "wish", "Wishing hole";
}

impl Project {
    /// Shells it takes.
    pub fn pot(self) -> u32 {
        match self {
            Project::Arch => 2000,
            Project::GreatSpruce => 4000,
            Project::Bell => 3000,
            Project::Bandstand => 3500,
            Project::Walrus => 2500,
            Project::Wish => 1500,
        }
    }
}

things! {
    /// Used once, and gone by morning.
    Once:
    Firework = "firework", "Firework";
    SkyLantern = "skylantern", "Sky lantern";
    Sparkler = "sparkler", "Sparkler";
    Cocoa = "cocoa", "Round of cocoa";
}

impl Once {
    pub fn price(self) -> u32 {
        match self {
            Once::Firework => 40,
            Once::SkyLantern => 60,
            Once::Sparkler => 20,
            Once::Cocoa => 80,
        }
    }

    /// The most times in a day.
    pub fn a_day(self) -> u8 {
        match self {
            Once::Firework | Once::Sparkler => 3,
            Once::SkyLantern | Once::Cocoa => 1,
        }
    }
}

/// What someone says is out at their spot, cut down to what can be: known
/// spot things, none twice, at most two.
pub fn clean_spot(words: Vec<String>) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for word in words {
        let known = Decor::ALL.iter().any(|d| d.place() == Place::Spot && d.word() == word);
        if known && !out.contains(&word) && out.len() < SPOT_MOST {
            out.push(word);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn there_are_twenty_seven_and_each_word_is_its_own() {
        let mut words: Vec<&str> = Decor::ALL.iter().map(|d| d.word()).collect();
        words.extend(Project::ALL.iter().map(|p| p.word()));
        words.extend(Once::ALL.iter().map(|o| o.word()));
        assert_eq!((Decor::ALL.len(), Project::ALL.len(), Once::ALL.len()), (17, 6, 4));
        words.sort_unstable();
        words.dedup();
        assert_eq!(words.len(), 27);
        for d in Decor::ALL {
            assert_eq!(serde_json::to_string(d).unwrap(), format!("\"{}\"", d.word()));
        }
        assert_eq!(serde_json::to_string(&Project::GreatSpruce).unwrap(), "\"greatspruce\"");
        assert_eq!(Decor::ALL.iter().filter(|d| d.place() == Place::Spot).count(), 10);
    }

    #[test]
    fn a_spot_holds_two_known_things() {
        let words = |w: &[&str]| w.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert_eq!(clean_spot(words(&["moon", "flag", "flag", "jetpack", "fort", "chair"])), words(&["flag", "fort"]));
        assert!(clean_spot(Vec::new()).is_empty());
    }
}

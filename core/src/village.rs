//! The village decorations friends buy with shells: which there are, shared by
//! everything that names them. Cosmetic only: none gives growth, shells or any
//! advantage. The words are the drawings' keys and what files hold.
//!
//! The site's part is here too: `POST /village` (`Ask`, `Reply`) for what
//! spends shells, and the village block of the lineup's answer (`News`).

use std::collections::BTreeMap;

use serde::{de::DeserializeOwned, Deserialize, Deserializer, Serialize};

use crate::shells::Shells;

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

things! {
    /// A building the whole group raises together, one at a time, picked by
    /// the owner. No deadline and no way to fail.
    Goal:
    Lighthouse = "lighthouse", "Isla's lighthouse";
    LongTable = "longtable", "The long table";
    Harbour = "harbour", "The old harbour";
}

/// The most shares one friend can give one goal.
pub const SHARES_EACH: u8 = 10;
/// Shares a goal takes for every friend who opened Banada lately.
pub const SHARES_PER_FRIEND: u32 = 5;
/// "Lately": within this many seconds.
pub const ACTIVE_SECS: u64 = 14 * 24 * 60 * 60;

/// The shares a goal takes while `active` friends are around.
pub fn goal_size(active: usize) -> u32 {
    u32::try_from(active.max(1)).unwrap_or(u32::MAX).saturating_mul(SHARES_PER_FRIEND)
}

/// The goal of this word.
pub fn goal(word: &str) -> Option<Goal> {
    Goal::ALL.iter().copied().find(|g| g.word() == word)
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

// ---------------------------------------------------------------- Wire ---

/// The longest `POST /village` body.
pub const MAX_BYTES: usize = 1024;
/// The longest there can be until a sender's midnight (`Ask::ends_in`).
pub const MOST_ENDS_IN: u32 = 90_000;

/// The least a chip is, unless the pot needs less.
pub const CHIP_LEAST: u32 = 10;

/// What Home's village lies in. The owner picks one for everybody, on the page
/// on their own PC.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Scenery {
    /// A bay under a sun that never quite sets.
    #[default]
    Sunset,
    Mountains,
    /// A canyon of ice with a frozen waterfall.
    Waterfall,
}

impl Scenery {
    pub const ALL: [Scenery; 3] = [Scenery::Sunset, Scenery::Mountains, Scenery::Waterfall];

    pub fn word(self) -> &'static str {
        match self {
            Scenery::Sunset => "sunset",
            Scenery::Mountains => "mountains",
            Scenery::Waterfall => "waterfall",
        }
    }

    pub fn of_word(word: &str) -> Option<Scenery> {
        Scenery::ALL.into_iter().find(|s| s.word() == word)
    }
}

/// The project of this word.
pub fn project(word: &str) -> Option<Project> {
    Project::ALL.iter().copied().find(|p| p.word() == word)
}

/// The thing of this word.
pub fn once(word: &str) -> Option<Once> {
    Once::ALL.iter().copied().find(|o| o.word() == word)
}

/// The id of one asking: `p` and 32 lowercase hex digits.
pub fn is_ask_id(id: &str) -> bool {
    id.len() == 33 && id.starts_with('p') && id[1..].bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Act {
    /// A use-once thing.
    Use,
    /// Shells into a project's pot.
    Chip,
    /// One share of the goal being raised. The price is the sender's own
    /// (a day of their village), so the site counts shares, not shells:
    /// `Reply::taken` is 1 if the share counted (spend all of it), else 0
    /// (give all of it back).
    Share,
}

/// `POST /village`.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub struct Ask {
    pub id: String,
    pub act: Act,
    /// The word of a `Once` or a `Project`.
    pub thing: String,
    pub shells: Shells,
    /// Seconds to the sender's midnight.
    #[serde(default)]
    pub ends_in: u32,
    /// Not a purchase: "what became of this id?" The site says what it took,
    /// or takes nothing for it ever after.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub void: bool,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Word {
    Ok,
    /// Enough for today.
    Already,
    No,
    /// The pot has all it needs.
    Full,
    /// Voided: nothing was or will be taken.
    Void,
    /// A word a newer site added: `taken` still counts.
    #[serde(other)]
    Unknown,
}

/// The site's answer to `POST /village`.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub struct Reply {
    pub word: Word,
    #[serde(default)]
    pub taken: u32,
    #[serde(default, skip_serializing_if = "Option::is_none", deserialize_with = "if_readable")]
    pub village: Option<News>,
}

/// A village block too new to be read is none: what was `taken` still settles.
fn if_readable<'de, T: DeserializeOwned, D: Deserializer<'de>>(d: D) -> Result<Option<T>, D::Error> {
    Ok(serde_json::from_value(serde_json::Value::deserialize(d)?).ok())
}

/// A project's pot: what is in it and who chipped in. Never who gave what.
#[derive(Clone, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
pub struct Pot {
    #[serde(default, rename = "in")]
    pub put: u32,
    #[serde(default)]
    pub names: Vec<String>,
}

/// The goal being raised, as one friend sees it. Who gave, never how much.
#[derive(Clone, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct GoalNews {
    /// A `Goal`'s word (a newer site may have others).
    pub goal: String,
    pub given: u32,
    pub needed: u32,
    /// First names, in the order they first gave.
    pub names: Vec<String>,
    /// The shares the asker has given.
    pub mine: u8,
}

/// A goal that was finished. It stands in everyone's village.
#[derive(Clone, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Raised {
    pub goal: String,
    /// The asker gave, so has its keepsake.
    pub mine: bool,
}

/// A use-once thing out in the village now.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub struct Out {
    pub id: String,
    pub thing: Once,
    /// Who sent it, by lineup key.
    pub by: String,
    /// Seconds it stays, from this answer.
    pub left: u32,
}

/// The village as the site has it, for one friend.
#[derive(Clone, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct News {
    /// The site can't read its village: nothing can be bought.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub closed: bool,
    pub pots: BTreeMap<String, Pot>,
    #[serde(deserialize_with = "readable")]
    pub built: Vec<Project>,
    #[serde(deserialize_with = "readable")]
    pub out: Vec<Out>,
    /// How many of each use-once thing the asker has left today.
    pub left: BTreeMap<String, u8>,
    #[serde(skip_serializing_if = "Option::is_none", deserialize_with = "if_readable")]
    pub goal: Option<GoalNews>,
    #[serde(deserialize_with = "readable")]
    pub raised: Vec<Raised>,
    /// None from a site from before there was a choice, or of one this app
    /// doesn't know: it keeps the one it has.
    #[serde(skip_serializing_if = "Option::is_none", deserialize_with = "if_readable")]
    pub scenery: Option<Scenery>,
}

/// A list without the things a newer site added.
fn readable<'de, T: DeserializeOwned, D: Deserializer<'de>>(d: D) -> Result<Vec<T>, D::Error> {
    Ok(Vec::<serde_json::Value>::deserialize(d)?.into_iter().filter_map(|v| serde_json::from_value(v).ok()).collect())
}

/// The village block of a lineup answer. `None`: a site from before the
/// village (or one too new to be read), which takes no shells.
pub fn parse_village(answer: &[u8]) -> Option<News> {
    let mut answer: serde_json::Value = serde_json::from_slice(answer).ok()?;
    serde_json::from_value(answer.get_mut("village")?.take()).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_answer_with_a_readable_taken_always_reads() {
        let reply: Reply = serde_json::from_str(r#"{"word":"ok","taken":5,"village":{"left":{"x":300}}}"#).unwrap();
        assert_eq!((reply.word, reply.taken, reply.village), (Word::Ok, 5, None));
        let reply: Reply = serde_json::from_str(r#"{"word":"later","taken":5}"#).unwrap();
        assert_eq!((reply.word, reply.taken), (Word::Unknown, 5));
    }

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
    fn the_wire_reads_what_it_knows() {
        let ask = Ask { id: format!("p{}", "0a".repeat(16)), act: Act::Use, thing: "firework".into(), shells: 40u32.into(), ends_in: 5, void: false };
        let text = serde_json::to_string(&ask).unwrap();
        assert!(is_ask_id(&ask.id) && !text.contains("void") && text.contains("\"act\":\"use\""), "{text}");
        assert_eq!(serde_json::from_str::<Ask>(&text).unwrap(), ask);
        assert!(!is_ask_id("p12") && !is_ask_id(&format!("v{}", "0a".repeat(16))));
        // An old site's answer has no village; a newer one's new things are left out.
        assert_eq!(parse_village(br#"{"friends": []}"#), None);
        assert!(parse_village(br#"{"village": {"closed": true}}"#).unwrap().closed);
        let newer = br#"{"friends": [], "village": {"new": 1, "built": ["bell", "moat"], "pots": {"bell": {"in": 5, "names": ["Sam"]}},
            "out": [{"id": "p1", "thing": "confetti", "by": "k", "left": 3}, {"id": "p2", "thing": "cocoa", "by": "k", "left": 3, "more": 2}], "left": {"cocoa": 0}}}"#;
        let news = parse_village(newer).unwrap();
        assert_eq!((news.built.as_slice(), news.out.len(), news.out[0].thing), ([Project::Bell].as_slice(), 1, Once::Cocoa));
        assert_eq!((news.pots["bell"].put, news.left["cocoa"]), (5, 0));
    }

    #[test]
    fn a_scenery_is_its_word_and_a_newer_one_is_none() {
        for s in Scenery::ALL {
            assert_eq!(serde_json::to_string(&s).unwrap(), format!("\"{}\"", s.word()));
            assert_eq!(Scenery::of_word(s.word()), Some(s));
        }
        assert_eq!(parse_village(br#"{"village": {"scenery": "waterfall"}}"#).unwrap().scenery, Some(Scenery::Waterfall));
        assert_eq!(parse_village(br#"{"village": {"scenery": "volcano", "built": ["bell"]}}"#).unwrap().built, [Project::Bell]);
        assert_eq!(parse_village(br#"{"village": {"scenery": "volcano"}}"#).unwrap().scenery, None);
    }

    #[test]
    fn a_spot_holds_two_known_things() {
        let words = |w: &[&str]| w.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert_eq!(clean_spot(words(&["moon", "flag", "flag", "jetpack", "fort", "chair"])), words(&["flag", "fort"]));
        assert!(clean_spot(Vec::new()).is_empty());
    }
}

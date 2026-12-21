//! Banada buddies: which arctic animal a friend gets, and how it grows.
//!
//! The mix (species, glow, accent, temper, aurora) is worked out from the
//! install id, so it never changes, works offline and needs no account. The
//! owner can hand-pick a friend's buddy instead: the pick travels in the
//! signed pack list (`Catalog::buddies`), filed under a hash of the install
//! id. The id itself works like a password (see `identity`), so it must
//! never be written into a file other friends can read.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

/// An enum whose values have a stable word in files and a name on screen.
macro_rules! traits {
    ($(#[$doc:meta])* $name:ident { $($variant:ident = $word:literal, $label:literal;)+ }) => {
        $(#[$doc])*
        #[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Serialize, Deserialize)]
        #[serde(rename_all = "snake_case")]
        pub enum $name { $($variant),+ }

        impl $name {
            pub const ALL: &'static [$name] = &[$($name::$variant),+];

            /// The word used in files.
            pub fn word(self) -> &'static str {
                match self { $($name::$variant => $word),+ }
            }

            /// What people read.
            pub fn label(self) -> &'static str {
                match self { $($name::$variant => $label),+ }
            }
        }
    };
}

traits! {
    Species {
        Puffin = "puffin", "Puffin";
        Fox = "fox", "Arctic fox";
        Seal = "seal", "Seal";
        Owl = "owl", "Snowy owl";
        Narwhal = "narwhal", "Narwhal";
        Penguin = "penguin", "Penguin";
        Bear = "bear", "Polar bear cub";
        Hare = "hare", "Snow hare";
    }
}

traits! {
    /// A line colour: the buddy's glow, and the second one for beak, nose and feet.
    Glow {
        Cyan = "cyan", "Cyan";
        Mint = "mint", "Mint";
        Amber = "amber", "Amber";
        Violet = "violet", "Violet";
    }
}

traits! {
    /// How it talks.
    Temper {
        Sleepy = "sleepy", "Sleepy";
        Nosy = "nosy", "Nosy";
        Brave = "brave", "Brave";
        Chatty = "chatty", "Chatty";
        Gremlin = "gremlin", "Gremlin";
    }
}

/// Everything that makes one buddy that buddy.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Serialize, Deserialize)]
pub struct Buddy {
    pub species: Species,
    pub glow: Glow,
    /// The second colour, never the same as `glow` in a natural one.
    pub accent: Glow,
    pub temper: Temper,
    /// About 1 in 20: a two-colour shimmer. Only looks.
    #[serde(default)]
    pub aurora: bool,
}

/// One in this many hatches with an aurora.
const AURORA_ONE_IN: usize = 20;

fn digest(purpose: &str, install_id: &str) -> [u8; 32] {
    Sha256::digest(format!("{purpose}:{install_id}").as_bytes()).into()
}

impl Buddy {
    /// The buddy that belongs to an install id. Changing anything here swaps
    /// every friend's buddy, so don't (the tests hold it still).
    pub fn of(install_id: &str) -> Buddy {
        let d = digest("banada-buddy", install_id);
        // Two bytes per choice: the slight lean of `%` is then far too small to see.
        let pick = |i: usize, n: usize| usize::from(u16::from_be_bytes([d[2 * i], d[2 * i + 1]])) % n;
        let glow = Glow::ALL[pick(1, Glow::ALL.len())];
        let others: Vec<Glow> = Glow::ALL.iter().copied().filter(|g| *g != glow).collect();
        Buddy {
            species: Species::ALL[pick(0, Species::ALL.len())],
            glow,
            accent: others[pick(2, others.len())],
            temper: Temper::ALL[pick(3, Temper::ALL.len())],
            aurora: pick(4, AURORA_ONE_IN) == 0,
        }
    }

    /// A name to start from in the "Name your buddy" field.
    pub fn suggested_name(install_id: &str) -> &'static str {
        const NAMES: [&str; 24] = [
            "Biscuit", "Pixel", "Moose", "Bolt", "Pebble", "Waffle", "Mochi", "Noodle", "Pickle", "Toast", "Nugget",
            "Comet", "Sprout", "Button", "Marble", "Tofu", "Radish", "Pepper", "Crumpet", "Fidget", "Olive", "Dumpling",
            "Ziggy", "Maple",
        ];
        NAMES[usize::from(digest("banada-buddy-name", install_id)[0]) % NAMES.len()]
    }
}

/// Buddies the owner picked by hand, by `pick_key`.
pub type Picks = BTreeMap<String, Buddy>;

/// The name an install id goes by in the pack list: a hash, so nobody
/// reading the list learns the id.
pub fn pick_key(install_id: &str) -> String {
    digest("banada-buddy-pick", install_id)[..16].iter().map(|b| format!("{b:02x}")).collect()
}

/// Picks from a pack list. One this version can't read (a species it doesn't
/// know yet) is left out, instead of the whole list failing.
pub fn lenient_picks<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Picks, D::Error> {
    let serde_json::Value::Object(raw) = serde_json::Value::deserialize(d)? else { return Ok(Picks::new()) };
    Ok(raw.into_iter().filter_map(|(k, v)| Some((k, serde_json::from_value(v).ok()?))).collect())
}

/// Longest buddy name, so it fits its button and the sidebar.
pub const NAME_CHARS: usize = 14;

/// What an app tells the site about its buddy, for the friends' lineup
/// (`POST /buddies`). Only for show: nothing is ever decided from it.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub struct Card {
    pub name: String,
    #[serde(flatten)]
    pub buddy: Buddy,
    /// Days Banada was opened (its stage).
    pub days: u32,
    /// The hat it wears, by its word.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hat: Option<String>,
    /// Best Snow Run score, in metres.
    #[serde(default)]
    pub best: u32,
}

/// The `POST /buddies` body. Without a card (usage is off in Settings) the
/// friend is left out of the lineup.
#[derive(Clone, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
pub struct CardPost {
    #[serde(default)]
    pub card: Option<Card>,
}

/// One buddy in the lineup, as the site sends it to approved friends.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub struct Friend {
    /// `pick_key` of the install id: tells friends apart without giving the
    /// id away.
    pub key: String,
    /// The first name the owner gave this friend ("" if none).
    #[serde(default)]
    pub owner: String,
    #[serde(flatten)]
    pub card: Card,
    /// Has Banada open right now.
    #[serde(default)]
    pub here: bool,
}

/// The site's answer to `POST /buddies`. A friend this version can't read
/// (a species it doesn't know yet) is left out.
pub fn parse_lineup(bytes: &[u8]) -> Option<Vec<Friend>> {
    let mut answer: serde_json::Value = serde_json::from_slice(bytes).ok()?;
    let serde_json::Value::Array(friends) = answer.get_mut("friends")?.take() else { return None };
    Some(friends.into_iter().filter_map(|f| serde_json::from_value(f).ok()).collect())
}

/// Same buddy, older. It counts the days Banada was opened, so it can only
/// go forward.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum Stage {
    Hatchling,
    Fledgling,
    Grown,
    Elder,
}

impl Stage {
    pub const ALL: [Stage; 4] = [Stage::Hatchling, Stage::Fledgling, Stage::Grown, Stage::Elder];

    /// Days Banada was opened when this stage begins.
    pub fn from_day(self) -> u32 {
        match self {
            Stage::Hatchling => 0,
            Stage::Fledgling => 20,
            Stage::Grown => 90,
            Stage::Elder => 250,
        }
    }

    pub fn of(days_opened: u32) -> Stage {
        Stage::ALL.into_iter().rev().find(|s| days_opened >= s.from_day()).unwrap_or(Stage::Hatchling)
    }

    pub fn label(self) -> &'static str {
        match self {
            Stage::Hatchling => "Hatchling",
            Stage::Fledgling => "Fledgling",
            Stage::Grown => "Grown",
            Stage::Elder => "Elder",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    fn ids(n: u32) -> impl Iterator<Item = String> {
        (0..n).map(|i| format!("{i:032x}"))
    }

    #[test]
    fn a_buddy_never_changes() {
        // Fixed examples: if this fails, every friend's buddy would be swapped.
        let words = |id: &str| {
            let b = Buddy::of(id);
            format!("{} {} {} {} {}", b.species.word(), b.glow.word(), b.accent.word(), b.temper.word(), b.aurora)
        };
        assert_eq!(
            [words("0123456789abcdef0123456789abcdef"), words("00000000000000000000000000000001")],
            ["puffin cyan mint chatty false", "owl violet cyan brave false"]
        );
    }

    #[test]
    fn every_kind_turns_up_and_auroras_are_rare() {
        let all: Vec<Buddy> = ids(4000).map(|id| Buddy::of(&id)).collect();
        assert_eq!(all.iter().map(|b| b.species).collect::<HashSet<_>>().len(), 8);
        assert_eq!(all.iter().map(|b| b.temper).collect::<HashSet<_>>().len(), 5);
        assert_eq!(all.iter().map(|b| (b.glow, b.accent)).collect::<HashSet<_>>().len(), 12);
        assert!(all.iter().all(|b| b.glow != b.accent));
        let auroras = all.iter().filter(|b| b.aurora).count();
        assert!((130..=270).contains(&auroras), "{auroras} of 4000");
    }

    #[test]
    fn growing_up_takes_its_time() {
        use Stage::*;
        assert_eq!([0, 19, 20, 89].map(Stage::of), [Hatchling, Hatchling, Fledgling, Fledgling]);
        assert_eq!([90, 249, 250, 9999].map(Stage::of), [Grown, Grown, Elder, Elder]);
    }

    #[test]
    fn a_pick_hides_the_install_id_and_unknown_ones_are_skipped() {
        let id = "0123456789abcdef0123456789abcdef";
        let key = pick_key(id);
        assert_eq!(key.len(), 32);
        assert_ne!(key, id);
        let list = r#"{"schema_version":1,"entries":[],"buddies":{
            "a":{"species":"fox","glow":"mint","accent":"amber","temper":"nosy"},"b":{"species":"yeti"}}}"#;
        let c = crate::catalog::Catalog::parse(list.as_bytes()).unwrap();
        assert_eq!(c.buddies.len(), 1);
        assert_eq!(c.buddies["a"].species, Species::Fox);
        assert!(!c.buddies["a"].aurora);
        // Left out when empty, so other pack lists stay byte-identical.
        let plain = crate::catalog::Catalog::parse(br#"{"schema_version":1,"entries":[]}"#).unwrap();
        assert!(!serde_json::to_string(&plain).unwrap().contains("buddies"));
    }

    #[test]
    fn a_lineup_skips_friends_it_cannot_read() {
        let card = Card { name: "Pixel".into(), buddy: Buddy::of("x"), days: 21, hat: Some("toque".into()), best: 1980 };
        let friend = Friend { key: pick_key("x"), owner: "Sam".into(), card, here: true };
        let mut yeti = serde_json::to_value(&friend).unwrap();
        yeti["species"] = "yeti".into();
        let answer = serde_json::json!({ "friends": [friend, yeti] }).to_string();
        assert_eq!(parse_lineup(answer.as_bytes()), Some(vec![friend]));
        assert_eq!(parse_lineup(b"ok"), None);
    }

    #[test]
    fn words_match_what_is_written() {
        assert!(Species::ALL.iter().all(|s| serde_json::to_value(s).unwrap() == s.word()));
        assert!(Temper::ALL.iter().all(|t| serde_json::to_value(t).unwrap() == t.word()));
        assert!(Glow::ALL.iter().all(|g| serde_json::to_value(g).unwrap() == g.word()));
    }
}

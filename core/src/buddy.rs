//! Banada buddies: which arctic animal a friend gets, and how it grows.
//!
//! The mix (species, glow, accent, temper) is worked out from the install id,
//! tilted by the first meeting's answers (`quiz`), so it works offline and needs
//! no account. Every buddy also has an aura of its own (`aura`). The
//! owner can hand-pick a friend's buddy instead: the pick travels in the
//! signed pack list (`Catalog::buddies`), filed under a hash of the install
//! id. The id itself works like a password (see `identity`), so it must
//! never be written into a file other friends can read.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::{
    shells::{ShellChange, Shells},
    aura::Aura,
    ranks::{Branch, Envelope},
    pc_card::{lenient_news, lenient_pc, PackNews, PcCard},
    jam::{lenient_jam, JamLink},
    song::{lenient_song, Song},
};

/// An enum whose values have a stable word in files and a name on screen.
macro_rules! traits {
    ($(#[$doc:meta])* $name:ident { $($(#[$of_one:meta])* $variant:ident = $word:literal, $label:literal;)+ }) => {
        $(#[$doc])*
        #[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Serialize, Deserialize)]
        #[serde(rename_all = "snake_case")]
        pub enum $name { $($(#[$of_one])* $variant),+ }

        impl $name {
            pub const ALL: &'static [$name] = &[$($name::$variant),+];

            /// The word used in files.
            pub fn word(self) -> &'static str {
                match self { $($name::$variant => $word),+ }
            }

            /// What people read.
            pub fn label(self) -> &'static str {
                if crate::buddy::drawn_as_alien(self.word()) {
                    return "Alien";
                }
                match self { $($name::$variant => $label),+ }
            }
        }
    };
}
pub(crate) use traits;

traits! {
    /// The voice a player picks for their buddy: who is speaking. How it
    /// speaks follows the buddy's age and temper (`client`'s `services::voices`).
    Voice {
        SouthernWoman = "southern_woman", "Southern woman";
        GravellyWoman = "gravelly_woman", "Gravelly woman";
        Diva = "diva", "Diva";
        CanadianWoman = "canadian_woman", "Canadian woman";
        AtlanticMan = "atlantic_man", "Atlantic Canadian man";
        SouthernMan = "southern_man", "Southern man";
        HeroMan = "hero_man", "Hero";
        AustralianMan = "australian_man", "Australian man";
    }
}

impl Voice {
    /// What a buddy speaks with until its player picks.
    pub fn of(species: Species) -> Voice {
        Voice::ALL[species as usize % Voice::ALL.len()]
    }
}

/// The alien is nobody's animal. In a pretend friend's run one animal's word
/// stands for it, and nowhere else.
static ALIEN: std::sync::OnceLock<&str> = std::sync::OnceLock::new();

/// For a pretend friend's run only: `species` is the alien.
pub fn pretend_alien(species: Species) {
    let _ = ALIEN.set(species.word());
}

/// Is this animal, by its word, the alien here?
pub fn drawn_as_alien(word: &str) -> bool {
    ALIEN.get() == Some(&word)
}

traits! {
    Species {
        Puffin = "puffin", "Puffin";
        Fox = "fox", "Arctic Fox";
        Seal = "seal", "Seal";
        Owl = "owl", "Snowy Owl";
        Narwhal = "narwhal", "Narwhal";
        Penguin = "penguin", "Penguin";
        Bear = "bear", "Polar Bear";
        Hare = "hare", "Snow Hare";
        Reindeer = "reindeer", "Reindeer";
        Lynx = "lynx", "Lynx";
        Otter = "otter", "Sea Otter";
        Crab = "crab", "Snow Crab";
        // Out of the Ice (`Species::ICE`).
        Dragon = "dragon", "Frost Dragon";
        Trex = "trex", "T. Rex";
        Kraken = "kraken", "Kraken";
        Yeti = "yeti", "Yeti";
        Phoenix = "phoenix", "Phoenix";
        Sabertooth = "sabertooth", "Sabertooth";
        Mammoth = "mammoth", "Woolly Mammoth";
        Fenrir = "fenrir", "Fenrir Wolf";
        Cerberus = "cerberus", "Cerberus";
        Megalodon = "megalodon", "Megalodon";
        Minotaur = "minotaur", "Minotaur";
        Griffin = "griffin", "Griffin";
        Mothman = "mothman", "Mothman";
        Gremlin = "gremlin", "Gremlin";
        Nessie = "nessie", "Loch Ness Monster";
        Sloth = "sloth", "Giant Ground Sloth";
    }
}

impl Species {
    /// The eight there were at first: what `Buddy::of` picks from, so a buddy
    /// that is worked out from an id stays the same animal. Never change it.
    const FIRST: &'static [Species] = Species::ALL.split_at(8).0;

    /// The twelve everybody can hatch.
    pub const BASIC: &'static [Species] = Species::ALL.split_at(12).0;

    /// The series "Out of the Ice". No hatch or reroll gives one by itself.
    pub const ICE: &'static [Species] = Species::ALL.split_at(12).1;

    /// No legs to run or stand up on: it slides, on its belly or its shell.
    pub fn slides(self) -> bool {
        use Species::*;
        matches!(self, Seal | Narwhal | Crab | Kraken | Megalodon | Nessie)
    }

    /// Its name inside a sentence: "snow hare", but "T. rex".
    pub fn in_words(self) -> String {
        use Species::*;
        match self {
            Trex => "T. rex".to_owned(),
            Fenrir => "Fenrir wolf".to_owned(),
            Nessie => "Loch Ness monster".to_owned(),
            Cerberus | Mothman => self.label().to_owned(),
            _ => self.label().to_lowercase(),
        }
    }

    /// What its favourite treat is worked out from. Never change it, or every
    /// friend's buddy likes something else.
    pub fn taste(self) -> String {
        let name = self.in_words();
        name[..1].to_uppercase() + &name[1..]
    }

    /// The animal a reroll offers instead of `current`: one nobody has taken.
    /// Unlike a hatch it never repeats: `None` when there is no free other one.
    pub fn reroll(seed: &str, current: Species, taken: &[Species]) -> Option<Species> {
        let free: Vec<Species> =
            Species::BASIC.iter().copied().filter(|s| *s != current && !taken.contains(s)).collect();
        if free.is_empty() {
            return None;
        }
        let d = digest("banada-buddy-reroll", seed);
        Some(free[usize::from(u16::from_be_bytes([d[0], d[1]])) % free.len()])
    }

    /// The species nobody has taken yet. Once all are taken (there are more
    /// friends than species) it is all of them again: a repeat beats no buddy.
    pub fn free(taken: &[Species]) -> Vec<Species> {
        let free: Vec<Species> = Species::BASIC.iter().copied().filter(|s| !taken.contains(s)).collect();
        if free.is_empty() { Species::BASIC.to_vec() } else { free }
    }

    /// Have all been taken?
    pub fn all_taken(taken: &[Species]) -> bool {
        Species::BASIC.iter().all(|s| taken.contains(s))
    }

    pub fn of_word(word: &str) -> Option<Species> {
        Species::ALL.iter().copied().find(|s| s.word() == word)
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

traits! {
    /// Something a buddy and its player did together. Seven of them come with a hat.
    Feat {
        Unpacked = "unpacked", "Unpacked";
        FullIgloo = "full_igloo", "Full igloo";
        IceLegs = "ice_legs", "Ice legs";
        NightWatch = "night_watch", "Night watch";
        ParcelService = "parcel_service", "Parcel service";
        Handy = "handy", "Handy";
        Marathon = "marathon", "Marathon";
        GoneFishing = "gone_fishing", "Gone fishing";
        Avalanche = "avalanche", "Avalanche";
        Regular = "regular", "Regular";
        Furniture = "furniture", "Part of the furniture";
        Wardrobe = "wardrobe", "Full wardrobe";
        OpenDoor = "open_door", "Open door";
        OutVisiting = "out_visiting", "Out visiting";
        // Looking after the PC.
        WeatherReport = "weather_report", "Weather report";
        ClearSkies = "clear_skies", "Clear skies";
        DugOut = "dug_out", "Dug out";
        Lookout = "lookout", "Lookout";
        MendedNet = "mended_net", "Mended net";
        CalmWinter = "calm_winter", "Calm winter";
        // Igloo Hold'em.
        DealtIn = "dealt_in", "Dealt in";
        CardShark = "card_shark", "Card shark";
        StoneFace = "stone_face", "Stone face";
        NorthernLights = "northern_lights", "Northern lights";
    }
}

impl Feat {
    /// What it takes.
    pub fn how(self) -> &'static str {
        match self {
            Feat::Unpacked => "First pack installed",
            Feat::FullIgloo => "Played with three friends",
            Feat::IceLegs => "1,000 m in Snow Run",
            Feat::NightWatch => "Opened Banada while the server was off",
            Feat::ParcelService => "Brought in 10 updates or packs",
            Feat::Handy => "Used three different tools",
            Feat::Marathon => "Played for 10 hours",
            Feat::GoneFishing => "Caught 100 fish",
            Feat::Avalanche => "5,000 m in Snow Run",
            Feat::Regular => "Opened Banada on 7 days",
            Feat::Furniture => "Opened Banada on 100 days",
            Feat::Wardrobe => "Earned four hats",
            Feat::OpenDoor => "Had 5 different friends' buddies over",
            Feat::OutVisiting => "Sent your buddy to 5 different friends",
            Feat::WeatherReport => "Ran Check my PC",
            Feat::ClearSkies => "A check with nothing to sort out",
            Feat::DugOut => "Sorted out something a check found",
            Feat::Lookout => "Checked your PC in 4 different months",
            Feat::MendedNet => "Ran Repair on a pack",
            Feat::CalmWinter => "Clear skies in 3 different months",
            Feat::DealtIn => "Finished a game of Igloo Hold'em",
            Feat::CardShark => "Won a Hold'em game against three or more friends",
            Feat::StoneFace => "Won a pot with nothing, by betting everyone out",
            Feat::NorthernLights => "Made a straight flush",
        }
    }

    /// `how` for a small card.
    pub fn short(self) -> &'static str {
        match self {
            Feat::NightWatch => "Here with the server off",
            Feat::ParcelService => "10 updates or packs",
            Feat::Regular => "Banada on 7 days",
            Feat::Furniture => "Banada on 100 days",
            Feat::OpenDoor => "5 friends' buddies over",
            Feat::OutVisiting => "Visited 5 friends",
            Feat::ClearSkies => "A spotless check",
            Feat::DugOut => "Sorted out a finding",
            Feat::Handy => "Used three tools",
            Feat::Lookout => "Checked in 4 months",
            Feat::MendedNet => "Repaired a pack",
            Feat::CalmWinter => "Clear in 3 months",
            Feat::DealtIn => "Finished a Hold'em game",
            Feat::CardShark => "Beat three friends",
            Feat::StoneFace => "Won a pot with nothing",
            Feat::NorthernLights => "A straight flush",
            _ => self.how(),
        }
    }

    pub fn of(word: &str) -> Option<Feat> {
        Feat::ALL.iter().copied().find(|f| f.word() == word)
    }

    /// Days Banada must have been opened for it.
    fn days(self) -> u32 {
        match self {
            Feat::Regular => 7,
            Feat::Furniture => 100,
            _ => 0,
        }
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
    /// The northern lights around it. `None`: it hatched before auras and
    /// its player hasn't been asked yet, or it runs in an older Banada.
    #[serde(default, deserialize_with = "crate::aura::lenient", skip_serializing_if = "Option::is_none")]
    pub aura: Option<Aura>,
}

pub(crate) fn digest(purpose: &str, install_id: &str) -> [u8; 32] {
    Sha256::digest(format!("{purpose}:{install_id}").as_bytes()).into()
}

impl Buddy {
    /// The buddy that belongs to an install id: that of everybody who skipped
    /// the questions or hatched before there were any, still without its
    /// aura. Changing anything here swaps their buddies, so don't (the tests
    /// hold it still). That is why it only knows `Species::FIRST`: a buddy
    /// that hatches now rolls among all of them (`of_among`, the quiz).
    pub fn of(install_id: &str) -> Buddy {
        let d = digest("banada-buddy", install_id);
        // Two bytes per choice: the slight lean of `%` is then far too small to see.
        let pick = |i: usize, n: usize| usize::from(u16::from_be_bytes([d[2 * i], d[2 * i + 1]])) % n;
        let glow = Glow::ALL[pick(1, Glow::ALL.len())];
        Buddy {
            species: Species::FIRST[pick(0, Species::FIRST.len())],
            glow,
            accent: Buddy::accent_for(install_id, glow),
            temper: Temper::ALL[pick(3, Temper::ALL.len())],
            aura: None,
        }
    }

    /// The buddy a new hatch gets for skipping the questions: the colours and
    /// temper of `of`, and an animal rolled among all that aren't in `taken`
    /// (one per person: see `Species::free`). It is saved once it hatched, so
    /// that more animals later swap nobody's.
    pub fn of_among(install_id: &str, taken: &[Species]) -> Buddy {
        let free = Species::free(taken);
        let d = digest("banada-buddy-hatch", install_id);
        let at = usize::from(u16::from_be_bytes([d[0], d[1]])) % free.len();
        Buddy { species: free[at], ..Buddy::of(install_id) }
    }

    /// The second colour next to this glow: one of the other three.
    pub(crate) fn accent_for(install_id: &str, glow: Glow) -> Glow {
        let d = digest("banada-buddy", install_id);
        let others: Vec<Glow> = Glow::ALL.iter().copied().filter(|g| *g != glow).collect();
        others[usize::from(u16::from_be_bytes([d[4], d[5]])) % others.len()]
    }

    /// Which of `n` foods this one likes best. It never says; the player finds out.
    pub fn favourite(who: &str, n: usize) -> usize {
        usize::from(digest("banada-buddy-favourite", who)[0]) % n
    }

    /// A name to start from in the "Name your buddy" field.
    pub fn suggested_name(install_id: &str) -> &'static str {
        const NAMES: [&str; 24] = [
            "Biscuit", "Pixel", "Moose", "Bolt", "Pebble", "Waffles", "Mochi", "Noodle", "Pickle", "Toast", "Nugget",
            "Comet", "Sprout", "Button", "Marble", "Tofu", "Radish", "Pepper", "Crumpet", "Fidget", "Olive", "Dumpling",
            "Ziggy", "Maple",
        ];
        NAMES[usize::from(digest("banada-buddy-name", install_id)[0]) % NAMES.len()]
    }
}

/// What a buddy was changed to after it hatched: by keeping the reroll, or by
/// the owner's testing editor in Banada Admin. It beats everything else, and
/// of two the newer one (`at`) wins.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Made {
    /// Seconds since 1970; 0: nothing was changed.
    pub at: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub buddy: Option<Buddy>,
    /// A growth stage set by hand. `None`: as old as it really is.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stage: Option<Stage>,
    /// The owner's own buddy only. The site never shows friends this one:
    /// theirs comes from the owner's edits (`Card::worn`).
    #[serde(deserialize_with = "or_default", skip_serializing_if = "Option::is_none")]
    pub worn: Option<Worn>,
}

impl Made {
    pub fn is_unset(&self) -> bool {
        self.at == 0
    }
}

/// The one reroll a player gets, ever: another animal, offered next to their
/// own. They keep either one.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub struct Reroll {
    pub offer: Species,
    /// They chose: the other animal is free for somebody else again.
    #[serde(default)]
    pub done: bool,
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

/// What this version can't read (an animal it doesn't know yet) counts as not
/// there, instead of failing everything it came with.
pub fn or_default<'de, D: serde::Deserializer<'de>, T: serde::de::DeserializeOwned + Default>(d: D) -> Result<T, D::Error> {
    Ok(serde_json::from_value(serde_json::Value::deserialize(d)?).unwrap_or_default())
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
    /// Growth points on top of the days (see `growth`).
    #[serde(default)]
    pub extra: u32,
    /// What it achieved, by `Feat::word`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub feats: Vec<String>,
    /// A stage the owner set in Banada Admin (testing). The site only passes on
    /// one it can find among the owner's own edits.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub grown: Option<Stage>,
    /// Starborn since then (seconds since 1970). Only the site sets it; a
    /// posted one is ignored.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub night: Option<u64>,
    /// What the owner put on their own buddy, for show. Only the site sets
    /// it, from the owner's edits; a posted one is ignored.
    #[serde(default, deserialize_with = "or_default", skip_serializing_if = "Option::is_none")]
    pub worn: Option<Worn>,
    /// How it did on each of Polar Pulse's Nights, the first one first.
    #[serde(default, deserialize_with = "or_default", skip_serializing_if = "Vec::is_empty")]
    pub pulse: Vec<NightBest>,
    /// The card deck it plays with, by its word: what the others see on its
    /// cards at a shared table. Empty: the plain cards.
    #[serde(default, deserialize_with = "or_default", skip_serializing_if = "Option::is_none")]
    pub deck: Option<String>,
    /// The prestige camo on its cards, by its word: the others see it as they
    /// see the deck. Apps from before it ignore it.
    #[serde(default, deserialize_with = "or_default", skip_serializing_if = "Option::is_none")]
    pub camo: Option<String>,
}

/// The longest a deck's word can be.
const DECK_CHARS: usize = 16;

impl Card {
    /// `real` as it shows beside this buddy, with what it wears for show.
    /// Boards and whoever leads go by `real`.
    pub fn shown(&self, real: Option<Standing>) -> Option<Standing> {
        real.map(|s| self.worn.map_or(s, |w| w.over(s)))
    }
}

/// Worn for show on the owner's own buddy, set in Banada Admin: what is really
/// theirs (animal, age, level) stays underneath and goes on counting.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Worn {
    /// Drawn as the alien.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub alien: bool,
    /// One of the other three ways an elder can be painted (1 to 3); 0: none.
    #[serde(skip_serializing_if = "nothing")]
    pub look: u8,
    /// A branch other than its animal's.
    #[serde(deserialize_with = "or_default", skip_serializing_if = "Option::is_none")]
    pub branch: Option<Branch>,
    #[serde(deserialize_with = "or_default", skip_serializing_if = "Option::is_none")]
    pub rank: Option<WornRank>,
}

fn nothing(look: &u8) -> bool {
    *look == 0
}

/// The part of a `Standing` that can be worn.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub struct WornRank {
    pub level: u32,
    pub prestige: u32,
    #[serde(default)]
    pub master: u32,
    #[serde(default, deserialize_with = "or_default", skip_serializing_if = "Option::is_none")]
    pub envelope: Option<Envelope>,
}

impl Worn {
    /// Cut down to what there is.
    pub fn tidy(mut self) -> Worn {
        self.look = if self.look > 3 { 0 } else { self.look };
        self.rank = self.rank.map(|r| {
            let s = r.over(Standing::default()).honest();
            WornRank { level: s.level, prestige: s.prestige, master: if s.prestige >= Standing::PRESTIGES { s.master } else { 0 }, envelope: s.envelope }
        });
        self
    }

    /// `real` as it shows while this is worn. For showing only: boards,
    /// prices and unlocks go by the real one.
    pub fn over(&self, real: Standing) -> Standing {
        self.rank.map_or(real, |r| r.over(real))
    }
}

impl WornRank {
    fn over(self, real: Standing) -> Standing {
        Standing { level: self.level, prestige: self.prestige, master: self.master, envelope: self.envelope, ..real }
    }
}

/// The best on one of Polar Pulse's Nights, for the friends' board.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct NightBest {
    // In this order: it is the order they rank in.
    /// Cleared with every hop on the beat.
    pub aurora: bool,
    /// How far the best ride came; 100 is home.
    pub percent: u8,
    /// Hidden pearls brought home.
    pub pearls: u8,
}

/// More Nights than there are, so a made-up list can't grow without end.
pub const MAX_NIGHTS: usize = 16;

impl NightBest {
    /// Cut down to what a ride can bring home.
    fn honest(self) -> NightBest {
        let percent = self.percent.min(100);
        let home = percent == 100;
        NightBest { aurora: self.aurora && home, percent, pearls: if home { self.pearls.min(3) } else { 0 } }
    }

    /// Put together what two of a player's PCs know, Night by Night.
    pub fn merge(into: &mut Vec<NightBest>, from: &[NightBest]) {
        into.resize(into.len().max(from.len()), NightBest::default());
        for (have, new) in into.iter_mut().zip(from) {
            have.aurora |= new.aurora;
            have.percent = have.percent.max(new.percent);
            have.pearls = have.pearls.max(new.pearls);
        }
    }
}

/// The day buddies came to Banada (2026-12-20, a day early for time zones),
/// in seconds since 1970.
const FIRST_DAY: u64 = 1_797_724_800;

/// The most days a buddy can have been around at `now` (seconds since 1970).
pub(crate) fn possible_days(now: u64) -> u32 {
    u32::try_from(now.saturating_sub(FIRST_DAY) / 86_400 + 2).unwrap_or(u32::MAX)
}

impl Card {
    pub fn stage(&self) -> Stage {
        self.grown.unwrap_or_else(|| self.natural_stage())
    }

    /// How grown up it is by its days, whatever was set by hand.
    pub fn natural_stage(&self) -> Stage {
        Stage::of(self.days, self.extra)
    }

    /// Cut down to what is possible at `now` (seconds since 1970): no buddy
    /// is older than buddies are, or grew faster than one can. An app can
    /// send anything; this keeps the others' igloo honest.
    pub fn honest(mut self, now: u64) -> Card {
        self.days = self.days.min(possible_days(now));
        self.extra = self.extra.min(most_extra(self.days));
        self.feats = Feat::ALL
            .iter()
            .filter(|f| self.days >= f.days() && self.feats.iter().any(|w| w == f.word()))
            .map(|f| f.word().to_owned())
            .collect();
        self.pulse.truncate(MAX_NIGHTS);
        self.pulse.iter_mut().for_each(|n| *n = n.honest());
        let word = |d: &String| d.len() <= DECK_CHARS && d.bytes().all(|b| b.is_ascii_lowercase() || b == b'_');
        self.deck = self.deck.filter(word);
        self.camo = self.camo.filter(word);
        self
    }
}

/// What a friend's PC is busy with, as far as Banada itself knows. Friends see
/// it under the buddy in the lineup.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Doing {
    // In this order: with several at once (or on several PCs), the first counts.
    GettingHelp,
    Installing,
    Updating,
    Playing,
}

impl Doing {
    pub const ALL: [Doing; 4] = [Doing::GettingHelp, Doing::Installing, Doing::Updating, Doing::Playing];

    /// The line under the buddy.
    pub fn label(self) -> &'static str {
        match self {
            Doing::GettingHelp => "Getting help",
            Doing::Installing => "Installing a pack",
            Doing::Updating => "Updating the pack",
            Doing::Playing => "Playing Minecraft",
        }
    }
}

/// One from a newer version counts as none: it must not cost the whole card.
fn known_doing<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Option<Doing>, D::Error> {
    Ok(serde_json::from_value(serde_json::Value::deserialize(d)?).ok())
}

/// Where a friend stands, for the village's boards and the emblem beside
/// their name. Only for show, like the card.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Standing {
    /// 1 to `TOP`.
    pub level: u32,
    /// 0 to `PRESTIGES`; at the last, `master` counts the levels.
    pub prestige: u32,
    pub master: u32,
    /// What their purse shows.
    pub purse: Shells,
    /// Snow Market things and village decorations they have, and the finishes
    /// bought for them.
    pub things: u32,
    /// The envelope they opened as a Master. A word this version doesn't
    /// know is none.
    #[serde(deserialize_with = "or_default", skip_serializing_if = "Option::is_none")]
    pub envelope: Option<Envelope>,
    /// What their village has: the Winter it is in, landmarks built over all of
    /// them, and Mr. Walrus's upgrades bought. All 0 from an older Banada.
    pub winter: u32,
    pub landmarks: u32,
    pub pages: u32,
}

impl Standing {
    pub const TOP: u32 = 50;
    pub const PRESTIGES: u32 = 10;
    /// Far more things than there are.
    const MOST_THINGS: u32 = 1_000;

    /// Cut down to what can be.
    pub fn honest(self) -> Standing {
        Standing {
            level: self.level.clamp(1, Self::TOP),
            prestige: self.prestige.min(Self::PRESTIGES),
            master: self.master,
            purse: self.purse.min(Shells::PURSE),
            things: self.things.min(Self::MOST_THINGS),
            envelope: self.envelope.filter(|_| self.prestige >= Self::PRESTIGES),
            winter: self.winter.min(10_000),
            landmarks: self.landmarks.min(100_000),
            pages: self.pages.min(1_000),
        }
    }
}

/// The `POST /buddies` body. Without a card (usage is off in Settings) the
/// friend is left out of the lineup.
#[derive(Clone, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
pub struct CardPost {
    #[serde(default)]
    pub card: Option<Card>,
    /// What this PC knows about the account's buddy, while signed in.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub keep: Option<crate::account::Keep>,
    /// What is in this PC's igloo, for the owner's Buddies page in Banada
    /// Admin. Only sent with a card, and never passed on to friends.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub purse: Option<Purse>,
    /// Passed on to friends, unlike `purse`. A site from before ignores it.
    #[serde(default, deserialize_with = "or_default", skip_serializing_if = "Option::is_none")]
    pub standing: Option<Standing>,
    /// The owner's gifts (`Gift::id`) and the visits (`Visit::id`) this app
    /// has put in its igloo, so the site stops sending them. At most `MAX_GOT`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub got: Vec<String>,
    /// The skin it is to wear (`skins`), 0 for none. The site cuts it down to
    /// the open ones and shows it to friends in the card's `worn`.
    #[serde(default, skip_serializing_if = "nothing")]
    pub skin: u8,
    /// The second skin was paid for (from the igloo's purse, so the app's word).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub skin_bought: bool,
    /// "Appear Offline": stay in the lineup, but never as someone who is here.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub appear_offline: bool,
    /// Never sent together with `appear_offline`.
    #[serde(default, deserialize_with = "known_doing", skip_serializing_if = "Option::is_none")]
    pub status: Option<Doing>,
    /// "Let buddies visit" in Settings. `None`: an app from before visits
    /// (or no card), so no buddy wanders over or out on its own.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub visitors: Option<bool>,
    /// Opt-in (off unless the player turned it on): this PC's card. A post
    /// without it takes it off the site.
    #[serde(default, deserialize_with = "lenient_pc", skip_serializing_if = "Option::is_none")]
    pub pc: Option<PcCard>,
    /// Opt-in the same way: the newest pack installed or updated. Never sent
    /// together with `appear_offline`.
    #[serde(default, deserialize_with = "lenient_news", skip_serializing_if = "Option::is_none")]
    pub news: Option<PackNews>,
    /// Opt-in the same way: the song playing right now. Never sent together
    /// with `appear_offline`.
    #[serde(default, deserialize_with = "lenient_song", skip_serializing_if = "Option::is_none")]
    pub song: Option<Song>,
    /// The Spotify Jam this player is hosting, shared with a press. Never
    /// sent together with `appear_offline`.
    #[serde(default, deserialize_with = "lenient_jam", skip_serializing_if = "Option::is_none")]
    pub jam: Option<JamLink>,
    /// This app can take the owner's buddy edits (`Gift::edit`). The site
    /// keeps them from one that can't, which would count them as arrived.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub edits: bool,
    /// This app takes treats and shows what comes back from a visit
    /// (`visit::Back`). The site keeps both from one that can't.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub replies: bool,
    /// The newest buddy wipe (`Wipe::number`) this app has been through.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub wipe: u32,
    /// The village decorations out at this player's spot (their words).
    #[serde(default, deserialize_with = "lenient_spot", skip_serializing_if = "Vec::is_empty")]
    pub spot: Vec<String>,
    /// "Friends hear about my games" is off: no table talk about them.
    #[serde(default, deserialize_with = "or_default", skip_serializing_if = "std::ops::Not::not")]
    pub quiet_games: bool,
}

/// Whatever isn't a spot that can be is nothing out (`village::clean_spot`).
fn lenient_spot<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Vec<String>, D::Error> {
    let words: Vec<String> = serde_json::from_value(serde_json::Value::deserialize(d)?).unwrap_or_default();
    Ok(crate::village::clean_spot(words))
}

fn is_zero(n: &u32) -> bool {
    *n == 0
}

/// The owner's buddy wipe (Banada Admin's Buddies page): everyone hatches
/// again. The site sends the newest one with every lineup, and ignores the
/// buddy of an app that hasn't been through it yet.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
pub struct Wipe {
    /// Counts up from 1.
    pub number: u32,
    /// When (seconds since 1970). A buddy hatched since is already new.
    #[serde(default)]
    pub at: u64,
    /// The newest wipe that also cleared the igloos (0: none did), so an app
    /// that slept through it still clears its own.
    #[serde(default)]
    pub everything: u32,
}

/// What a friend's igloo holds: shells, treats and the Snow Market things
/// they own (by their file word, e.g. `bow_tie`). For the owner's eyes only.
#[derive(Clone, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Purse {
    pub shells: Shells,
    pub sardines: u32,
    pub salmon: u32,
    pub jellies: u32,
    /// Treats fed so far (the treat jar).
    pub jar: u32,
    pub owned: Vec<String>,
}

impl Purse {
    /// Within reason, so a made-up post can't stretch the owner's page.
    pub fn tidy(mut self) -> Purse {
        self.owned.retain(|w| is_word(w));
        self.owned.truncate(MAX_ITEMS);
        self
    }
}

/// The most gift ids an app sends back at once.
pub const MAX_GOT: usize = 20;
/// The most things in one gift, and in a purse's list.
pub const MAX_ITEMS: usize = 40;
/// The most of anything one gift can give or take. Shells can go past it, up
/// to a full purse: Admin holds them to this until its limit is switched off.
pub const MAX_GIFT: i64 = 1_000_000;

/// A Snow Market thing's file word: lowercase letters and `_`.
pub fn is_word(w: &str) -> bool {
    !w.is_empty() && w.len() <= 24 && w.bytes().all(|b| b.is_ascii_lowercase() || b == b'_')
}

/// Something the owner gives a friend's igloo from Banada Admin, or takes
/// from it (negative numbers, `take`). The site hands it to the friend's app
/// with the lineup until the app says it `got` it; the app keeps the ids it
/// applied, so each gift counts once. Taking never goes below nothing.
#[derive(Clone, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Gift {
    pub id: String,
    pub shells: ShellChange,
    pub sardines: i64,
    pub salmon: i64,
    pub jellies: i64,
    /// Snow Market things to add, and to take away, by file word.
    pub give: Vec<String>,
    pub take: Vec<String>,
    /// When the owner sent it (seconds since 1970).
    pub made: u64,
    /// From the owner's testing editor: the buddy itself.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub edit: Option<Edit>,
}

/// What the testing editor changes. Only what is set changes anything.
#[derive(Clone, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Edit {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// Species, colours, temper and aura, all together.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub buddy: Option<Buddy>,
    /// `stage` counts (with `None`: back to its real age).
    pub set_stage: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stage: Option<Stage>,
    /// The hats it has from now on, and the one it wears.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hats: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub wearing: Option<String>,
    /// The igloo's contents from now on (exact numbers, not more or less).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub purse: Option<Purse>,
    /// Starborn on or off, for testing.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub night: Option<bool>,
    /// What the owner's own buddy wears for show from now on; an empty one
    /// takes it all off.
    #[serde(default, deserialize_with = "or_default", skip_serializing_if = "Option::is_none")]
    pub worn: Option<Worn>,
}

impl Edit {
    fn cleaned(mut self) -> Edit {
        self.name = self.name.and_then(|n| {
            let short: String = crate::identity::clean_name(&n)?.chars().take(NAME_CHARS).collect();
            Some(short.trim().to_owned())
        });
        self.buddy = self.buddy.map(|b| Buddy { aura: b.aura.map(Aura::tidy), ..b });
        self.hats = self.hats.map(|mut h| {
            h.retain(|w| is_word(w));
            h.truncate(MAX_ITEMS);
            h
        });
        self.wearing = self.wearing.filter(|w| is_word(w));
        self.purse = self.purse.map(Purse::tidy);
        self.worn = self.worn.map(Worn::tidy);
        self
    }
}

impl Gift {
    /// A gift as it may travel, or `None` for one that makes no sense.
    pub fn cleaned(mut self) -> Option<Gift> {
        let id_ok = !self.id.is_empty() && self.id.len() <= 40 && self.id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-');
        if !id_ok {
            return None;
        }
        self.shells.by = self.shells.by.min(Shells::PURSE);
        for n in [&mut self.sardines, &mut self.salmon, &mut self.jellies] {
            *n = (*n).clamp(-MAX_GIFT, MAX_GIFT);
        }
        for list in [&mut self.give, &mut self.take] {
            list.retain(|w| is_word(w));
            list.sort();
            list.dedup();
            list.truncate(MAX_ITEMS);
        }
        self.edit = self.edit.map(Edit::cleaned);
        Some(self)
    }

    pub fn is_empty(&self) -> bool {
        self.shells.is_zero()
            && [self.sardines, self.salmon, self.jellies].iter().all(|n| *n == 0)
            && self.give.is_empty()
            && self.take.is_empty()
            && self.edit.as_ref().is_none_or(|e| *e == Edit::default())
    }
}

/// The owner's gifts in the site's answer to `POST /buddies`.
pub fn parse_gifts(bytes: &[u8]) -> Vec<Gift> {
    #[derive(Deserialize)]
    struct Answer {
        #[serde(default)]
        gifts: Vec<serde_json::Value>,
    }
    let Ok(answer) = serde_json::from_slice::<Answer>(bytes) else { return Vec::new() };
    answer.gifts.into_iter().filter_map(|g| serde_json::from_value::<Gift>(g).ok()?.cleaned()).collect()
}

/// The newest buddy wipe, from the site's answer (`wipe`).
pub fn parse_wipe(bytes: &[u8]) -> Option<Wipe> {
    #[derive(Deserialize)]
    struct Answer {
        wipe: Option<Wipe>,
    }
    serde_json::from_slice::<Answer>(bytes).ok()?.wipe.filter(|w| w.number > 0)
}

/// The species the site says are taken by other friends (`taken` in its
/// answer), one per person. One this version doesn't know is left out.
pub fn parse_taken(bytes: &[u8]) -> Vec<Species> {
    #[derive(Deserialize)]
    struct Answer {
        #[serde(default)]
        taken: Vec<String>,
    }
    let Ok(answer) = serde_json::from_slice::<Answer>(bytes) else { return Vec::new() };
    answer.taken.iter().filter_map(|w| Species::of_word(w)).collect()
}

/// One buddy in the lineup, as the site sends it to approved friends.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub struct Friend {
    /// `account::public_key`, or `pick_key` of the install id for one who
    /// hasn't signed in: tells friends apart without giving the id away.
    pub key: String,
    /// The first name the owner gave this friend ("" if none).
    #[serde(default)]
    pub owner: String,
    #[serde(flatten)]
    pub card: Card,
    /// Has Banada running right now (its window, or in the tray), and lets
    /// friends see it.
    #[serde(default)]
    pub here: bool,
    /// Their Banada can take a treat (`visit::Treat`).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub treats: bool,
    /// Only for someone who is `here`.
    #[serde(default, deserialize_with = "known_doing", skip_serializing_if = "Option::is_none")]
    pub status: Option<Doing>,
    /// Only if they chose to share it.
    #[serde(default, deserialize_with = "lenient_pc", skip_serializing_if = "Option::is_none")]
    pub pc: Option<PcCard>,
    /// Only if they chose to share it, and no older than a week.
    #[serde(default, deserialize_with = "lenient_news", skip_serializing_if = "Option::is_none")]
    pub news: Option<PackNews>,
    /// What is out at their spot in the village.
    #[serde(default, deserialize_with = "lenient_spot", skip_serializing_if = "Vec::is_empty")]
    pub spot: Vec<String>,
    /// Wears the crown of the hands of the day (`hands`).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub crown: bool,
    /// Their level, purse and things. `None`: their Banada or the site is
    /// from before.
    #[serde(default, deserialize_with = "or_default", skip_serializing_if = "Option::is_none")]
    pub standing: Option<Standing>,
    /// Sits at the friends' table of Igloo 21 (`table`).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub at_table: bool,
    /// Sits at the friends' table of Igloo Hold'em.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub at_holdem: bool,
    /// Holds the Lucky Tusk: won the latest friends' game of Hold'em that had
    /// three or more friends.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub tusk: bool,
    /// Wears the Night Crown of the last Game Night.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub night_crown: bool,
    /// The trophies held, by their words (`talk`), the newest moving one first.
    #[serde(default, deserialize_with = "or_default", skip_serializing_if = "Vec::is_empty")]
    pub holds: Vec<String>,
    /// The id of the game whose table they sit at.
    #[serde(default, deserialize_with = "or_default", skip_serializing_if = "Option::is_none")]
    pub at: Option<String>,
    /// Only for someone who is `here` and chose to share it.
    #[serde(default, deserialize_with = "lenient_song", skip_serializing_if = "Option::is_none")]
    pub song: Option<Song>,
    /// Only for someone who is `here` and hosting.
    #[serde(default, deserialize_with = "lenient_jam", skip_serializing_if = "Option::is_none")]
    pub jam: Option<JamLink>,
}

/// The site's answer to `POST /buddies`. A friend this version can't read
/// (a species it doesn't know yet) is left out.
pub fn parse_lineup(bytes: &[u8]) -> Option<Vec<Friend>> {
    let mut answer: serde_json::Value = serde_json::from_slice(bytes).ok()?;
    let serde_json::Value::Array(friends) = answer.get_mut("friends")?.take() else { return None };
    Some(friends.into_iter().filter_map(|f| serde_json::from_value(f).ok()).collect())
}

/// The keys of everyone in that answer, also of friends `parse_lineup` leaves
/// out. `None` if it doesn't say who is all there.
pub fn parse_lineup_keys(bytes: &[u8]) -> Option<Vec<String>> {
    let answer: serde_json::Value = serde_json::from_slice(bytes).ok()?;
    answer.get("friends")?.as_array()?.iter().map(|f| Some(f.get("key")?.as_str()?.to_owned())).collect()
}

/// Growth points for a day Banada was opened.
pub const DAY_POINTS: u32 = 10;
/// The most that doing things (updates, tools, playing) adds in one day: at
/// best a buddy grows up twice as fast.
pub const EXTRA_A_DAY: u32 = 10;
/// A week in which the buddy got its treats counts as this many days more.
pub const BONUS_DAYS_A_WEEK: u32 = 1;

/// The most points a buddy can have besides its days': what was done each
/// day, and the bonus day of every week so far.
pub fn most_extra(days: u32) -> u32 {
    days.saturating_mul(EXTRA_A_DAY).saturating_add(days.div_ceil(7) * BONUS_DAYS_A_WEEK * DAY_POINTS)
}

/// All growth points together. They are only ever added.
pub fn growth(days: u32, extra: u32) -> u32 {
    days.saturating_mul(DAY_POINTS).saturating_add(extra)
}

/// Same buddy, older. It grows with the days Banada was opened and with
/// what was done there, so it can only go forward.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Stage {
    Hatchling,
    Fledgling,
    Grown,
    Elder,
}

impl Stage {
    pub const ALL: [Stage; 4] = [Stage::Hatchling, Stage::Fledgling, Stage::Grown, Stage::Elder];

    /// Days Banada was opened when this stage begins, if nothing else was done.
    pub fn from_day(self) -> u32 {
        match self {
            Stage::Hatchling => 0,
            Stage::Fledgling => 6,
            Stage::Grown => 30,
            Stage::Elder => 180,
        }
    }

    /// Days Banada must have been opened, however much was done there: hard
    /// work brings Grown to about three weeks and doesn't shorten Elder.
    pub fn least_days(self) -> u32 {
        match self {
            Stage::Hatchling | Stage::Fledgling => 0,
            Stage::Grown => 21,
            Stage::Elder => 180,
        }
    }

    /// Growth points at which this stage begins.
    pub fn from_points(self) -> u32 {
        self.from_day() * DAY_POINTS
    }

    /// How grown up a buddy is that was around for `days` and did `extra`.
    pub fn of(days: u32, extra: u32) -> Stage {
        let points = growth(days, extra);
        let reached = |s: &Stage| points >= s.from_points() && days >= s.least_days();
        Stage::ALL.into_iter().rev().find(reached).unwrap_or(Stage::Hatchling)
    }

    /// The stage this many points lie in, whatever the days (where a moment
    /// sits on the growing-up line).
    pub fn at(points: u32) -> Stage {
        Stage::ALL.into_iter().rev().find(|s| points >= s.from_points()).unwrap_or(Stage::Hatchling)
    }

    pub fn next(self) -> Option<Stage> {
        Stage::ALL.into_iter().find(|s| *s > self)
    }

    /// What this stage brings.
    pub fn brings(self) -> &'static str {
        match self {
            Stage::Hatchling => "Small and wobbly, fresh out of the ice. One colour only.",
            Stage::Fledgling => "Its second colour comes in, and it can wear hats.",
            Stage::Grown => "Full size. It learns new idle tricks and has more to say.",
            Stage::Elder => "Its aura glows a bit brighter, after all those days together.",
        }
    }

    /// What people read: every animal has its own words for its age. A name,
    /// so each word has a capital; inside a sentence, `in_words`.
    pub fn name(self, species: Species) -> &'static str {
        use Species::*;
        let [little, young, grown, elder] = match species {
            _ if drawn_as_alien(species.word()) => ["Little Alien", "Young Alien", "Grown Alien", "Elder Alien"],
            Puffin => ["Puffling", "Fledgling", "Grown Puffin", "Elder Puffin"],
            Fox => ["Kit", "Young Fox", "Grown Fox", "Elder Fox"],
            Seal => ["Pup", "Yearling", "Grown Seal", "Elder Seal"],
            Owl => ["Owlet", "Fledgling", "Grown Owl", "Elder Owl"],
            Narwhal => ["Calf", "Young Narwhal", "Grown Narwhal", "Elder Narwhal"],
            Penguin => ["Chick", "Fledgling", "Grown Penguin", "Elder Penguin"],
            Bear => ["Cub", "Yearling", "Grown Bear", "Elder Bear"],
            Hare => ["Leveret", "Young Hare", "Grown Hare", "Elder Hare"],
            Reindeer => ["Fawn", "Young Reindeer", "Grown Reindeer", "Elder Reindeer"],
            Lynx => ["Kitten", "Young Lynx", "Grown Lynx", "Elder Lynx"],
            Otter => ["Otter Pup", "Young Otter", "Grown Otter", "Elder Otter"],
            Crab => ["Crablet", "Young Crab", "Grown Crab", "Elder Crab"],
            Dragon => ["Dragonling", "Young Dragon", "Grown Dragon", "Elder Dragon"],
            Trex => ["Rexling", "Young T. Rex", "Grown T. Rex", "Elder T. Rex"],
            Kraken => ["Krakling", "Young Kraken", "Grown Kraken", "Elder Kraken"],
            Yeti => ["Snowball", "Young Yeti", "Grown Yeti", "Elder Yeti"],
            Phoenix => ["Ember", "Fledgling", "Grown Phoenix", "Elder Phoenix"],
            Sabertooth => ["Saber Kitten", "Young Sabertooth", "Grown Sabertooth", "Elder Sabertooth"],
            Mammoth => ["Mammoth Calf", "Young Mammoth", "Grown Mammoth", "Elder Mammoth"],
            Fenrir => ["Wolf Pup", "Young Fenrir", "Grown Fenrir", "Elder Fenrir"],
            Cerberus => ["Three Pups", "Young Cerberus", "Grown Cerberus", "Elder Cerberus"],
            Megalodon => ["Shark Pup", "Young Megalodon", "Grown Megalodon", "Elder Megalodon"],
            Minotaur => ["Bull Calf", "Young Minotaur", "Grown Minotaur", "Elder Minotaur"],
            Griffin => ["Fluffball", "Fledgling", "Grown Griffin", "Elder Griffin"],
            Mothman => ["Mothling", "Young Mothman", "Grown Mothman", "Elder Mothman"],
            Gremlin => ["Gremling", "Young Gremlin", "Grown Gremlin", "Elder Gremlin"],
            Nessie => ["Little Ripple", "Young Nessie", "Grown Nessie", "Elder Nessie"],
            Sloth => ["Sloth Baby", "Young Sloth", "Grown Sloth", "Elder Sloth"],
        };
        match self {
            Stage::Hatchling => little,
            Stage::Fledgling => young,
            Stage::Grown => grown,
            Stage::Elder => elder,
        }
    }

    /// Its name inside a sentence: "grown fox", but "young Fenrir".
    pub fn in_words(self, species: Species) -> String {
        in_a_sentence(self.name(species))
    }

    /// The word kept in a buddy's memories, the same for every animal
    /// (people read `name`).
    pub fn label(self) -> &'static str {
        match self {
            Stage::Hatchling => "Hatchling",
            Stage::Fledgling => "Fledgling",
            Stage::Grown => "Grown",
            Stage::Elder => "Elder",
        }
    }
}

/// The name of a buddy's age without its capitals, for inside a sentence.
/// Names that are somebody's own keep theirs.
pub fn in_a_sentence(name: &str) -> String {
    let small = |word: &str| match word {
        "T." | "Fenrir" | "Cerberus" | "Nessie" | "Mothman" => word.to_owned(),
        _ => word.to_lowercase(),
    };
    name.split(' ').map(small).collect::<Vec<_>>().join(" ")
}

/// A little moment between two stages, by growth points: the buddy picks up
/// a habit and something to keep. Worked out from the points, never sent.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Moment {
    Snowball,
    Stargazer,
    SnowAngel,
    Sculptor,
}

impl Moment {
    /// In the order they come.
    pub const ALL: [Moment; 4] = [Moment::Snowball, Moment::Stargazer, Moment::SnowAngel, Moment::Sculptor];

    /// Growth points at which it happens.
    pub fn from_points(self) -> u32 {
        match self {
            Moment::Snowball => 600,
            Moment::Stargazer => 900,
            Moment::SnowAngel => 1200,
            Moment::Sculptor => 1500,
        }
    }

    /// Days Banada must have been opened for it, however much was done: a
    /// busy player still gets one every few weeks until Elder.
    pub fn least_days(self) -> u32 {
        match self {
            Moment::Snowball => 45,
            Moment::Stargazer => 80,
            Moment::SnowAngel => 115,
            Moment::Sculptor => 150,
        }
    }

    /// The word kept in the buddy's save and memories.
    pub fn word(self) -> &'static str {
        match self {
            Moment::Snowball => "snowball",
            Moment::Stargazer => "stargazer",
            Moment::SnowAngel => "snow_angel",
            Moment::Sculptor => "sculptor",
        }
    }

    /// What people read.
    pub fn label(self) -> &'static str {
        match self {
            Moment::Snowball => "Snowball season",
            Moment::Stargazer => "Stargazing",
            Moment::SnowAngel => "Snow angels",
            Moment::Sculptor => "Ice carving",
        }
    }

    /// Has a buddy of `days` with this many points come to it?
    pub fn is_reached(self, days: u32, points: u32) -> bool {
        days >= self.least_days() && points >= self.from_points()
    }

    /// The ones it has come to.
    pub fn reached(days: u32, points: u32) -> impl Iterator<Item = Moment> {
        Moment::ALL.into_iter().filter(move |m| m.is_reached(days, points))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn moments_come_between_the_stages() {
        assert_eq!(Moment::reached(180, 599).count(), 0);
        assert_eq!(Moment::reached(80, 900).collect::<Vec<_>>(), [Moment::Snowball, Moment::Stargazer]);
        // Points alone don't bring them sooner.
        assert_eq!(Moment::reached(44, u32::MAX).count(), 0);
        assert_eq!(Moment::reached(150, u32::MAX).count(), 4);
        for m in Moment::ALL {
            assert!(Stage::ALL.iter().all(|s| s.from_points() != m.from_points()), "{m:?}");
        }
    }

    #[test]
    fn every_animal_has_its_own_words_for_its_age() {
        assert_eq!(Stage::Hatchling.name(Species::Bear), "Cub");
        assert_eq!(Stage::Hatchling.name(Species::Owl), "Owlet");
        let mut little: Vec<_> = Species::ALL.iter().map(|s| Stage::Hatchling.name(*s)).collect();
        little.sort_unstable();
        little.dedup();
        assert_eq!(little.len(), Species::ALL.len());
        for species in Species::ALL {
            let mut names = Stage::ALL.map(|s| s.name(*species)).to_vec();
            names.dedup();
            assert_eq!(names.len(), 4, "{species:?}");
        }
    }

    #[test]
    fn every_word_of_a_name_has_its_capital() {
        for &species in Species::ALL {
            for name in Stage::ALL.map(|s| s.name(species)).into_iter().chain([species.label()]) {
                assert!(name.split(' ').all(|word| word.starts_with(char::is_uppercase)), "{name}");
            }
        }
        assert_eq!(Stage::Elder.name(Species::Griffin), "Elder Griffin");
        let said = [(Stage::Elder, Species::Griffin), (Stage::Fledgling, Species::Fenrir), (Stage::Grown, Species::Trex), (Stage::Hatchling, Species::Otter)];
        assert_eq!(said.map(|(stage, species)| stage.in_words(species)), ["elder griffin", "young Fenrir", "grown T. rex", "otter pup"]);
    }

    #[test]
    fn what_a_buddy_likes_never_changes() {
        // What the names were when the first treats were given.
        let was = [(Species::Fox, "Arctic fox"), (Species::Trex, "T. rex"), (Species::Fenrir, "Fenrir wolf"), (Species::Nessie, "Loch Ness monster"), (Species::Mothman, "Mothman"), (Species::Puffin, "Puffin"), (Species::Sloth, "Giant ground sloth")];
        for (species, words) in was {
            assert_eq!(species.taste(), words);
        }
    }
    use std::collections::HashSet;

    fn ids(n: u32) -> impl Iterator<Item = String> {
        (0..n).map(|i| format!("{i:032x}"))
    }

    #[test]
    fn a_buddy_never_changes() {
        // Fixed examples: if this fails, every friend's buddy would be swapped.
        let words = |id: &str| {
            let b = Buddy::of(id);
            format!("{} {} {} {}", b.species.word(), b.glow.word(), b.accent.word(), b.temper.word())
        };
        assert_eq!(
            [words("0123456789abcdef0123456789abcdef"), words("00000000000000000000000000000001")],
            ["puffin cyan mint chatty", "owl violet cyan brave"]
        );
    }

    #[test]
    fn a_status_is_optional_and_an_unknown_one_costs_nothing() {
        // What an app from before sends, and what a new one with nothing to say does.
        let old = r#"{"card":null}"#;
        assert_eq!(serde_json::from_str::<CardPost>(old).unwrap(), CardPost::default());
        assert_eq!(serde_json::to_string(&CardPost::default()).unwrap(), old);
        for doing in Doing::ALL {
            let post = CardPost { status: Some(doing), appear_offline: true, ..CardPost::default() };
            assert_eq!(serde_json::from_str::<CardPost>(&serde_json::to_string(&post).unwrap()).unwrap(), post);
        }
        assert_eq!(serde_json::from_str::<CardPost>(r#"{"card":null,"status":"moonwalking"}"#).unwrap(), CardPost::default());
        let friend = |status: &str| {
            let text = format!(r#"{{"friends":[{{"key":"k","name":"Pixel","species":"fox","glow":"mint","accent":"amber","temper":"nosy","days":2,"here":true{status}}}]}}"#);
            parse_lineup(text.as_bytes()).unwrap().first().map(|f| f.status)
        };
        assert_eq!(friend(""), Some(None), "from an older server");
        assert_eq!(friend(r#","status":"getting_help""#), Some(Some(Doing::GettingHelp)));
        assert_eq!(friend(r#","status":"moonwalking""#), Some(None), "still in the lineup");
        assert_eq!(friend(r#","status":7"#), Some(None));
    }

    #[test]
    fn the_pc_card_and_news_are_optional_and_a_bad_one_costs_nothing() {
        let pc = PcCard { processor: "p".into(), graphics: "g".into(), memory_gb: 16, ..PcCard::default() };
        let news = PackNews { pack: "SMP".into(), version: "2".into(), verb: crate::pc_card::Verb::Updated, t: 5 };
        let post = CardPost { pc: Some(pc.clone()), news: Some(news.clone()), ..CardPost::default() };
        assert_eq!(serde_json::from_str::<CardPost>(&serde_json::to_string(&post).unwrap()).unwrap(), post);
        let bad = r#"{"card":null,"pc":{"memory_gb":-4},"news":{"pack":"x","verb":"exploded","t":1}}"#;
        assert_eq!(serde_json::from_str::<CardPost>(bad).unwrap(), CardPost::default());
        let text = |extra: &str| format!(r#"{{"friends":[{{"key":"k","name":"Pixel","species":"fox","glow":"mint","accent":"amber","temper":"nosy","days":2{extra}}}]}}"#);
        let friend = |extra: &str| parse_lineup(text(extra).as_bytes()).unwrap().remove(0);
        assert_eq!((friend("").pc, friend("").news), (None, None), "from an older server");
        assert_eq!((friend(r#","pc":7,"news":[]"#).pc, friend(r#","pc":7,"news":[]"#).news), (None, None), "still in the lineup");
        let got = friend(&format!(r#","pc":{},"news":{}"#, serde_json::to_string(&pc).unwrap(), serde_json::to_string(&news).unwrap()));
        assert_eq!((got.pc, got.news), (Some(pc), Some(news)));
    }

    #[test]
    fn standing_goes_both_ways_and_a_bad_one_costs_nothing() {
        let standing = Standing { level: 23, prestige: 4, master: 0, purse: Shells::pow10(20), things: 12, envelope: None, ..Standing::default() };
        let post = CardPost { standing: Some(standing), ..CardPost::default() };
        let sent = serde_json::to_string(&post).unwrap();
        assert_eq!(serde_json::from_str::<CardPost>(&sent).unwrap(), post);
        // What an app from before sends.
        assert_eq!(serde_json::from_str::<CardPost>(r#"{"card":null}"#).unwrap().standing, None);
        assert_eq!(serde_json::from_str::<CardPost>(r#"{"card":null,"standing":7}"#).unwrap().standing, None);
        let friend = |extra: &str| {
            let text = format!(r#"{{"friends":[{{"key":"k","name":"Pixel","species":"fox","glow":"mint","accent":"amber","temper":"nosy","days":2{extra}}}]}}"#);
            parse_lineup(text.as_bytes()).unwrap().remove(0).standing
        };
        assert_eq!(friend(""), None, "from an older site");
        assert_eq!(friend(r#","standing":{"level":"many"}"#), None, "still in the lineup");
        assert_eq!(friend(r#","standing":{"level":3,"purse":900,"later":true}"#), Some(Standing { level: 3, purse: 900u32.into(), ..Standing::default() }));
        let wild = Standing { level: 999, prestige: 99, master: 5, purse: Shells::MAX, things: u32::MAX, envelope: Some(Envelope::Eagle), ..Standing::default() }.honest();
        assert_eq!((wild.level, wild.prestige, wild.master, wild.purse, wild.things, wild.envelope), (50, 10, 5, Shells::PURSE, 1_000, Some(Envelope::Eagle)));
        // An envelope is only a Master's.
        assert_eq!(Standing { prestige: 9, ..wild }.honest().envelope, None);
        // An opened one goes both ways, one from a later version is none, and
        // the card stays either way.
        let opened = Standing { envelope: Some(Envelope::Maple), ..wild };
        let sent = serde_json::to_string(&opened).unwrap();
        assert!(sent.contains(r#""envelope":"maple""#), "{sent}");
        assert_eq!(serde_json::from_str::<Standing>(&sent).unwrap(), opened);
        assert!(!serde_json::to_string(&Standing::default()).unwrap().contains("envelope"));
        for odd in [r#""narwhal""#, "7", "null"] {
            let got = friend(&format!(r#","standing":{{"level":3,"envelope":{odd}}}"#)).unwrap();
            assert_eq!((got.level, got.envelope), (3, None), "{odd}");
        }
        assert_eq!(friend(r#","standing":{"level":3,"envelope":"eagle"}"#).unwrap().envelope, Some(Envelope::Eagle));
    }

    #[test]
    fn every_kind_turns_up() {
        let all: Vec<Buddy> = ids(4000).map(|id| Buddy::of(&id)).collect();
        // Worked out from an id alone: only the first eight, as before there were more.
        assert_eq!(all.iter().map(|b| b.species).collect::<HashSet<_>>(), Species::FIRST.iter().copied().collect());
        assert_eq!(Species::FIRST.last(), Some(&Species::Hare));
        assert_eq!(all.iter().map(|b| b.temper).collect::<HashSet<_>>().len(), 5);
        assert_eq!(all.iter().map(|b| (b.glow, b.accent)).collect::<HashSet<_>>().len(), 12);
        assert!(all.iter().all(|b| b.glow != b.accent));
    }

    #[test]
    fn growing_up_takes_its_time() {
        use Stage::*;
        let by_days = |d| Stage::of(d, 0);
        assert_eq!([0, 5, 6, 29].map(by_days), [Hatchling, Hatchling, Fledgling, Fledgling]);
        assert_eq!([30, 179, 180, 9999].map(by_days), [Grown, Grown, Elder, Elder]);
        // Doing something every day: Fledgling twice as fast, Grown in three
        // weeks, and Elder not a day sooner.
        let busy = |d| Stage::of(d, d * EXTRA_A_DAY);
        assert_eq!([2, 3, 20, 21, 179, 180].map(busy), [Hatchling, Fledgling, Fledgling, Grown, Grown, Elder]);
        // However many points, the days have to pass.
        assert_eq!([1, 20, 179].map(|d| Stage::of(d, u32::MAX)), [Fledgling, Fledgling, Grown]);
    }

    #[test]
    fn a_deck_goes_with_the_card_and_only_as_a_word() {
        let card = Card { name: "Pixel".into(), buddy: Buddy::of("x"), days: 1, hat: None, best: 0, extra: 0, feats: vec![], grown: None, night: None, worn: None, pulse: vec![], deck: Some("buddy_court".into()), camo: None };
        let json = serde_json::to_string(&card).unwrap();
        assert_eq!(serde_json::from_str::<Card>(&json).unwrap().honest(0).deck.as_deref(), Some("buddy_court"));
        for odd in ["a word far too long to be one", "Marbles!"] {
            assert_eq!(Card { deck: Some(odd.into()), ..card.clone() }.honest(0).deck, None);
        }
        let odd = r#"{"name":"Pixel","species":"fox","glow":"mint","accent":"amber","temper":"nosy","days":2,"deck":7}"#;
        assert_eq!(serde_json::from_str::<Card>(odd).unwrap().deck, None);
    }

    #[test]
    fn polar_pulse_bests_are_cut_down_and_put_together() {
        let ride = |aurora, percent, pearls| NightBest { aurora, percent, pearls };
        let mut card = Card { name: "Pixel".into(), buddy: Buddy::of("x"), days: 1, hat: None, best: 0, extra: 0, feats: vec![], grown: None, night: None, worn: None, pulse: vec![ride(true, 40, 3), ride(true, 250, 9)], deck: None, camo: None };
        card.pulse.extend([NightBest::default(); 40]);
        let card = card.honest(FIRST_DAY);
        assert_eq!((card.pulse.len(), &card.pulse[..2]), (MAX_NIGHTS, &[ride(false, 40, 0), ride(true, 100, 3)][..]));

        let mut mine = vec![ride(false, 62, 0)];
        NightBest::merge(&mut mine, &[ride(false, 30, 0), ride(false, 100, 2)]);
        assert_eq!(mine, [ride(false, 62, 0), ride(false, 100, 2)]);

        // An Aurora clear ranks over a clear with every pearl, and that over nearly home.
        assert!(ride(true, 100, 0) > ride(false, 100, 3) && ride(false, 100, 0) > ride(false, 99, 0));
        // A list from a newer Banada that can't be read costs only itself.
        let odd = r#"{"name":"Pixel","species":"fox","glow":"mint","accent":"amber","temper":"nosy","days":2,"pulse":"soon"}"#;
        assert!(serde_json::from_str::<Card>(odd).unwrap().pulse.is_empty());
    }

    #[test]
    fn a_card_is_cut_down_to_what_is_possible() {
        let card = |days, extra| Card {
            name: "Pixel".into(),
            buddy: Buddy::of("x"),
            days,
            hat: None,
            best: 0,
            extra,
            feats: ["regular", "furniture", "handy", "handy", "made_up"].map(String::from).to_vec(),
            grown: None,
            night: None, worn: None, deck: None,
            pulse: vec![],
            camo: None,
        };
        let after = |days: u64| FIRST_DAY + days * 86_400;
        let forged = card(9999, u32::MAX).honest(after(10));
        // 12 days, all done every day, and two weeks' bonus days.
        assert_eq!((forged.days, forged.extra, forged.stage()), (12, 140, Stage::Fledgling));
        assert_eq!(forged.feats, ["handy", "regular"]);
        // An honest one passes as it is, but for words nobody knows.
        let fine = card(8, 31).honest(after(10));
        assert_eq!((fine.days, fine.extra), (8, 31));
        // A server whose clock is wrong doesn't break anything.
        assert_eq!(card(1, 4).honest(5).days, 1);
    }

    #[test]
    fn an_older_banadas_card_still_reads() {
        let old = r#"{"name":"Pixel","species":"fox","glow":"mint","accent":"amber","temper":"nosy","days":21,"best":3}"#;
        let card: Card = serde_json::from_str(old).unwrap();
        assert_eq!((card.stage(), card.extra, card.feats.len()), (Stage::Fledgling, 0, 0));
        assert_eq!(card.buddy.aura, None);
    }

    #[test]
    fn a_card_carries_its_aura_and_survives_one_it_cannot_read() {
        let buddy = Buddy { aura: Some(Aura::of("x")), ..Buddy::of("x") };
        let card = Card { name: "Pixel".into(), buddy, days: 1, hat: None, best: 0, extra: 0, feats: vec![], grown: None, night: None, worn: None, pulse: vec![], deck: None, camo: None };
        let mut sent = serde_json::to_value(&card).unwrap();
        assert_eq!(serde_json::from_value::<Card>(sent.clone()).unwrap(), card);
        sent["aura"]["tilt"] = 120.into();
        assert_eq!(serde_json::from_value::<Card>(sent.clone()).unwrap().buddy.aura.unwrap().tilt, crate::aura::TILT);
        sent["aura"]["shape"] = "tornado".into();
        assert_eq!(serde_json::from_value::<Card>(sent.clone()).unwrap().buddy.aura, None);
        // Banada 0.16 sent this.
        sent["aurora"] = true.into();
        assert!(serde_json::from_value::<Card>(sent).is_ok());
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
        assert_eq!(c.buddies["a"].aura, None);
        // Left out when empty, so other pack lists stay byte-identical.
        let plain = crate::catalog::Catalog::parse(br#"{"schema_version":1,"entries":[]}"#).unwrap();
        assert!(!serde_json::to_string(&plain).unwrap().contains("buddies"));
    }

    #[test]
    fn a_lineup_skips_friends_it_cannot_read() {
        let card = Card { name: "Pixel".into(), buddy: Buddy::of("x"), days: 21, hat: Some("toque".into()), best: 1980, extra: 0, feats: vec![], grown: None, night: None, worn: None, pulse: vec![], deck: None, camo: None };
        let friend = Friend { key: pick_key("x"), owner: "Sam".into(), card, here: true, treats: false, status: None, pc: None, news: None, song: None, jam: None, crown: false, spot: vec![], at_table: false, at_holdem: false, tusk: false, night_crown: false, standing: None, holds: vec![], at: None };
        let mut unicorn = serde_json::to_value(&friend).unwrap();
        unicorn["species"] = "unicorn".into();
        let answer = serde_json::json!({ "friends": [friend, unicorn] }).to_string();
        assert_eq!(parse_lineup(answer.as_bytes()), Some(vec![friend]));
        assert_eq!(parse_lineup(b"ok"), None);
        // One this version can't read isn't gone.
        let keys = |text: &str| parse_lineup_keys(text.as_bytes());
        let newer = r#"{"friends":[{"key":"a","species":"unicorn"},{"key":"b"}]}"#;
        assert_eq!(parse_lineup(newer.as_bytes()), Some(vec![]));
        assert_eq!(keys(newer), Some(vec!["a".into(), "b".into()]));
        assert_eq!([keys(r#"{"friends":[{"key":"a"},{}]}"#), keys("ok")], [None, None]);
    }

    #[test]
    fn words_match_what_is_written() {
        assert!(Species::ALL.iter().all(|s| serde_json::to_value(s).unwrap() == s.word()));
        assert!(Temper::ALL.iter().all(|t| serde_json::to_value(t).unwrap() == t.word()));
        assert!(Feat::ALL.iter().all(|f| serde_json::to_value(f).unwrap() == f.word() && Feat::of(f.word()) == Some(*f)));
        assert!(Glow::ALL.iter().all(|g| serde_json::to_value(g).unwrap() == g.word()));
    }

    #[test]
    fn a_reroll_is_always_another_free_animal() {
        let taken = [Species::Penguin, Species::Bear, Species::Owl];
        for id in ids(500) {
            let own = Buddy::of_among(&id, &taken).species;
            let new = Species::reroll(&id, own, &taken).unwrap();
            assert!(new != own && !taken.contains(&new));
            assert_eq!(Species::reroll(&id, own, &taken), Some(new), "asking again changes nothing");
        }
        // Nothing but their own is free: no repeat, no reroll.
        let others: Vec<Species> = Species::ALL.iter().copied().filter(|s| *s != Species::Fox).collect();
        assert!(ids(200).all(|id| !Species::ICE.contains(&Species::reroll(&id, Species::Fox, &[]).unwrap())));
        assert_eq!(Species::reroll("a", Species::Fox, &others), None);
    }

    #[test]
    fn a_gift_of_shells_goes_up_to_a_full_purse_and_no_further() {
        let shells = |by: Shells| Gift { id: "g".into(), shells: ShellChange { less: false, by }, ..Gift::default() }.cleaned().unwrap().shells.by;
        assert_eq!(shells(Shells::pow10(12)), Shells::pow10(12));
        assert_eq!(shells(Shells::MAX), Shells::PURSE);
    }

    #[test]
    fn an_edit_counts_as_something_and_is_cleaned() {
        let edit = Edit { name: Some("  A very long name indeed ".into()), hats: Some(vec!["toque".into(), "Not A Word".into()]), ..Edit::default() };
        let gift = Gift { id: "g1".into(), edit: Some(edit), ..Gift::default() };
        assert!(!gift.is_empty());
        let got = gift.cleaned().unwrap().edit.unwrap();
        assert_eq!(got.name.as_deref(), Some("A very long na"));
        assert_eq!(got.hats.unwrap(), ["toque"]);
        assert!(Gift { id: "g2".into(), edit: Some(Edit::default()), ..Gift::default() }.is_empty());
    }

    #[test]
    fn skippers_get_a_free_animal_too() {
        let ids = || (0..500).map(|i| format!("pc-{i}"));
        // A new hatch can be any of them.
        assert_eq!(ids().map(|id| Buddy::of_among(&id, &[]).species).collect::<HashSet<_>>(), Species::BASIC.iter().copied().collect());
        let taken = [Species::Penguin, Species::Bear, Species::Owl];
        for id in ids() {
            let b = Buddy::of_among(&id, &taken);
            assert!(!taken.contains(&b.species));
            // Only the animal differs from the id's own.
            assert_eq!(Buddy { species: Buddy::of(&id).species, ..b }, Buddy::of(&id));
        }
        assert_eq!(Species::free(Species::BASIC).len(), Species::BASIC.len());
        assert!(Species::all_taken(Species::BASIC) && !Species::all_taken(&taken));
        assert_eq!(parse_taken(br#"{"taken":["fox","unicorn","owl"]}"#), [Species::Fox, Species::Owl]);
    }

    /// A post and an answer from before the village, and ones with it, read
    /// both ways.
    #[test]
    fn the_spot_is_read_by_old_and_new() {
        let old: CardPost = serde_json::from_str(r#"{"card": null}"#).unwrap();
        assert!(old.spot.is_empty() && !serde_json::to_string(&old).unwrap().contains("spot"));
        let new: CardPost = serde_json::from_str(r#"{"spot": ["flag", "moon", "flag", "chair", "fort"], "later": 1}"#).unwrap();
        assert_eq!(new.spot, ["flag", "chair"]);
        for odd in [r#"{"spot": 4}"#, r#"{"spot": [1, 2]}"#, r#"{"spot": null}"#] {
            assert!(serde_json::from_str::<CardPost>(odd).unwrap().spot.is_empty(), "{odd}");
        }
        let card = Card { name: "Pixel".into(), buddy: Buddy::of("a"), days: 1, hat: None, best: 0, extra: 0, feats: vec![], grown: None, night: None, worn: None, pulse: vec![], deck: None, camo: None };
        let friend = Friend { key: "k".into(), owner: "Sam".into(), card, here: true, status: None, pc: None, news: None, treats: false, at_table: false, song: None, jam: None, spot: vec!["flag".into()], crown: false, at_holdem: false, tusk: false, night_crown: false, standing: None, holds: vec![], at: None };
        let mut answer = serde_json::to_value(&friend).unwrap();
        let read = |v: serde_json::Value| parse_lineup(serde_json::json!({ "friends": [v] }).to_string().as_bytes()).unwrap().remove(0);
        assert_eq!(read(answer.clone()), friend);
        answer.as_object_mut().unwrap().remove("spot");
        assert!(read(answer).spot.is_empty());
    }

    #[test]
    fn the_holdem_seat_and_tusk_are_left_out_when_off() {
        let card = Card { name: "Pixel".into(), buddy: Buddy::of("a"), days: 1, hat: None, best: 0, extra: 0, feats: vec![], grown: None, night: None, worn: None, pulse: vec![], deck: None, camo: None };
        let mut friend = Friend { key: "k".into(), owner: "Sam".into(), card, here: true, treats: false, status: None, pc: None, news: None, song: None, jam: None, crown: false, spot: vec![], at_table: false, at_holdem: false, tusk: false, night_crown: false, standing: None, holds: vec![], at: None };
        let plain = serde_json::to_string(&friend).unwrap();
        assert!(!plain.contains("at_holdem") && !plain.contains("tusk"));
        assert_eq!(serde_json::from_str::<Friend>(&plain).unwrap(), friend);
        (friend.at_holdem, friend.tusk) = (true, true);
        let both = serde_json::to_string(&friend).unwrap();
        assert!(both.contains(r#""at_holdem":true"#) && both.contains(r#""tusk":true"#));
        assert_eq!(serde_json::from_str::<Friend>(&both).unwrap(), friend);
    }
}

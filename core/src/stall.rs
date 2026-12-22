//! The owner's own Snow Market things ("New on the stall"): a picture, a name,
//! a line and a price, added in Banada Admin without a release. Like Polar
//! Pulse's music pack (`music`), the site serves them only while access control
//! is on (`/stall.json`, its `.sig`, `/stall/<sha256>`), `stall.json` is signed
//! with the content key and names each picture's size and SHA-256.
//!
//! Everything read here is checked, signed or not: the pack's text never
//! becomes a file name, and a picture is measured from its first bytes before
//! anything is set aside to decode it.

mod picture;

use serde::{Deserialize, Deserializer, Serialize};

pub use picture::{decode, decode_within, measure, Picture};

use crate::{
    error::{Error, Result},
    manifest::Sha256,
    pc::days_since_1970,
    shells::Shells,
};

/// What tells this apart from everything else the content key signs.
pub const KIND: &str = "banada-stall";
pub const SCHEMA: u32 = 1;
/// The most things there can be.
pub const MAX_THINGS: usize = 200;
/// A picture is at most this wide and this tall.
pub const MAX_SIDE: u32 = 512;
/// And at most this many bytes.
pub const MAX_PICTURE: u64 = 512 * 1024;
/// The longest name, and the longest line about a thing, in characters.
pub const MAX_NAME: usize = 32;
pub const MAX_ABOUT: usize = 140;
/// How long an id is.
pub const ID_LENGTH: std::ops::RangeInclusive<usize> = 3..=40;

/// Where a thing goes on Home.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Place {
    /// It stands by the igloo.
    Ground,
    /// It hangs over it.
    Sky,
}

impl Place {
    pub const ALL: [Place; 2] = [Place::Ground, Place::Sky];

    pub fn word(self) -> &'static str {
        match self {
            Place::Ground => "ground",
            Place::Sky => "sky",
        }
    }
}

/// How a thing moves. The movement is done by code on the one picture
/// (`banada_ui::motion`); the pack only says which.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Motion {
    Sway,
    Bob,
    Spin,
    Breathe,
    Hop,
    Flicker,
    Glow,
    Wiggle,
    Drift,
}

impl Motion {
    pub const ALL: [Motion; 9] = [Motion::Sway, Motion::Bob, Motion::Spin, Motion::Breathe, Motion::Hop, Motion::Flicker, Motion::Glow, Motion::Wiggle, Motion::Drift];

    pub fn word(self) -> &'static str {
        match self {
            Motion::Sway => "sway",
            Motion::Bob => "bob",
            Motion::Spin => "spin",
            Motion::Breathe => "breathe",
            Motion::Hop => "hop",
            Motion::Flicker => "flicker",
            Motion::Glow => "glow",
            Motion::Wiggle => "wiggle",
            Motion::Drift => "drift",
        }
    }

    /// What Admin calls it.
    pub fn label(self) -> &'static str {
        match self {
            Motion::Sway => "Sway",
            Motion::Bob => "Bob",
            Motion::Spin => "Spin",
            Motion::Breathe => "Breathe",
            Motion::Hop => "Hop",
            Motion::Flicker => "Flicker",
            Motion::Glow => "Glow",
            Motion::Wiggle => "Wiggle",
            Motion::Drift => "Drift",
        }
    }

    pub fn of_word(word: &str) -> Option<Motion> {
        Motion::ALL.into_iter().find(|m| m.word() == word)
    }
}

/// The paces: 1 slow, 2 normal, 3 quick.
pub const PACES: std::ops::RangeInclusive<u8> = 1..=3;
pub const NORMAL_PACE: u8 = 2;

/// A motion that isn't a word is left out, so it never costs the whole thing.
fn a_word<'de, D: Deserializer<'de>>(d: D) -> std::result::Result<Option<String>, D::Error> {
    Ok(serde_json::Value::deserialize(d)?.as_str().map(str::to_owned))
}

/// Likewise for the pace; anything that isn't a small number is no pace at all
/// (0), which stands still.
fn a_pace<'de, D: Deserializer<'de>>(d: D) -> std::result::Result<Option<u8>, D::Error> {
    let value = serde_json::Value::deserialize(d)?;
    Ok((!value.is_null()).then(|| value.as_u64().and_then(|n| u8::try_from(n).ok()).unwrap_or(0)))
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Thing {
    /// Made once by Admin, never reused: what owners have it by.
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub about: String,
    pub price: Shells,
    /// "YYYY-MM-DD": not on the stall before.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from: Option<String>,
    /// Taken off the stall. Whoever has it keeps it.
    #[serde(default)]
    pub off: bool,
    /// A `Place`'s word.
    pub kind: String,
    /// A `Motion`'s word; nothing: still. Read through `movement`.
    #[serde(default, skip_serializing_if = "Option::is_none", deserialize_with = "a_word")]
    pub motion: Option<String>,
    /// How fast it moves (`PACES`).
    #[serde(default, skip_serializing_if = "Option::is_none", deserialize_with = "a_pace")]
    pub pace: Option<u8>,
    pub w: u16,
    pub h: u16,
    pub size: u64,
    pub sha256: Sha256,
}

/// Text that is only what it looks like: no control characters, and nothing
/// that turns the reading direction or hides.
fn plain(text: &str) -> bool {
    !text.chars().any(|c| c.is_control() || crate::upload::is_invisible(c) || matches!(c, '\u{2028}' | '\u{2029}'))
}

pub fn is_id(id: &str) -> bool {
    ID_LENGTH.contains(&id.len()) && id.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}

impl Thing {
    pub fn place(&self) -> Option<Place> {
        Place::ALL.into_iter().find(|p| p.word() == self.kind)
    }

    /// How it moves and how fast. `None`: still, also for a motion or a pace
    /// this Banada doesn't know. No pace at all is the normal one.
    pub fn movement(&self) -> Option<(Motion, u8)> {
        let motion = Motion::of_word(self.motion.as_deref()?)?;
        let pace = self.pace.unwrap_or(NORMAL_PACE);
        PACES.contains(&pace).then_some((motion, pace))
    }

    /// Is it for sale on `today` ("YYYY-MM-DD")?
    pub fn for_sale(&self, today: &str) -> bool {
        !self.off && self.from.as_deref().is_none_or(|from| from <= today)
    }

    /// What is wrong with it, in plain words.
    pub fn check(&self) -> std::result::Result<(), &'static str> {
        let name = self.name.chars().count();
        if !is_id(&self.id) {
            Err("its id is wrong")
        } else if !(1..=MAX_NAME).contains(&name) || self.name.trim().is_empty() {
            Err("the name has to be 1 to 32 characters")
        } else if self.about.chars().count() > MAX_ABOUT {
            Err("the line about it can be 140 characters at most")
        } else if !plain(&self.name) || !plain(&self.about) {
            Err("the text has hidden characters in it")
        } else if self.price.is_zero() || self.price > Shells::PURSE {
            Err("the price has to be at least 1 shell and no more than a purse can hold")
        } else if self.from.as_deref().is_some_and(|d| days_since_1970(d).is_none()) {
            Err("the date has to be written like 2027-03-01")
        } else if self.place().is_none() {
            Err("it has to stand on the ground or hang in the sky")
        } else if !(1..=MAX_SIDE).contains(&u32::from(self.w)) || !(1..=MAX_SIDE).contains(&u32::from(self.h)) {
            Err("the picture's measurements are wrong")
        } else if self.size == 0 || self.size > MAX_PICTURE {
            Err("the picture is too big")
        } else {
            Ok(())
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Pack {
    /// When it was published (Unix seconds): an older one is refused.
    pub issued: u64,
    pub things: Vec<Thing>,
    /// How many entries were left out as unusable. Admin never writes over a
    /// pack it couldn't read whole.
    pub left_out: usize,
}

#[derive(Serialize, Deserialize)]
struct Wire<T> {
    kind: String,
    schema: u32,
    issued: u64,
    things: Vec<T>,
}

impl Pack {
    /// Read `bytes`, only after their signature was checked. A thing that
    /// can't be used is left out, and the rest stays.
    pub fn parse(bytes: &[u8]) -> Result<Pack> {
        let bad = |why: &str| Error::ContentRejected(format!("the stall: {why}"));
        let wire: Wire<serde_json::Value> = serde_json::from_slice(bytes).map_err(|_| bad("it can't be read"))?;
        if wire.kind != KIND || wire.schema != SCHEMA {
            return Err(bad("it isn't a stall this Banada knows"));
        }
        if wire.things.len() > MAX_THINGS {
            return Err(bad("there are too many things on it"));
        }
        let listed = wire.things.len();
        let mut things: Vec<Thing> = Vec::new();
        for value in wire.things {
            let Ok(thing) = serde_json::from_value::<Thing>(value) else { continue };
            if thing.check().is_ok() && !things.iter().any(|t| t.id == thing.id) {
                things.push(thing);
            }
        }
        let left_out = listed - things.len();
        Ok(Pack { issued: wire.issued, things, left_out })
    }

    /// The bytes to sign and publish.
    pub fn to_bytes(&self) -> Vec<u8> {
        let wire = Wire { kind: KIND.to_owned(), schema: SCHEMA, issued: self.issued, things: self.things.iter().collect::<Vec<_>>() };
        // Plain data: this can't fail.
        serde_json::to_vec_pretty(&wire).unwrap_or_default()
    }

    pub fn thing(&self, id: &str) -> Option<&Thing> {
        self.things.iter().find(|t| t.id == id)
    }
}

/// The picture of `thing` from `bytes`: the size and hash the signed pack
/// names, then decoded within the limits, and as large as the pack says.
pub fn picture_of(thing: &Thing, bytes: &[u8]) -> Result<Picture> {
    let bad = |why: &str| Error::ContentRejected(format!("a stall picture: {why}"));
    if bytes.len() as u64 != thing.size || Sha256::of_bytes(bytes) != thing.sha256 {
        return Err(bad("it isn't the file the stall names"));
    }
    let picture = decode(bytes).map_err(bad)?;
    if (picture.width, picture.height) != (u32::from(thing.w), u32::from(thing.h)) {
        return Err(bad("its measurements don't match the stall"));
    }
    Ok(picture)
}

#[cfg(test)]
mod tests {
    use super::*;

    pub(crate) fn thing(id: &str) -> Thing {
        Thing { id: id.to_owned(), name: "A thing".into(), about: "It is a thing.".into(), price: 500u32.into(), from: None, off: false, kind: "ground".into(), motion: None, pace: None, w: 64, h: 48, size: 100, sha256: Sha256::of_bytes(b"x") }
    }

    fn pack(things: Vec<Thing>) -> Pack {
        Pack { issued: 7, things, left_out: 0 }
    }

    #[test]
    fn a_sound_pack_reads_back() {
        let mut sky = thing("moon-lamp-ab12");
        (sky.kind, sky.price, sky.from) = ("sky".into(), Shells::pow10(40), Some("2027-03-01".into()));
        let given = pack(vec![thing("abc"), sky]);
        assert_eq!(Pack::parse(&given.to_bytes()).unwrap(), given);
    }

    #[test]
    fn a_bad_thing_is_left_out_and_the_rest_stays() {
        let breaks: [fn(&mut Thing); 17] = [
            |t| t.id = "ab".into(),
            |t| t.id = "Big".into(),
            |t| t.id = "../x".into(),
            |t| t.id = "a".repeat(41),
            |t| t.name = String::new(),
            |t| t.name = "   ".into(),
            |t| t.name = "n".repeat(33),
            |t| t.name = "a\nb".into(),
            |t| t.name = "gnp\u{202e}exe".into(),
            |t| t.about = "a".repeat(141),
            |t| t.about = "x\u{2066}y".into(),
            |t| t.price = Shells::ZERO,
            |t| t.price = Shells::PURSE + Shells::from(1u32),
            |t| t.from = Some("soon".into()),
            |t| t.kind = "water".into(),
            |t| t.w = 513,
            |t| t.size = MAX_PICTURE + 1,
        ];
        for (n, wreck) in breaks.into_iter().enumerate() {
            let mut bad = thing("bad-one");
            wreck(&mut bad);
            let got = Pack::parse(&pack(vec![bad, thing("good")]).to_bytes()).unwrap();
            assert_eq!((got.things.len(), got.left_out), (1, 1), "break {n}");
        }
        // Something that isn't a thing at all, and the same id twice.
        let text = String::from_utf8(pack(vec![thing("good"), thing("good")]).to_bytes()).unwrap();
        let text = text.replacen("\"things\": [", "\"things\": [5, {\"id\": \"x\"},", 1);
        let got = Pack::parse(text.as_bytes()).unwrap();
        assert_eq!((got.things.len(), got.left_out), (1, 3));
        // The longest that is allowed.
        let mut long = thing(&"a".repeat(40));
        (long.name, long.about, long.price, long.w, long.h, long.size) = ("é".repeat(32), "é".repeat(140), Shells::PURSE, 512, 512, MAX_PICTURE);
        assert_eq!(long.check(), Ok(()));
    }

    #[test]
    fn what_is_not_a_stall_is_refused_whole() {
        let many = |n| pack((0..n).map(|i| thing(&format!("thing-{i}"))).collect()).to_bytes();
        assert_eq!(Pack::parse(&many(MAX_THINGS)).unwrap().things.len(), 200);
        assert!(Pack::parse(&many(MAX_THINGS + 1)).is_err());
        for wrong in [
            br#"{"kind":"banada-music-pack","schema":1,"issued":1,"things":[]}"#.as_slice(),
            br#"{"kind":"banada-stall","schema":2,"issued":1,"things":[]}"#,
            br#"{"schema_version":3,"packs":[]}"#,
            b"<html>",
        ] {
            assert!(Pack::parse(wrong).is_err());
        }
    }

    #[test]
    fn a_movement_is_optional_and_an_unknown_one_stands_still() {
        let still = thing("abc");
        let text = String::from_utf8(pack(vec![still.clone()]).to_bytes()).unwrap();
        assert!(!text.contains("motion") && !text.contains("pace"), "left out when still");
        assert_eq!(still.movement(), None);
        for motion in Motion::ALL {
            let mut moving = thing("abc");
            (moving.motion, moving.pace) = (Some(motion.word().into()), Some(3));
            let got = Pack::parse(&pack(vec![moving]).to_bytes()).unwrap();
            assert_eq!(got.things[0].movement(), Some((motion, 3)));
        }
        let with = |extra: &str| {
            let text = text.replacen("\"kind\": \"ground\"", &format!("\"kind\": \"ground\", {extra}"), 1);
            let got = Pack::parse(text.as_bytes()).unwrap();
            assert_eq!((got.things.len(), got.left_out), (1, 0), "{extra}: the thing stays");
            got.things[0].movement()
        };
        assert_eq!(with(r#""motion": "bob""#), Some((Motion::Bob, NORMAL_PACE)));
        for unknown in [r#""motion": "teleport""#, r#""motion": 7"#, r#""motion": "bob", "pace": 0"#, r#""motion": "bob", "pace": 4"#, r#""motion": "bob", "pace": 999"#, r#""motion": "bob", "pace": "quick""#, r#""pace": 2"#] {
            assert_eq!(with(unknown), None, "{unknown}");
        }
        // Apps from before 0.40.0 read such a pack: they only ignore fields
        // they don't know, so `Thing` must never deny them.
        assert!(with(r#""something_new": [1]"#).is_none());
    }

    #[test]
    fn for_sale_from_its_day_until_it_goes_off() {
        let mut t = thing("abc");
        assert!(t.for_sale("2026-12-22"));
        t.from = Some("2027-01-01".into());
        assert!(!t.for_sale("2026-12-31") && t.for_sale("2027-01-01"));
        t.off = true;
        assert!(!t.for_sale("2027-02-01"));
    }

    #[test]
    fn a_picture_has_to_be_the_one_the_pack_names() {
        let png = picture::tests::png(16, 8, png::ColorType::Rgba, |_, _| [1, 2, 3, 0]);
        let mut t = thing("abc");
        (t.w, t.h, t.size, t.sha256) = (16, 8, png.len() as u64, Sha256::of_bytes(&png));
        assert_eq!(picture_of(&t, &png).unwrap().width, 16);
        let mut other = png.clone();
        *other.last_mut().unwrap() ^= 1;
        assert!(picture_of(&t, &other).is_err(), "another file");
        t.w = 32;
        assert!(picture_of(&t, &png).is_err(), "not the size it says");
    }
}

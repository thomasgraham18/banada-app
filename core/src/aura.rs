//! Auras: the northern lights around a buddy. Every buddy has one, each is
//! its own, and none is rarer or better than another. Built from the first
//! meeting's answers (`quiz`) and the install id, or from the id alone.
//!
//! What is seen is an edge light round the buddy, the same for everybody, and
//! one `Signature`, in the aura's two colours. The recipe is written as it was
//! before the redesign, so every friend keeps theirs and older Banadas still
//! read it: `motion`, `pace`, `charm` and `strands` no longer show.

use serde::{Deserialize, Serialize};

use crate::buddy::{digest, traits};

traits! {
    /// How it moves.
    Motion {
        Drift = "drift", "Drifts";
        Shimmer = "shimmer", "Shimmers";
        Bounce = "bounce", "Bounces";
    }
}

traits! {
    /// Which `Signature` it has: two shapes share the companion.
    Shape {
        // The words are what the shapes were first called; they are in
        // friends' files, so they stay.
        #[serde(rename = "halo")]
        Flare = "halo", "Companion";
        #[serde(rename = "rings")]
        Shockwave = "rings", "Ground mark";
        #[serde(rename = "ribbons")]
        Bolts = "ribbons", "Companion";
        #[serde(rename = "curtain")]
        Blizzard = "curtain", "Ribbon";
    }
}

traits! {
    /// The three small things floating in it.
    Charm {
        // Still written "hearts", their first name: older Banadas drop an
        // aura with a word they don't know.
        #[serde(rename = "hearts", alias = "embers")]
        Embers = "hearts", "Embers";
        Fish = "fish", "Fish";
        Stars = "stars", "Sparks";
        Steam = "steam", "Steam";
        Snowflakes = "snowflakes", "Snowflakes";
    }
}

traits! {
    /// Its two colours, two pairs for each of a buddy's four glows (in the
    /// order of `Glow::ALL`). Coral is fine here: it is no button.
    Colours {
        CyanViolet = "cyan_violet", "Cyan + violet";
        CyanMint = "cyan_mint", "Cyan + mint";
        MintAmber = "mint_amber", "Mint + amber";
        MintCyan = "mint_cyan", "Mint + cyan";
        AmberCoral = "amber_coral", "Amber + coral";
        AmberWhite = "amber_white", "Amber + warm white";
        VioletMint = "violet_mint", "Violet + mint";
        VioletCoral = "violet_coral", "Violet + coral";
    }
}

/// The one thing besides the edge light that an aura shows.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Signature {
    /// One small light circling the buddy.
    Companion,
    /// A rune ring in the snow under it.
    GroundMark,
    /// One band of northern light round it.
    Ribbon,
}

impl Signature {
    pub const ALL: [Signature; 3] = [Signature::Companion, Signature::GroundMark, Signature::Ribbon];

    /// The shape a new choice of it is written as.
    pub fn shape(self) -> Shape {
        match self {
            Signature::Companion => Shape::Flare,
            Signature::GroundMark => Shape::Shockwave,
            Signature::Ribbon => Shape::Blizzard,
        }
    }

    pub fn label(self) -> &'static str {
        self.shape().label()
    }
}

impl Shape {
    pub fn signature(self) -> Signature {
        match self {
            Shape::Flare | Shape::Bolts => Signature::Companion,
            Shape::Shockwave => Signature::GroundMark,
            Shape::Blizzard => Signature::Ribbon,
        }
    }
}

/// The liveliest an aura gets (`Aura::pace`).
pub const PACE: u8 = 3;
/// It leans at most this many degrees, either way.
pub const TILT: i8 = 15;
/// Its two colours mix at most this much, in percent.
pub const SHADE: u8 = 20;

/// The recipe an aura is drawn from.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Serialize, Deserialize)]
pub struct Aura {
    pub motion: Motion,
    /// How lively, 0 to `PACE`.
    pub pace: u8,
    pub colours: Colours,
    pub shape: Shape,
    pub charm: Charm,
    // The rest is its fingerprint, always from the install id: two friends
    // who answer the same still get different auras.
    /// Where its waves are, 0 to 255 for once around.
    pub phase: u8,
    /// How far it leans, in degrees.
    pub tilt: i8,
    /// A blizzard's streaks or a flare's points.
    pub strands: u8,
    /// How far each colour leans to the other, in percent.
    pub shade: u8,
}

impl Shape {
    /// The fewest and the most streaks or points it is drawn with.
    fn strands(self) -> (u8, u8) {
        match self {
            Shape::Blizzard => (5, 7),
            Shape::Flare => (7, 11),
            Shape::Shockwave | Shape::Bolts => (2, 2),
        }
    }
}

/// Choices from an install id that have nothing to do with each other.
pub(crate) struct Dice([u8; 32], usize);

impl Dice {
    pub(crate) fn new(purpose: &str, install_id: &str) -> Dice {
        Dice(digest(purpose, install_id), 0)
    }

    /// 0 to `n - 1`. Sixteen throws at most.
    pub(crate) fn below(&mut self, n: usize) -> usize {
        let at = self.1;
        self.1 += 2;
        usize::from(u16::from_be_bytes([self.0[at], self.0[at + 1]])) % n
    }

    fn one<T: Copy>(&mut self, all: &[T]) -> T {
        all[self.below(all.len())]
    }
}

impl Aura {
    /// The aura of somebody who skipped the questions: all of it from the
    /// install id, everything equally likely. Changing this or
    /// `with_fingerprint` changes friends' auras.
    pub fn of(install_id: &str) -> Aura {
        let mut dice = Dice::new("banada-aura", install_id);
        let motion = dice.one(Motion::ALL);
        let pace = if motion == Motion::Shimmer { 0 } else { 1 + dice.below(usize::from(PACE)) as u8 };
        Aura::with_fingerprint(install_id, motion, pace, dice.one(Colours::ALL), dice.one(Shape::ALL), dice.one(Charm::ALL))
    }

    pub(crate) fn with_fingerprint(install_id: &str, motion: Motion, pace: u8, colours: Colours, shape: Shape, charm: Charm) -> Aura {
        let mut dice = Dice::new("banada-aura-fingerprint", install_id);
        let (fewest, most) = shape.strands();
        Aura {
            motion,
            pace,
            colours,
            shape,
            charm,
            phase: dice.below(256) as u8,
            tilt: dice.below(2 * TILT as usize + 1) as i8 - TILT,
            strands: fewest + dice.below(usize::from(most - fewest) + 1) as u8,
            shade: dice.below(usize::from(SHADE) + 1) as u8,
        }
    }

    /// Within what can be drawn, whatever a file or a friend's app says.
    pub fn tidy(mut self) -> Aura {
        let (fewest, most) = self.shape.strands();
        self.pace = self.pace.min(PACE);
        self.tilt = self.tilt.clamp(-TILT, TILT);
        self.strands = self.strands.clamp(fewest, most);
        self.shade = self.shade.min(SHADE);
        self
    }
}

/// An aura from a file or another app: one this version can't read is left
/// out, rather than its whole buddy.
pub(crate) fn lenient<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Option<Aura>, D::Error> {
    let value = serde_json::Value::deserialize(d)?;
    Ok(serde_json::from_value::<Option<Aura>>(value).ok().flatten().map(Aura::tidy))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    fn all() -> Vec<Aura> {
        (0..4000).map(|i| Aura::of(&format!("{i:032x}"))).collect()
    }

    #[test]
    fn nothing_is_rare() {
        let all = all();
        let share = |n: usize, of: usize| {
            let even = 4000 / of;
            assert!((even * 8 / 10..=even * 12 / 10).contains(&n), "{n} of 4000, expected about {even}");
        };
        Motion::ALL.iter().for_each(|m| share(all.iter().filter(|a| a.motion == *m).count(), 3));
        Shape::ALL.iter().for_each(|s| share(all.iter().filter(|a| a.shape == *s).count(), 4));
        Charm::ALL.iter().for_each(|c| share(all.iter().filter(|a| a.charm == *c).count(), 5));
        Colours::ALL.iter().for_each(|c| share(all.iter().filter(|a| a.colours == *c).count(), 8));
    }

    #[test]
    fn it_never_changes_and_stays_in_range() {
        assert!(all().iter().all(|a| a.tidy() == *a));
        let counts = |shape| all().iter().filter(|a| a.shape == shape).map(|a| a.strands).collect::<HashSet<_>>().len();
        assert_eq!((counts(Shape::Blizzard), counts(Shape::Flare)), (3, 5));
        // A fixed example: if this fails, friends' auras would change.
        let a = Aura::of("0123456789abcdef0123456789abcdef");
        assert_eq!(serde_json::to_string(&a).unwrap(), PINNED);
    }

    const PINNED: &str = r#"{"motion":"bounce","pace":2,"colours":"violet_mint","shape":"curtain","charm":"snowflakes","phase":37,"tilt":-1,"strands":6,"shade":18}"#;

    #[test]
    fn a_strange_one_is_cut_to_size() {
        let wild = Aura { pace: 200, tilt: -90, strands: 255, shade: 100, ..Aura::of("x") }.tidy();
        assert_eq!((wild.pace, wild.tilt, wild.shade), (PACE, -TILT, SHADE));
        assert!(wild.strands <= 11);
    }

    #[test]
    fn embers_are_written_as_hearts() {
        // Both words are read; only the one older Banadas know is written.
        for word in ["hearts", "embers"] {
            let aura: Aura = serde_json::from_str(&PINNED.replace("snowflakes", word)).unwrap();
            assert_eq!(aura.charm, Charm::Embers);
            assert_eq!(serde_json::to_value(aura).unwrap()["charm"], "hearts");
        }
    }

    #[test]
    fn words_match_what_is_written() {
        assert!(Motion::ALL.iter().all(|w| serde_json::to_value(w).unwrap() == w.word()));
        assert!(Shape::ALL.iter().all(|w| serde_json::to_value(w).unwrap() == w.word()));
        assert!(Charm::ALL.iter().all(|w| serde_json::to_value(w).unwrap() == w.word()));
        assert!(Colours::ALL.iter().all(|w| serde_json::to_value(w).unwrap() == w.word()));
    }
}

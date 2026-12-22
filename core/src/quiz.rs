//! The four questions before a buddy hatches. The answers tilt which buddy
//! comes out and build its aura; the install id still makes the final roll,
//! so the same PC with the same answers always gets the same buddy.
//!
//! The answers stay on the player's PC. Only what came of them (the buddy
//! and its aura) is ever shared.

use serde::{Deserialize, Serialize};

use crate::{
    aura::{Aura, Charm, Colours, Dice, Motion, Shape},
    buddy::{digest, traits, Buddy, Glow, Species, Temper},
};

traits! {
    /// What was grabbed off the cracking ice.
    Grab {
        Hand = "hand", "Your friend's hand";
        Rod = "rod", "The fishing rod";
        Compass = "compass", "The compass";
        Cocoa = "cocoa", "The hot cocoa";
        Nothing = "nothing", "Nothing";
    }
}

/// What the player answered.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub struct Answers {
    /// "Cat or dog?": -3 (cats) to 3 (dogs).
    pub pull: i8,
    /// "Rate a banana": 1 to 10, and 11 for off the scale.
    pub banana: u8,
    /// "When do you feel most like yourself?": 0 (sunrise) to 5 (3 AM).
    pub hour: u8,
    pub grab: Grab,
    /// How long the grab took, in milliseconds.
    pub grab_ms: u32,
}

/// The most the rope can be pulled, either way.
pub const PULL: i8 = 3;
/// Off the scale.
pub const BANANAS: u8 = 11;
/// The six stops of the sky dial.
pub const HOURS: [&str; 6] = ["Sunrise", "Morning", "Afternoon", "Sunset", "Late night", "3 AM"];
/// How long the ice waits, in milliseconds.
pub const GRAB_MS: u32 = 5000;
/// A grab faster than this is a brave one.
const QUICK_MS: u32 = 1000;

/// What an answer says back: a line and a trait.
pub type Reply = (&'static str, &'static str);

pub fn pull_reply(pull: i8) -> Reply {
    const LINES: [&str; 7] = [
        "Cat person. Absolutely.", "Mostly cats.", "Cats, a little.", "Both. Obviously.", "Dogs, a little.", "Mostly dogs.",
        "Dog person. No question.",
    ];
    let word = match pull {
        ..0 => "Solo cat",
        0 => "Fence sitter",
        _ => "Pack animal",
    };
    (LINES[(pull.clamp(-PULL, PULL) + PULL) as usize], word)
}

pub fn banana_reply(banana: u8) -> Reply {
    const LINES: [&str; 11] = [
        "Who hurt you?", "Harsh.", "Not a fan.", "It's a snack.", "Perfectly average.", "Fine, actually.", "Solid fruit.",
        "Big fan.", "Nearly perfect.", "No notes.", "Off the scale. Respect.",
    ];
    let word = match banana {
        ..=3 => "Tough critic",
        4..=6 => "Fair judge",
        7..=10 => "Easy to please",
        _ => "Banana devotee",
    };
    (LINES[usize::from(banana.clamp(1, BANANAS)) - 1], word)
}

pub fn hour_reply(hour: u8) -> Reply {
    const REPLIES: [Reply; 6] = [
        ("Up with the sun.", "Early bird"),
        ("Coffee, then conquer.", "Early bird"),
        ("Peak hours, midday.", "Daytimer"),
        ("Golden hour person.", "Twilight"),
        ("The house is quiet. Finally.", "Night owl"),
        ("Everyone's asleep. Not you.", "Night owl"),
    ];
    REPLIES[usize::from(hour).min(5)]
}

pub fn grab_reply(grab: Grab) -> Reply {
    match grab {
        Grab::Hand => ("You grabbed your friend. Loyal to the end.", "Loyal"),
        Grab::Rod => ("You grabbed the rod. Already thinking about dinner.", "Practical"),
        Grab::Compass => ("You grabbed the compass. So, where next?", "Explorer"),
        Grab::Cocoa => ("You grabbed the cocoa. Priorities.", "Cosy"),
        Grab::Nothing => ("You grabbed nothing. Bold.", "Froze solid"),
    }
}

/// The glow a banana score leans toward.
pub fn banana_glow(banana: u8) -> Glow {
    match banana {
        ..=3 => Glow::Violet,
        4..=6 => Glow::Cyan,
        7..=8 => Glow::Mint,
        _ => Glow::Amber,
    }
}

/// The place in `weights` that the install id lands on: twice the weight,
/// twice as likely.
fn roll(salt: &str, install_id: &str, weights: &[u32]) -> usize {
    let d = digest(&format!("banada-buddy-quiz-{salt}"), install_id);
    let mut at = u64::from_be_bytes([d[0], d[1], d[2], d[3], d[4], d[5], d[6], d[7]]) % u64::from(weights.iter().sum::<u32>());
    for (i, w) in weights.iter().enumerate() {
        match at.checked_sub(u64::from(*w)) {
            Some(rest) => at = rest,
            None => return i,
        }
    }
    0
}

/// One point for everything, so nothing is ever ruled out, plus these.
fn weights<T: PartialEq>(all: &[T], extra: &[(T, u32)]) -> Vec<u32> {
    all.iter().map(|t| 1 + extra.iter().filter(|(e, _)| e == t).map(|(_, n)| n).sum::<u32>()).collect()
}

impl Answers {
    fn species_weights(&self) -> Vec<u32> {
        use Species::*;
        let far = u32::from(self.pull.unsigned_abs());
        let mut extra = match self.pull {
            1.. => vec![(Fox, far), (Hare, far / 2)],
            0 => vec![],
            _ => vec![(Seal, far), (Owl, far / 2)],
        };
        // Lynx for the cat people, otter for the dog people.
        match self.pull {
            1.. => extra.push((Otter, far / 2)),
            0 => {}
            _ => extra.push((Lynx, far)),
        }
        let (most, some) = match self.hour {
            0 => (Puffin, Hare),
            1 => (Penguin, Puffin),
            2 => (Seal, Bear),
            3 => (Fox, Bear),
            4 => (Narwhal, Owl),
            _ => (Owl, Narwhal),
        };
        extra.extend([(most, 4), (some, 2)]);
        let also = match self.hour {
            0 | 2 => Reindeer,
            1 => Otter,
            3 | 4 => Lynx,
            _ => Crab,
        };
        extra.push((also, 3));
        // The steady ones hold on, the playful ones reach out; grab nothing
        // and a crab may turn up.
        extra.extend_from_slice(match self.grab {
            Grab::Hand => &[(Otter, 2), (Penguin, 2)],
            Grab::Rod => &[(Bear, 2), (Penguin, 2)],
            Grab::Compass => &[(Reindeer, 2), (Hare, 2)],
            Grab::Cocoa => &[(Bear, 2), (Hare, 2)],
            Grab::Nothing => &[(Crab, 4)],
        });
        weights(Species::BASIC, &extra)
    }

    fn temper_weights(&self) -> Vec<u32> {
        use Temper::*;
        let far = u32::from(self.pull.unsigned_abs());
        let mut extra = match self.pull {
            1.. => vec![(Chatty, far), (Nosy, far.div_ceil(2))],
            0 => vec![(Nosy, 1)],
            _ => vec![(Sleepy, far), (Gremlin, far.div_ceil(2))],
        };
        if far == 3 {
            extra.push((Brave, 1));
        }
        extra.push((
            match self.grab {
                Grab::Hand => Chatty,
                Grab::Rod => Brave,
                Grab::Compass => Nosy,
                Grab::Cocoa => Sleepy,
                Grab::Nothing => Gremlin,
            },
            3,
        ));
        if self.grab != Grab::Nothing && self.grab_ms < QUICK_MS {
            extra.push((Brave, 1));
        }
        weights(Temper::ALL, &extra)
    }

    /// The buddy these answers and this install id make together. Changing
    /// it doesn't swap anybody's (each is saved once it hatched), but two
    /// versions would then hatch different ones.
    pub fn buddy(&self, install_id: &str) -> Buddy {
        self.buddy_among(install_id, &[])
    }

    /// The same, but never a species in `taken`: the roll is only among the
    /// free ones, still tilted by the answers. With nothing taken it is
    /// `buddy`; with everything taken the roll is over all again.
    pub fn buddy_among(&self, install_id: &str, taken: &[Species]) -> Buddy {
        let free = Species::free(taken);
        let by_species: Vec<u32> =
            Species::BASIC.iter().zip(self.species_weights()).map(|(s, w)| if free.contains(s) { w } else { 0 }).collect();
        let glow = Glow::ALL[roll("glow", install_id, &weights(Glow::ALL, &[(banana_glow(self.banana), 4)]))];
        Buddy {
            species: Species::BASIC[roll("species", install_id, &by_species)],
            glow,
            accent: Buddy::accent_for(install_id, glow),
            temper: Temper::ALL[roll("temper", install_id, &self.temper_weights())],
            aura: None,
        }
    }

    /// The animals of the north, the one these answers fit best first: rolled
    /// one after another without putting back. The first is `buddy`'s.
    pub fn ranked(&self, install_id: &str) -> Vec<Species> {
        let mut weights = self.species_weights();
        let mut order = Vec::with_capacity(weights.len());
        for n in 0..weights.len() {
            let salt = if n == 0 { "species".to_owned() } else { format!("species-{n}") };
            let at = roll(&salt, install_id, &weights);
            weights[at] = 0;
            order.push(Species::BASIC[at]);
        }
        order
    }

    /// The aura these answers and this install id make together.
    pub fn aura(&self, install_id: &str) -> Aura {
        let motion = match self.pull {
            ..0 => Motion::Drift,
            0 => Motion::Shimmer,
            _ => Motion::Bounce,
        };
        let pairs = match banana_glow(self.banana) {
            Glow::Cyan => [Colours::CyanViolet, Colours::CyanMint],
            Glow::Mint => [Colours::MintAmber, Colours::MintCyan],
            Glow::Amber => [Colours::AmberCoral, Colours::AmberWhite],
            Glow::Violet => [Colours::VioletMint, Colours::VioletCoral],
        };
        let shape = match self.hour {
            0 | 1 => Shape::Flare,
            2 => Shape::Shockwave,
            3 => Shape::Bolts,
            _ => Shape::Blizzard,
        };
        let charm = match self.grab {
            Grab::Hand => Charm::Embers,
            Grab::Rod => Charm::Fish,
            Grab::Compass => Charm::Stars,
            Grab::Cocoa => Charm::Steam,
            Grab::Nothing => Charm::Snowflakes,
        };
        let pair = pairs[Dice::new("banada-aura-pair", install_id).below(2)];
        Aura::with_fingerprint(install_id, motion, self.pull.unsigned_abs().min(PULL as u8), pair, shape, charm)
    }

    /// The four traits, in the order of the questions.
    pub fn traits(&self) -> [&'static str; 4] {
        [pull_reply(self.pull).1, banana_reply(self.banana).1, hour_reply(self.hour).1, grab_reply(self.grab).1]
    }

    /// The "How we met" card: each answer in plain words, and its trait.
    pub fn how_we_met(&self) -> [(String, &'static str); 4] {
        const PULLS: [&str; 7] = [
            "Cat person, absolutely", "Cat person, mostly", "Cat person, a little", "Cats and dogs, both", "Dog person, a little",
            "Dog person, mostly", "Dog person, no question",
        ];
        const WHEN: [&str; 6] = ["at sunrise", "in the morning", "in the afternoon", "at sunset", "late at night", "at 3 AM"];
        let grabbed = match self.grab {
            Grab::Hand => "Grabbed a friend's hand",
            Grab::Rod => "Grabbed the fishing rod",
            Grab::Compass => "Grabbed the compass",
            Grab::Cocoa => "Grabbed the hot cocoa",
            Grab::Nothing => "Grabbed nothing at all",
        };
        let words = [
            PULLS[(self.pull.clamp(-PULL, PULL) + PULL) as usize].to_owned(),
            format!("Gave a banana {} / 10", self.banana.clamp(1, BANANAS)),
            format!("Most themselves {}", WHEN[usize::from(self.hour).min(5)]),
            grabbed.to_owned(),
        ];
        let mut traits = self.traits().into_iter();
        words.map(|w| (w, traits.next().unwrap_or_default()))
    }

    /// Up in the small hours, and so is their buddy.
    pub fn night_owl(&self) -> bool {
        self.hour >= 4
    }

    pub fn early_bird(&self) -> bool {
        self.hour <= 1
    }

    pub fn tough_critic(&self) -> bool {
        self.banana <= 3
    }

    pub fn easy_to_please(&self) -> bool {
        self.banana >= 7
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    const BOARD: Answers = Answers { pull: 2, banana: 2, hour: 5, grab: Grab::Hand, grab_ms: 1800 };
    const ID: &str = "0123456789abcdef0123456789abcdef";

    fn ids(n: u32) -> impl Iterator<Item = String> {
        (0..n).map(|i| format!("{i:032x}"))
    }

    fn every_answer() -> impl Iterator<Item = Answers> {
        (-PULL..=PULL).flat_map(|pull| {
            (1..=BANANAS).flat_map(move |banana| {
                (0..6).flat_map(move |hour| {
                    Grab::ALL.iter().flat_map(move |&grab| [400, 2000].map(|grab_ms| Answers { pull, banana, hour, grab, grab_ms }))
                })
            })
        })
    }

    #[test]
    fn the_boards_example() {
        // 3 AM, mostly dogs and a friend's hand: the animals in `Species::BASIC`'s order.
        let w = BOARD.species_weights();
        assert_eq!(w, [1, 3, 1, 5, 3, 3, 1, 2, 1, 1, 4, 4]);
        let percent: Vec<u32> = w.iter().map(|w| (w * 100 + 14) / 29).collect();
        assert_eq!(percent, [3, 10, 3, 17, 10, 10, 3, 7, 3, 3, 14, 14]);
        // And the roll follows them.
        let owls = ids(4000).filter(|id| BOARD.buddy(id).species == Species::Owl).count();
        assert!((600..=780).contains(&owls), "{owls} of 4000");
    }

    #[test]
    fn every_weight_is_as_agreed() {
        let a = |pull, hour, grab, grab_ms| Answers { pull, banana: 5, hour, grab, grab_ms };
        let species = |pull, hour| a(pull, hour, Grab::Rod, 2000).species_weights();
        assert_eq!(species(0, 0), [5, 1, 1, 1, 1, 3, 3, 3, 4, 1, 1, 1]);
        assert_eq!(species(0, 1), [3, 1, 1, 1, 1, 7, 3, 1, 1, 1, 4, 1]);
        assert_eq!(species(0, 2), [1, 1, 5, 1, 1, 3, 5, 1, 4, 1, 1, 1]);
        assert_eq!(species(3, 3), [1, 8, 1, 1, 1, 3, 5, 2, 1, 4, 2, 1]);
        assert_eq!(species(-3, 4), [1, 1, 4, 4, 5, 3, 3, 1, 1, 7, 1, 1]);
        // sleepy, nosy, brave, chatty, gremlin
        let temper = |pull, grab, ms| a(pull, 0, grab, ms).temper_weights();
        assert_eq!(temper(2, Grab::Hand, 2000), [1, 2, 1, 6, 1]);
        assert_eq!(temper(3, Grab::Rod, 999), [1, 3, 6, 4, 1]);
        assert_eq!(temper(0, Grab::Compass, 1000), [1, 5, 1, 1, 1]);
        assert_eq!(temper(-3, Grab::Cocoa, 2000), [7, 1, 2, 1, 3]);
        assert_eq!(temper(-1, Grab::Nothing, 0), [2, 1, 1, 1, 5]);
        assert_eq!([1, 3, 4, 6, 7, 8, 9, 11].map(banana_glow), {
            use Glow::*;
            [Violet, Violet, Cyan, Cyan, Mint, Mint, Amber, Amber]
        });
    }

    /// Over all the answers no animal is much likelier than another.
    #[test]
    fn every_animal_has_about_the_same_chance() {
        let mut share = [0.0_f64; 12];
        let all = every_answer().count() as f64;
        for answers in every_answer() {
            let w = answers.species_weights();
            let sum = f64::from(w.iter().sum::<u32>());
            for (s, w) in share.iter_mut().zip(w) {
                *s += f64::from(w) / sum / all;
            }
        }
        assert_eq!(share.len(), Species::BASIC.len());
        assert!(share.iter().all(|s| (0.065..=0.105).contains(s)), "{share:?}");
    }

    #[test]
    fn same_pc_and_answers_same_buddy() {
        for answers in every_answer() {
            let b = answers.buddy(ID);
            assert_eq!((b, answers.aura(ID)), (answers.buddy(ID), answers.aura(ID)));
            assert_ne!(b.glow, b.accent);
            assert_eq!(answers.aura(ID).tidy(), answers.aura(ID));
        }
        // Nothing is ruled out, whatever the answers.
        assert_eq!(ids(4000).map(|id| BOARD.buddy(&id).species).collect::<HashSet<_>>().len(), Species::BASIC.len());
        assert_eq!(ids(4000).map(|id| BOARD.buddy(&id).temper).collect::<HashSet<_>>().len(), 5);
        assert_eq!(ids(4000).map(|id| BOARD.buddy(&id).glow).collect::<HashSet<_>>().len(), 4);
    }

    #[test]
    fn the_aura_follows_the_answers() {
        let aura = BOARD.aura(ID);
        assert_eq!((aura.motion, aura.pace, aura.shape, aura.charm), (Motion::Bounce, 2, Shape::Blizzard, Charm::Embers));
        assert!(matches!(aura.colours, Colours::VioletMint | Colours::VioletCoral));
        let both: HashSet<_> = ids(50).map(|id| BOARD.aura(&id).colours).collect();
        assert_eq!(both.len(), 2, "the install id picks one of the two pairs");
        let other = Answers { pull: 0, banana: 11, hour: 1, grab: Grab::Nothing, grab_ms: GRAB_MS }.aura(ID);
        assert_eq!((other.motion, other.pace, other.shape, other.charm), (Motion::Shimmer, 0, Shape::Flare, Charm::Snowflakes));
        assert!(matches!(other.colours, Colours::AmberCoral | Colours::AmberWhite));
    }

    #[test]
    fn nobody_gets_an_animal_somebody_holds() {
        assert_eq!(BOARD.buddy_among(ID, &[]), BOARD.buddy(ID), "nothing taken, nothing changes");
        // All but one taken: the one left is the only possible roll.
        let left = Species::Seal;
        let taken: Vec<Species> = Species::BASIC.iter().copied().filter(|s| *s != left).collect();
        assert!(ids(300).all(|id| BOARD.buddy_among(&id, &taken).species == left));
        // Still random among the rest, and the answers still tilt it.
        let some = [Species::Puffin, Species::Fox];
        let seen: HashSet<_> = ids(2000).map(|id| BOARD.buddy_among(&id, &some).species).collect();
        assert_eq!(seen.len(), Species::BASIC.len() - 2);
        assert!(!seen.contains(&Species::Puffin) && !seen.contains(&Species::Fox));
        // Everything taken: a repeat, not a crash.
        assert!(ids(50).all(|id| Species::BASIC.contains(&BOARD.buddy_among(&id, Species::BASIC).species)));
    }

    #[test]
    fn two_friends_with_the_same_answers_look_different() {
        let auras: Vec<Aura> = ids(10).map(|id| BOARD.aura(&id)).collect();
        assert_eq!(auras.iter().collect::<HashSet<_>>().len(), 10);
        assert!(auras.windows(2).all(|p| (p[0].phase, p[0].tilt) != (p[1].phase, p[1].tilt)));
    }

    #[test]
    fn how_we_met_reads_like_the_board() {
        let card = BOARD.how_we_met();
        let rows: Vec<(&str, &str)> = card.iter().map(|(a, t)| (a.as_str(), *t)).collect();
        assert_eq!(rows, [
            ("Dog person, mostly", "Pack animal"),
            ("Gave a banana 2 / 10", "Tough critic"),
            ("Most themselves at 3 AM", "Night owl"),
            ("Grabbed a friend's hand", "Loyal"),
        ]);
    }

    #[test]
    fn answers_from_a_damaged_file_do_no_harm() {
        let odd = Answers { pull: -128, banana: 0, hour: 200, grab: Grab::Hand, grab_ms: 0 };
        odd.how_we_met();
        odd.buddy(ID);
        assert_eq!(odd.aura(ID).pace, 3);
        assert_eq!(banana_reply(255).1, "Banana devotee");
    }
}

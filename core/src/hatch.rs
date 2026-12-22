//! The three shapes a hatch offers (`POST /hatch`). The app lists the animals
//! it can draw, best match first; the site knows who is a friend and what
//! others hold, picks three and holds them for a while, so two friends are
//! never offered the same one at once.

use serde::{Deserialize, Serialize};

use crate::buddy::Species;

/// How many are offered.
pub const SHAPES: usize = 3;
/// How long the site holds an offer.
pub const HOLD_SECS: u64 = 10 * 60;
/// The most a question may weigh.
pub const MAX_BYTES: usize = 2048;

/// What the app asks.
#[derive(Clone, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Ask {
    /// The animals this Banada can draw, best match first (their words).
    pub can: Vec<String>,
}

/// What the site answers.
#[derive(Clone, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Answer {
    pub shapes: Vec<String>,
}

impl Ask {
    pub fn new(can: &[Species]) -> Ask {
        Ask { can: can.iter().map(|s| s.word().to_owned()).collect() }
    }

    /// The animals this version knows, each once, in the app's order.
    pub fn species(&self) -> Vec<Species> {
        known(&self.can)
    }
}

impl Answer {
    pub fn species(&self) -> Vec<Species> {
        let mut shapes = known(&self.shapes);
        shapes.truncate(SHAPES);
        shapes
    }
}

fn known(words: &[String]) -> Vec<Species> {
    let mut all = Vec::new();
    for species in words.iter().filter_map(|w| Species::of_word(w)) {
        if !all.contains(&species) {
            all.push(species);
        }
    }
    all
}

/// Three of `can` for one friend. `of_the_ice`: they are in the friends'
/// series; if the app can't draw any of it yet, they get the north like
/// everybody. Animals in `held` only fill the places nothing free is left for.
pub fn pick(can: &[Species], of_the_ice: bool, held: &[Species]) -> Vec<Species> {
    let ice = of_the_ice && can.iter().any(|s| Species::ICE.contains(s));
    let pool = can.iter().copied().filter(|s| if ice { Species::ICE.contains(s) } else { Species::BASIC.contains(s) });
    let (free, taken): (Vec<Species>, Vec<Species>) = pool.partition(|s| !held.contains(s));
    free.into_iter().chain(taken).take(SHAPES).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn three_free_ones_in_the_apps_order() {
        use Species::*;
        let can = [Fox, Seal, Owl, Crab, Hare];
        assert_eq!(pick(&can, false, &[Seal]), [Fox, Owl, Crab]);
        // Nothing of the series to draw: a friend of it gets the north.
        assert_eq!(pick(&can, true, &[]), [Fox, Seal, Owl]);
        // A repeat beats no buddy.
        assert_eq!(pick(&can, false, &[Fox, Seal, Owl, Crab]), [Hare, Fox, Seal]);
        assert_eq!(pick(&[], false, &[]), []);
    }

    #[test]
    fn unknown_and_repeated_words_are_left_out() {
        let ask = Ask { can: ["fox", "unicorn", "fox", "owl"].map(String::from).to_vec() };
        assert_eq!(ask.species(), [Species::Fox, Species::Owl]);
    }
}

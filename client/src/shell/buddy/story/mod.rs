//! The story: why the legends woke up, told by the buddy itself in five
//! chapters about a week apart, by Mr. Walrus in hints at his tables, and by
//! Nana Moss and Pip over their counters. Small talk only, never a pop-up.
//!
//! One sentence holds it all: the legends didn't wake because the winter
//! ended, they woke because somebody finally kept a fire going.
//!
//! How to write for it: every line fits a bubble (88 characters), the buddy
//! is talking to its own person ("you"), and it is never sad for long. A
//! chapter is a few beats said one after another. `after` are remarks it may
//! make any day once that chapter was heard. `{name}` is the buddy's name.
//!
//! Chapters and beats can be reworded, but never taken out or moved: friends
//! are halfway through them.

use banada_core::buddy::Species;

mod ice_one;
mod ice_two;
pub mod keeper;
mod north;
pub mod villagers;
pub mod walrus;

pub struct Chapter {
    /// On the buddy's page, once heard.
    pub title: &'static str,
    pub beats: &'static [&'static str],
    pub after: &'static [&'static str],
}

pub struct Story {
    pub species: Species,
    /// What it woke up holding, or has always carried: "a swim ring".
    #[allow(dead_code)] // Nothing shows it yet; it is what the words are written around.
    pub keeps: &'static str,
    pub chapters: [Chapter; 5],
    /// What it says about it as an Elder, once all five were heard.
    pub elder: &'static [&'static str],
}

const fn chapter(
    title: &'static str,
    beats: &'static [&'static str],
    after: &'static [&'static str],
) -> Chapter {
    Chapter {
        title,
        beats,
        after,
    }
}

/// The story of this kind of buddy.
pub fn of(species: Species) -> Option<&'static Story> {
    ice_one::STORIES
        .iter()
        .chain(ice_two::STORIES)
        .chain(north::STORIES)
        .find(|s| s.species == species)
}

//! Chip sets sold at the Snow Market: each chip's face and its side painted
//! flat, as textures the tables lay out at their own angle. The colour of each
//! value is the same in every set, and the big chip (worth ten of the largest)
//! is matte black with red slashes in every set, so neither can be mistaken.
//! A set changes only the drawing. The numbers are the table's own, on top.

use eframe::egui::{Color32, Context, TextureId};
use resvg::tiny_skia::Pixmap;

use crate::{decks, decks::Deck, sprite};

/// The sets, in the order they are sold: cheapest first. Each goes with a deck.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum ChipSet {
    Campfire,
    EightBit,
    NightDrive,
    DragonKeep,
    HighRoller,
    BuddyCourt,
    Tactical,
}

/// The big chip's place after the five of the rack.
pub const BIG: usize = 5;

/// What each value is: mint, sky, amber, pink, violet.
const COLORS: [&str; 5] = ["#35e0a8", "#45a8ff", "#ffa23f", "#ff5fb2", "#a47cff"];
/// Tactical's quieter take on the same five.
const DULL: [&str; 5] = ["#9dc48d", "#82aed6", "#d6ad6c", "#d68a9f", "#a797d0"];
const RED: &str = "#e0404f";

impl ChipSet {
    pub const ALL: [ChipSet; 7] = [ChipSet::Campfire, ChipSet::EightBit, ChipSet::NightDrive, ChipSet::DragonKeep, ChipSet::HighRoller, ChipSet::BuddyCourt, ChipSet::Tactical];

    /// The deck it goes with, whose name and price it shares.
    pub fn deck(self) -> Deck {
        match self {
            ChipSet::Campfire => Deck::Campfire,
            ChipSet::EightBit => Deck::EightBit,
            ChipSet::NightDrive => Deck::NightDrive,
            ChipSet::DragonKeep => Deck::DragonKeep,
            ChipSet::HighRoller => Deck::HighRoller,
            ChipSet::BuddyCourt => Deck::BuddyCourt,
            ChipSet::Tactical => Deck::Tactical,
        }
    }

    /// Its word in saved files. Never change one.
    pub fn word(self) -> &'static str {
        self.deck().word()
    }

    pub fn from_word(word: &str) -> Option<ChipSet> {
        ChipSet::ALL.into_iter().find(|s| s.word() == word)
    }

    pub fn label(self) -> &'static str {
        self.deck().label()
    }

    pub fn about(self) -> &'static str {
        match self {
            ChipSet::Campfire => "A slice of log with a glowing ember rim.",
            ChipSet::EightBit => "Blocky all the way round.",
            ChipSet::NightDrive => "Neon tubes, and a sunset behind the number.",
            ChipSet::DragonKeep => "Stone, dragon scales and brass studs.",
            ChipSet::HighRoller => "Gold edges and ivory diamonds.",
            ChipSet::BuddyCourt => "Paw prints round the rim. Mr. Walrus gets the big one.",
            ChipSet::Tactical => "Matte black, knurled edge and chevrons.",
        }
    }
}

/// The number on top of `chip` of `set`: its colour, and how far below the
/// face's middle it sits, of the face's height.
pub fn words(set: Option<ChipSet>, chip: usize) -> (Color32, f32) {
    let warm = Color32::from_rgb(0xff, 0xf3, 0xe0);
    if chip >= BIG {
        let down = if set.is_none_or(|s| s == ChipSet::Tactical) { 0.016 } else { 0.11 };
        return (Color32::from_rgb(0xe0, 0x40, 0x4f), down);
    }
    match set {
        Some(ChipSet::Campfire) => (Color32::from_rgb(0xff, 0xf1, 0xdc), 0.08),
        Some(ChipSet::EightBit | ChipSet::NightDrive) => (Color32::WHITE, 0.0),
        Some(ChipSet::DragonKeep) => (Color32::from_rgb(0x22, 0x1c, 0x22), 0.0),
        Some(ChipSet::HighRoller) => (Color32::from_rgb(0x17, 0x13, 0x10), 0.0),
        Some(ChipSet::BuddyCourt) => (Color32::from_rgb(0x1b, 0x16, 0x38), 0.065),
        Some(ChipSet::Tactical) => (sprite_color(DULL[chip]), 0.016),
        None => (warm, 0.0),
    }
}

fn sprite_color(hex: &str) -> Color32 {
    let n = u32::from_str_radix(&hex[1..], 16).unwrap_or(0);
    Color32::from_rgb((n >> 16) as u8, (n >> 8) as u8, n as u8)
}

/// The face of `chip`, about `across` pixels on screen. `set` `None` has one
/// only for the big chip: the rest are the table's own shapes.
pub fn face(ctx: &Context, set: Option<ChipSet>, chip: usize, across: f32) -> Option<TextureId> {
    if set.is_none() && chip < BIG {
        return None;
    }
    // A few sizes only, the next one up, so a moving window doesn't paint anew.
    let px = (across.ceil().max(1.0) as u32).next_power_of_two().clamp(64, 512);
    let key = format!("chip/{}/{}/face", set.map_or("plain", ChipSet::word), chip.min(BIG));
    sprite::kept(ctx, &key, [px, px], || face_pixels(set, chip.min(BIG), px)).map(|t| t.id())
}

/// The side of `chip` as a strip once round it: 0 degrees at its left end,
/// clockwise from the right as the screen has it.
pub fn side(ctx: &Context, set: Option<ChipSet>, chip: usize) -> Option<TextureId> {
    if set.is_none() && chip < BIG {
        return None;
    }
    let key = format!("chip/{}/{}/side", set.map_or("plain", ChipSet::word), chip.min(BIG));
    let size = [720, 32];
    sprite::kept(ctx, &key, size, || sprite::render([0.0, 0.0, 1440.0, 64.0], &art::side(set, chip.min(BIG)), size)).map(|t| t.id())
}

/// Premultiplied RGBA, `px` across: the chip's face, and the figure in the
/// middle of a big one.
fn face_pixels(set: Option<ChipSet>, chip: usize, px: u32) -> Option<Vec<u8>> {
    let (body, figure) = art::face(set, chip);
    let mut card = Pixmap::from_vec(sprite::render([0.0, 0.0, 512.0, 512.0], &body, [px, px])?, resvg::tiny_skia::IntSize::from_wh(px, px)?)?;
    if let Some(who) = figure {
        decks::stand_on(&mut card, who, [151.0, 108.0, 210.0, 150.0], px as f32 / 512.0);
    }
    Some(card.take())
}

mod art;

#[cfg(test)]
mod tests;

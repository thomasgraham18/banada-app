//! Each chip's pictures, by set and value, the big chip last. Baked from the
//! drawings; a part a chip hasn't got is `None`.

use super::{ChipSet, Files, BIG};

macro_rules! part {
    ($name:literal) => {
        include_bytes!(concat!("../../assets/chips/", $name, ".webp"))
    };
}

/// A Tactical chip's face while it can't be afforded.
pub(super) static CLASSIFIED: &[u8] = part!("classified");

pub(super) fn of(set: Option<ChipSet>, chip: usize) -> &'static Files {
    let all: &'static [Files; BIG + 1] = match set {
        None => &PLAIN,
        Some(ChipSet::Campfire) => &CAMPFIRE,
        Some(ChipSet::EightBit) => &EIGHT_BIT,
        Some(ChipSet::NightDrive) => &NIGHT_DRIVE,
        Some(ChipSet::DragonKeep) => &DRAGON_KEEP,
        Some(ChipSet::HighRoller) => &HIGH_ROLLER,
        Some(ChipSet::BuddyCourt) => &BUDDY_COURT,
        Some(ChipSet::Tactical) => &TACTICAL,
    };
    &all[chip]
}

static PLAIN: [Files; BIG + 1] = [
    Files { face: part!("plain-0-face"), small: None, side: part!("plain-0-side"), pulse: None, spin: Some(part!("plain-0-spin")) },
    Files { face: part!("plain-1-face"), small: None, side: part!("plain-1-side"), pulse: None, spin: Some(part!("plain-1-spin")) },
    Files { face: part!("plain-2-face"), small: None, side: part!("plain-2-side"), pulse: None, spin: Some(part!("plain-2-spin")) },
    Files { face: part!("plain-3-face"), small: None, side: part!("plain-3-side"), pulse: None, spin: Some(part!("plain-3-spin")) },
    Files { face: part!("plain-4-face"), small: None, side: part!("plain-4-side"), pulse: None, spin: Some(part!("plain-4-spin")) },
    Files { face: part!("plain-5-face"), small: None, side: part!("plain-5-side"), pulse: Some(part!("plain-5-pulse")), spin: Some(part!("plain-5-spin")) },
];

static CAMPFIRE: [Files; BIG + 1] = [
    Files { face: part!("campfire-0-face"), small: None, side: part!("campfire-0-side"), pulse: Some(part!("campfire-0-pulse")), spin: None },
    Files { face: part!("campfire-1-face"), small: None, side: part!("campfire-1-side"), pulse: Some(part!("campfire-1-pulse")), spin: None },
    Files { face: part!("campfire-2-face"), small: None, side: part!("campfire-2-side"), pulse: Some(part!("campfire-2-pulse")), spin: None },
    Files { face: part!("campfire-3-face"), small: None, side: part!("campfire-3-side"), pulse: Some(part!("campfire-3-pulse")), spin: None },
    Files { face: part!("campfire-4-face"), small: None, side: part!("campfire-4-side"), pulse: Some(part!("campfire-4-pulse")), spin: None },
    Files { face: part!("campfire-5-face"), small: None, side: part!("campfire-5-side"), pulse: Some(part!("campfire-5-pulse")), spin: None },
];

static EIGHT_BIT: [Files; BIG + 1] = [
    Files { face: part!("eight_bit-0-face"), small: None, side: part!("eight_bit-0-side"), pulse: Some(part!("eight_bit-0-pulse")), spin: None },
    Files { face: part!("eight_bit-1-face"), small: None, side: part!("eight_bit-1-side"), pulse: Some(part!("eight_bit-1-pulse")), spin: None },
    Files { face: part!("eight_bit-2-face"), small: None, side: part!("eight_bit-2-side"), pulse: Some(part!("eight_bit-2-pulse")), spin: None },
    Files { face: part!("eight_bit-3-face"), small: None, side: part!("eight_bit-3-side"), pulse: Some(part!("eight_bit-3-pulse")), spin: None },
    Files { face: part!("eight_bit-4-face"), small: None, side: part!("eight_bit-4-side"), pulse: Some(part!("eight_bit-4-pulse")), spin: None },
    Files { face: part!("eight_bit-5-face"), small: None, side: part!("eight_bit-5-side"), pulse: Some(part!("eight_bit-5-pulse")), spin: None },
];

static NIGHT_DRIVE: [Files; BIG + 1] = [
    Files { face: part!("night_drive-0-face"), small: None, side: part!("night_drive-0-side"), pulse: Some(part!("night_drive-0-pulse")), spin: None },
    Files { face: part!("night_drive-1-face"), small: None, side: part!("night_drive-1-side"), pulse: Some(part!("night_drive-1-pulse")), spin: None },
    Files { face: part!("night_drive-2-face"), small: None, side: part!("night_drive-2-side"), pulse: Some(part!("night_drive-2-pulse")), spin: None },
    Files { face: part!("night_drive-3-face"), small: None, side: part!("night_drive-3-side"), pulse: Some(part!("night_drive-3-pulse")), spin: None },
    Files { face: part!("night_drive-4-face"), small: None, side: part!("night_drive-4-side"), pulse: Some(part!("night_drive-4-pulse")), spin: None },
    Files { face: part!("night_drive-5-face"), small: None, side: part!("night_drive-5-side"), pulse: Some(part!("night_drive-5-pulse")), spin: None },
];

static DRAGON_KEEP: [Files; BIG + 1] = [
    Files { face: part!("dragon_keep-0-face"), small: None, side: part!("dragon_keep-0-side"), pulse: Some(part!("dragon_keep-0-pulse")), spin: Some(part!("dragon_keep-0-spin")) },
    Files { face: part!("dragon_keep-1-face"), small: None, side: part!("dragon_keep-1-side"), pulse: Some(part!("dragon_keep-1-pulse")), spin: Some(part!("dragon_keep-1-spin")) },
    Files { face: part!("dragon_keep-2-face"), small: None, side: part!("dragon_keep-2-side"), pulse: Some(part!("dragon_keep-2-pulse")), spin: Some(part!("dragon_keep-2-spin")) },
    Files { face: part!("dragon_keep-3-face"), small: None, side: part!("dragon_keep-3-side"), pulse: Some(part!("dragon_keep-3-pulse")), spin: Some(part!("dragon_keep-3-spin")) },
    Files { face: part!("dragon_keep-4-face"), small: None, side: part!("dragon_keep-4-side"), pulse: Some(part!("dragon_keep-4-pulse")), spin: Some(part!("dragon_keep-4-spin")) },
    Files { face: part!("dragon_keep-5-face"), small: None, side: part!("dragon_keep-5-side"), pulse: Some(part!("dragon_keep-5-pulse")), spin: None },
];

static HIGH_ROLLER: [Files; BIG + 1] = [
    Files { face: part!("high_roller-0-face"), small: None, side: part!("high_roller-0-side"), pulse: Some(part!("high_roller-0-pulse")), spin: None },
    Files { face: part!("high_roller-1-face"), small: None, side: part!("high_roller-1-side"), pulse: Some(part!("high_roller-1-pulse")), spin: None },
    Files { face: part!("high_roller-2-face"), small: None, side: part!("high_roller-2-side"), pulse: Some(part!("high_roller-2-pulse")), spin: None },
    Files { face: part!("high_roller-3-face"), small: None, side: part!("high_roller-3-side"), pulse: Some(part!("high_roller-3-pulse")), spin: None },
    Files { face: part!("high_roller-4-face"), small: None, side: part!("high_roller-4-side"), pulse: Some(part!("high_roller-4-pulse")), spin: None },
    Files { face: part!("high_roller-5-face"), small: None, side: part!("high_roller-5-side"), pulse: Some(part!("high_roller-5-pulse")), spin: None },
];

static BUDDY_COURT: [Files; BIG + 1] = [
    Files { face: part!("buddy_court-0-face"), small: Some(part!("buddy_court-0-small")), side: part!("buddy_court-0-side"), pulse: None, spin: None },
    Files { face: part!("buddy_court-1-face"), small: Some(part!("buddy_court-1-small")), side: part!("buddy_court-1-side"), pulse: None, spin: None },
    Files { face: part!("buddy_court-2-face"), small: Some(part!("buddy_court-2-small")), side: part!("buddy_court-2-side"), pulse: None, spin: None },
    Files { face: part!("buddy_court-3-face"), small: Some(part!("buddy_court-3-small")), side: part!("buddy_court-3-side"), pulse: None, spin: None },
    Files { face: part!("buddy_court-4-face"), small: Some(part!("buddy_court-4-small")), side: part!("buddy_court-4-side"), pulse: None, spin: None },
    Files { face: part!("buddy_court-5-face"), small: Some(part!("buddy_court-5-small")), side: part!("buddy_court-5-side"), pulse: None, spin: None },
];

static TACTICAL: [Files; BIG + 1] = [
    Files { face: part!("tactical-0-face"), small: None, side: part!("tactical-0-side"), pulse: Some(part!("tactical-0-pulse")), spin: None },
    Files { face: part!("tactical-1-face"), small: None, side: part!("tactical-1-side"), pulse: Some(part!("tactical-1-pulse")), spin: None },
    Files { face: part!("tactical-2-face"), small: None, side: part!("tactical-2-side"), pulse: Some(part!("tactical-2-pulse")), spin: None },
    Files { face: part!("tactical-3-face"), small: None, side: part!("tactical-3-side"), pulse: Some(part!("tactical-3-pulse")), spin: None },
    Files { face: part!("tactical-4-face"), small: None, side: part!("tactical-4-side"), pulse: Some(part!("tactical-4-pulse")), spin: None },
    Files { face: part!("tactical-5-face"), small: None, side: part!("tactical-5-side"), pulse: Some(part!("tactical-5-pulse")), spin: None },
];

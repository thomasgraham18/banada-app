//! How Mr. Walrus's words are lettered, wherever he talks: like "Ask Mr.
//! Walrus" on the Igloo 21 table, DM Mono Medium in warm white. Only what he
//! says: never a buddy's line, another villager's, or words about him.

use eframe::egui::{text::LayoutJob, Color32, FontId};

use crate::{mono_bold, pal};

/// The room from one line of his to the next, in font sizes.
pub const LEADING: f32 = 1.35;

/// DM Mono is wider than the body text, so past this many letters he talks a
/// little smaller.
const LONG: usize = 60;

/// His letters at `size`, already in points.
pub fn font(size: f32) -> FontId {
    mono_bold(size)
}

/// Their colour: warm white, or the theme's ink on a light ground.
pub fn ink() -> Color32 {
    pal::warm_white()
}

/// A line that wants more room.
pub fn long(words: &str) -> bool {
    words.chars().count() > LONG
}

/// The size for this line of his, where a short one is `size` units.
pub fn units(words: &str, size: f32) -> f32 {
    if long(words) {
        size * 0.92
    } else {
        size
    }
}

/// His words, wrapped at `wrap` points and never cut short.
pub fn job(words: &str, size: f32, wrap: f32) -> LayoutJob {
    let mut job = LayoutJob::simple(words.to_owned(), font(size), ink(), wrap);
    job.sections.iter_mut().for_each(|s| s.format.line_height = Some(size * LEADING));
    job
}

//! Brick by Brick's sounds, made here from a few notes and a little noise, so
//! that a tap can climb as the cube comes apart.

use eframe::egui;

/// What is heard.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Cue {
    /// The cube is tapped, this many bricks into it.
    Tap(u8),
    /// A block of the arch is pressed, counted from the left.
    Spot(u8),
    /// The ice, or a brick that is taken hold of.
    Knock,
    /// Bricks meet, this hard (metres a second).
    Clack(f32),
    /// A brick is picked up.
    Lift,
    /// A brick is hit in the air, this many times running.
    Toss(u8),
    /// Something that can't be had yet.
    No,
    /// The cube bursts.
    Burst,
    /// The new cube lands.
    Slam,
    /// A landmark stands.
    Build,
    /// A kind of crew doubles, or a tool is bought.
    Double,
    /// Mr. Walrus signs a page.
    Page,
    /// Spring: the ice drips.
    Drip(u8),
    /// A friend is waved at.
    Hello,
}

/// Something is heard now.
pub fn play(_cue: Cue) {}

/// Every frame: play what was asked for at `notch` (`None`: switched off).
pub fn tick(_ctx: &egui::Context, _notch: Option<u8>) {}

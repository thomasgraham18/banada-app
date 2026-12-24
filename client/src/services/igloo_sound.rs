//! Igloo 21's own band: the song that never ends, the layers that join when
//! much is riding, the room, and the sounds of a big win, all mixed here so
//! that they can step back for each other and start on the dot. The table says
//! what happens; the shell's `tick` says what may be heard.

/// A sound of a big win.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Hit {
    /// Step `1..=20` of a count, a note higher each time.
    Tick { step: u8, of: u8 },
    /// The count's last hit: 1 good, 2 big, 3 huge.
    Land(u8),
    /// His hidden card is lifted slowly, and comes down.
    Lift,
    Snap,
    /// The same for a card he draws in the hush.
    QuickSnap,
    /// His hidden card turned in the usual way.
    Turn,
    /// A rare hand is called out.
    Rare,
    /// The table's heartbeat, this strong (0 to 1).
    Thump(f32),
}

/// Play `hit` at egui's time `at`.
pub fn hit(_hit: Hit, _at: f64) {}

/// What waits is not played: the player skipped it.
pub fn cancel() {}

/// The song and the room go to `level` (1: as they are) in about `secs`.
pub fn bed(_level: f32, _secs: f32) {}

/// This many top bets are riding (0 to 3): layers of the song join.
pub fn stakes(_top_bets: usize) {}

/// The number burns, or no longer.
pub fn burn(_on: bool) {}

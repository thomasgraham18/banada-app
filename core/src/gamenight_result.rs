//! What a finished friends' game tells Game Night. Only the site server makes
//! these, when it is the one that knows how the game came out.

/// The games a Game Night can be about.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum NightGame {
    Igloo21,
    Holdem,
    Chess,
    Board,
    FourInARow,
    Fleet,
    Dice,
    Cards,
    Draw,
}

/// One finished game.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Finished {
    pub game: NightGame,
    /// Seconds since 1970, when it began and ended.
    pub started: u64,
    pub ended: u64,
    /// The friends who played, by their key on this site. Never a solo
    /// buddy or the Walrus.
    pub players: Vec<String>,
    /// Who won, from `players`. More than one on a shared win; empty on a
    /// draw, or if a buddy or the Walrus won.
    pub winners: Vec<String>,
    /// The one thing worth telling the others, if the game saw one.
    pub moment: Option<Moment>,
    /// Played for a pot, which has paid: no other prize.
    pub pot: bool,
}

/// A standout thing that happened in a game. Words come from a fixed list per
/// game, never free text; an app that does not know a word skips it.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Moment {
    pub word: String,
    /// The player it happened to, by key.
    pub about: String,
    /// The player who did it, if anyone did.
    pub by: Option<String>,
    /// A number for the line: moves, rounds, points.
    pub n: u32,
}

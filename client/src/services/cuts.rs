//! What Thomas cut from the app on December 24, 2026: nothing shows it and
//! nothing does it, but its code, settings and saves stay. Taking one line out
//! of `CUT` brings that one back.

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Cut {
    /// Points for using a tool, and the seven achievements for looking after
    /// the PC. The ones already won stay.
    PcChores,
    /// "Show my PC card".
    PcCard,
    /// "Show what I install and update".
    PackActivity,
    /// The page that asks about sharing before anything else (`shell::optins_page`).
    SharingPage,
    /// Spotify Jam invites: sharing one, and friends' on Home.
    SpotifyJam,
    /// "Play in voice" on the music player.
    PlayInVoice,
    /// Thaw & Order: its card in the game room, Home's line, the "in court"
    /// marks and its Settings switch. Thomas, December 25.
    Thaw,
}

const CUT: &[Cut] = &[Cut::PcChores, Cut::PcCard, Cut::PackActivity, Cut::SharingPage, Cut::SpotifyJam, Cut::PlayInVoice, Cut::Thaw];

pub fn cut(what: Cut) -> bool {
    CUT.contains(&what)
}

//! Hosting a Spotify Jam: the link this PC shares with friends. Kept in memory
//! only, so quitting Banada ends it. Banada can't ask Spotify whether the Jam
//! is still on, so it ends by itself: after some hours, or a while after the
//! music it heard stopped.

use std::time::{Duration, Instant};

use banada_core::jam::JamLink;

/// The longest a shared link stays up.
const LONGEST: Duration = Duration::from_secs(4 * 60 * 60);
/// This long with no music, after there was some.
const QUIET: Duration = Duration::from_secs(20 * 60);
/// How long the clipboard has to answer.
const PASTE: Duration = Duration::from_secs(1);
/// How long a note stays.
const NOTE: Duration = Duration::from_secs(8);

const COPY_FIRST: &str = "Copy the Jam link first";

#[derive(Default)]
pub struct Jam {
    hosting: Option<Hosting>,
    /// Asked for the clipboard at.
    asked: Option<Instant>,
    note: Option<(&'static str, Instant)>,
}

struct Hosting {
    link: JamLink,
    since: Instant,
    /// The last time music was heard, if any was.
    music: Option<Instant>,
}

impl Jam {
    /// The clipboard was asked for: what arrives next is the link.
    pub fn ask(&mut self, now: Instant) {
        self.asked = Some(now);
        self.note = None;
    }

    pub fn asking(&self) -> bool {
        self.asked.is_some()
    }

    /// What the clipboard held. Only looked at right after `ask`, never kept.
    pub fn pasted(&mut self, copied: &str, now: Instant) {
        if self.asked.take().is_none() {
            return;
        }
        match JamLink::find(copied) {
            Some(link) => {
                self.hosting = Some(Hosting { link, since: now, music: None });
                self.note = Some(("Your Jam is shared", now));
            }
            None => self.note = Some((COPY_FIRST, now)),
        }
    }

    /// `music`: something plays on this PC. `may`: sharing is still allowed
    /// (not appearing offline, and there are friends to share with).
    pub fn tick(&mut self, music: bool, may: bool, now: Instant) {
        // An empty clipboard answers nothing.
        if self.asked.is_some_and(|at| now.saturating_duration_since(at) >= PASTE) {
            self.asked = None;
            self.note = Some((COPY_FIRST, now));
        }
        self.note = self.note.filter(|(_, at)| now.saturating_duration_since(*at) < NOTE);
        if let Some(h) = &mut self.hosting {
            if music {
                h.music = Some(now);
            }
            let quiet = h.music.is_some_and(|at| now.saturating_duration_since(at) >= QUIET);
            if !may || quiet || now.saturating_duration_since(h.since) >= LONGEST {
                self.hosting = None;
            }
        }
    }

    pub fn stop(&mut self) {
        self.hosting = None;
        self.note = None;
    }

    pub fn link(&self) -> Option<&JamLink> {
        self.hosting.as_ref().map(|h| &h.link)
    }

    pub fn note(&self) -> Option<&'static str> {
        self.note.map(|(words, _)| words)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hosting(start: Instant) -> Jam {
        let mut jam = Jam::default();
        jam.ask(start);
        jam.pasted("https://spotify.link/abc", start);
        jam
    }

    #[test]
    fn only_a_jam_link_asked_for_is_shared() {
        let now = Instant::now();
        let mut jam = Jam::default();
        jam.pasted("https://spotify.link/abc", now);
        assert!(jam.link().is_none(), "nobody asked");
        jam.ask(now);
        jam.pasted("my password", now);
        assert_eq!((jam.link(), jam.note()), (None, Some(COPY_FIRST)));
        jam.ask(now);
        jam.tick(false, true, now + PASTE);
        assert_eq!((jam.asking(), jam.note()), (false, Some(COPY_FIRST)));
        assert!(hosting(now).link().is_some());
    }

    #[test]
    fn it_ends_by_itself() {
        let start = Instant::now();
        // Hearing nothing at all (the Jam plays from a phone) isn't quiet.
        let mut jam = hosting(start);
        jam.tick(false, true, start + QUIET * 2);
        assert!(jam.link().is_some());
        jam.tick(false, true, start + LONGEST);
        assert!(jam.link().is_none());
        let mut jam = hosting(start);
        jam.tick(true, true, start);
        jam.tick(false, true, start + QUIET - Duration::from_secs(1));
        assert!(jam.link().is_some());
        jam.tick(false, true, start + QUIET);
        assert!(jam.link().is_none());
        // Appearing offline ends it, and it doesn't come back.
        let mut jam = hosting(start);
        jam.tick(true, false, start);
        jam.tick(true, true, start);
        assert!(jam.link().is_none());
    }
}

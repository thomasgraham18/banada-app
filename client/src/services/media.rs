//! What is playing on this PC, for the buddy to dance to (`shell::buddy::jam`).
//!
//! Windows keeps a list of what players and browsers are playing: it is what
//! the volume keys' panel shows. Banada only reads that list, from a thread of
//! its own, and only while the window is open and the player's switch
//! (`Settings::skip_buddy_dance`) allows it. Nothing of it is saved, logged or
//! sent anywhere. If Windows won't tell, nothing is playing.

use std::{
    sync::{
        mpsc::{self, Receiver, RecvTimeoutError, Sender},
        Arc, Mutex, PoisonError,
    },
    thread,
    time::{Duration, Instant},
};

/// How often to look.
const LOOK: Duration = Duration::from_secs(2);
/// A player that hangs can keep Windows from answering: what was heard longer
/// ago than this doesn't count.
const STALE: Duration = Duration::from_secs(20);

/// Something plays. Without a title and an artist it isn't known to be a song.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct Playing {
    pub title: String,
    pub artist: String,
}

impl Playing {
    /// `app`: who plays it, as Windows calls it.
    #[cfg_attr(not(windows), allow(dead_code))] // only Windows uses it
    fn new(app: &str, title: &str, artist: &str, album: &str) -> Playing {
        let (title, artist) = (tidy_title(&one_line(title)), one_line(artist));
        // A browser says the same of any video, with the channel as the
        // artist. Only music sites also name an album.
        let song = !title.is_empty() && !artist.is_empty() && (!is_browser(app) || !album.trim().is_empty());
        if song { Playing { title, artist } } else { Playing::default() }
    }

    pub fn is_song(&self) -> bool {
        !self.title.is_empty()
    }
}

#[cfg_attr(not(windows), allow(dead_code))] // only Windows uses it
fn is_browser(app: &str) -> bool {
    let app = app.to_lowercase();
    // The number is Firefox's.
    ["chrome", "chromium", "msedge", "firefox", "308046b0af4a39cb", "brave", "opera", "vivaldi", "librewolf"].iter().any(|b| app.contains(b))
}

/// Titles come from anywhere: no line breaks or other surprises.
#[cfg_attr(not(windows), allow(dead_code))] // only Windows uses it
fn one_line(words: &str) -> String {
    let plain: String = words.chars().map(|c| if c.is_control() { ' ' } else { c }).collect();
    plain.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// "Song (feat. Someone) - Remastered 2011" is just "Song" to a friend.
#[cfg_attr(not(windows), allow(dead_code))] // only Windows uses it
fn tidy_title(title: &str) -> String {
    let end = [" (", " [", " - "].iter().filter_map(|m| title.find(m)).filter(|at| *at > 0).min().unwrap_or(title.len());
    title[..end].to_owned()
}

struct Heard {
    playing: Option<Playing>,
    at: Instant,
}

struct Ears {
    /// Dropping it ends the thread.
    _stop: Sender<()>,
    /// Of this thread only: one that hung can't talk into a later one's.
    heard: Arc<Mutex<Heard>>,
}

#[derive(Default)]
pub struct Media {
    ears: Option<Ears>,
}

impl Media {
    /// Listen, or stop listening. Cheap to call every frame. `wake` makes what
    /// is called when something else plays than before.
    pub fn listen(&mut self, on: bool, wake: impl FnOnce() -> Box<dyn Fn() + Send>) {
        if !on {
            self.ears = None;
        } else if self.ears.is_none() {
            let (stop, stopped) = mpsc::channel();
            let heard = Arc::new(Mutex::new(Heard { playing: None, at: Instant::now() }));
            let (tell, wake) = (heard.clone(), wake());
            let _ = thread::Builder::new().name("media".into()).spawn(move || run(&stopped, &tell, &*wake));
            self.ears = Some(Ears { _stop: stop, heard });
        }
    }

    pub fn playing(&self) -> Option<Playing> {
        let heard = self.ears.as_ref()?.heard.lock().unwrap_or_else(PoisonError::into_inner);
        heard.playing.clone().filter(|_| heard.at.elapsed() < STALE)
    }
}

fn run(stopped: &Receiver<()>, heard: &Mutex<Heard>, wake: &dyn Fn()) {
    #[allow(clippy::default_constructed_unit_structs)] // it is only a unit struct off Windows
    let mut look = look::Look::default();
    loop {
        let playing = look.now();
        let changed = {
            let mut heard = heard.lock().unwrap_or_else(PoisonError::into_inner);
            let changed = heard.playing != playing;
            *heard = Heard { playing, at: Instant::now() };
            changed
        };
        if changed {
            wake();
        }
        if stopped.recv_timeout(LOOK) != Err(RecvTimeoutError::Timeout) {
            return;
        }
    }
}

#[cfg(windows)]
mod look {
    use windows::{
        core::Result,
        Media::Control::{
            GlobalSystemMediaTransportControlsSession as Session, GlobalSystemMediaTransportControlsSessionManager as Manager,
            GlobalSystemMediaTransportControlsSessionPlaybackStatus as Status,
        },
    };

    use super::Playing;

    #[derive(Default)]
    pub struct Look(Option<Manager>);

    impl Look {
        pub fn now(&mut self) -> Option<Playing> {
            let found = self.ask();
            if found.is_err() {
                // Start afresh the next time.
                self.0 = None;
            }
            found.ok().flatten()
        }

        fn ask(&mut self) -> Result<Option<Playing>> {
            let manager = match &self.0 {
                Some(manager) => manager.clone(),
                None => self.0.insert(Manager::RequestAsync()?.join()?).clone(),
            };
            // The one Windows would show first; it may be paused while another plays.
            let current = manager.GetCurrentSession().ok();
            let Some(session) = current.into_iter().chain(manager.GetSessions()?).find(plays) else { return Ok(None) };
            Ok(Some(what(&session).unwrap_or_default()))
        }
    }

    fn plays(session: &Session) -> bool {
        session.GetPlaybackInfo().and_then(|i| i.PlaybackStatus()).is_ok_and(|s| s == Status::Playing)
    }

    fn what(session: &Session) -> Result<Playing> {
        let about = session.TryGetMediaPropertiesAsync()?.join()?;
        let words = |w: Result<windows::core::HSTRING>| w.map(|w| w.to_string_lossy()).unwrap_or_default();
        Ok(Playing::new(&words(session.SourceAppUserModelId()), &words(about.Title()), &words(about.Artist()), &words(about.AlbumTitle())))
    }
}

/// Elsewhere it never hears anything.
#[cfg(not(windows))]
mod look {
    #[derive(Default)]
    pub struct Look;

    impl Look {
        pub fn now(&mut self) -> Option<super::Playing> {
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_song_is_told_from_a_video() {
        let song = |app, album| Playing::new(app, "Night Drive", "The Floes", album).is_song();
        assert!(song("Spotify.exe", ""));
        assert!(song("Chrome", "Long Roads"), "a music site names the album");
        assert!(!song("Chrome", "") && !song("MSEdge", " ") && !song("308046B0AF4A39CB", ""));
        assert!(!Playing::new("vlc.exe", "holiday.2019.mkv", "", "").is_song());
        assert_eq!(Playing::new("Spotify.exe", "", "The Floes", ""), Playing::default());
    }

    #[test]
    fn titles_are_tidied() {
        let title = |t| Playing::new("Spotify.exe", t, "The Floes", "").title;
        assert_eq!(title("Night Drive (feat. Someone) - Remastered 2011"), "Night Drive");
        assert_eq!(title("Night Drive - Live"), "Night Drive");
        assert_eq!(title(" Night\r\n Drive\t"), "Night Drive");
        // Nothing would be left of these.
        assert_eq!(title("(Untitled)"), "(Untitled)");
        assert_eq!(title("Jay-Walking"), "Jay-Walking");
    }

    #[test]
    fn it_only_listens_while_it_may() {
        let mut media = Media::default();
        media.listen(false, || unreachable!("no thread while it is off"));
        assert_eq!(media.playing(), None);
    }

    /// What this PC plays now: `cargo test -p client -- --ignored --nocapture what_plays_here`.
    #[test]
    #[ignore = "depends on what this PC plays"]
    fn what_plays_here() {
        #[allow(clippy::default_constructed_unit_structs)]
        let mut look = look::Look::default();
        println!("{:?}", look.now());
    }
}

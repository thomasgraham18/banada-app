//! What is playing on this PC: for the buddy to dance to (`shell::buddy::jam`)
//! and for the music player (`shell::player`).
//!
//! Windows keeps a list of what players and browsers are playing: it is what
//! the volume keys' panel shows. Banada reads that list, and asks a player to
//! pause, skip and so on when a button of its music player is pressed, from a
//! thread of its own, and only while the window is open and a switch allows it
//! (`Settings::skip_buddy_dance`, `Settings::show_player`). Nothing of it is
//! saved or logged, and nothing is sent anywhere but in two cases. Pressing
//! "Play in voice" sends that song to Banada Bot (`services::voice`). A player
//! who opted in to show friends their song (`Settings::share_song`) is listened
//! to in the tray too, and the title and artist go with the buddy's card. If
//! Windows won't tell, nothing is playing.
//!
//! That list has no volume. The player's volume is its own line in Windows'
//! volume mixer (`mixer`), found by the programs that run under its name.

use std::{
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc::{self, Receiver, RecvTimeoutError, Sender},
        Arc, Mutex, PoisonError,
    },
    thread,
    time::{Duration, Instant},
};

use banada_core::song::Song;

/// How often to look.
const LOOK: Duration = Duration::from_secs(2);
/// How soon to look again after asking a player for something.
const AFTER_A_PRESS: Duration = Duration::from_millis(300);
/// A position this far from where it should be by now is news.
const JUMP: Duration = Duration::from_secs(2);
/// A player that hangs can keep Windows from answering: what was heard longer
/// ago than this doesn't count.
const STALE: Duration = Duration::from_secs(20);

/// Something plays. Without a title and an artist it isn't known to be a song.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct Playing {
    pub title: String,
    pub artist: String,
    /// Surely music, so friends may be told (`Media::song`): stricter than
    /// what is good enough to dance to.
    pub tellable: bool,
}

impl Playing {
    /// `app`: who plays it, as Windows calls it.
    #[cfg_attr(not(windows), allow(dead_code))] // only Windows uses it
    fn new(app: &str, title: &str, artist: &str, album: &str) -> Playing {
        let (title, artist) = (tidy_title(&one_line(title)), one_line(artist));
        // A browser says the same of any video, with the channel as the
        // artist. Only music sites also name an album.
        let song = !title.is_empty()
            && !artist.is_empty()
            && (!is_browser(app) || !album.trim().is_empty());
        // Chat apps, video players and browsers missing from the list can name
        // a title and an artist too: an album or a known music player tells.
        let tellable = !album.trim().is_empty() || is_music_app(app);
        if song {
            Playing {
                title,
                artist,
                tellable,
            }
        } else {
            Playing::default()
        }
    }

    pub fn is_song(&self) -> bool {
        !self.title.is_empty()
    }
}

#[cfg_attr(not(windows), allow(dead_code))] // only Windows uses it
fn is_music_app(app: &str) -> bool {
    let app = app.to_lowercase();
    [
        "spotify",
        "applemusic",
        "itunes",
        "tidal",
        "deezer",
        "foobar2000",
        "musicbee",
        "aimp",
        "winamp",
        "mediamonkey",
        "amazon music",
        "amazonmusic",
        "youtube music",
    ]
    .iter()
    .any(|m| app.contains(m))
}

#[cfg_attr(not(windows), allow(dead_code))] // only Windows uses it
fn is_browser(app: &str) -> bool {
    let app = app.to_lowercase();
    // The number is Firefox's.
    [
        "chrome",
        "chromium",
        "msedge",
        "firefox",
        "308046b0af4a39cb",
        "brave",
        "opera",
        "vivaldi",
        "librewolf",
    ]
    .iter()
    .any(|b| app.contains(b))
}

/// Titles come from anywhere: no line breaks or other surprises.
#[cfg_attr(not(windows), allow(dead_code))] // only Windows uses it
fn one_line(words: &str) -> String {
    let plain: String = words
        .chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect();
    plain.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// "Song (feat. Someone) - Remastered 2011" is just "Song" to a friend.
#[cfg_attr(not(windows), allow(dead_code))] // only Windows uses it
fn tidy_title(title: &str) -> String {
    let end = [" (", " [", " - "]
        .iter()
        .filter_map(|m| title.find(m))
        .filter(|at| *at > 0)
        .min()
        .unwrap_or(title.len());
    title[..end].to_owned()
}

/// A song's cover, small and ready to be drawn.
pub struct Art {
    /// The same picture has the same number.
    pub id: u64,
    pub width: usize,
    pub height: usize,
    /// Not premultiplied, `width * height * 4` bytes.
    pub rgba: Vec<u8>,
}

impl std::fmt::Debug for Art {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Art({}x{})", self.width, self.height)
    }
}

/// The largest picture that is read at all, and the size it is drawn from.
#[cfg_attr(not(windows), allow(dead_code))] // only Windows uses it
const ART_BYTES: u32 = 4 * 1024 * 1024;
const ART_SIDE: u32 = 128;

impl Art {
    /// From a PNG or JPEG. Pictures come from anywhere, so their size is
    /// limited before anything is unpacked.
    #[cfg_attr(not(windows), allow(dead_code))] // only Windows uses it
    pub fn read(bytes: &[u8]) -> Option<Art> {
        use std::hash::{Hash, Hasher};
        let mut reader = image::ImageReader::new(std::io::Cursor::new(bytes))
            .with_guessed_format()
            .ok()?;
        let mut limits = image::Limits::default();
        (
            limits.max_image_width,
            limits.max_image_height,
            limits.max_alloc,
        ) = (Some(4096), Some(4096), Some(64 * 1024 * 1024));
        reader.limits(limits);
        let small = reader
            .decode()
            .ok()?
            .thumbnail(ART_SIDE, ART_SIDE)
            .to_rgba8();
        let mut hasher = std::collections::hash_map::DefaultHasher::new();
        bytes.hash(&mut hasher);
        Some(Art {
            id: hasher.finish(),
            width: small.width() as usize,
            height: small.height() as usize,
            rgba: small.into_raw(),
        })
    }
}

/// What a player goes round again.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Repeat {
    Off,
    /// The playlist or album.
    All,
    One,
}

impl Repeat {
    /// The button's next step, in the order Spotify's has.
    pub fn next(self) -> Repeat {
        match self {
            Repeat::Off => Repeat::All,
            Repeat::All => Repeat::One,
            Repeat::One => Repeat::Off,
        }
    }
}

/// What the player says it can be asked for.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Controls {
    pub play_pause: bool,
    pub previous: bool,
    pub next: bool,
    pub shuffle: bool,
    pub repeat: bool,
    pub seek: bool,
}

/// What the music player shows: playing or paused.
#[derive(Clone, Debug)]
pub struct Track {
    pub title: String,
    pub artist: String,
    pub art: Option<Arc<Art>>,
    pub playing: bool,
    /// `None`: the player doesn't say how long it is or how far it got.
    pub time: Option<Timeline>,
    pub controls: Controls,
    pub shuffle: bool,
    pub repeat: Repeat,
    /// The player's volume in Windows' mixer (0 to 1). `None`: not found.
    pub volume: Option<f32>,
}

#[derive(Clone, Copy, Debug)]
pub struct Timeline {
    /// How far it was at `at`.
    pub position: Duration,
    pub length: Duration,
    /// Seconds of song per second.
    pub speed: f64,
    pub at: Instant,
}

impl Track {
    /// How far it is now: players only say so now and then.
    pub fn position(&self, now: Instant) -> Option<Duration> {
        let time = self.time?;
        let since = if self.playing {
            now.saturating_duration_since(time.at).mul_f64(time.speed)
        } else {
            Duration::ZERO
        };
        Some((time.position + since).min(time.length))
    }

    /// The same, but for the position moving on as it should.
    fn same_as(&self, other: &Track, now: Instant) -> bool {
        let jumped = match (self.position(now), other.position(now)) {
            (Some(a), Some(b)) => a.abs_diff(b) > JUMP,
            (a, b) => a != b,
        };
        !jumped
            && self.title == other.title
            && self.artist == other.artist
            && self.playing == other.playing
            && self.shuffle == other.shuffle
            && self.repeat == other.repeat
            && self.controls == other.controls
            && self.volume.map(percent) == other.volume.map(percent)
            && self.art.as_ref().map(|a| a.id) == other.art.as_ref().map(|a| a.id)
            && self.time.map(|t| t.length) == other.time.map(|t| t.length)
    }
}

/// What a button of the music player asks for.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Command {
    PlayPause,
    /// Only ever stops: a player already paused stays paused.
    Pause,
    Previous,
    Next,
    Shuffle(bool),
    Repeat(Repeat),
    Seek(Duration),
    /// 0 to 1.
    Volume(f32),
    /// Only look again, at once.
    Look,
}

impl Command {
    pub fn allowed(self, track: &Track) -> bool {
        let can = track.controls;
        match self {
            Command::PlayPause | Command::Pause => can.play_pause,
            Command::Previous => can.previous,
            Command::Next => can.next,
            Command::Shuffle(_) => can.shuffle,
            Command::Repeat(_) => can.repeat,
            Command::Seek(_) => can.seek,
            Command::Volume(_) => track.volume.is_some(),
            Command::Look => false,
        }
    }

    /// What it should look like at once, before the player has answered.
    fn expect(self, track: &mut Track, now: Instant) {
        let position = track.position(now);
        match self {
            Command::PlayPause => track.playing = !track.playing,
            Command::Pause => track.playing = false,
            Command::Shuffle(on) => track.shuffle = on,
            Command::Repeat(mode) => track.repeat = mode,
            Command::Volume(level) => track.volume = Some(level.clamp(0.0, 1.0)),
            Command::Previous | Command::Next | Command::Seek(_) | Command::Look => {}
        }
        if let Some(time) = &mut track.time {
            time.position = match self {
                Command::Seek(to) => to.min(time.length),
                _ => position.unwrap_or(time.position),
            };
            time.at = now;
        }
    }
}

/// A volume as the knob says it.
pub fn percent(level: f32) -> u8 {
    (level.clamp(0.0, 1.0) * 100.0).round() as u8
}

/// Is the program `exe` one that plays for `app`, as Windows calls a player?
#[cfg_attr(not(windows), allow(dead_code))] // only Windows uses it
fn plays_for(app: &str, exe: &str) -> bool {
    let (app, exe) = (app.to_lowercase(), exe.to_lowercase());
    let Some(name) = exe.strip_suffix(".exe").filter(|name| !name.is_empty()) else {
        return false;
    };
    match app.split_once('!') {
        // From the Store: "SpotifyAB.SpotifyMusic_zpdnekdrzrea0!Spotify".
        Some((package, entry)) => {
            let package = package.split('_').next().unwrap_or_default();
            name == entry
                || (name.len() >= 5 && package.contains(name))
                || (name == "applemusic" && package.contains("applemusic"))
        }
        // The number is Firefox's.
        None if app == "308046b0af4a39cb" => name == "firefox",
        None => name == app.strip_suffix(".exe").unwrap_or(&app),
    }
}

/// What one look found.
#[derive(Default)]
struct Found {
    /// Only while something plays (what the buddy dances to).
    playing: Option<Playing>,
    /// Playing or paused (what the music player shows).
    track: Option<Track>,
}

struct Heard {
    found: Found,
    at: Instant,
}

struct Ears {
    /// Dropping it ends the thread.
    ask: Sender<Command>,
    /// Of this thread only: one that hung can't talk into a later one's.
    heard: Arc<Mutex<Heard>>,
    /// Only what plays is wanted, not the music player's picture and volume.
    quiet: Arc<AtomicBool>,
}

#[derive(Default)]
pub struct Media {
    ears: Option<Ears>,
    /// A made-up song, for pictures and tests: the PC isn't listened to.
    made_up: Option<Track>,
}

impl Media {
    /// Listen, or stop listening. Cheap to call every frame. `quiet`: the
    /// window is hidden, so there is no music player to fill. `wake` makes what
    /// is called when something else plays than before.
    pub fn listen(&mut self, on: bool, quiet: bool, wake: impl FnOnce() -> Box<dyn Fn() + Send>) {
        if !on || self.made_up.is_some() {
            self.ears = None;
        } else if self.ears.is_none() {
            let (ask, asked) = mpsc::channel();
            let heard = Arc::new(Mutex::new(Heard {
                found: Found::default(),
                at: Instant::now(),
            }));
            let (tell, wake) = (heard.clone(), wake());
            let hush = Arc::new(AtomicBool::new(quiet));
            let hushed = hush.clone();
            let _ = thread::Builder::new()
                .name("media".into())
                .spawn(move || run(&asked, &tell, &hushed, &*wake));
            self.ears = Some(Ears {
                ask,
                heard,
                quiet: hush,
            });
        }
        if let Some(ears) = &self.ears {
            if ears.quiet.swap(quiet, Ordering::Relaxed) && !quiet {
                // The music player is wanted again: look now.
                let _ = ears.ask.send(Command::Look);
            }
        }
    }

    pub fn playing(&self) -> Option<Playing> {
        let heard = self
            .ears
            .as_ref()?
            .heard
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        heard
            .found
            .playing
            .clone()
            .filter(|_| heard.at.elapsed() < STALE)
    }

    /// What plays, as friends would be told it (`core::song`). A made-up song
    /// counts, for pictures.
    pub fn song(&self) -> Option<Song> {
        let (title, artist) = match &self.made_up {
            Some(track) => track
                .playing
                .then(|| (track.title.clone(), track.artist.clone()))?,
            None => self
                .playing()
                .filter(|p| p.is_song() && p.tellable)
                .map(|p| (p.title, p.artist))?,
        };
        Some(Song { title, artist })
    }

    pub fn track(&self) -> Option<Track> {
        if self.made_up.is_some() {
            return self.made_up.clone();
        }
        let heard = self
            .ears
            .as_ref()?
            .heard
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        heard
            .found
            .track
            .clone()
            .filter(|_| heard.at.elapsed() < STALE)
    }

    /// Ask the player of `track` for something. Never waits for it.
    pub fn send(&mut self, command: Command) {
        let now = Instant::now();
        if let Some(track) = &mut self.made_up {
            if command.allowed(track) {
                command.expect(track, now);
            }
            return;
        }
        let Some(ears) = &self.ears else { return };
        {
            let mut heard = ears.heard.lock().unwrap_or_else(PoisonError::into_inner);
            let Some(track) = &mut heard.found.track else {
                return;
            };
            if !command.allowed(track) {
                return;
            }
            command.expect(track, now);
        }
        let _ = ears.ask.send(command);
    }

    /// Show this instead of what the PC plays; its buttons change only it.
    #[cfg(any(debug_assertions, test))]
    pub fn make_up(&mut self, track: Track) {
        self.ears = None;
        self.made_up = Some(track);
    }
}

fn run(asked: &Receiver<Command>, heard: &Mutex<Heard>, quiet: &AtomicBool, wake: &dyn Fn()) {
    #[allow(clippy::default_constructed_unit_structs)] // it is only a unit struct off Windows
    let mut look = look::Look::default();
    let mut wait = LOOK;
    let mut missed = false;
    let mut silent = false;
    loop {
        let mut found = look.now(quiet.load(Ordering::Relaxed));
        let changed = {
            let mut heard = heard.lock().unwrap_or_else(PoisonError::into_inner);
            // Between two songs some players say nothing for a moment: one
            // empty look doesn't take the music player away.
            if found.track.is_some() {
                missed = false;
            } else if heard.found.track.is_some() && !std::mem::replace(&mut missed, true) {
                found.track = heard.found.track.clone();
            }
            // Nor does it stop the dancing, or take the song from friends.
            let song = |p: &Option<Playing>| p.as_ref().is_some_and(Playing::is_song);
            if song(&found.playing) {
                silent = false;
            } else if song(&heard.found.playing) && !std::mem::replace(&mut silent, true) {
                found.playing = heard.found.playing.clone();
            }
            let now = Instant::now();
            let same = match (&heard.found.track, &found.track) {
                (Some(a), Some(b)) => a.same_as(b, now),
                (a, b) => a.is_none() && b.is_none(),
            };
            let changed = heard.found.playing != found.playing || !same;
            *heard = Heard { found, at: now };
            changed
        };
        if changed {
            wake();
        }
        match asked.recv_timeout(wait) {
            Ok(mut command) => {
                // A knob being turned asks many times over: only where it got
                // to counts.
                while let Ok(more) = asked.try_recv() {
                    if !matches!((command, more), (Command::Volume(_), Command::Volume(_))) {
                        look.press(command);
                    }
                    command = more;
                }
                look.press(command);
                wait = AFTER_A_PRESS;
            }
            Err(RecvTimeoutError::Timeout) => wait = LOOK,
            Err(RecvTimeoutError::Disconnected) => return,
        }
    }
}

#[cfg(windows)]
mod look {
    use std::{
        sync::Arc,
        time::{Duration, Instant, SystemTime, UNIX_EPOCH},
    };

    use windows::{
        core::{Result, HSTRING},
        Media::{
            Control::{
                GlobalSystemMediaTransportControlsSession as Session,
                GlobalSystemMediaTransportControlsSessionManager as Manager,
                GlobalSystemMediaTransportControlsSessionMediaProperties as About,
                GlobalSystemMediaTransportControlsSessionPlaybackStatus as Status,
            },
            MediaPlaybackAutoRepeatMode as Mode, MediaPlaybackType as Kind,
        },
        Storage::Streams::DataReader,
    };

    use super::{
        mixer, one_line, Art, Command, Controls, Found, Playing, Repeat, Timeline, Track, ART_BYTES,
    };

    /// A player may name a new song a little before it has its cover, so the
    /// cover is read again this often, and for longer while there is none.
    const ART_TRIES: u8 = 3;
    const ART_WAITS: u8 = 10;
    /// Windows' dates count tenths of microseconds from the year 1601.
    const UNTIL_1970: u64 = 11_644_473_600 * 10_000_000;

    #[derive(Default)]
    pub struct Look {
        manager: Option<Manager>,
        /// The one the music player shows, and so the one its buttons are for.
        shown: Option<Session>,
        /// What Windows calls its player, for the mixer.
        app: String,
        /// Where its song starts, for seeking.
        start: i64,
        /// The song the cover is of, how often it was read, and the cover.
        cover: Option<(String, u8, Option<Arc<Art>>)>,
    }

    impl Look {
        pub fn now(&mut self, quiet: bool) -> Found {
            let found = self.ask(quiet);
            if found.is_err() {
                // Start afresh the next time.
                (self.manager, self.shown) = (None, None);
            }
            found.unwrap_or_default()
        }

        fn ask(&mut self, quiet: bool) -> Result<Found> {
            let manager = match &self.manager {
                Some(manager) => manager.clone(),
                None => self
                    .manager
                    .insert(Manager::RequestAsync()?.join()?)
                    .clone(),
            };
            // The one Windows would show first; it may be paused while another plays.
            let current = manager.GetCurrentSession().ok();
            let playing = current
                .clone()
                .into_iter()
                .chain(manager.GetSessions()?)
                .find(plays);
            let dances = playing.is_some();
            let Some(session) = playing.or_else(|| current.filter(paused)) else {
                self.shown = None;
                return Ok(Found::default());
            };
            let words = |w: Result<HSTRING>| w.map(|w| w.to_string_lossy()).unwrap_or_default();
            let about = session
                .TryGetMediaPropertiesAsync()
                .and_then(|a| a.join())
                .ok();
            let (title, artist, album_artist, album) = match &about {
                Some(a) => (
                    words(a.Title()),
                    words(a.Artist()),
                    words(a.AlbumArtist()),
                    words(a.AlbumTitle()),
                ),
                None => Default::default(),
            };
            let app = words(session.SourceAppUserModelId());
            let video = session
                .GetPlaybackInfo()
                .and_then(|i| i.PlaybackType())
                .and_then(|k| k.Value())
                .is_ok_and(|k| k == Kind::Video);
            let playing = dances
                .then(|| Playing::new(&app, &title, &artist, &album))
                .map(|p| Playing {
                    tellable: p.tellable && !video,
                    ..p
                });
            let title = one_line(&title);
            let track = match &about {
                // Without a title there is nothing to show.
                Some(about) if !title.is_empty() && !quiet => {
                    let artist = one_line(if artist.trim().is_empty() {
                        &album_artist
                    } else {
                        &artist
                    });
                    let art = self.art(format!("{app}\n{title}\n{artist}\n{album}"), about);
                    let mut track = self.track(&session, title, artist, art, dances)?;
                    track.volume = mixer::volume(&app);
                    Some(track)
                }
                _ => None,
            };
            self.shown = track.is_some().then_some(session);
            self.app = app;
            Ok(Found { playing, track })
        }

        fn track(
            &mut self,
            session: &Session,
            title: String,
            artist: String,
            art: Option<Arc<Art>>,
            playing: bool,
        ) -> Result<Track> {
            let info = session.GetPlaybackInfo()?;
            let can = info.Controls()?;
            let yes = |b: Result<bool>| b.unwrap_or(false);
            let shuffle = info.IsShuffleActive().and_then(|s| s.Value()).ok();
            let repeat = info.AutoRepeatMode().and_then(|r| r.Value()).ok();
            let speed = info
                .PlaybackRate()
                .and_then(|r| r.Value())
                .ok()
                .filter(|r| (0.1..=8.0).contains(r))
                .unwrap_or(1.0);
            let time = self.timeline(session, playing, speed);
            let controls = Controls {
                play_pause: yes(can.IsPlayPauseToggleEnabled())
                    || yes(if playing {
                        can.IsPauseEnabled()
                    } else {
                        can.IsPlayEnabled()
                    }),
                previous: yes(can.IsPreviousEnabled()),
                next: yes(can.IsNextEnabled()),
                shuffle: yes(can.IsShuffleEnabled()) && shuffle.is_some(),
                repeat: yes(can.IsRepeatEnabled()) && repeat.is_some(),
                seek: yes(can.IsPlaybackPositionEnabled()) && time.is_some(),
            };
            let repeat = match repeat {
                Some(Mode::Track) => Repeat::One,
                Some(Mode::List) => Repeat::All,
                _ => Repeat::Off,
            };
            Ok(Track {
                title,
                artist,
                art,
                playing,
                time,
                controls,
                shuffle: shuffle.unwrap_or(false),
                repeat,
                volume: None,
            })
        }

        fn timeline(&mut self, session: &Session, playing: bool, speed: f64) -> Option<Timeline> {
            let line = session.GetTimelineProperties().ok()?;
            let (start, end, position) = (
                line.StartTime().ok()?.Duration,
                line.EndTime().ok()?.Duration,
                line.Position().ok()?.Duration,
            );
            let ticks =
                |t: i64| Duration::from_nanos(u64::try_from(t).unwrap_or(0).saturating_mul(100));
            let length = ticks(end.saturating_sub(start));
            if length.is_zero() {
                return None;
            }
            self.start = start;
            let mut position = ticks(position.saturating_sub(start));
            // Where it was when the player last said so; it has moved on since.
            let said = line
                .LastUpdatedTime()
                .ok()
                .and_then(|t| u64::try_from(t.UniversalTime).ok())
                .filter(|t| *t > UNTIL_1970);
            let now = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .ok()
                .map(|d| (d.as_nanos() / 100) as u64 + UNTIL_1970);
            if let (Some(said), Some(now), true) = (said, now, playing) {
                position += Duration::from_nanos(now.saturating_sub(said).saturating_mul(100))
                    .mul_f64(speed);
            }
            Some(Timeline {
                position: position.min(length),
                length,
                speed,
                at: Instant::now(),
            })
        }

        fn art(&mut self, song: String, about: &About) -> Option<Arc<Art>> {
            let (tries, old) = match &self.cover {
                Some((of, tries, art)) if *of == song => (*tries, art.clone()),
                _ => (0, None),
            };
            if tries >= ART_WAITS || (tries >= ART_TRIES && old.is_some()) {
                return old;
            }
            let read = picture(about).ok().flatten();
            let art = read
                .and_then(|bytes| Art::read(&bytes))
                .map(Arc::new)
                .or(old);
            self.cover = Some((song, tries + 1, art.clone()));
            art
        }

        pub fn press(&mut self, command: Command) {
            let Some(session) = &self.shown else { return };
            // A player that says no, or is gone, is simply left as it is: the
            // next look shows what really happened.
            let asked = match command {
                Command::Volume(level) => return mixer::set_volume(&self.app, level),
                Command::Look => return,
                Command::PlayPause => session.TryTogglePlayPauseAsync(),
                Command::Pause => session.TryPauseAsync(),
                Command::Previous => session.TrySkipPreviousAsync(),
                Command::Next => session.TrySkipNextAsync(),
                Command::Shuffle(on) => session.TryChangeShuffleActiveAsync(on),
                Command::Repeat(mode) => session.TryChangeAutoRepeatModeAsync(match mode {
                    Repeat::Off => Mode::None,
                    Repeat::All => Mode::List,
                    Repeat::One => Mode::Track,
                }),
                Command::Seek(to) => {
                    let ticks = i64::try_from(to.as_nanos() / 100).unwrap_or(0);
                    session.TryChangePlaybackPositionAsync(self.start.saturating_add(ticks))
                }
            };
            let _ = asked.and_then(|asked| asked.join());
        }
    }

    fn picture(about: &About) -> Result<Option<Vec<u8>>> {
        let stream = about.Thumbnail()?.OpenReadAsync()?.join()?;
        let size = match u32::try_from(stream.Size()?) {
            Ok(size) if size > 0 && size <= ART_BYTES => size,
            _ => return Ok(None),
        };
        let reader = DataReader::CreateDataReader(&stream.GetInputStreamAt(0)?)?;
        let got = reader.LoadAsync(size)?.join()?;
        let mut bytes = vec![0; got.min(size) as usize];
        reader.ReadBytes(&mut bytes)?;
        Ok(Some(bytes))
    }

    fn status(session: &Session) -> Option<Status> {
        session
            .GetPlaybackInfo()
            .and_then(|i| i.PlaybackStatus())
            .ok()
    }

    fn plays(session: &Session) -> bool {
        status(session) == Some(Status::Playing)
    }

    /// Stopped for now: also between two songs.
    fn paused(session: &Session) -> bool {
        matches!(
            status(session),
            Some(Status::Paused | Status::Changing | Status::Opened)
        )
    }
}

/// The player's line in Windows' volume mixer, on whichever speakers it uses.
#[cfg(windows)]
mod mixer {
    use windows::{
        core::{Interface, Result},
        Win32::{
            Media::Audio::{
                eRender, IAudioSessionControl2, IAudioSessionManager2, IMMDeviceEnumerator,
                ISimpleAudioVolume, MMDeviceEnumerator, DEVICE_STATE_ACTIVE,
            },
            System::Com::{CoCreateInstance, CoInitializeEx, CLSCTX_ALL, COINIT_MULTITHREADED},
        },
    };

    use crate::services::processes;

    /// The loudest of its lines; a muted one is silent.
    pub fn volume(app: &str) -> Option<f32> {
        let mut loudest: Option<f32> = None;
        lines(app, |line| {
            // SAFETY: a live interface, asked for two plain values.
            let (level, muted) = unsafe { (line.GetMasterVolume()?, line.GetMute()?.as_bool()) };
            let level = if muted { 0.0 } else { level };
            loudest = Some(loudest.map_or(level, |other| other.max(level)));
            Ok(())
        })
        .ok()?;
        loudest
    }

    pub fn set_volume(app: &str, level: f32) {
        let level = level.clamp(0.0, 1.0);
        let _ = lines(app, |line| {
            // SAFETY: a live interface; no event context is passed.
            unsafe {
                if level > 0.0 {
                    line.SetMute(false, std::ptr::null())?;
                }
                line.SetMasterVolume(level, std::ptr::null())
            }
        });
    }

    fn lines(app: &str, mut each: impl FnMut(&ISimpleAudioVolume) -> Result<()>) -> Result<()> {
        let pids = processes::ids(|exe| super::plays_for(app, exe));
        if pids.is_empty() {
            return Ok(());
        }
        // SAFETY: COM is set up on this thread first (saying so twice is
        // harmless), and every interface is used on this thread only.
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            let enumerator: IMMDeviceEnumerator =
                CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
            let devices = enumerator.EnumAudioEndpoints(eRender, DEVICE_STATE_ACTIVE)?;
            for i in 0..devices.GetCount()? {
                let manager: IAudioSessionManager2 = devices.Item(i)?.Activate(CLSCTX_ALL, None)?;
                let sessions = manager.GetSessionEnumerator()?;
                for j in 0..sessions.GetCount()? {
                    let session = sessions.GetSession(j)?;
                    // Windows' own sounds have no one program: they fail here.
                    let Ok(pid) = session.cast::<IAudioSessionControl2>()?.GetProcessId() else {
                        continue;
                    };
                    if pids.contains(&pid) {
                        each(&session.cast::<ISimpleAudioVolume>()?)?;
                    }
                }
            }
        }
        Ok(())
    }
}

/// Elsewhere it never hears anything.
#[cfg(not(windows))]
mod look {
    #[derive(Default)]
    pub struct Look;

    impl Look {
        pub fn now(&mut self, _: bool) -> super::Found {
            super::Found::default()
        }

        pub fn press(&mut self, _: super::Command) {}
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
        assert_eq!(
            Playing::new("Spotify.exe", "", "The Floes", ""),
            Playing::default()
        );
    }

    #[test]
    fn only_music_is_told_to_friends() {
        let told = |app, album| Playing::new(app, "Night Drive", "The Floes", album).tellable;
        assert!(
            told("Spotify.exe", "") && told("SpotifyAB.SpotifyMusic_zpdnekdrzrea0!Spotify", "")
        );
        assert!(told("Chrome", "Long Roads"));
        assert!(
            !told("Discord.exe", "")
                && !told("Arc.exe", "")
                && !told("zen.exe", "")
                && !told("vlc.exe", "")
        );
    }

    #[test]
    fn titles_are_tidied() {
        let title = |t| Playing::new("Spotify.exe", t, "The Floes", "").title;
        assert_eq!(
            title("Night Drive (feat. Someone) - Remastered 2011"),
            "Night Drive"
        );
        assert_eq!(title("Night Drive - Live"), "Night Drive");
        assert_eq!(title(" Night\r\n Drive\t"), "Night Drive");
        // Nothing would be left of these.
        assert_eq!(title("(Untitled)"), "(Untitled)");
        assert_eq!(title("Jay-Walking"), "Jay-Walking");
    }

    #[test]
    fn it_only_listens_while_it_may() {
        let mut media = Media::default();
        media.listen(false, false, || unreachable!("no thread while it is off"));
        assert_eq!(media.playing(), None);
    }

    fn track(playing: bool, at: Instant) -> Track {
        let secs = Duration::from_secs;
        Track {
            title: "Night Drive".into(),
            artist: "The Floes".into(),
            art: None,
            playing,
            time: Some(Timeline {
                position: secs(10),
                length: secs(100),
                speed: 1.0,
                at,
            }),
            controls: Controls {
                play_pause: true,
                next: true,
                seek: true,
                ..Controls::default()
            },
            shuffle: false,
            repeat: Repeat::Off,
            volume: Some(0.5),
        }
    }

    #[test]
    fn the_position_moves_on_only_while_it_plays_and_stops_at_the_end() {
        let (start, secs) = (Instant::now(), Duration::from_secs);
        assert_eq!(track(true, start).position(start + secs(5)), Some(secs(15)));
        assert_eq!(
            track(false, start).position(start + secs(5)),
            Some(secs(10))
        );
        assert_eq!(
            track(true, start).position(start + secs(500)),
            Some(secs(100))
        );
        assert_eq!(
            Track {
                time: None,
                ..track(true, start)
            }
            .position(start),
            None
        );
    }

    #[test]
    fn moving_on_is_no_news_but_a_jump_is() {
        let (start, secs) = (Instant::now(), Duration::from_secs);
        let mut later = track(true, start + secs(2));
        later.time.as_mut().unwrap().position = secs(12);
        assert!(track(true, start).same_as(&later, start + secs(2)));
        later.time.as_mut().unwrap().position = secs(60);
        assert!(!track(true, start).same_as(&later, start + secs(2)));
        assert!(!track(true, start).same_as(&track(false, start), start));
    }

    #[test]
    fn a_press_shows_at_once_and_only_what_the_player_allows() {
        let secs = Duration::from_secs;
        let mut media = Media::default();
        media.make_up(track(true, Instant::now()));
        media.send(Command::PlayPause);
        assert!(!media.track().unwrap().playing);
        media.send(Command::Seek(secs(500)));
        assert_eq!(
            media.track().unwrap().position(Instant::now()),
            Some(secs(100))
        );
        // This one can neither shuffle nor repeat.
        media.send(Command::Shuffle(true));
        media.send(Command::Repeat(Repeat::All));
        let now = media.track().unwrap();
        assert!(!now.shuffle && now.repeat == Repeat::Off);
        assert_eq!(media.playing(), None, "a made-up song is not danced to");
        assert_eq!(
            [Repeat::Off.next(), Repeat::All.next(), Repeat::One.next()],
            [Repeat::All, Repeat::One, Repeat::Off]
        );
    }

    #[test]
    fn a_players_programs_are_told_by_its_name() {
        let yes = [
            ("Spotify.exe", "Spotify.exe"),
            (
                "SpotifyAB.SpotifyMusic_zpdnekdrzrea0!Spotify",
                "Spotify.exe",
            ),
            ("AppleInc.AppleMusicWin_nzyj5cx40ttqa!App", "AppleMusic.exe"),
            ("Chrome", "chrome.exe"),
            ("MSEdge", "msedge.exe"),
            ("308046B0AF4A39CB", "firefox.exe"),
        ];
        for (app, exe) in yes {
            assert!(plays_for(app, exe), "{app} {exe}");
        }
        for (app, exe) in [
            ("Spotify.exe", "chrome.exe"),
            ("Chrome", "chromedriver.exe"),
            ("", ".exe"),
            ("A.B_c!App", "b.exe"),
        ] {
            assert!(!plays_for(app, exe), "{app} {exe}");
        }
    }

    #[test]
    fn the_volume_changes_only_where_there_is_one() {
        let mut media = Media::default();
        media.make_up(track(true, Instant::now()));
        media.send(Command::Volume(1.7));
        assert_eq!(media.track().unwrap().volume, Some(1.0));
        media.make_up(Track {
            volume: None,
            ..track(true, Instant::now())
        });
        media.send(Command::Volume(0.2));
        assert_eq!(media.track().unwrap().volume, None);
    }

    #[test]
    fn covers_are_shrunk_and_nonsense_is_not_one() {
        let mut png = Vec::new();
        image::RgbaImage::from_pixel(600, 300, image::Rgba([1, 2, 3, 255]))
            .write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png)
            .unwrap();
        let art = Art::read(&png).unwrap();
        assert_eq!(
            (art.width, art.height, art.rgba.len()),
            (128, 64, 128 * 64 * 4)
        );
        assert_eq!(art.id, Art::read(&png).unwrap().id);
        assert!(Art::read(b"not a picture").is_none());
    }

    /// What this PC plays now: `cargo test -p client -- --ignored --nocapture what_plays_here`.
    #[test]
    #[ignore = "depends on what this PC plays"]
    fn what_plays_here() {
        #[allow(clippy::default_constructed_unit_structs)]
        let mut look = look::Look::default();
        let found = look.now(false);
        println!("{:?}\n{:#?}", found.playing, found.track);
    }

    /// Turns what this PC plays down by one step and back:
    /// `cargo test -p client -- --ignored --nocapture the_volume_is_the_mixers`.
    #[test]
    #[ignore = "needs a player with sound on this PC"]
    fn the_volume_is_the_mixers() {
        #[allow(clippy::default_constructed_unit_structs)]
        let mut look = look::Look::default();
        let mut level = || {
            look.now(false)
                .track
                .and_then(|t| t.volume)
                .map(|v| (percent(v), v))
        };
        let (was, exact) = level().expect("no player with a line in the mixer");
        let to = if was > 0 { exact - 0.01 } else { 0.01 };
        look.press(Command::Volume(to));
        let got = look.now(false).track.and_then(|t| t.volume);
        look.press(Command::Volume(exact));
        let back = look.now(false).track.and_then(|t| t.volume);
        println!("volume {was}% -> {got:?} -> {back:?}");
        assert_eq!(got.map(percent), Some(percent(to)));
        assert_eq!(back.map(percent), Some(was));
    }
}

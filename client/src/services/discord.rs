//! "Playing Banada" on the player's Discord profile (Rich Presence).
//!
//! The Discord app on this PC listens on a named pipe. Banada tells it what
//! to show, and Discord does the rest: no account, no login, nothing sent
//! anywhere by Banada itself. Without Discord running nothing happens; it is
//! looked for again every now and then. What is shown is decided by the
//! shell (`shell::discord_activity`); the player's switch is
//! `Settings::hide_from_discord`.
//!
//! One thread owns the pipe, so a Discord that hangs never holds up the
//! window. When Banada closes, so does the pipe, and Discord clears the
//! profile by itself.

use std::{
    io::{self, Read, Write},
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc::{self, Receiver, RecvTimeoutError, Sender},
        Arc,
    },
    thread,
    time::Duration,
};

use serde_json::{json, Value};

/// Its name is what Discord writes after "Playing".
use banada_core::account::APPLICATION;
use crate::shell::presence::Art;

/// The big pictures. Discord fetches them itself, from the public `banada-downloads` repository, which
/// `scripts/publish-github.ps1` fills from `assets/`.
/// (`banada-256.png` and `banada-walrus-256.png` beside the cube are for older versions, which still ask for them.)
macro_rules! assets {
    ($file:literal) => {
        concat!("https://raw.githubusercontent.com/thomasgraham18/banada-downloads/main/assets/", $file)
    };
}

/// The button under it, for whoever sees the profile (Discord never shows the
/// player their own).
const GET: &str = "https://thomasg.ca/banada/";

/// The big picture for where the player is, and its words.
fn picture(art: Art) -> (&'static str, &'static str) {
    match art {
        Art::App => (assets!("icon/banada-cube-256.png"), "Banada"),
        Art::Igloo => (assets!("discord/igloo21.png"), "Igloo 21"),
        Art::Holdem => (assets!("discord/holdem.png"), "Igloo Hold'em"),
        Art::Bricks => (assets!("discord/bricks.png"), "Brick by Brick"),
    }
}

/// Where the buddies' pictures are (`assets/buddies/3d/`), likewise.
pub const BUDDY_PICTURES: &str = "https://raw.githubusercontent.com/thomasgraham18/banada-downloads/main/assets/buddies/3d/";

/// Discord takes about 5 changes per 20 seconds.
const BETWEEN: Duration = Duration::from_secs(5);
/// How often to look for Discord, and whether it is still there.
const LOOK: Duration = Duration::from_secs(20);

/// What the profile shows.
#[derive(Clone, Debug, PartialEq)]
pub struct Activity {
    /// The first line, e.g. "Playing Banada 26.4".
    pub details: String,
    /// The second line; empty = none.
    pub state: String,
    /// Counts up from here (Unix seconds).
    pub since: Option<u64>,
    /// The big picture.
    pub art: Art,
    /// The player's buddy, in the corner of the picture: its picture's web
    /// address (Discord fetches it) and its words.
    pub buddy: Option<(String, String)>,
}

impl Activity {
    fn json(&self) -> Value {
        let (image, words) = picture(self.art);
        let mut assets = json!({ "large_image": image, "large_text": words });
        if let Some((picture, words)) = &self.buddy {
            assets["small_image"] = json!(picture);
            assets["small_text"] = json!(fitting(words));
        }
        let buttons = json!([{ "label": "Get Banada", "url": GET }]);
        let mut activity = json!({ "type": 0, "details": fitting(&self.details), "assets": assets, "buttons": buttons });
        if !self.state.is_empty() {
            activity["state"] = json!(fitting(&self.state));
        }
        if let Some(since) = self.since {
            activity["timestamps"] = json!({ "start": since });
        }
        activity
    }
}

/// Discord refuses lines under 2 or over 128 characters.
fn fitting(line: &str) -> String {
    let mut line: String = line.chars().take(128).collect();
    while line.chars().count() < 2 {
        line.push(' ');
    }
    line
}

pub struct Discord {
    tell: Option<Sender<Option<Activity>>>,
    /// What the thread was told last.
    told: Option<Activity>,
    shown: Arc<AtomicBool>,
}

impl Default for Discord {
    fn default() -> Self {
        Discord { tell: None, told: None, shown: Arc::new(AtomicBool::new(false)) }
    }
}

impl Discord {
    /// Show this (`None` = nothing). Cheap to call every frame.
    pub fn show(&mut self, activity: Option<Activity>) {
        // A test run stays off the profile of whoever runs it.
        if cfg!(feature = "ui-testing") || super::pretend::on() || activity == self.told {
            return;
        }
        let shown = &self.shown;
        let tell = self.tell.get_or_insert_with(|| {
            let (tx, rx) = mpsc::channel();
            let shown = shown.clone();
            let _ = thread::Builder::new().name("discord".into()).spawn(move || run(&rx, &shown));
            tx
        });
        let _ = tell.send(activity.clone());
        self.told = activity;
    }

    /// Discord has taken something to show since Banada started.
    pub fn has_shown(&self) -> bool {
        self.shown.load(Ordering::Relaxed)
    }
}

fn run(rx: &Receiver<Option<Activity>>, shown: &AtomicBool) {
    let mut wanted: Option<Activity> = None;
    // The open pipe, and what Discord shows because of it.
    let mut pipe: Option<(Pipe, Option<Activity>)> = None;
    let mut wait = Duration::ZERO;
    // The same trouble is logged once, not every 20 seconds.
    let mut trouble = String::new();
    loop {
        match rx.recv_timeout(wait) {
            Ok(activity) => wanted = activity,
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => return,
        }
        // Only the newest counts.
        while let Ok(newer) = rx.try_recv() {
            wanted = newer;
        }
        if pipe.as_ref().is_some_and(|(p, _)| !p.alive()) {
            pipe = None;
        }
        if pipe.is_none() && wanted.is_some() {
            pipe = Pipe::open().and_then(|mut p| match greet(&mut p) {
                Ok(()) => Some((p, None)),
                Err(e) => {
                    log_once(&mut trouble, &e);
                    None
                }
            });
        }
        let mut sent = false;
        if let Some((p, showing)) = &mut pipe {
            if *showing != wanted {
                sent = true;
                match set(p, wanted.as_ref()) {
                    Ok(_) => {
                        *showing = wanted.clone();
                        trouble.clear();
                        if wanted.is_some() {
                            shown.store(true, Ordering::Relaxed);
                        }
                    }
                    Err(e) => {
                        log_once(&mut trouble, &e);
                        pipe = None;
                    }
                }
            }
        }
        if wanted.is_none() {
            // Nothing to show: let go of Discord altogether.
            pipe = None;
        }
        if sent {
            thread::sleep(BETWEEN);
        }
        wait = LOOK;
    }
}

fn log_once(last: &mut String, e: &io::Error) {
    let text = e.to_string();
    if *last != text {
        super::log::info(format!("discord: {text}"));
        *last = text;
    }
}

// ------------------------------------------------------ Discord's messages ---
// Each is two little-endian u32s (what kind, how long) and then JSON.

const HANDSHAKE: u32 = 0;
const FRAME: u32 = 1;
const CLOSE: u32 = 2;
const PING: u32 = 3;
const PONG: u32 = 4;

/// Its answers are a few hundred bytes; far more isn't Discord.
const LONGEST: u32 = 256 * 1024;

fn send(pipe: &mut impl Write, kind: u32, body: &[u8]) -> io::Result<()> {
    // In one write: Discord reads a message at a time.
    let mut message = Vec::with_capacity(8 + body.len());
    message.extend(kind.to_le_bytes());
    message.extend((body.len() as u32).to_le_bytes());
    message.extend(body);
    pipe.write_all(&message)?;
    pipe.flush()
}

/// The next answer, seeing to pings on the way.
fn receive(pipe: &mut (impl Read + Write)) -> io::Result<Value> {
    loop {
        let mut head = [0; 8];
        pipe.read_exact(&mut head)?;
        let kind = u32::from_le_bytes([head[0], head[1], head[2], head[3]]);
        let len = u32::from_le_bytes([head[4], head[5], head[6], head[7]]);
        if len > LONGEST {
            return Err(io::Error::other("an answer that isn't Discord's"));
        }
        let mut body = vec![0; len as usize];
        pipe.read_exact(&mut body)?;
        match kind {
            FRAME => return serde_json::from_slice(&body).map_err(io::Error::other),
            PING => send(pipe, PONG, &body)?,
            CLOSE => return Err(io::Error::other(format!("Discord hung up: {}", String::from_utf8_lossy(&body)))),
            _ => {}
        }
    }
}

fn greet(pipe: &mut (impl Read + Write)) -> io::Result<()> {
    send(pipe, HANDSHAKE, json!({ "v": 1, "client_id": APPLICATION }).to_string().as_bytes())?;
    let answer = receive(pipe)?;
    if answer["evt"] == "READY" {
        Ok(())
    } else {
        Err(io::Error::other(format!("Discord said no: {}", answer["data"]["message"])))
    }
}

/// Show it; returns what Discord made of it.
fn set(pipe: &mut (impl Read + Write), activity: Option<&Activity>) -> io::Result<Value> {
    let message = json!({
        "cmd": "SET_ACTIVITY",
        "nonce": "banada",
        "args": { "pid": std::process::id(), "activity": activity.map(Activity::json) },
    });
    send(pipe, FRAME, message.to_string().as_bytes())?;
    loop {
        let answer = receive(pipe)?;
        if answer["nonce"] != "banada" {
            continue; // something else it wanted to say
        }
        if answer["evt"] == "ERROR" {
            return Err(io::Error::other(format!("Discord refused it: {}", answer["data"]["message"])));
        }
        return Ok(answer);
    }
}

// --------------------------------------------------------------- The pipe ---

struct Pipe(std::fs::File);

#[cfg(windows)]
impl Pipe {
    /// Discord's pipe, if Discord is running (a second Discord, such as the
    /// beta, takes the next number).
    fn open() -> Option<Pipe> {
        use std::os::windows::fs::OpenOptionsExt;
        use windows_sys::Win32::Storage::FileSystem::SECURITY_IDENTIFICATION;
        (0..10).find_map(|n| {
            std::fs::OpenOptions::new()
                .read(true)
                .write(true)
                // Whoever is at the other end can't act as the player.
                .security_qos_flags(SECURITY_IDENTIFICATION)
                .open(format!(r"\\.\pipe\discord-ipc-{n}"))
                .ok()
                .map(Pipe)
        })
    }

    /// Is Discord still at the other end?
    fn alive(&self) -> bool {
        use std::os::windows::io::AsRawHandle;
        use windows_sys::Win32::System::Pipes::PeekNamedPipe;
        let none = std::ptr::null_mut();
        // SAFETY: the handle is open as long as `self`; every out-pointer may be null.
        unsafe { PeekNamedPipe(self.0.as_raw_handle(), none, 0, none.cast(), none.cast(), none.cast()) != 0 }
    }
}

#[cfg(not(windows))]
impl Pipe {
    fn open() -> Option<Pipe> {
        None
    }

    fn alive(&self) -> bool {
        false
    }
}

impl Read for Pipe {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        self.0.read(buf)
    }
}

impl Write for Pipe {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        self.0.write(buf)
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(()) // FlushFileBuffers would wait until Discord has read it all
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A Discord that has its answers ready.
    struct Fake {
        answers: io::Cursor<Vec<u8>>,
        heard: Vec<u8>,
    }

    impl Fake {
        fn new(answers: &[(u32, Value)]) -> Self {
            let mut bytes = Vec::new();
            for (kind, body) in answers {
                send(&mut bytes, *kind, body.to_string().as_bytes()).unwrap();
            }
            Fake { answers: io::Cursor::new(bytes), heard: Vec::new() }
        }

        /// The messages it was sent.
        fn heard(&self) -> Vec<(u32, Value)> {
            let mut rest = &self.heard[..];
            let mut out = Vec::new();
            while !rest.is_empty() {
                let kind = u32::from_le_bytes(rest[..4].try_into().unwrap());
                let len = u32::from_le_bytes(rest[4..8].try_into().unwrap()) as usize;
                out.push((kind, serde_json::from_slice(&rest[8..8 + len]).unwrap()));
                rest = &rest[8 + len..];
            }
            out
        }
    }

    impl Read for Fake {
        fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
            self.answers.read(buf)
        }
    }

    impl Write for Fake {
        fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
            self.heard.write(buf)
        }
        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    fn playing() -> Activity {
        Activity { details: "Playing the pack".into(), state: "Minecraft 26.4".into(), since: Some(1_700_000_000), art: Art::App, buddy: None }
    }

    #[test]
    fn says_hello_then_what_to_show() {
        let mut d = Fake::new(&[
            (FRAME, json!({ "cmd": "DISPATCH", "evt": "READY" })),
            (PING, json!({ "still": "there" })),
            (FRAME, json!({ "cmd": "SET_ACTIVITY", "evt": null, "nonce": "banada" })),
        ]);
        greet(&mut d).unwrap();
        set(&mut d, Some(&playing())).unwrap();
        let heard = d.heard();
        assert_eq!(heard[0].0, HANDSHAKE);
        assert_eq!(heard[0].1["v"], 1);
        let shown = &heard[1].1["args"]["activity"];
        assert_eq!(shown["details"], "Playing the pack");
        assert_eq!(shown["state"], "Minecraft 26.4");
        assert_eq!(shown["timestamps"]["start"], 1_700_000_000);
        assert_eq!(shown["buttons"][0]["url"], GET);
        assert!(shown["assets"].get("small_image").is_none());
        assert_eq!(heard[2], (PONG, json!({ "still": "there" })));
    }

    #[test]
    fn nothing_to_show_clears_it() {
        let mut d = Fake::new(&[(FRAME, json!({ "nonce": "banada" }))]);
        set(&mut d, None).unwrap();
        assert_eq!(d.heard()[0].1["args"]["activity"], Value::Null);
    }

    #[test]
    fn a_refusal_or_a_hang_up_is_an_error() {
        let mut d = Fake::new(&[(FRAME, json!({ "evt": "ERROR", "nonce": "banada", "data": { "message": "no" } }))]);
        assert!(set(&mut d, None).is_err());
        let mut d = Fake::new(&[(CLOSE, json!({ "code": 4000, "message": "Invalid Client ID" }))]);
        assert!(greet(&mut d).unwrap_err().to_string().contains("Invalid Client ID"));
        // A length no answer has isn't believed.
        let mut d = Fake::new(&[]);
        d.answers = io::Cursor::new([1u32.to_le_bytes(), u32::MAX.to_le_bytes()].concat());
        assert!(receive(&mut d).is_err());
    }

    #[test]
    fn the_buddy_goes_in_the_corner() {
        let with = Activity { buddy: Some(("https://example.com/b.png".into(), "Biscuit".into())), ..playing() };
        assert_eq!(with.json()["assets"]["small_image"], "https://example.com/b.png");
        assert_eq!(with.json()["assets"]["small_text"], "Biscuit");
    }

    #[test]
    fn every_picture_is_in_the_repository() {
        let assets = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../assets");
        for art in [Art::App, Art::Igloo, Art::Holdem, Art::Bricks] {
            let (url, _) = picture(art);
            let file = url.split_once("/main/assets/").unwrap().1;
            assert!(assets.join(file).is_file(), "{file}");
        }
    }

    #[test]
    fn lines_fit_what_discord_takes() {
        assert_eq!(fitting("x").chars().count(), 2);
        assert_eq!(fitting(&"é".repeat(300)).chars().count(), 128);
    }

    /// With the real Discord open: `cargo test -p client real_discord -- --ignored --nocapture`.
    /// The profile shows it for a few seconds.
    #[test]
    #[ignore = "needs Discord running, and shows on your profile"]
    fn real_discord_takes_it() {
        let mut pipe = Pipe::open().expect("Discord isn't running");
        greet(&mut pipe).unwrap();
        let answer = set(&mut pipe, Some(&playing())).unwrap();
        println!("{answer:#}");
        assert_eq!(answer["data"]["name"], "Banada");
        assert!(pipe.alive());
        thread::sleep(BETWEEN);
        println!("{:#}", set(&mut pipe, None).unwrap());
    }
}

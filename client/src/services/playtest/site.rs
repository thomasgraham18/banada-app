//! The guest's talk with the site, on a thread of its own: join, "is it
//! open?" every minute, notes and numbers. The token is never logged.

use std::{
    io::Cursor,
    sync::{
        mpsc::{self, Receiver, RecvTimeoutError, Sender},
        Arc,
    },
    thread,
    time::{Duration, Instant},
};

use banada_core::{
    identity::ClientId,
    net::Server,
    playtest::{self as wire, CheckAnswer, HelpAsk, JoinAnswer, JoinAsk, NoteAsk, Place, Stats},
    remote_help::HelpPost,
};
use base64::{engine::general_purpose::STANDARD, Engine};

/// How often the site is asked whether it is open.
const CHECK_EVERY: Duration = Duration::from_secs(60);
/// A join that found nobody is tried again.
const JOIN_AGAIN: Duration = Duration::from_secs(15);
/// The longest closing Banada waits for the last numbers to go.
pub const CLOSING: Duration = Duration::from_secs(2);
/// The largest the site takes, with room to spare.
const MOST_PICTURE: usize = wire::PICTURE_BYTES - 4096;
const MOST_WIDE: u32 = 1920;
const MOST_HIGH: u32 = 1080;

/// What the site said to "may I join?".
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Joined {
    Yes { token: String, name: String },
    /// A wrong code, or somebody removed.
    Refused,
    Closed,
    /// The name isn't taken: the site's own sentence.
    Name(String),
    TooMany,
    Unreachable,
}

/// What a check came to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Checked {
    Here { open: bool, name: String },
    /// Removed: the token counts for nothing.
    Gone,
    Unreachable,
    /// Asked too often: says nothing either way.
    Busy,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Noted {
    Sent,
    /// The plain words for why not. The text is kept.
    Not(&'static str),
}

#[derive(Debug)]
pub enum Heard {
    Joined(Joined),
    Checked(Checked),
    Noted(Noted),
}

pub enum Say {
    Join { code: String, name: String },
    Note { text: String, place: Place, picture: Option<Picture> },
    Stats(Box<Stats>),
    /// Ask now, whether it is open.
    Check,
    /// The last numbers, then end; the sender hears when it is done.
    Close(Box<Option<Stats>>, Sender<()>),
}

/// Banada's own window as it was, to be made small enough.
#[derive(Clone)]
pub struct Picture {
    pub wide: u32,
    pub high: u32,
    pub rgba: Arc<Vec<u8>>,
}

fn status_words(status: u16) -> &'static str {
    match status {
        403 => "The playtest is closed right now.",
        429 => "That's a lot of notes. Try again later.",
        _ => "That didn't go. Try again.",
    }
}

fn join_answer(status: u16, body: &[u8]) -> Joined {
    match status {
        200 => match serde_json::from_slice::<JoinAnswer>(body) {
            Ok(a) => Joined::Yes { token: a.token, name: a.name },
            Err(_) => Joined::Unreachable,
        },
        403 => Joined::Closed,
        404 => Joined::Refused,
        422 => Joined::Name(String::from_utf8_lossy(body).trim().chars().take(80).collect()),
        429 => Joined::TooMany,
        _ => Joined::Unreachable,
    }
}

fn check_answer(status: u16, body: &[u8]) -> Checked {
    match status {
        200 => match serde_json::from_slice::<CheckAnswer>(body) {
            Ok(a) => Checked::Here { open: a.open, name: a.name },
            Err(_) => Checked::Unreachable,
        },
        404 => Checked::Gone,
        429 => Checked::Busy,
        _ => Checked::Unreachable,
    }
}

/// The picture as a JPEG no bigger than 1920x1080 and under the site's limit.
pub fn jpeg(picture: &Picture) -> Option<Vec<u8>> {
    use image::{codecs::jpeg::JpegEncoder, imageops::FilterType, DynamicImage, RgbaImage};
    let image = RgbaImage::from_raw(picture.wide, picture.high, picture.rgba.to_vec())?;
    let mut image = DynamicImage::ImageRgba8(image);
    if image.width() > MOST_WIDE || image.height() > MOST_HIGH {
        image = image.resize(MOST_WIDE, MOST_HIGH, FilterType::Triangle);
    }
    let image = image.into_rgb8();
    for quality in [80, 65, 50, 35, 20] {
        let mut bytes = Vec::new();
        JpegEncoder::new_with_quality(Cursor::new(&mut bytes), quality).encode_image(&image).ok()?;
        if bytes.len() <= MOST_PICTURE {
            return Some(bytes);
        }
    }
    None
}

pub(super) struct Line {
    url: String,
    id: ClientId,
    token: Option<String>,
}

impl Line {
    fn post(&self, path: &str, body: &impl serde::Serialize) -> Option<(u16, Vec<u8>)> {
        let server = Server::new(&self.url).ok()?.identified(&self.id).ok()?;
        let server = match &self.token {
            Some(token) => server.signed_in(&self.id, token).ok()?,
            None => server,
        };
        server.post_answer(path, &serde_json::to_value(body).ok()?).ok()
    }

    fn join(&mut self, code: &str, name: &str) -> Joined {
        self.token = None;
        let ask = JoinAsk { code: code.to_owned(), name: name.to_owned() };
        let joined = self.post("/playtest/join", &ask).map_or(Joined::Unreachable, |(s, b)| join_answer(s, &b));
        if let Joined::Yes { token, .. } = &joined {
            self.token = Some(token.clone());
        }
        joined
    }

    fn check(&self) -> Checked {
        self.post("/playtest/check", &serde_json::json!({})).map_or(Checked::Unreachable, |(s, b)| check_answer(s, &b))
    }

    fn note(&self, text: &str, place: Place, picture: Option<&Picture>) -> Noted {
        let picture = picture.and_then(jpeg).map(|bytes| STANDARD.encode(bytes));
        let ask = NoteAsk { text: text.to_owned(), place, picture };
        match self.post("/playtest/note", &ask) {
            Some((200, _)) => Noted::Sent,
            Some((status, _)) => Noted::Not(status_words(status)),
            None => Noted::Not("Banada can't reach Thomas right now."),
        }
    }

    fn stats(&self, stats: &Stats) {
        let _ = self.post("/playtest/stats", stats);
    }
}

/// A guest's "Get help" post, as the help session sends it: their own route
/// with their token. What a friend's request says about the PC is left out.
pub fn help_post(url: &str, id: ClientId, token: String, mouse: bool, place: Place) -> crate::services::help::Post {
    let line = Line { url: url.to_owned(), id, token: Some(token) };
    Arc::new(move |post: &HelpPost| {
        let ask = help_ask(post, mouse, place);
        let server = Server::new(&line.url)?.identified(&line.id)?;
        let server = server.signed_in(&line.id, line.token.as_deref().unwrap_or_default())?;
        server.post_status("/playtest/help", &serde_json::to_value(ask).unwrap_or_default())
    })
}

fn help_ask(post: &HelpPost, mouse: bool, place: Place) -> HelpAsk {
    match post.clone() {
        HelpPost::Ask { session, remote_id, password, pc: _ } => HelpAsk::Ask { session, remote_id, password, mouse, place },
        HelpPost::Alive { session } => HelpAsk::Alive { session },
        HelpPost::End { session } => HelpAsk::End { session },
    }
}

/// The thread, and what it hears.
pub struct Site {
    say: Sender<Say>,
    heard: Receiver<Heard>,
}

impl Site {
    /// `token`: the one kept. `wake`: asks for a frame when something came.
    pub fn start(url: &str, id: ClientId, token: Option<String>, wake: impl Fn() + Send + 'static) -> Site {
        let (say, said) = mpsc::channel();
        let (tell, heard) = mpsc::channel();
        let line = Line { url: url.to_owned(), id, token };
        let spawned = thread::Builder::new().name("playtest".into()).spawn(move || run(line, said, tell, wake));
        if let Err(e) = spawned {
            crate::services::log::error(format!("playtest: couldn't start: {e}"));
        }
        Site { say, heard }
    }

    pub fn say(&self, what: Say) {
        let _ = self.say.send(what);
    }

    pub fn heard(&self) -> Option<Heard> {
        self.heard.try_recv().ok()
    }

    /// The last numbers, within `CLOSING`: closing is never held up longer.
    pub fn close(&self, stats: Option<Stats>) {
        let (done, wait) = mpsc::channel();
        if self.say.send(Say::Close(Box::new(stats), done)).is_ok() {
            let _ = wait.recv_timeout(CLOSING);
        }
    }
}

fn run(mut line: Line, said: Receiver<Say>, tell: Sender<Heard>, wake: impl Fn()) {
    // A join that found nobody, to be tried again.
    let mut joining: Option<(String, String)> = None;
    let mut next = Instant::now();
    let hear = |what: Heard| {
        let _ = tell.send(what);
        wake();
    };
    loop {
        match said.recv_timeout(next.saturating_duration_since(Instant::now())) {
            Ok(Say::Join { code, name }) => {
                let joined = line.join(&code, &name);
                joining = (joined == Joined::Unreachable).then_some((code, name));
                next = Instant::now() + if joining.is_some() { JOIN_AGAIN } else { Duration::ZERO };
                hear(Heard::Joined(joined));
            }
            Ok(Say::Note { text, place, picture }) => hear(Heard::Noted(line.note(&text, place, picture.as_ref()))),
            Ok(Say::Stats(stats)) => line.stats(&stats),
            Ok(Say::Check) => next = Instant::now(),
            Ok(Say::Close(stats, done)) => {
                if let Some(stats) = *stats {
                    line.stats(&stats);
                }
                let _ = done.send(());
                return;
            }
            Err(RecvTimeoutError::Disconnected) => return,
            Err(RecvTimeoutError::Timeout) => {
                next = Instant::now() + CHECK_EVERY;
                if let Some((code, name)) = joining.clone() {
                    let joined = line.join(&code, &name);
                    if joined == Joined::Unreachable {
                        next = Instant::now() + JOIN_AGAIN;
                    } else {
                        joining = None;
                        hear(Heard::Joined(joined));
                    }
                } else if line.token.is_some() {
                    hear(Heard::Checked(line.check()));
                }
            }
        }
    }
}

#[cfg(test)]
mod tests;

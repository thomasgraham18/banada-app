//! Stall pictures drawn from the owner's words, by OpenAI's image service with
//! the owner's own API key. Every picture costs him money, so nothing here
//! asks twice by itself.
//!
//! **The key is money.** The rules it is kept by:
//!
//! * It lives in Admin's own folder, encrypted for this Windows user
//!   (`secret`), never in the workspace the site server reads. Only the admin
//!   GUI loads it.
//! * It goes to one fixed https address, in one header. A redirect is not
//!   followed.
//! * It is never logged, shown again, printed by `Debug`, put in an error or
//!   on a command line. What the service says back is dropped if it holds it.
//!
//! What is sent: the style text, the owner's words and the fixed settings of
//! `Ask`. No name, no id, nothing else.
//!
//! What comes back is not trusted: the answer is read up to a limit, each
//! picture is measured before it is decoded, and only a picture that passes
//! the stall's own `decode` is handed on.

use std::{
    fmt, fs,
    io::{self, Read},
    ops::RangeInclusive,
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

use banada_core::stall::{self, Picture, MAX_PICTURE, MAX_SIDE};
use base64::{engine::general_purpose::STANDARD, Engine};
use serde::{Deserialize, Serialize};

use crate::secret::{protect, unprotect};

const API: &str = "https://api.openai.com";
const PATH: &str = "/v1/images/generations";
/// Where the owner looks at what it cost.
pub const USAGE_PAGE: &str = "https://platform.openai.com/usage";
pub const KEYS_PAGE: &str = "https://platform.openai.com/api-keys";
pub const BILLING_PAGE: &str = "https://platform.openai.com/settings/organization/billing/overview";
const VERIFY_PAGE: &str = "https://platform.openai.com/settings/organization/general";

/// What every picture is asked to look like, unless the owner changes it.
pub const STYLE: &str = "A single object as a sticker for a cosy arctic night game: clean bold outline, simple shapes, \
soft neon glow colours (mint, violet, amber, ice blue), a thin light die-cut edge, centred, seen from the front, \
standing upright with a flat base. Transparent background, no ground, no shadow, no scenery, no text, no border.";
/// The part of `STYLE` about standing, and what a thing in the sky says there.
const STANDS: &str = "standing upright with a flat base";
const HANGS: &str = "hanging or floating";

/// How long the words about the object may be, in characters.
pub const WORDS: RangeInclusive<usize> = 3..=300;
/// The longest style text.
pub const MAX_STYLE: usize = 1000;
/// The most pictures in one go.
pub const MAX_COUNT: u8 = 4;

/// The whole call, the answer included.
const TIMEOUT: Duration = Duration::from_secs(180);
const MAX_ANSWER: u64 = 40 * 1024 * 1024;
/// What is asked for, and the most that is decoded.
const DRAWN_SIDE: u32 = 1024;
const MAX_DRAWN: u64 = 8 * 1024 * 1024;

const KEY_FILE: &str = "openai-key.dat";
const COUNT_FILE: &str = "pictures-drawn.json";

/// An OpenAI API key.
#[derive(Clone, PartialEq, Eq)]
pub struct Key(String);

/// Never prints the key.
impl fmt::Debug for Key {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Key(hidden)")
    }
}

impl Key {
    /// From what the owner pasted.
    pub fn new(typed: &str) -> Result<Key, &'static str> {
        let key = typed.trim();
        // It goes into a header: printable ASCII only.
        if key.is_empty() || key.len() > 512 || !key.bytes().all(|b| b.is_ascii_graphic()) {
            return Err("That doesn't look like an API key. Copy it again, the whole of it.");
        }
        Ok(Key(key.to_owned()))
    }
}

/// The saved key, if there is one this Windows user can read.
pub fn load_key(dir: &Path) -> Option<Key> {
    let plain = unprotect(&fs::read(dir.join(KEY_FILE)).ok()?)?;
    Key::new(std::str::from_utf8(&plain).ok()?).ok()
}

/// Keep `key`, in place of any before it. The month's count starts again: it
/// counts what was drawn with this key.
pub fn save_key(dir: &Path, key: &Key) -> io::Result<()> {
    fs::create_dir_all(dir)?;
    let bytes = protect(key.0.as_bytes()).ok_or_else(|| io::Error::other("Windows couldn't encrypt it"))?;
    let temp = key_temp(dir);
    fs::write(&temp, bytes)?;
    fs::rename(&temp, dir.join(KEY_FILE))?;
    remove(&dir.join(COUNT_FILE))
}

pub fn forget_key(dir: &Path) -> io::Result<()> {
    remove(&dir.join(KEY_FILE))?;
    remove(&key_temp(dir))?;
    remove(&dir.join(COUNT_FILE))
}

fn key_temp(dir: &Path) -> PathBuf {
    dir.join("openai-key.tmp")
}

fn remove(path: &Path) -> io::Result<()> {
    match fs::remove_file(path) {
        Err(e) if e.kind() != io::ErrorKind::NotFound => Err(e),
        _ => Ok(()),
    }
}

#[derive(Serialize, Deserialize, Default)]
struct Count {
    month: String,
    drawn: u32,
}

/// "2026-12", UTC.
fn month(now: u64) -> String {
    let (year, month, _) = crate::usage::civil_date(now);
    format!("{year:04}-{month:02}")
}

/// Pictures drawn with this key on this PC in the month of `now` (seconds
/// since 1970).
pub fn drawn_this_month(dir: &Path, now: u64) -> u32 {
    let count: Option<Count> = fs::read(dir.join(COUNT_FILE)).ok().and_then(|b| serde_json::from_slice(&b).ok());
    count.filter(|c| c.month == month(now)).map_or(0, |c| c.drawn)
}

/// Note `more` pictures the service sent (it charges for each).
pub fn count_drawn(dir: &Path, now: u64, more: usize) {
    let drawn = drawn_this_month(dir, now).saturating_add(u32::try_from(more).unwrap_or(u32::MAX));
    let count = Count { month: month(now), drawn };
    // Only a number for the screen: nothing depends on it.
    if let Ok(bytes) = serde_json::to_vec(&count) {
        let _ = fs::create_dir_all(dir).and_then(|()| fs::write(dir.join(COUNT_FILE), bytes));
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Model {
    #[default]
    Quick,
    Finer,
}

impl Model {
    fn name(self) -> &'static str {
        match self {
            Model::Quick => "gpt-image-2.6-flare",
            Model::Finer => "gpt-image-2.6-sunburst",
        }
    }
}

/// What the owner wants drawn.
#[derive(Clone, Debug)]
pub struct Ask {
    pub words: String,
    /// `STYLE`, or the owner's own.
    pub style: String,
    /// It hangs in the sky.
    pub sky: bool,
    pub count: u8,
    pub model: Model,
}

/// The request's body: these fields and no others.
#[derive(Serialize)]
struct Body<'a> {
    model: &'a str,
    prompt: String,
    n: u8,
    background: &'a str,
    output_format: &'a str,
    size: &'a str,
    quality: &'a str,
}

impl Ask {
    /// Why this can't be sent yet.
    pub fn check(&self) -> Result<(), &'static str> {
        if !WORDS.contains(&self.words.trim().chars().count()) {
            return Err("Say what to draw, in 3 to 300 characters.");
        }
        if self.style.chars().count() > MAX_STYLE {
            return Err("The style text is too long.");
        }
        Ok(())
    }

    fn count(&self) -> u8 {
        self.count.clamp(1, MAX_COUNT)
    }

    fn body(&self) -> Body<'static> {
        let style = self.style.trim();
        let style = if self.sky { style.replace(STANDS, HANGS) } else { style.to_owned() };
        let prompt = format!("{style} The object: {}", self.words.trim()).trim_start().to_owned();
        Body {
            model: self.model.name(),
            prompt,
            n: self.count(),
            background: "transparent",
            output_format: "png",
            size: "1024x1024",
            quality: "medium",
        }
    }
}

/// A picture ready for the stall.
#[derive(Debug)]
pub struct Made {
    /// The PNG, as it would be published.
    pub bytes: Vec<u8>,
    pub picture: Picture,
}

#[derive(Debug, Default)]
pub struct Drawn {
    pub pictures: Vec<Made>,
    /// Sent by the service, but not usable.
    pub left_out: usize,
}

/// Why nothing was drawn, in plain words.
#[derive(Debug, PartialEq, Eq)]
pub enum DrawError {
    Ask(&'static str),
    Key,
    Unverified,
    NoCredit,
    TooFast,
    Refused,
    Offline,
    TimedOut,
    Broke,
    TooBig,
    Nonsense,
    /// Anything else, with what the service said if it is safe to show.
    Service { status: u16, said: Option<String> },
}

impl fmt::Display for DrawError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            DrawError::Ask(why) => why,
            DrawError::Key => "OpenAI didn't accept the key. Replace it with a new one.",
            DrawError::Unverified => "OpenAI wants your organization verified before it draws: press \"Verify organization\" on its settings page.",
            DrawError::NoCredit => "Your OpenAI account has no credit left.",
            DrawError::TooFast => "That was too fast for OpenAI. Wait a minute, then draw again.",
            DrawError::Refused => "The service won't draw that, try other words.",
            DrawError::Offline => "Couldn't reach OpenAI. Check the internet connection.",
            DrawError::TimedOut => "OpenAI took too long to answer. It may still have been charged.",
            DrawError::Broke => "The connection broke before the pictures arrived. It may still have been charged.",
            DrawError::TooBig => "OpenAI's answer was far too big, so it was dropped. It may still have been charged.",
            DrawError::Nonsense => "OpenAI's answer makes no sense. It may still have been charged.",
            DrawError::Service { status, said } => {
                write!(f, "OpenAI couldn't draw it (it answered {status}).")?;
                return said.as_ref().map_or(Ok(()), |said| write!(f, " It said: {said}"));
            }
        })
    }
}

impl DrawError {
    /// A page that helps, with what to call it.
    pub fn link(&self) -> Option<(&'static str, &'static str)> {
        match self {
            DrawError::Key => Some(("Your API keys", KEYS_PAGE)),
            DrawError::Unverified => Some(("Organization settings", VERIFY_PAGE)),
            DrawError::NoCredit => Some(("Billing", BILLING_PAGE)),
            _ => None,
        }
    }
}

/// Ask OpenAI for pictures. Blocks for up to three minutes, asks once.
pub fn draw(key: &Key, ask: &Ask) -> Result<Drawn, DrawError> {
    draw_at(API, key, ask, TIMEOUT)
}

/// `draw` against a stand-in on this PC, for looking at Admin's screens.
#[cfg(feature = "ui-testing")]
pub fn draw_from_stand_in(base: &str, key: &Key, ask: &Ask) -> Result<Drawn, DrawError> {
    if !banada_core::loopback::is_loopback_url(base) {
        return Err(DrawError::Offline);
    }
    draw_at(base, key, ask, TIMEOUT)
}

/// `base` is `API`, but for tests.
fn draw_at(base: &str, key: &Key, ask: &Ask, timeout: Duration) -> Result<Drawn, DrawError> {
    ask.check().map_err(DrawError::Ask)?;
    let deadline = Instant::now() + timeout;
    let builder = reqwest::blocking::Client::builder()
        .timeout(timeout)
        .connect_timeout(Duration::from_secs(30).min(timeout))
        .redirect(reqwest::redirect::Policy::none());
    // The real address is https or nothing; a stand-in is on this PC.
    let builder = if base == API { builder.https_only(true) } else { builder.no_proxy() };
    let client = builder.build().map_err(|_| DrawError::Offline)?;
    let body = serde_json::to_string(&ask.body()).map_err(|_| DrawError::Nonsense)?;
    let request = client.post(format!("{base}{PATH}")).bearer_auth(&key.0).header("Content-Type", "application/json").body(body);
    let response = request.send().map_err(|e| {
        if e.is_connect() {
            DrawError::Offline
        } else if e.is_timeout() {
            DrawError::TimedOut
        } else {
            DrawError::Broke
        }
    })?;
    let status = response.status().as_u16();
    let answer = read_answer(response, deadline);
    if status != 200 {
        return Err(refusal(status, &answer.unwrap_or_default(), key));
    }
    pictures(&answer?, usize::from(ask.count()))
}

/// The answer's bytes, never more than the limit and never past the deadline.
fn read_answer(from: impl Read, deadline: Instant) -> Result<Vec<u8>, DrawError> {
    let mut from = from.take(MAX_ANSWER + 1);
    let mut answer = Vec::new();
    let mut piece = vec![0; 64 * 1024];
    loop {
        match from.read(&mut piece) {
            Ok(0) => break,
            Ok(read) => answer.extend_from_slice(&piece[..read]),
            Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
            Err(_) if Instant::now() >= deadline => return Err(DrawError::TimedOut),
            Err(_) => return Err(DrawError::Broke),
        }
        if Instant::now() >= deadline {
            return Err(DrawError::TimedOut);
        }
    }
    if answer.len() as u64 > MAX_ANSWER {
        return Err(DrawError::TooBig);
    }
    Ok(answer)
}

#[derive(Deserialize, Default)]
struct Failure {
    #[serde(default)]
    error: FailureWords,
}

#[derive(Deserialize, Default)]
struct FailureWords {
    message: Option<String>,
    #[serde(rename = "type")]
    kind: Option<String>,
    code: Option<String>,
}

/// What a status other than 200 means.
fn refusal(status: u16, answer: &[u8], key: &Key) -> DrawError {
    let error = serde_json::from_slice::<Failure>(answer).unwrap_or_default().error;
    let is = |word: &str| error.code.as_deref() == Some(word) || error.kind.as_deref() == Some(word);
    match status {
        401 => DrawError::Key,
        403 => DrawError::Unverified,
        429 if is("insufficient_quota") => DrawError::NoCredit,
        429 => DrawError::TooFast,
        400 if is("moderation_blocked") => DrawError::Refused,
        _ => DrawError::Service { status, said: error.message.as_deref().and_then(|said| shown(said, key)) },
    }
}

/// The service's own words, short and plain; nothing that holds a key.
fn shown(said: &str, key: &Key) -> Option<String> {
    // Looked for before shortening, so no cut-off key gets through.
    if said.contains(&key.0) || said.contains("sk-") {
        return None;
    }
    let turns_text = |c: char| matches!(c, '\u{200b}'..='\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}');
    let plain: String = said.chars().map(|c| if c.is_control() { ' ' } else { c }).filter(|c| !turns_text(*c)).take(200).collect();
    let plain = plain.trim();
    (!plain.is_empty()).then(|| plain.to_owned())
}

#[derive(Deserialize)]
struct Answer {
    data: Vec<Item>,
}

#[derive(Deserialize)]
struct Item {
    b64_json: Option<String>,
}

/// The pictures of a good answer: at most `asked` are decoded.
fn pictures(answer: &[u8], asked: usize) -> Result<Drawn, DrawError> {
    let answer: Answer = serde_json::from_slice(answer).map_err(|_| DrawError::Nonsense)?;
    if answer.data.is_empty() {
        return Err(DrawError::Nonsense);
    }
    let mut drawn = Drawn::default();
    for item in answer.data.into_iter().take(asked) {
        match item.b64_json.and_then(|text| fitted(&text)) {
            Some(made) => drawn.pictures.push(made),
            None => drawn.left_out += 1,
        }
    }
    Ok(drawn)
}

/// One picture of the answer, made to fit the stall.
fn fitted(text: &str) -> Option<Made> {
    if text.len() as u64 > MAX_DRAWN / 3 * 4 + 4 {
        return None;
    }
    let png = STANDARD.decode(text).ok()?;
    let mut picture = stall::decode_within(&png, DRAWN_SIDE, MAX_DRAWN)?.trimmed().shrunk(MAX_SIDE);
    loop {
        let bytes = encode(&picture)?;
        if bytes.len() as u64 <= MAX_PICTURE {
            // The stall's own check has the last word.
            let picture = stall::decode(&bytes).ok()?;
            return Some(Made { bytes, picture });
        }
        let side = picture.width.max(picture.height);
        if side <= 1 {
            return None;
        }
        picture = picture.shrunk(side / 2);
    }
}

fn encode(picture: &Picture) -> Option<Vec<u8>> {
    let mut out = Vec::new();
    let mut encoder = png::Encoder::new(&mut out, picture.width, picture.height);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    encoder.set_compression(png::Compression::High);
    let mut writer = encoder.write_header().ok()?;
    writer.write_image_data(&picture.rgba).ok()?;
    writer.finish().ok()?;
    Some(out)
}

#[cfg(test)]
mod tests;

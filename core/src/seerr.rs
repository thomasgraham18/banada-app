//! Movies and shows: the owner's Seerr (the request site that goes with his
//! Plex), driven through its API so Banada can draw its own screens.
//!
//! The player signs in with Plex in their own browser (a "PIN" sign-in, so
//! Banada never sees a password). The Plex token that comes out is a key to
//! their whole Plex account: it is held in memory just long enough to hand to
//! Seerr, and never written down or logged. What Banada keeps is Seerr's own
//! session cookie (`Session`). There is no Seerr API key anywhere.
//!
//! None of these requests carry Banada's own headers (the install id works
//! like a password), none follow redirects, and nothing here writes to the
//! log: what someone searches for or asks for is theirs.

use std::{collections::BTreeMap, io::Read, time::Duration};

use reqwest::{blocking::RequestBuilder, header, Method};
use serde::{de::DeserializeOwned, Deserialize, Serialize};
use serde_json::{json, Value};

use crate::loopback;

/// Seerr's permission bits that matter here.
const ADMIN: u64 = 2;
const MANAGE_REQUESTS: u64 = 16;

/// Where Plex answers, and the page the player approves Banada on.
pub const PLEX_API: &str = "https://plex.tv";
pub const PLEX_PAGE: &str = "https://app.plex.tv/auth";

/// The largest answer read (a list of twenty things is a few hundred KB).
const MAX_ANSWER: u64 = 4 * 1024 * 1024;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Error {
    /// No answer at all.
    Offline,
    /// The session is over (or there never was one).
    SignedOut,
    /// Signed in, but not allowed (or over the limit).
    NotAllowed,
    /// Plex account that the owner hasn't shared his Plex with.
    NoAccess,
    /// Already asked for.
    Already,
    /// Someone already said yes or no to it.
    Decided,
    /// Nothing left to ask for (every season is there or asked for).
    NothingLeft,
    /// Any other status.
    Status(u16),
    /// An answer that makes no sense, or an address that may not be used.
    Odd,
}

impl Error {
    pub fn message(self, owner: &str) -> String {
        match self {
            Error::Offline => format!("Can't reach {owner}'s request server. It may be off: try again later."),
            Error::SignedOut => "Your Plex sign-in ran out. Sign in again.".into(),
            Error::NotAllowed => format!("The request server said no. You may have reached your limit: ask {owner}."),
            Error::NoAccess => format!("This Plex account isn't on {owner}'s Plex yet. Ask {owner} to share it with you."),
            Error::Already => "That has already been asked for.".into(),
            Error::Decided => "That request was already answered.".into(),
            Error::NothingLeft => "There's nothing left to ask for: it's all there or asked for.".into(),
            Error::Status(s) => format!("The request server had a problem (error {s}). Try again later."),
            Error::Odd => "The request server's answer makes no sense. Is Banada up to date?".into(),
        }
    }
}

pub type Result<T> = std::result::Result<T, Error>;

fn client() -> Result<reqwest::blocking::Client> {
    reqwest::blocking::Client::builder()
        .connect_timeout(Duration::from_secs(10))
        .timeout(Duration::from_secs(40))
        .redirect(reqwest::redirect::Policy::none())
        .user_agent("Banada")
        .build()
        .map_err(|_| Error::Odd)
}

/// Https, or a test server on this PC.
fn usable(base: &str) -> bool {
    base.starts_with("https://") || loopback::is_loopback_url(base)
}

fn send(request: RequestBuilder) -> Result<reqwest::blocking::Response> {
    request.send().map_err(|_| Error::Offline)
}

fn body(response: reqwest::blocking::Response) -> Result<Vec<u8>> {
    let mut bytes = Vec::new();
    response.take(MAX_ANSWER + 1).read_to_end(&mut bytes).map_err(|_| Error::Offline)?;
    if bytes.len() as u64 > MAX_ANSWER {
        return Err(Error::Odd);
    }
    Ok(bytes)
}

fn parse<T: DeserializeOwned>(bytes: &[u8]) -> Result<T> {
    serde_json::from_slice(bytes).map_err(|_| Error::Odd)
}

/// Percent-encode everything but letters, digits and `-._~` (Seerr refuses a
/// query with reserved characters left bare).
pub fn encode(text: &str) -> String {
    text.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' => (b as char).to_string(),
            _ => format!("%{b:02X}"),
        })
        .collect()
}

// -------------------------------------------------------------- Plex ---

/// A sign-in in progress: show `page` in the browser, then `check` until a
/// token comes.
#[derive(Clone)]
pub struct Pin {
    base: String,
    id: u64,
    client_id: String,
    pub page: String,
}

/// A Plex account token. It can't be printed, saved or compared.
pub struct PlexToken(String);

fn plex_headers(request: RequestBuilder, client_id: &str) -> RequestBuilder {
    request
        .header(header::ACCEPT, "application/json")
        .header("X-Plex-Product", "Banada")
        .header("X-Plex-Client-Identifier", client_id)
}

/// Ask Plex for a PIN. `client_id` is a random value made for Plex alone,
/// never Banada's install id.
pub fn start_pin(base: &str, client_id: &str) -> Result<Pin> {
    #[derive(Deserialize)]
    struct Made {
        id: u64,
        code: String,
    }
    if !usable(base) {
        return Err(Error::Odd);
    }
    let url = format!("{base}/api/v2/pins?strong=true");
    let answer = send(plex_headers(client()?.post(url), client_id))?;
    if !answer.status().is_success() {
        return Err(Error::Status(answer.status().as_u16()));
    }
    let made: Made = parse(&body(answer)?)?;
    let page = format!(
        "{PLEX_PAGE}#?clientID={}&code={}&context%5Bdevice%5D%5Bproduct%5D=Banada",
        encode(client_id),
        encode(&made.code)
    );
    Ok(Pin { base: base.to_owned(), id: made.id, client_id: client_id.to_owned(), page })
}

impl Pin {
    /// `None` while the player hasn't said yes.
    pub fn check(&self) -> Result<Option<PlexToken>> {
        #[derive(Deserialize)]
        #[serde(rename_all = "camelCase")]
        struct State {
            #[serde(default)]
            auth_token: Option<String>,
        }
        let url = format!("{}/api/v2/pins/{}", self.base, self.id);
        let answer = send(plex_headers(client()?.get(url), &self.client_id))?;
        if !answer.status().is_success() {
            return Err(Error::Status(answer.status().as_u16()));
        }
        let state: State = parse(&body(answer)?)?;
        Ok(state.auth_token.filter(|t| !t.is_empty()).map(PlexToken))
    }
}

// ------------------------------------------------------------- Seerr ---

/// What is kept between runs: Seerr's cookies, and the only address they may
/// go to. Works like a password: keep it locked, never log it.
#[derive(Clone, Default, Serialize, Deserialize)]
pub struct Session {
    origin: String,
    cookies: BTreeMap<String, String>,
}

impl Session {
    pub fn is_empty(&self) -> bool {
        !self.cookies.contains_key("connect.sid")
    }
}

/// Who is signed in.
#[derive(Clone, PartialEq, Eq, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Me {
    pub id: u64,
    pub display_name: String,
    pub permissions: u64,
}

impl Me {
    /// May approve and decline other people's requests.
    pub fn manages(&self) -> bool {
        self.permissions & (ADMIN | MANAGE_REQUESTS) != 0
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash, PartialOrd, Ord)]
pub enum Kind {
    Movie,
    Show,
}

impl Kind {
    fn path(self) -> &'static str {
        match self {
            Kind::Movie => "movie",
            Kind::Show => "tv",
        }
    }

    fn of(word: &str) -> Option<Kind> {
        match word {
            "movie" => Some(Kind::Movie),
            "tv" => Some(Kind::Show),
            _ => None,
        }
    }
}

/// Where a title stands on the owner's Plex.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Status {
    #[default]
    NotAsked,
    /// Asked for, not approved yet.
    Waiting,
    /// Approved, on its way.
    Coming,
    /// Some seasons are there.
    Partly,
    Available,
    Blocked,
}

impl Status {
    fn of(n: u64) -> Status {
        match n {
            2 => Status::Waiting,
            3 => Status::Coming,
            4 => Status::Partly,
            5 => Status::Available,
            6 => Status::Blocked,
            // 1 is unknown, 7 deleted: both can be asked for.
            _ => Status::NotAsked,
        }
    }
}

#[derive(Clone, PartialEq, Debug)]
pub struct Title {
    pub kind: Kind,
    pub id: u64,
    pub name: String,
    pub year: Option<u16>,
    /// TMDB's path, "/abc.jpg".
    pub poster: Option<String>,
    pub overview: String,
    pub status: Status,
    /// A page on app.plex.tv, once it is there.
    pub plex: Option<String>,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Season {
    pub number: u32,
    pub episodes: u32,
    pub status: Status,
}

impl Season {
    /// Neither there, on its way, nor asked for.
    pub fn can_request(&self) -> bool {
        self.status == Status::NotAsked
    }
}

#[derive(Clone, PartialEq, Debug)]
pub struct Details {
    pub title: Title,
    /// Empty for a movie.
    pub seasons: Vec<Season>,
}

/// Where one request stands.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Stage {
    Waiting,
    Approved,
    Downloading { percent: u8 },
    Ready,
    Declined,
    Failed,
}

#[derive(Clone, PartialEq, Debug)]
pub struct Request {
    pub id: u64,
    pub kind: Kind,
    pub tmdb: u64,
    pub stage: Stage,
    pub seasons: Vec<u32>,
    pub by: String,
    /// "2026-12-22".
    pub date: String,
    pub plex: Option<String>,
}

/// How many more may be asked for. `None`: no limit.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Quota {
    pub movie: Option<Left>,
    pub show: Option<Left>,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Left {
    pub used: u32,
    pub limit: u32,
    pub days: u32,
}

/// What can be listed without searching.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum List {
    Trending,
    Movies,
    Shows,
}

/// Only a page on Plex's own site may be opened.
fn plex_link(media: &Value) -> Option<String> {
    let url = reqwest::Url::parse(media.get("mediaUrl")?.as_str()?).ok()?;
    let plex = url.scheme() == "https"
        && url.host_str() == Some("app.plex.tv")
        && url.port().is_none()
        && url.username().is_empty()
        && url.password().is_none();
    // As parsed, so nothing odd reaches the browser's command line.
    plex.then(|| url.to_string())
}

/// A TMDB picture path and nothing else ("/abc123.jpg").
fn poster_path(value: Option<&Value>) -> Option<String> {
    let path = value?.as_str()?;
    let name = path.strip_prefix('/')?;
    let plain = !name.is_empty() && name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'.' || b == b'_' || b == b'-');
    plain.then(|| path.to_owned())
}

fn words<'a>(value: &'a Value, key: &str) -> &'a str {
    value.get(key).and_then(Value::as_str).unwrap_or("")
}

fn number(value: &Value, key: &str) -> u64 {
    value.get(key).and_then(Value::as_u64).unwrap_or(0)
}

fn list<'a>(value: &'a Value, key: &str) -> &'a [Value] {
    value.get(key).and_then(Value::as_array).map_or(&[], Vec::as_slice)
}

/// Text from outside, cut to a sensible length, without control characters.
fn tidy(text: &str, chars: usize) -> String {
    text.chars().filter(|c| !c.is_control()).take(chars).collect()
}

fn title_of(value: &Value, kind: Kind) -> Option<Title> {
    let id = value.get("id")?.as_u64()?;
    let name = match kind {
        Kind::Movie => words(value, "title"),
        Kind::Show => words(value, "name"),
    };
    let date = match kind {
        Kind::Movie => words(value, "releaseDate"),
        Kind::Show => words(value, "firstAirDate"),
    };
    let media = value.get("mediaInfo").unwrap_or(&Value::Null);
    Some(Title {
        kind,
        id,
        name: tidy(name, 120),
        year: date.get(..4).and_then(|y| y.parse().ok()),
        poster: poster_path(value.get("posterPath")),
        overview: tidy(words(value, "overview"), 1200),
        status: Status::of(number(media, "status")),
        plex: plex_link(media),
    })
}

/// People and collections are left out.
fn titles(answer: &Value, fallback: Option<Kind>) -> Vec<Title> {
    list(answer, "results")
        .iter()
        .filter_map(|r| {
            let kind = match r.get("mediaType").and_then(Value::as_str) {
                Some(word) => Kind::of(word),
                None => fallback,
            }?;
            title_of(r, kind)
        })
        .collect()
}

fn details_of(value: &Value, kind: Kind) -> Option<Details> {
    let mut title = title_of(value, kind)?;
    let media = value.get("mediaInfo").unwrap_or(&Value::Null);
    let mut seasons = Vec::new();
    if kind == Kind::Show {
        // What is on Plex, then what open requests cover (declined ones don't).
        let mut known: BTreeMap<u64, Status> = BTreeMap::new();
        for s in list(media, "seasons") {
            known.insert(number(s, "seasonNumber"), Status::of(number(s, "status")));
        }
        for request in list(media, "requests") {
            let stage = match number(request, "status") {
                1 => Status::Waiting,
                2 | 4 => Status::Coming,
                _ => continue,
            };
            if request.get("is4k").and_then(Value::as_bool) == Some(true) {
                continue;
            }
            for s in list(request, "seasons") {
                let have = known.entry(number(s, "seasonNumber")).or_default();
                if *have == Status::NotAsked {
                    *have = stage;
                }
            }
        }
        for s in list(value, "seasons") {
            let n = number(s, "seasonNumber");
            // Season 0 is the specials.
            if n == 0 {
                continue;
            }
            let Ok(n32) = u32::try_from(n) else { continue };
            seasons.push(Season {
                number: n32,
                episodes: u32::try_from(number(s, "episodeCount")).unwrap_or(0),
                status: known.get(&n).copied().unwrap_or_default(),
            });
        }
        // A show with some seasons missing can still be asked for.
        if title.status == Status::Available && seasons.iter().any(Season::can_request) {
            title.status = Status::Partly;
        }
    }
    Some(Details { title, seasons })
}

fn request_of(value: &Value) -> Option<Request> {
    let media = value.get("media")?;
    let kind = Kind::of(words(value, "type")).or_else(|| Kind::of(words(media, "mediaType")))?;
    let downloads = list(media, "downloadStatus");
    let size: f64 = downloads.iter().filter_map(|d| d.get("size").and_then(Value::as_f64)).sum();
    let left: f64 = downloads.iter().filter_map(|d| d.get("sizeLeft").and_then(Value::as_f64)).sum();
    let on_plex = Status::of(number(media, "status"));
    let stage = match number(value, "status") {
        3 => Stage::Declined,
        4 => Stage::Failed,
        5 => Stage::Ready,
        1 => Stage::Waiting,
        _ if on_plex == Status::Available => Stage::Ready,
        _ if size > 0.0 => Stage::Downloading { percent: (((size - left) / size) * 100.0).clamp(0.0, 100.0) as u8 },
        _ => Stage::Approved,
    };
    let by = value.get("requestedBy").map_or("", |u| words(u, "displayName"));
    Some(Request {
        id: value.get("id")?.as_u64()?,
        kind,
        tmdb: media.get("tmdbId")?.as_u64()?,
        stage,
        seasons: list(value, "seasons").iter().filter_map(|s| u32::try_from(number(s, "seasonNumber")).ok()).collect(),
        by: tidy(by, 40),
        date: tidy(words(value, "createdAt"), 10),
        plex: plex_link(media),
    })
}

fn left_of(value: Option<&Value>) -> Option<Left> {
    let value = value?;
    let small = |key| u32::try_from(number(value, key)).unwrap_or(u32::MAX);
    let limit = small("limit");
    (limit > 0).then(|| Left { used: small("used"), limit, days: small("days") })
}

/// The owner's Seerr, with whatever session this PC has.
pub struct Seerr {
    base: String,
    client: reqwest::blocking::Client,
    session: Session,
}

impl Seerr {
    /// `saved` is used only if it was made with this same address.
    pub fn new(base: &str, saved: Option<Session>) -> Result<Self> {
        let base = base.trim_end_matches('/').to_owned();
        if !usable(&base) {
            return Err(Error::Odd);
        }
        let session = saved
            .filter(|s| s.origin == base)
            .unwrap_or_else(|| Session { origin: base.clone(), ..Session::default() });
        Ok(Seerr { client: client()?, base, session })
    }

    pub fn session(&self) -> &Session {
        &self.session
    }

    /// Forget the session without telling Seerr.
    pub fn forget(&mut self) {
        self.session.cookies.clear();
    }

    fn call(&mut self, method: Method, path: &str, send_body: Option<&Value>) -> Result<(u16, Vec<u8>)> {
        let mut request = self.client.request(method.clone(), format!("{}/api/v1{path}", self.base));
        if !self.session.cookies.is_empty() {
            let cookies: Vec<String> = self.session.cookies.iter().map(|(k, v)| format!("{k}={v}")).collect();
            if let Ok(mut value) = header::HeaderValue::from_str(&cookies.join("; ")) {
                value.set_sensitive(true);
                request = request.header(header::COOKIE, value);
            }
        }
        // Seerr's optional protection against forged requests: echo its token.
        if method != Method::GET {
            if let Some(token) = self.session.cookies.get("XSRF-TOKEN") {
                request = request.header("X-XSRF-TOKEN", token);
            }
        }
        if let Some(v) = send_body {
            request = request.header(header::CONTENT_TYPE, "application/json").body(v.to_string());
        }
        let answer = send(request)?;
        let status = answer.status().as_u16();
        for value in answer.headers().get_all(header::SET_COOKIE) {
            let Ok(text) = value.to_str() else { continue };
            let pair = text.split(';').next().unwrap_or("");
            let Some((name, value)) = pair.split_once('=') else { continue };
            if value.is_empty() {
                self.session.cookies.remove(name.trim());
            } else {
                self.session.cookies.insert(name.trim().to_owned(), value.trim().to_owned());
            }
        }
        Ok((status, body(answer)?))
    }

    /// A call that needs a session. Seerr answers 403 both to "not allowed"
    /// and to "not signed in", so a 403 is looked into.
    fn ask(&mut self, method: Method, path: &str, send_body: Option<&Value>) -> Result<(u16, Vec<u8>)> {
        let (status, bytes) = self.call(method, path, send_body)?;
        match status {
            401 | 403 => {
                let (me, _) = self.call(Method::GET, "/auth/me", None)?;
                if me == 401 || me == 403 {
                    self.forget();
                    Err(Error::SignedOut)
                } else {
                    Err(Error::NotAllowed)
                }
            }
            409 => Err(Error::Already),
            202 => Err(Error::NothingLeft),
            200..=299 => Ok((status, bytes)),
            s => Err(Error::Status(s)),
        }
    }

    fn get(&mut self, path: &str) -> Result<Value> {
        let (_, bytes) = self.ask(Method::GET, path, None)?;
        parse(&bytes)
    }

    /// Hand Plex's token to Seerr, which answers with a session.
    pub fn sign_in(&mut self, token: PlexToken) -> Result<Me> {
        self.forget();
        // Picks up the anti-forgery cookies, if Seerr uses them.
        self.call(Method::GET, "/settings/public", None)?;
        let (status, _) = self.call(Method::POST, "/auth/plex", Some(&json!({ "authToken": token.0 })))?;
        drop(token);
        match status {
            200..=299 => self.me(),
            403 => Err(Error::NoAccess),
            s => Err(Error::Status(s)),
        }
    }

    /// End the session at Seerr and here. Here happens even if Seerr is off.
    pub fn sign_out(&mut self) {
        let _ = self.call(Method::POST, "/auth/logout", None);
        self.forget();
    }

    pub fn me(&mut self) -> Result<Me> {
        if self.session.is_empty() {
            return Err(Error::SignedOut);
        }
        let value = self.get("/auth/me")?;
        serde_json::from_value(value).map_err(|_| Error::Odd)
    }

    pub fn list(&mut self, which: List) -> Result<Vec<Title>> {
        let (path, kind) = match which {
            List::Trending => ("/discover/trending", None),
            List::Movies => ("/discover/movies", Some(Kind::Movie)),
            List::Shows => ("/discover/tv", Some(Kind::Show)),
        };
        Ok(titles(&self.get(&format!("{path}?page=1"))?, kind))
    }

    pub fn search(&mut self, query: &str) -> Result<Vec<Title>> {
        Ok(titles(&self.get(&format!("/search?query={}&page=1", encode(query)))?, None))
    }

    pub fn details(&mut self, kind: Kind, id: u64) -> Result<Details> {
        let value = self.get(&format!("/{}/{id}", kind.path()))?;
        details_of(&value, kind).ok_or(Error::Odd)
    }

    /// Ask for a movie, or for these seasons of a show.
    pub fn request(&mut self, kind: Kind, id: u64, seasons: &[u32]) -> Result<()> {
        let mut ask = json!({ "mediaType": kind.path(), "mediaId": id });
        if kind == Kind::Show {
            ask["seasons"] = json!(seasons);
        }
        self.ask(Method::POST, "/request", Some(&ask))?;
        Ok(())
    }

    fn requests(&mut self, query: &str) -> Result<Vec<Request>> {
        let answer = self.get(&format!("/request?skip=0&sort=added&{query}"))?;
        Ok(list(&answer, "results").iter().filter_map(request_of).collect())
    }

    /// The newest of one person's own requests.
    pub fn my_requests(&mut self, me: u64) -> Result<Vec<Request>> {
        self.requests(&format!("take=15&filter=all&requestedBy={me}"))
    }

    /// Everyone's requests that wait for a yes or no.
    pub fn waiting(&mut self) -> Result<Vec<Request>> {
        self.requests("take=30&filter=pending")
    }

    pub fn decide(&mut self, request: u64, approve: bool) -> Result<()> {
        let word = if approve { "approve" } else { "decline" };
        match self.ask(Method::POST, &format!("/request/{request}/{word}"), None) {
            // Here a 409 means it no longer waits.
            Err(Error::Already) => Err(Error::Decided),
            other => other.map(|_| ()),
        }
    }

    pub fn quota(&mut self, me: u64) -> Result<Quota> {
        let value = self.get(&format!("/user/{me}/quota"))?;
        Ok(Quota { movie: left_of(value.get("movie")), show: left_of(value.get("tv")) })
    }
}

/// TMDB's picture for a poster path, at card size.
pub fn poster_url(base: &str, path: &str) -> String {
    format!("{base}/t/p/w342{path}")
}

pub const PICTURES: &str = "https://image.tmdb.org";

/// A poster's bytes. No cookie, no header of ours.
pub fn poster(base: &str, path: &str) -> Result<Vec<u8>> {
    if !usable(base) || poster_path(Some(&Value::from(path))).is_none() {
        return Err(Error::Odd);
    }
    let answer = send(client()?.get(poster_url(base, path)))?;
    if !answer.status().is_success() {
        return Err(Error::Status(answer.status().as_u16()));
    }
    body(answer)
}

#[cfg(test)]
mod tests;

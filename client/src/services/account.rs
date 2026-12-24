//! "Sign in with Discord" on this PC (`banada_core::account` has the shared
//! part).
//!
//! The browser shows Discord's own page and brings a one-time code back to a
//! tiny web server here, which listens only on this PC (127.0.0.1) and only
//! while a sign-in is going on. The code goes to Banada's site, which answers
//! with a session token.
//!
//! The token works like a password. It is kept in `signin.dat`, locked with
//! Windows' own encryption (DPAPI) so only this Windows user can read it, is
//! never logged and never in `settings.json`, and only goes to Banada's own
//! site, with what friends share (`social_server`).
//!
//! The site is often off: that never signs anyone out. Only its 401 does.
//!
//! Until the site says that signing in is set up (`Ready`), none of this
//! shows anywhere.

use std::{
    io::{self, Read, Write},
    net::{Ipv4Addr, TcpListener, TcpStream},
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc::{self, Receiver},
        Arc, Mutex, MutexGuard,
    },
    thread,
    time::{Duration, Instant},
};

use banada_core::{
    account::{self, authorize_url, random_secret, read_callback, Callback, Me, SignIn, SignedIn},
    buddy::CardPost,
    net::Server,
};
use eframe::egui;

use super::{
    dirs, log,
    settings::{BuddySave, Settings, SettingsStore},
};

const FILE: &str = "signin.dat";
/// How long the browser gets to come back.
/// How often the site is asked whether friends can sign in.
const ASK_READY: Duration = Duration::from_secs(5 * 60);
const PATIENCE: Duration = Duration::from_secs(5 * 60);
/// How long one connection may take to say what it wants. A browser also
/// opens some it never uses.
const ASKING: Duration = Duration::from_secs(1);

// ------------------------------------------------------------ the session ---

#[derive(Default)]
struct Session {
    token: Option<String>,
    /// Goes up with every sign-in and sign-out, so a late answer to an older
    /// session changes nothing.
    turn: u64,
}

static SESSION: Mutex<Session> = Mutex::new(Session {
    token: None,
    turn: 0,
});
/// The site said 401 since the last look (`Account::poll`).
static REFUSED: AtomicBool = AtomicBool::new(false);

fn session() -> MutexGuard<'static, Session> {
    SESSION.lock().unwrap_or_else(|e| e.into_inner())
}

fn set_token(token: Option<String>) {
    let mut s = session();
    s.token = token;
    s.turn += 1;
}

fn file() -> Option<PathBuf> {
    dirs::data_dir().ok().map(|d| d.join(FILE))
}

/// The site, for what friends share: with the session, if there is one. Give
/// `turn` to `heard` with the answer's status.
pub fn social_server() -> banada_core::error::Result<(Server, u64)> {
    let server = super::server()?;
    let (token, turn) = {
        let s = session();
        (s.token.clone(), s.turn)
    };
    Ok(match (token, super::client_id()) {
        (Some(token), Some(id)) => (server.signed_in(&id, &token)?, turn),
        _ => (server, turn),
    })
}

/// What the site answered. 401: the session is over (or signing in is needed
/// now), so sign out quietly.
pub fn heard(status: u16, turn: u64) {
    let mut s = session();
    if status != 401 || s.turn != turn {
        return;
    }
    // Without a session there is nothing to end, and starting over would
    // only ask again at once.
    if s.token.take().is_none() {
        return;
    }
    log::info("sign-in: the site ended this session");
    s.turn += 1;
    drop(s);
    if let Some(file) = file() {
        let _ = std::fs::remove_file(file);
    }
    REFUSED.store(true, Ordering::Relaxed);
}

/// Is this still the session that `turn` was about?
pub fn is_current(turn: u64) -> bool {
    session().turn == turn
}

// ------------------------------------------------------------- the player ---

/// The sign-in going on, if any, and the player's picture.
#[derive(Default)]
pub struct Account {
    ready: Ready,
    flow: Option<Flow>,
    problem: Option<String>,
    /// The "Your Minecraft name" field.
    pub minecraft: MinecraftField,
    /// The player's Discord picture.
    pub portraits: banada_ui::portrait::Portraits,
    /// Asking whether the owner has said yes: when last, and the answer.
    asked_in: Option<Instant>,
    let_in: Option<Receiver<Option<Me>>>,
}

/// How often somebody waiting to be let in asks.
const ASK_LET_IN: Duration = Duration::from_secs(20);

/// "Your Minecraft name" in Settings.
#[derive(Default)]
pub struct MinecraftField {
    /// What is being typed; `None` until touched.
    pub typed: Option<String>,
    /// How the last save went: (words, is an error).
    pub note: Option<(String, bool)>,
    saving: Option<Receiver<Result<Option<String>, String>>>,
}

impl MinecraftField {
    pub fn saving(&self) -> bool {
        self.saving.is_some()
    }

    /// Tell the site the name (`None`: unlink it).
    pub fn save(&mut self, name: Option<String>, ctx: &egui::Context) {
        if self.saving.is_some() {
            return;
        }
        self.note = None;
        let (tx, rx) = mpsc::channel();
        self.saving = Some(rx);
        let ctx = ctx.clone();
        thread::spawn(move || {
            let _ = tx.send(save_minecraft(name));
            ctx.request_repaint();
        });
    }

    /// Take the answer. True when the linked name changed.
    fn poll(&mut self, settings: &mut SettingsStore) -> bool {
        let done = match self.saving.as_ref().map(Receiver::try_recv) {
            Some(Ok(done)) => done,
            Some(Err(mpsc::TryRecvError::Disconnected)) => Err(minecraft_words(0)),
            _ => return false,
        };
        self.saving = None;
        match done {
            Ok(name) => {
                let words = match &name {
                    Some(name) => format!("Saved as {name}."),
                    None => "Removed.".to_owned(),
                };
                self.note = Some((words, false));
                self.typed = None;
                settings.update(|s| {
                    if let Some(mc) = s.account.as_mut().and_then(|a| a.minecraft.as_mut()) {
                        mc.name = name;
                    }
                });
                true
            }
            Err(why) => {
                self.note = Some((why, true));
                false
            }
        }
    }
}

/// `None`: not yet (or the site didn't say).
fn am_i_in(wipe: u32) -> Option<Me> {
    let (server, turn) = social_server().ok()?;
    let ask = serde_json::to_value(CardPost {
        wipe,
        ..CardPost::default()
    })
    .ok()?;
    let (status, bytes) = server.post_answer("/buddies", &ask).ok()?;
    heard(status, turn);
    account::parse_me(&bytes).filter(|me| status == 200 && me.approved && is_current(turn))
}

fn save_minecraft(name: Option<String>) -> Result<Option<String>, String> {
    let (server, turn) = social_server().map_err(|_| minecraft_words(0))?;
    let (status, bytes) = server
        .post_answer("/account/minecraft", &serde_json::json!({ "name": name }))
        .map_err(|e| {
            log::info(format!("Minecraft name: {e}"));
            minecraft_words(0)
        })?;
    heard(status, turn);
    if status != 200 {
        return Err(minecraft_words(status));
    }
    let answer: serde_json::Value =
        serde_json::from_slice(&bytes).map_err(|_| minecraft_words(0))?;
    Ok(answer["name"].as_str().map(str::to_owned))
}

/// The site's refusal in words for the player.
fn minecraft_words(status: u16) -> String {
    match status {
        400 => "A Minecraft name is 1 to 16 letters, digits or underscores.",
        401 => "Sign in again, then save it.",
        403 => "You haven't been let in yet.",
        404 => "The server owner has turned this off for now.",
        409 => "That name is already linked to somebody else. Ask the owner.",
        422 => "No Minecraft account has that name.",
        429 => "Too many changes. Try again later, or ask the owner.",
        502 => "Couldn't check the name with Mojang. Try again in a minute.",
        _ => "Couldn't reach the site. Try again in a minute.",
    }
    .to_owned()
}

/// Is signing in set up on the site? Asked now and then; the answer stays in
/// the settings, for when the site is off.
#[derive(Default)]
struct Ready {
    asked: Option<Instant>,
    answer: Option<Receiver<Option<bool>>>,
}

impl Ready {
    /// Returns how long until there is something to do.
    fn poll(
        &mut self,
        settings: &mut SettingsStore,
        ask: impl FnOnce() -> Option<bool> + Send + 'static,
        repaint: impl FnOnce() + Send + 'static,
    ) -> Duration {
        match self.answer.as_ref().map(Receiver::try_recv) {
            Some(Ok(answer)) => {
                self.answer = None;
                // No answer: what it said last still counts.
                if let Some(ready) = answer.filter(|r| *r != settings.get().sign_in_ready) {
                    settings.update(|s| s.sign_in_ready = ready);
                }
            }
            Some(Err(mpsc::TryRecvError::Disconnected)) => self.answer = None,
            Some(Err(mpsc::TryRecvError::Empty)) | None => {}
        }
        let left = self
            .asked
            .map_or(Duration::ZERO, |at| ASK_READY.saturating_sub(at.elapsed()));
        if self.answer.is_some() || !left.is_zero() {
            return left.max(Duration::from_secs(1));
        }
        self.asked = Some(Instant::now());
        let (tx, rx) = mpsc::channel();
        self.answer = Some(rx);
        thread::spawn(move || {
            let _ = tx.send(ask());
            repaint();
        });
        ASK_READY
    }
}

struct Flow {
    cancel: Arc<AtomicBool>,
    /// Discord answered; the site is asked now.
    finishing: Arc<AtomicBool>,
    done: Receiver<Result<SignedIn, String>>,
}

/// What a sign-in button shows.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Step {
    Idle,
    /// The browser has Discord's page open.
    InBrowser,
    Finishing,
}

impl Account {
    /// Read the saved session. The token and who it is for belong together:
    /// one without the other is no sign-in.
    pub fn open(settings: &mut SettingsStore) -> Account {
        if let Some(path) = file() {
            let token = patiently(|| std::fs::read(&path))
                .ok()
                .and_then(|b| unlock(&b))
                .and_then(|b| String::from_utf8(b).ok());
            match (
                token.filter(|t| account::is_code(t)),
                settings.get().account.is_some(),
            ) {
                (Some(token), true) => set_token(Some(token)),
                (None, true) => {
                    log::info("sign-in: the saved session can't be read; sign in again");
                    settings.update(signed_out);
                }
                (_, false) => {
                    let _ = std::fs::remove_file(path);
                }
            }
        }
        Account::default()
    }

    pub fn step(&self) -> Step {
        match &self.flow {
            None => Step::Idle,
            Some(f) if f.finishing.load(Ordering::Relaxed) => Step::Finishing,
            Some(_) => Step::InBrowser,
        }
    }

    /// Why the last try didn't work.
    pub fn problem(&self) -> Option<&str> {
        self.problem.as_deref()
    }

    /// Open Discord's page in the browser and wait for it.
    pub fn sign_in(&mut self, ctx: &egui::Context) {
        if self.flow.is_some() {
            return;
        }
        self.problem = None;
        let (tx, done) = mpsc::channel();
        let flow = Flow {
            cancel: Arc::default(),
            finishing: Arc::default(),
            done,
        };
        let (cancel, finishing, ctx) = (flow.cancel.clone(), flow.finishing.clone(), ctx.clone());
        thread::spawn(move || {
            let result = run(&cancel, &finishing, &ctx);
            let _ = tx.send(result);
            ctx.request_repaint();
        });
        self.flow = Some(flow);
    }

    /// Stop waiting for the browser.
    pub fn cancel(&mut self) {
        if let Some(flow) = self.flow.take() {
            flow.cancel.store(true, Ordering::Relaxed);
        }
    }

    pub fn sign_out(&mut self, settings: &mut SettingsStore) {
        self.cancel();
        self.problem = None;
        // Tell the site, if it is there; here it ends anyway.
        let server = session().token.is_some().then(social_server);
        if let Some(Ok((server, _))) = server {
            thread::spawn(move || {
                if let Err(e) = server.post_status("/auth/signout", &serde_json::json!({})) {
                    log::info(format!(
                        "sign-in: the site wasn't told about signing out: {e}"
                    ));
                }
            });
        }
        set_token(None);
        if let Some(file) = file() {
            let _ = std::fs::remove_file(file);
        }
        settings.update(signed_out);
    }

    /// Somebody signed in and waiting, who has no buddy yet: nothing else of
    /// theirs asks the site, so this does, now and then, until it says yes.
    /// A card-less lineup post: refused while waiting, and answered with who
    /// they are once they're in. Returns how long until the next one.
    pub fn wait_for_yes(&mut self, settings: &mut SettingsStore, ctx: &egui::Context) -> Duration {
        match self.let_in.as_ref().map(Receiver::try_recv) {
            Some(Ok(answer)) => {
                self.let_in = None;
                if let Some(me) = answer {
                    settings.update(|s| know(s, me));
                    return ASK_LET_IN;
                }
            }
            Some(Err(mpsc::TryRecvError::Disconnected)) => self.let_in = None,
            Some(Err(mpsc::TryRecvError::Empty)) | None => {}
        }
        let left = self
            .asked_in
            .map_or(Duration::ZERO, |at| ASK_LET_IN.saturating_sub(at.elapsed()));
        if self.let_in.is_some() || !left.is_zero() {
            return left.max(Duration::from_secs(1));
        }
        self.asked_in = Some(Instant::now());
        let (tx, rx) = mpsc::channel();
        self.let_in = Some(rx);
        let (wipe, ctx) = (settings.get().buddy_wipe, ctx.clone());
        thread::spawn(move || {
            let _ = tx.send(am_i_in(wipe));
            ctx.request_repaint();
        });
        ASK_LET_IN
    }

    /// Every frame while the window is open: may friends sign in by now?
    pub fn poll_ready(&mut self, settings: &mut SettingsStore, ctx: &egui::Context) {
        let repaint = ctx.clone();
        let ask = || super::server().and_then(|s| s.sign_in_ready()).ok();
        let wait = self
            .ready
            .poll(settings, ask, move || repaint.request_repaint());
        ctx.request_repaint_after(wait);
    }

    /// Every frame: take what the threads brought. True when who is signed in
    /// changed.
    pub fn poll(&mut self, settings: &mut SettingsStore) -> bool {
        let mut changed = self.minecraft.poll(settings);
        if REFUSED.swap(false, Ordering::Relaxed) && session().token.is_none() {
            settings.update(signed_out);
            changed = true;
        }
        let done = self.flow.as_ref().and_then(|f| match f.done.try_recv() {
            Ok(done) => Some(done),
            Err(mpsc::TryRecvError::Empty) => None,
            Err(mpsc::TryRecvError::Disconnected) => {
                Some(Err("Signing in stopped unexpectedly. Try once more.".into()))
            }
        });
        if let Some(done) = done {
            self.flow = None;
            match done {
                Ok(SignedIn { token, me }) => {
                    match file().map(|f| save(&f, &token)) {
                        Some(Ok(())) => {}
                        // It works until Banada closes.
                        Some(Err(e)) => log::error(format!("sign-in: couldn't be saved: {e}")),
                        None => {}
                    }
                    set_token(Some(token));
                    REFUSED.store(false, Ordering::Relaxed);
                    settings.update(|s| signed_in(s, me));
                    changed = true;
                }
                Err(why) => self.problem = (!why.is_empty()).then_some(why),
            }
        }
        changed
    }
}

/// This PC is somebody's now.
fn signed_in(s: &mut Settings, me: Me) {
    if !s.buddy_of.is_empty() && s.buddy_of != me.key {
        // Another player's buddy stays with their account.
        s.buddy = BuddySave::default();
    }
    s.sign_in_needed = false;
    s.door_later = false;
    know(s, me);
}

/// What the site says about the player: from signing in, and with every
/// lineup. Their buddy here and there becomes one.
pub fn know(s: &mut Settings, mut me: Me) {
    // A buddy from before a reset goes first (`shell::buddy::wipe`, with the
    // next lineup): mixed into the account's new one it would end up both
    // here and in the village. The account's comes with the answer after.
    let keep = me
        .keep
        .take()
        .filter(|keep| keep.wipe <= s.buddy_wipe || s.buddy.name.is_empty());
    if let Some(mut keep) = keep {
        s.buddy_wipe = s.buddy_wipe.max(keep.wipe);
        // The site's copy first: where nobody knows better, it is right.
        keep.merge(&s.buddy.keep());
        s.buddy.take(&keep);
    }
    s.buddy_of = me.key.clone();
    s.account = Some(me);
}

/// The buddy stays on this PC, for when they come back.
fn signed_out(s: &mut Settings) {
    s.account = None;
    s.sign_in_needed = true;
}

// ------------------------------------------------------------ signing in ---

/// The whole sign-in. An empty error: the player stopped it, nothing to say.
fn run(
    cancel: &AtomicBool,
    finishing: &AtomicBool,
    ctx: &egui::Context,
) -> Result<SignedIn, String> {
    let odd = |e: io::Error| {
        log::error(format!("sign-in: {e}"));
        "Couldn't start signing in. Restart Banada and try again.".to_owned()
    };
    let (state, verifier) = (random_secret().map_err(odd)?, random_secret().map_err(odd)?);
    // Admin's pretend site has a stand-in Discord that takes any code: no
    // browser, and nothing asked of the real one.
    if super::pretend::on() {
        finishing.store(true, Ordering::Relaxed);
        return ask_site("pretend-friend".into(), verifier, odd);
    }
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, account::PORT)).map_err(|e| {
        log::error(format!("sign-in: port {}: {e}", account::PORT));
        "Another program is in the way of signing in. Close a second Banada if there is one, or restart this PC.".to_owned()
    })?;
    let began = Instant::now();
    let step = |what: &str| {
        log::info(format!(
            "sign-in: {what} ({})",
            banada_core::trace::secs(began.elapsed())
        ))
    };
    step("opening Discord's page");
    if !open_browser(&authorize_url(&state, &verifier)) {
        return Err("Couldn't open your web browser.".into());
    }
    let code = match wait(&listener, &state, cancel, PATIENCE).map_err(odd)? {
        Some(Callback::Code(code)) => code,
        Some(Callback::Declined) => {
            return Err("You pressed Cancel on Discord's page. Nothing was changed.".into())
        }
        None if cancel.load(Ordering::Relaxed) => return Err(String::new()),
        None => return Err("Nothing came back from Discord's page. Try once more.".into()),
    };
    drop(listener);
    step("back from the browser, asking the site");
    finishing.store(true, Ordering::Relaxed);
    ctx.request_repaint();
    ask_site(code, verifier, odd).inspect(|_| step("signed in"))
}

/// Give the site the code; it answers with the session.
fn ask_site(
    code: String,
    verifier: String,
    odd: impl Fn(io::Error) -> String,
) -> Result<SignedIn, String> {
    let ask = SignIn {
        code,
        code_verifier: verifier,
        redirect_uri: account::REDIRECT.into(),
    };
    let body = serde_json::to_value(&ask).map_err(|e| odd(e.into()))?;
    // With the session, if this PC still has one: the site wants it before
    // another account may take over.
    let answer = social_server().and_then(|(s, _)| s.post_answer("/auth/discord", &body));
    match answer {
        Ok((200, body)) => serde_json::from_slice(&body)
            .map_err(|_| "The server's answer makes no sense. Is Banada up to date?".into()),
        Ok((status, _)) => {
            log::error(format!("sign-in: the site answered {status}"));
            Err(refused(status).into())
        }
        Err(e) => {
            log::error(format!("sign-in: the site can't be reached: {e}"));
            Err("Discord said yes, but Banada's server doesn't answer. It may be off: try again later.".into())
        }
    }
}

fn refused(status: u16) -> &'static str {
    match status {
        400 => "Discord didn't accept that. Try once more.",
        403 => "This account or PC can't sign in. Ask the person who runs the server.",
        404 | 405 => "The server doesn't know about signing in yet. Tell the person who runs it.",
        409 => "Another Discord account is signed in to Banada on this PC. Sign out of that one first, or ask Thomas.",
        429 => "That's a lot of tries. Wait a little and try again.",
        501 => "Signing in isn't set up on the server yet. Tell the person who runs it.",
        502 => "The server couldn't reach Discord. Try again in a few minutes.",
        _ => "The server had a problem. Try again later.",
    }
}

/// Wait for the browser to come back with the answer to `state`. Anything
/// else that knocks gets a 404. `None`: cancelled, or nobody came.
fn wait(
    listener: &TcpListener,
    state: &str,
    cancel: &AtomicBool,
    patience: Duration,
) -> io::Result<Option<Callback>> {
    listener.set_nonblocking(true)?;
    let until = Instant::now() + patience;
    while Instant::now() < until && !cancel.load(Ordering::Relaxed) {
        match listener.accept() {
            Ok((stream, _)) => {
                if let Some(callback) = answer(stream, state) {
                    return Ok(Some(callback));
                }
            }
            Err(e) if e.kind() == io::ErrorKind::WouldBlock => {
                thread::sleep(Duration::from_millis(50))
            }
            // One that hung up again before it was looked at.
            Err(e)
                if e.kind() == io::ErrorKind::ConnectionReset
                    || e.kind() == io::ErrorKind::ConnectionAborted => {}
            Err(e) => return Err(e),
        }
    }
    Ok(None)
}

/// One connection: read what it asks, and answer.
fn answer(mut stream: TcpStream, state: &str) -> Option<Callback> {
    let head = read_head(&mut stream)?;
    let callback = read_callback(head.lines().next().unwrap_or(""), state);
    let (status, words) = match &callback {
        Some(Callback::Code(_)) => (
            "200 OK",
            "Discord said yes. Go back to Banada. You can close this tab.",
        ),
        Some(Callback::Declined) => ("200 OK", "You weren't signed in. You can close this tab."),
        None => ("404 Not Found", "Nothing here."),
    };
    let icon = tab_icon();
    let page = format!(
        "<!doctype html><html lang=\"en\"><meta charset=\"utf-8\"><title>Banada</title><link rel=\"icon\" href=\"{icon}\">\
         <body style=\"background:#0a0c1c;color:#e8ecf8;font:18px system-ui;display:grid;place-items:center;height:90vh\"><p>{words}</p>"
    );
    let _ = write!(
        stream,
        "HTTP/1.1 {status}\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nCache-Control: no-store\r\n\
         Referrer-Policy: no-referrer\r\nConnection: close\r\n\r\n{page}",
        page.len()
    );
    let _ = stream.shutdown(std::net::Shutdown::Write);
    callback
}

/// The mark on the browser's tab, inside the page: nothing else is served.
fn tab_icon() -> String {
    const SVG: &str =
        include_str!("../../../assets/brand/neon-script-b/neon-script-b-icon-tile.svg");
    let escaped: String = SVG
        .bytes()
        .map(|b| match b {
            b'A'..=b'Z'
            | b'a'..=b'z'
            | b'0'..=b'9'
            | b'-'
            | b'.'
            | b'_'
            | b' '
            | b'='
            | b'/'
            | b':' => (b as char).to_string(),
            b'\r' | b'\n' => " ".to_owned(),
            _ => format!("%{b:02X}"),
        })
        .collect();
    format!("data:image/svg+xml,{escaped}")
}

/// The head of a request. `None`: too long, too slow, or nothing.
fn read_head(stream: &mut TcpStream) -> Option<String> {
    stream.set_nonblocking(false).ok()?;
    stream.set_write_timeout(Some(ASKING)).ok()?;
    let until = Instant::now() + ASKING;
    let mut head = Vec::new();
    let mut piece = [0; 2048];
    while !head.windows(4).any(|w| w == b"\r\n\r\n") {
        let left = until.saturating_duration_since(Instant::now());
        if left.is_zero() || head.len() > 32 * 1024 {
            return None;
        }
        stream.set_read_timeout(Some(left)).ok()?;
        match stream.read(&mut piece) {
            Ok(n) if n > 0 => head.extend_from_slice(&piece[..n]),
            _ => return None,
        }
    }
    String::from_utf8(head).ok()
}

#[cfg(windows)]
fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain([0]).collect()
}

#[cfg(not(windows))]
pub(crate) fn open_browser(_url: &str) -> bool {
    false
}

/// Open `url` in the player's browser. Only for addresses built by Banada
/// or checked to be on a known site (Discord's sign-in, Plex's own pages).
#[cfg(windows)]
pub(crate) fn open_browser(url: &str) -> bool {
    use windows_sys::Win32::UI::{Shell::ShellExecuteW, WindowsAndMessaging::SW_SHOWNORMAL};
    let (verb, url) = (wide("open"), wide(url));
    // SAFETY: both strings end in a zero and live until the call returns.
    let done = unsafe {
        ShellExecuteW(
            std::ptr::null_mut(),
            verb.as_ptr(),
            url.as_ptr(),
            std::ptr::null(),
            std::ptr::null(),
            SW_SHOWNORMAL,
        )
    };
    done as usize > 32
}

// -------------------------------------------------------------- the file ---

fn save(path: &Path, token: &str) -> io::Result<()> {
    let locked = lock(token.as_bytes()).ok_or_else(io::Error::last_os_error)?;
    let tmp = path.with_extension("tmp");
    patiently(|| std::fs::write(&tmp, &locked))?;
    patiently(|| std::fs::rename(&tmp, path))
}

/// A virus scanner may hold a file for a moment, above all a new one. That
/// must not cost anybody their sign-in, so try for up to a second.
pub(crate) fn patiently<T>(mut f: impl FnMut() -> io::Result<T>) -> io::Result<T> {
    for _ in 0..20 {
        match f() {
            // Access denied, or in use by another program.
            Err(e) if matches!(e.raw_os_error(), Some(5 | 32 | 33)) => {
                thread::sleep(Duration::from_millis(50))
            }
            other => return other,
        }
    }
    f()
}

/// Encrypt for this Windows user (DPAPI).
pub(crate) fn lock(plain: &[u8]) -> Option<Vec<u8>> {
    dpapi(plain, true)
}

pub(crate) fn unlock(locked: &[u8]) -> Option<Vec<u8>> {
    dpapi(locked, false)
}

/// Without DPAPI no token is kept: never write it down unprotected.
#[cfg(not(windows))]
fn dpapi(_bytes: &[u8], _protect: bool) -> Option<Vec<u8>> {
    None
}

#[cfg(windows)]
fn dpapi(bytes: &[u8], protect: bool) -> Option<Vec<u8>> {
    use std::ptr::{null, null_mut};
    use windows_sys::Win32::{
        Foundation::LocalFree,
        Security::Cryptography::{
            CryptProtectData, CryptUnprotectData, CRYPTPROTECT_UI_FORBIDDEN, CRYPT_INTEGER_BLOB,
        },
    };
    let input = CRYPT_INTEGER_BLOB {
        cbData: u32::try_from(bytes.len()).ok()?,
        pbData: bytes.as_ptr().cast_mut(),
    };
    let mut out = CRYPT_INTEGER_BLOB {
        cbData: 0,
        pbData: null_mut(),
    };
    // SAFETY: `input` points at `bytes`, which is only read; Windows fills
    // `out` with memory of its own, copied and freed below.
    unsafe {
        let ok = if protect {
            CryptProtectData(
                &input,
                null(),
                null(),
                null(),
                null(),
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut out,
            )
        } else {
            CryptUnprotectData(
                &input,
                null_mut(),
                null(),
                null(),
                null(),
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut out,
            )
        };
        if ok == 0 || out.pbData.is_null() {
            return None;
        }
        let result = std::slice::from_raw_parts(out.pbData, out.cbData as usize).to_vec();
        LocalFree(out.pbData.cast());
        Some(result)
    }
}

/// For tests elsewhere: someone who is signed in.
#[cfg(test)]
pub fn somebody(key: &str) -> Me {
    use banada_core::buddy::{pick_key, Buddy};
    Me {
        key: key.into(),
        name: "Sammy".into(),
        avatar: None,
        approved: true,
        buddy: Buddy::of(key),
        pick_key: pick_key(key),
        suggested_name: "Pixel".into(),
        keep: None,
        minecraft: None,
    }
}

/// Debug builds: `account` in `BANADA_BUDDY_PREVIEW` is someone signed in,
/// `waiting` someone who isn't let in yet, `signed-out` somebody who left.
#[cfg(debug_assertions)]
pub fn preview_from_env(settings: &mut SettingsStore) {
    use banada_core::buddy::{pick_key, Buddy};
    let words = std::env::var("BANADA_BUDDY_PREVIEW").unwrap_or_default();
    let has = |word: &str| words.split_whitespace().any(|w| w == word);
    if has("account") || has("waiting") || has("signed-out") || has("signin") {
        settings.update(|s| s.sign_in_ready = true);
    }
    if has("account") || has("waiting") {
        let me = Me {
            key: "preview".into(),
            name: "Sammy".into(),
            avatar: None,
            approved: !has("waiting"),
            buddy: Buddy::of("preview"),
            pick_key: pick_key("preview"),
            suggested_name: String::new(),
            keep: None,
            minecraft: Some(banada_core::account::MinecraftMe {
                name: None,
                may_join: true,
            }),
        };
        settings.update(|s| know(s, me));
    } else if has("signed-out") {
        settings.update(signed_out);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use banada_core::account::Keep;

    fn ask(port: u16, line: &str) -> String {
        let mut s = TcpStream::connect((Ipv4Addr::LOCALHOST, port)).unwrap();
        write!(s, "{line}\r\nHost: 127.0.0.1\r\n\r\n").unwrap();
        let mut answer = String::new();
        let _ = s.read_to_string(&mut answer);
        answer
    }

    #[test]
    fn a_buddy_from_before_a_reset_is_not_mixed_into_the_new_one() {
        let new = || Keep {
            name: "New".into(),
            days: 2,
            wipe: 1,
            ..Keep::default()
        };
        let me = || Me {
            key: "k".into(),
            name: "Sam".into(),
            avatar: None,
            approved: true,
            buddy: banada_core::buddy::Buddy::of("x"),
            pick_key: String::new(),
            suggested_name: String::new(),
            keep: Some(new()),
            minecraft: None,
        };
        let mut old = Settings::default();
        old.buddy.name = "Old".into();
        know(&mut old, me());
        assert_eq!(
            (old.buddy.name.as_str(), old.buddy_wipe),
            ("Old", 0),
            "the reset takes it first"
        );
        let mut fresh = Settings::default();
        know(&mut fresh, me());
        assert_eq!((fresh.buddy.name.as_str(), fresh.buddy_wipe), ("New", 1));
    }

    #[test]
    fn it_waits_for_our_own_answer_only() {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        let port = listener.local_addr().unwrap().port();
        let waiting = thread::spawn(move || {
            let got = wait(
                &listener,
                "abc",
                &AtomicBool::new(false),
                Duration::from_secs(20),
            )
            .unwrap();
            drop(listener);
            got
        });
        // A connection the browser opened and never used.
        let idle = TcpStream::connect((Ipv4Addr::LOCALHOST, port)).unwrap();
        assert!(ask(port, "GET /favicon.ico HTTP/1.1").starts_with("HTTP/1.1 404"));
        assert!(
            ask(port, "GET /callback?code=evil&state=guess HTTP/1.1").starts_with("HTTP/1.1 404")
        );
        let page = ask(port, "GET /callback?code=good&state=abc HTTP/1.1");
        assert!(page.starts_with("HTTP/1.1 200") && page.contains("You can close this tab"));
        assert_eq!(waiting.join().unwrap(), Some(Callback::Code("good".into())));
        // After that one, nobody listens any more.
        assert!(TcpStream::connect((Ipv4Addr::LOCALHOST, port)).is_err());
        drop(idle);
    }

    #[test]
    fn it_gives_up_when_told_or_when_nobody_comes() {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        let start = Instant::now();
        assert_eq!(
            wait(&listener, "abc", &AtomicBool::new(true), PATIENCE).unwrap(),
            None
        );
        assert_eq!(
            wait(
                &listener,
                "abc",
                &AtomicBool::new(false),
                Duration::from_millis(100)
            )
            .unwrap(),
            None
        );
        assert!(start.elapsed() < Duration::from_secs(10));
    }

    #[cfg(windows)] // DPAPI
    #[test]
    fn the_token_is_locked_on_disk() {
        let path = std::env::temp_dir().join(format!("banada-signin-{}.dat", std::process::id()));
        save(&path, "a-secret-token").unwrap();
        let bytes = patiently(|| std::fs::read(&path)).unwrap();
        assert!(!bytes.windows(8).any(|w| w == b"a-secret"));
        assert_eq!(unlock(&bytes).as_deref(), Some(&b"a-secret-token"[..]));
        assert_eq!(unlock(b"something else"), None);
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn a_file_in_use_for_a_moment_is_waited_for() {
        let mut tries = 0;
        let read = patiently(|| {
            tries += 1;
            if tries < 3 {
                Err(io::Error::from_raw_os_error(32))
            } else {
                Ok(tries)
            }
        });
        assert_eq!(read.unwrap(), 3);
        // A missing file is no reason to wait.
        let start = Instant::now();
        assert!(patiently(|| std::fs::read("no such file here")).is_err());
        assert!(start.elapsed() < Duration::from_millis(500));
    }

    #[test]
    fn whether_to_offer_signing_in_is_the_last_thing_the_site_said() {
        let (mut settings, _) = SettingsStore::open(None);
        assert!(
            !settings.get().sign_in_ready,
            "never heard of it: not set up"
        );
        for (answer, then) in [
            (None, false),
            (Some(true), true),
            (None, true),
            (Some(false), false),
            (Some(true), true),
        ] {
            let mut ready = Ready::default();
            let (tx, rx) = mpsc::channel();
            ready.poll(&mut settings, move || answer, move || tx.send(()).unwrap());
            rx.recv_timeout(Duration::from_secs(10)).unwrap();
            let wait = ready.poll(&mut settings, || panic!("not again so soon"), || ());
            assert!(wait > Duration::from_secs(200));
            assert_eq!(settings.get().sign_in_ready, then, "{answer:?}");
        }
    }

    /// The only test that touches the one session of this process.
    #[test]
    fn a_late_refusal_ends_nothing_newer() {
        set_token(Some("one".into()));
        let old = session().turn;
        set_token(Some("two".into()));
        heard(401, old);
        assert_eq!(session().token.as_deref(), Some("two"));
        let now = session().turn;
        heard(403, now);
        heard(500, now);
        assert!(is_current(now) && !is_current(old));
        // Not `heard(401, now)`: it would delete the file of a real copy.
        set_token(None);
        // Signed out already: a 401 changes nothing, so nothing starts over.
        let signed_out = session().turn;
        heard(401, signed_out);
        assert!(is_current(signed_out) && !REFUSED.load(Ordering::Relaxed));
    }

    #[test]
    fn the_buddy_goes_along_but_not_to_somebody_else() {
        let mut s = Settings::default();
        s.buddy.name = "Biscuit".into();
        s.buddy.days = 12;
        let keep = Keep {
            name: "Bolt".into(),
            days: 40,
            hats: vec!["toque".into(), "crown".into()],
            ..Keep::default()
        };
        signed_in(
            &mut s,
            Me {
                keep: Some(keep),
                ..somebody("sam")
            },
        );
        // Where nobody chose later, the account's name stays.
        assert_eq!(
            (s.buddy.name.as_str(), s.buddy.days, s.buddy.hats.len()),
            ("Bolt", 40, 1)
        );
        assert_eq!(s.account.as_ref().unwrap().keep, None);
        s.buddy.style(|b| b.name = "Comet".into());
        know(
            &mut s,
            Me {
                keep: Some(Keep {
                    name: "Bolt".into(),
                    days: 3,
                    ..Keep::default()
                }),
                ..somebody("sam")
            },
        );
        assert_eq!(
            (s.buddy.name.as_str(), s.buddy.days),
            ("Comet", 40),
            "a newer name wins, days never go down"
        );
        // Signed out and back in: still there. Somebody else: their own.
        signed_out(&mut s);
        assert!(s.sign_in_needed && s.account.is_none());
        signed_in(&mut s, somebody("sam"));
        assert_eq!(s.buddy.name, "Comet");
        signed_in(&mut s, somebody("jo"));
        assert_eq!(
            (s.buddy.name.as_str(), s.buddy.days, s.buddy_of.as_str()),
            ("", 0, "jo")
        );
    }
}

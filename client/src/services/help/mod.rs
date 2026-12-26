//! "Request help": one click, and the owner can see and control this PC
//! until either side ends it.
//!
//! The click is the friend's consent. A worker thread gets RustDesk ready
//! (downloading it the first time), starts it with a password made for this
//! session only, and tells Banada's own site how to reach this PC
//! (`POST /help`; the password goes nowhere else and is never logged). It
//! then watches the session. Stop, the owner finishing, or Banada closing
//! ends RustDesk, and the password with it.

pub mod history;
#[cfg_attr(not(windows), path = "rustdesk_other.rs")]
mod rustdesk;

use std::{
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc::{self, RecvTimeoutError, TryRecvError},
        Arc, Mutex,
    },
    thread,
    time::{Duration, Instant},
};

use banada_core::{
    remote_help::{self, HelpPost},
    Error,
};

use super::log;

/// Who will be let in, and so what they may do on this PC.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Access {
    /// A friend asked: the owner sees the PC and uses it.
    Friend,
    /// A playtester asked (`shell::playtest`): the owner only sees the
    /// screen, unless they ticked that he may use mouse and keyboard.
    Guest { mouse: bool },
}

/// What a guest's session never allows. RustDesk 1.5.5's names for them
/// (`libs/base/src/config/keys.rs`); each is checked on the PC that is
/// connected to, in `src/server/connection.rs`.
const GUEST_NEVER: [&str; 13] = [
    "enable-clipboard",
    "enable-file-transfer",
    "enable-audio",
    "enable-terminal",
    "enable-camera",
    "enable-tunnel",
    "enable-remote-restart",
    "enable-record-session",
    "enable-block-input",
    "enable-privacy-mode",
    "enable-remote-printer",
    "allow-remote-config-modification",
    "allow-auto-record-incoming",
];

/// The RustDesk options for one session; an empty value removes the option.
fn options_for(access: Access) -> Vec<(&'static str, &'static str)> {
    let mut all = vec![
        ("verification-method", "use-permanent-password"),
        ("approve-mode", "password"),
        // "Y" would mean: let nobody connect.
        ("stop-service", ""),
        // Their own limits on who gets in and what they may do. "full" and
        // "view" would overrule every `enable-` below.
        ("access-mode", ""),
        ("whitelist", ""),
        ("id-whitelist", ""),
        ("enable-keyboard", if access == (Access::Guest { mouse: false }) { "N" } else { "" }),
    ];
    match access {
        // Nothing unseen, and Stop always in reach.
        Access::Friend => all.extend(["enable-terminal", "enable-camera", "enable-tunnel", "enable-privacy-mode", "enable-block-input"].map(|k| (k, "N"))),
        Access::Guest { .. } => all.extend(GUEST_NEVER.map(|k| (k, "N"))),
    }
    all.extend(remote_help::network_options());
    all
}

/// What the friend is shown.
#[derive(Clone, Debug, PartialEq)]
pub enum State {
    Idle,
    /// Getting ready: how much of the download is done, during it.
    Preparing(Option<f32>),
    /// The owner was told.
    Waiting,
    /// The owner sees this PC.
    Connected,
    Over(Over),
}

/// Why it ended.
#[derive(Clone, Debug, PartialEq)]
pub enum Over {
    /// The friend pressed Stop or Cancel.
    Stopped,
    /// The owner disconnected.
    Finished,
    /// The owner dismissed the request.
    Declined,
    /// Nobody connected.
    NoAnswer,
    /// What to tell the friend.
    Failed(String),
}

#[derive(Default)]
pub struct Help {
    shared: Arc<Shared>,
    worker: Option<thread::JoinHandle<()>>,
}

struct Shared {
    state: Mutex<State>,
    stop: AtomicBool,
    /// The site has heard that a session ended, and nobody has looked yet.
    told: AtomicBool,
}

impl Default for Shared {
    fn default() -> Self {
        Shared { state: Mutex::new(State::Idle), stop: AtomicBool::new(false), told: AtomicBool::new(false) }
    }
}

impl Shared {
    fn set(&self, state: State) {
        *self.state.lock().unwrap_or_else(|e| e.into_inner()) = state;
    }

    fn stopping(&self) -> bool {
        self.stop.load(Ordering::SeqCst)
    }
}

/// See `Help::stopper`.
pub struct Stopper(Arc<Shared>);

impl Stopper {
    pub fn stop(&self) {
        self.0.stop.store(true, Ordering::SeqCst);
    }

    pub fn stopping(&self) -> bool {
        self.0.stopping()
    }
}

impl Help {
    pub fn state(&self) -> State {
        self.shared.state.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }

    /// True once after each session the site was told about has ended.
    pub fn just_ended(&self) -> bool {
        self.shared.told.swap(false, Ordering::SeqCst)
    }

    pub fn active(&self) -> bool {
        matches!(self.state(), State::Preparing(_) | State::Waiting | State::Connected)
    }

    /// Can a new request start? (The last one's worker may still be closing
    /// RustDesk for a moment.)
    pub fn ready(&self) -> bool {
        !self.active() && self.worker.as_ref().is_none_or(|w| w.is_finished())
    }

    /// The friend pressed Request help. `repaint` is called on every change.
    pub fn request(&mut self, repaint: impl Fn() + Send + Sync + 'static) {
        self.begin(Access::Friend, Arc::new(post_help), repaint);
    }

    /// A playtester pressed Request help. `post` talks to their own route
    /// (`services::playtest::site::help_post`).
    pub fn request_guest(&mut self, mouse: bool, post: Post, repaint: impl Fn() + Send + Sync + 'static) {
        self.begin(Access::Guest { mouse }, post, repaint);
    }

    fn begin(&mut self, access: Access, post: Post, repaint: impl Fn() + Send + Sync + 'static) {
        if !self.ready() {
            return;
        }
        // A new one each time, so a late change from the last session's
        // worker can't show up in this one.
        let shared = Arc::new(Shared::default());
        shared.set(State::Preparing(None));
        self.shared = shared.clone();
        let spawned = thread::Builder::new().name("request-help".into()).spawn(move || {
            let set = |state: State| {
                shared.set(state);
                repaint();
            };
            let mut session = None;
            let over = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| run(&shared, &set, &mut session, access, &post)))
                .unwrap_or_else(|_| Over::Failed("Something went wrong inside Banada. Try again.".into()));
            log::info(format!("help session over: {over:?}"));
            // The owner sees why in their Inbox, without being told.
            if let (Over::Failed(why), Access::Friend) = (&over, access) {
                tell_owner(Some(why));
            }
            // RustDesk is closed by now (that cut the owner off); the goodbye
            // to the site comes last, since it may be slow.
            set(State::Over(over));
            if let Some(session) = session {
                let _ = post(&HelpPost::End { session });
                shared.told.store(true, Ordering::SeqCst);
                repaint();
            }
        });
        match spawned {
            Ok(worker) => self.worker = Some(worker),
            Err(e) => {
                log::error(format!("couldn't start the help worker: {e}"));
                self.shared.set(State::Over(Over::Failed("Windows is out of resources. Restart the PC and try again.".into())));
            }
        }
    }

    /// Stop or Cancel: the owner is cut off at once.
    pub fn stop(&self) {
        self.stopper().stop();
    }

    pub fn stopping(&self) -> bool {
        self.stopper().stopping()
    }

    /// Stops the current session from anywhere.
    pub fn stopper(&self) -> Stopper {
        Stopper(self.shared.clone())
    }

    /// The friend has read how it ended.
    pub fn dismiss(&self) {
        if !self.active() {
            self.shared.set(State::Idle);
        }
    }

    /// Banada is closing: end the session and give RustDesk's settings a
    /// moment to be put back. (If that takes too long, Windows still ends
    /// RustDesk with us, and the settings are put back next time.)
    pub fn shut_down(&mut self) {
        self.stop();
        let Some(worker) = self.worker.take() else { return };
        let deadline = Instant::now() + Duration::from_secs(4);
        while !worker.is_finished() && Instant::now() < deadline {
            thread::sleep(Duration::from_millis(50));
        }
    }

    /// Debug builds: show a state without a session (to check its look).
    #[cfg(debug_assertions)]
    pub fn pretend(&self, state: State) {
        self.shared.set(state);
    }
}

/// How a request went, for the owner's Inbox. A later one that gets through
/// marks a failure there as sorted.
fn tell_owner(error: Option<&str>) {
    super::report::outcome("help", "remote-help", "", error);
}

/// A friend who gave up on the download after this long didn't get help either.
const GAVE_UP: Duration = Duration::from_secs(60);

const DOWNLOAD_STOPPED: &str = "The download of the remote help program kept stopping. Check your internet connection, then press \
                                Request help again: it carries on from where it got to.";

/// Sends one help post; gives the site's HTTP status.
pub type Post = Arc<dyn Fn(&HelpPost) -> Result<u16, Error> + Send + Sync>;

/// The remote-control program, as the session watches it.
trait Desk {
    fn running(&mut self) -> bool;
    /// Is the owner connected (with the right password) right now?
    fn connected(&mut self) -> bool;
}

fn data_dir() -> Result<std::path::PathBuf, Error> {
    Ok(super::dirs::data_dir()?.join("remote-help"))
}

/// Call once at start: undo what an interrupted session left behind, trying
/// again for as long as Banada is open.
pub fn clean_up() {
    // It puts RustDesk's settings back: not a pretend friend's to touch.
    if crate::services::pretend::on() {
        return;
    }
    thread::spawn(|| {
        let Ok(dir) = data_dir() else { return };
        loop {
            rustdesk::clean_up(&dir);
            thread::sleep(Duration::from_secs(20));
        }
    });
}

const SITE_OFF: &str = "Couldn't get through to the server, so nobody was told. It may be off right now, or something on this PC \
                        (often an antivirus) is blocking Banada. Try again later.";
const CUT_OFF: &str = "The remote help program started, but then Banada couldn't get through to the server, so nobody was told. \
                       An antivirus on this PC may be blocking it.";

/// What the site said to a `/help` post that didn't work out.
fn refused(answer: &Result<u16, Error>, no_answer: &str, access: Access) -> Over {
    log::error(match answer {
        Ok(status) => format!("help: the site answered {status}"),
        Err(e) => format!("help: the site can't be reached: {e}"),
    });
    if access != Access::Friend {
        return Over::Failed(match answer {
            Ok(403) => "The playtest is closed right now.".into(),
            Ok(404) => "Thomas can't be asked from this Banada any more.".into(),
            Ok(429) => "That's enough asking for now. Try again later.".into(),
            _ => no_answer.into(),
        });
    }
    Over::Failed(match answer {
        Ok(401) => "Sign in with Discord first, on Banada's Settings page.".into(),
        Ok(403) => "This PC isn't approved for help yet. Send a message with the button on Banada's Settings page, and try \
                    again once you're told it's approved."
            .into(),
        Ok(404 | 405) => "The server doesn't know about help requests yet. Tell the person who runs it.".into(),
        Ok(429) => "That's a lot of requests. Wait a little and try again.".into(),
        _ => no_answer.into(),
    })
}

fn post_help(post: &HelpPost) -> Result<u16, Error> {
    let body = serde_json::to_value(post).unwrap_or_default();
    let (server, turn) = super::account::social_server()?;
    let status = server.post_status("/help", &body)?;
    super::account::heard(status, turn);
    Ok(status)
}

/// The whole session, from the click to the end. `asked` is set once the
/// site may know about it.
fn run(shared: &Shared, set: &dyn Fn(State), asked: &mut Option<String>, access: Access, post: &Post) -> Over {
    // Never RustDesk, or its settings, from a test run.
    if cfg!(feature = "ui-testing") {
        return Over::Failed("Not in a UI-testing build.".into());
    }
    // Request help changes RustDesk's settings on this PC.
    if crate::services::pretend::on() {
        return Over::Failed("Request help is off for a pretend friend.".into());
    }
    // First see that a request can get through and that this PC may ask,
    // before downloading or starting anything: a "still here" for a session
    // the site can't know, which it answers with 409.
    // Each step is logged with the time since the press, so a session that
    // never gets going shows where it stopped.
    let began = Instant::now();
    let step = |what: &str| log::info(format!("help: {what} ({})", banada_core::trace::secs(began.elapsed())));
    step("asked for, checking the site");
    match send_steady(post, &HelpPost::Alive { session: remote_help::new_session() }, shared) {
        None => return Over::Stopped,
        Some(Ok(409)) => {}
        Some(answer) => return refused(&answer, SITE_OFF, access),
    }
    step("the site answers");
    // Takes a few seconds, so it runs while RustDesk gets ready. Nothing
    // about a playtester's PC is sent.
    let (tell, pc) = mpsc::channel();
    if access == Access::Friend {
        thread::spawn(move || {
            let _ = tell.send(Box::new(super::pc::gather()));
        });
    }
    let data = match data_dir() {
        Ok(dir) => dir,
        Err(e) => return Over::Failed(e.user_message()),
    };
    if let Err(e) = std::fs::create_dir_all(&data) {
        return Over::Failed(Error::io(&data, e).user_message());
    }
    let started = Instant::now();
    let mut done = 0u64;
    // `n` is how much is here in all, not what just came.
    let mut on_bytes = |n: u64| {
        done = n;
        set(State::Preparing(Some((done as f32 / remote_help::SIZE as f32).min(1.0))));
    };
    step("getting the RustDesk program ready");
    let exe = match remote_help::ensure(&data, &shared.stop, &mut on_bytes) {
        Ok(exe) => exe,
        Err(_) if shared.stopping() => {
            if started.elapsed() >= GAVE_UP && access == Access::Friend {
                tell_owner(Some(&format!("They cancelled after {} with {} of {} MB downloaded.", minutes(started.elapsed()), megabytes(done), megabytes(remote_help::SIZE))));
            }
            return Over::Stopped;
        }
        Err(e) => {
            log::error(format!("help: couldn't get RustDesk after {} of {} MB: {e}", megabytes(done), megabytes(remote_help::SIZE)));
            return Over::Failed(match e {
                Error::Network { .. } => DOWNLOAD_STOPPED.into(),
                e => e.user_message(),
            });
        }
    };
    set(State::Preparing(None));
    if shared.stopping() {
        return Over::Stopped;
    }
    step("RustDesk is ready, starting it");

    let password = match remote_help::new_password() {
        Ok(p) => p,
        Err(e) => return Over::Failed(e.user_message()),
    };
    let mut host = match rustdesk::Host::start(&exe, &data, &password, access, &shared.stop) {
        Ok(host) => host,
        Err(_) if shared.stopping() => return Over::Stopped,
        Err(why) => return Over::Failed(why),
    };
    let deadline = Instant::now() + Duration::from_secs(45);
    while !host.online() {
        if shared.stopping() {
            return Over::Stopped;
        }
        if !host.running() {
            return Over::Failed("The remote help program closed by itself. Your antivirus may have blocked it.".into());
        }
        if Instant::now() > deadline {
            return Over::Failed("Couldn't reach the remote help service. Check your internet connection and try again.".into());
        }
        thread::sleep(Duration::from_millis(250));
    }
    step("RustDesk is online");
    let Some(remote_id) = host.id(&shared.stop) else {
        if shared.stopping() {
            return Over::Stopped;
        }
        return Over::Failed("The remote help program didn't answer. Try again.".into());
    };

    step("RustDesk gave its number, sending the request");
    let session = remote_help::new_session();
    *asked = Some(session.clone());
    let ask = HelpPost::Ask { session: session.clone(), remote_id, password, pc: pc.recv().ok() };
    match send_steady(post, &ask, shared) {
        None => Over::Stopped,
        Some(Ok(200)) => {
            step("help requested");
            let timing = if access == Access::Friend {
                tell_owner(None);
                &Timing::REAL
            } else {
                &Timing::GUEST
            };
            watch(&mut host, &session, post, shared, set, timing)
        }
        Some(answer) => refused(&answer, CUT_OFF, access),
    }
}

/// Whole megabytes, as the bar and the owner say it.
pub fn megabytes(bytes: u64) -> u64 {
    bytes / 1_000_000
}

fn minutes(time: Duration) -> String {
    match time.as_secs().div_ceil(60) {
        1 => "a minute".into(),
        n => format!("{n} minutes"),
    }
}

/// Post on a thread of its own: a slow site must not hold up Stop.
fn post_aside(post: &Post, body: HelpPost) -> mpsc::Receiver<Result<u16, Error>> {
    let (tx, rx) = mpsc::channel();
    let post = post.clone();
    thread::spawn(move || {
        let _ = tx.send(post(&body));
    });
    rx
}

/// Post and wait for the answer; `None` if the friend stopped meanwhile.
fn send(post: &Post, body: HelpPost, shared: &Shared) -> Option<Result<u16, Error>> {
    let rx = post_aside(post, body);
    loop {
        if shared.stopping() {
            return None;
        }
        match rx.recv_timeout(Duration::from_millis(100)) {
            Ok(answer) => return Some(answer),
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => return Some(Ok(0)),
        }
    }
}

/// `send`, trying again when there was no proper answer: the network may
/// falter for a moment, for one while RustDesk starts.
fn send_steady(post: &Post, body: &HelpPost, shared: &Shared) -> Option<Result<u16, Error>> {
    for _ in 0..2 {
        match send(post, body.clone(), shared)? {
            Err(e) => log::info(format!("help: trying again after: {e}")),
            Ok(status @ (0 | 500..)) => log::info(format!("help: trying again after status {status}")),
            answer => return Some(answer),
        }
        for _ in 0..20 {
            if shared.stopping() {
                return None;
            }
            thread::sleep(Duration::from_millis(100));
        }
    }
    send(post, body.clone(), shared)
}

struct Timing {
    tick: Duration,
    alive_every: Duration,
    /// Give up when nobody has connected by then.
    longest_wait: Duration,
    /// The owner may drop out and come back (a network blip) for this long.
    grace: Duration,
    /// The session ends by then, whatever happens.
    longest: Duration,
    /// A playtester's session: it ends when the site refuses it in any way,
    /// or hasn't taken a "still here" for this long (by then it has dropped
    /// the request, so closing the playtest could no longer reach us).
    strict: Option<Duration>,
}

impl Timing {
    const REAL: Timing = Timing {
        tick: Duration::from_millis(250),
        alive_every: Duration::from_secs(remote_help::ALIVE_EVERY_SECS),
        longest_wait: Duration::from_secs(30 * 60),
        grace: Duration::from_secs(30),
        longest: Duration::MAX,
        strict: None,
    };

    const GUEST: Timing = Timing {
        longest: Duration::from_secs(banada_core::playtest::HELP_LASTS_SECS),
        strict: Some(Duration::from_secs(remote_help::EXPIRES_AFTER_SECS)),
        ..Timing::REAL
    };
}

/// From "the owner was told" to the end.
fn watch(desk: &mut dyn Desk, session: &str, post: &Post, shared: &Shared, set: &dyn Fn(State), timing: &Timing) -> Over {
    let asked = Instant::now();
    let mut last_alive = Instant::now();
    // When the site last took one.
    let mut heard = Instant::now();
    let mut answer: Option<mpsc::Receiver<Result<u16, Error>>> = None;
    // When the owner was last connected.
    let mut last_connected: Option<Instant> = None;
    let mut shown = State::Waiting;
    set(shown.clone());
    loop {
        if shared.stopping() {
            return Over::Stopped;
        }
        if !desk.running() {
            return Over::Failed("The remote help program closed by itself.".into());
        }
        let connected = desk.connected();
        if connected {
            last_connected = Some(Instant::now());
        }
        match last_connected {
            Some(t) if t.elapsed() > timing.grace => return Over::Finished,
            None if asked.elapsed() > timing.longest_wait => return Over::NoAnswer,
            _ => {}
        }
        let ended = if last_connected.is_some() { Over::Finished } else { Over::NoAnswer };
        if asked.elapsed() >= timing.longest || timing.strict.is_some_and(|d| heard.elapsed() >= d) {
            return ended;
        }
        let state = if connected { State::Connected } else { State::Waiting };
        if state != shown {
            log::info(if connected { "help: connected" } else { "help: disconnected" });
            shown = state.clone();
            set(state);
        }

        if answer.is_none() && last_alive.elapsed() >= timing.alive_every {
            last_alive = Instant::now();
            answer = Some(post_aside(post, HelpPost::Alive { session: session.to_owned() }));
        }
        match answer.as_ref().map(mpsc::Receiver::try_recv) {
            Some(Ok(Ok(200))) => (heard, answer) = (Instant::now(), None),
            // Closed, removed, or forgotten.
            Some(Ok(Ok(401 | 403 | 404 | 409))) if timing.strict.is_some() => return ended,
            // The owner dismissed or ended it.
            Some(Ok(Ok(410))) => {
                return if last_connected.is_some() { Over::Finished } else { Over::Declined };
            }
            // The site forgot it (it was out of reach for too long). Nobody
            // can come any more, but someone already here may stay.
            Some(Ok(Ok(409))) if last_connected.is_none() => return Over::NoAnswer,
            // Anything else, even no answer: keep going, the site may be back.
            Some(Ok(_) | Err(TryRecvError::Disconnected)) => answer = None,
            Some(Err(TryRecvError::Empty)) | None => {}
        }
        thread::sleep(timing.tick);
    }
}

#[cfg(test)]
// One stretch of being connected is a list of one range, on purpose.
#[allow(clippy::single_range_in_vec_init)]
mod tests {
    use super::*;

    /// Connected during these stretches (milliseconds from the start).
    struct Fake {
        start: Instant,
        connected: Vec<std::ops::Range<u64>>,
        dies_at: u64,
    }

    impl Fake {
        fn new(connected: Vec<std::ops::Range<u64>>) -> Fake {
            Fake { start: Instant::now(), connected, dies_at: u64::MAX }
        }
        fn now(&self) -> u64 {
            self.start.elapsed().as_millis() as u64
        }
    }

    impl Desk for Fake {
        fn running(&mut self) -> bool {
            self.now() < self.dies_at
        }
        fn connected(&mut self) -> bool {
            let now = self.now();
            self.connected.iter().any(|r| r.contains(&now))
        }
    }

    const FAST: Timing = Timing {
        tick: Duration::from_millis(5),
        alive_every: Duration::from_millis(40),
        longest_wait: Duration::from_millis(1500),
        grace: Duration::from_millis(400),
        longest: Duration::MAX,
        strict: None,
    };

    /// Runs `watch` against a site that always answers `status`.
    fn watch_with(mut desk: Fake, status: u16, stop_after: Option<u64>) -> (Over, Vec<State>) {
        let shared = Arc::new(Shared::default());
        let seen = Mutex::new(Vec::new());
        let post: Post = Arc::new(move |_| Ok(status));
        if let Some(ms) = stop_after {
            let shared = shared.clone();
            thread::spawn(move || {
                thread::sleep(Duration::from_millis(ms));
                shared.stop.store(true, Ordering::SeqCst);
            });
        }
        let over = watch(&mut desk, "s", &post, &shared, &|s| seen.lock().unwrap().push(s), &FAST);
        (over, seen.into_inner().unwrap())
    }

    #[test]
    fn a_blip_is_forgiven_and_leaving_ends_it() {
        let (over, seen) = watch_with(Fake::new(vec![50..250, 400..600]), 200, None);
        assert_eq!(over, Over::Finished);
        use State::{Connected, Waiting};
        assert_eq!(seen, [Waiting, Connected, Waiting, Connected, Waiting]);
    }

    #[test]
    fn nobody_comes() {
        // A site that stops answering properly doesn't end the wait early.
        for status in [200, 503] {
            let start = Instant::now();
            assert_eq!(watch_with(Fake::new(vec![]), status, None).0, Over::NoAnswer);
            assert!(start.elapsed() >= FAST.longest_wait);
        }
    }

    #[test]
    fn the_owner_can_end_it_but_a_forgetful_site_does_not_cut_a_live_session() {
        assert_eq!(watch_with(Fake::new(vec![]), 410, None).0, Over::Declined);
        assert_eq!(watch_with(Fake::new(vec![]), 409, None).0, Over::NoAnswer);
        let start = Instant::now();
        assert_eq!(watch_with(Fake::new(vec![0..5000]), 410, None).0, Over::Finished);
        assert!(start.elapsed() < Duration::from_millis(1000));
        let start = Instant::now();
        assert_eq!(watch_with(Fake::new(vec![0..400]), 409, None).0, Over::Finished);
        assert!(start.elapsed() >= Duration::from_millis(390));
    }

    #[test]
    fn stop_and_a_dead_program_end_it() {
        assert_eq!(watch_with(Fake::new(vec![0..5000]), 200, Some(100)).0, Over::Stopped);
        let desk = Fake { dies_at: 100, ..Fake::new(vec![]) };
        assert!(matches!(watch_with(desk, 200, None).0, Over::Failed(_)));
    }

    #[test]
    fn a_network_hiccup_is_tried_again_but_a_refusal_is_not() {
        let tries = Arc::new(Mutex::new(0));
        let count = tries.clone();
        let post: Post = Arc::new(move |_| {
            let mut n = count.lock().unwrap();
            *n += 1;
            match *n {
                1 => Err(Error::Network { url: "u".into(), message: "reset".into() }),
                2 => Ok(200),
                _ => Ok(403),
            }
        });
        let (shared, alive) = (Shared::default(), HelpPost::Alive { session: "s".into() });
        assert!(matches!(send_steady(&post, &alive, &shared), Some(Ok(200))));
        assert!(matches!(send_steady(&post, &alive, &shared), Some(Ok(403))));
        assert_eq!(*tries.lock().unwrap(), 3);
        // A PC that isn't approved is told so, not that the server is off.
        assert!(matches!(refused(&Ok(403), SITE_OFF, Access::Friend), Over::Failed(why) if why.contains("approved")));
    }

    #[test]
    fn stop_does_not_wait_for_a_slow_site() {
        let shared = Arc::new(Shared::default());
        shared.stop.store(true, Ordering::SeqCst);
        let post: Post = Arc::new(|_| {
            thread::sleep(Duration::from_secs(5));
            Ok(200)
        });
        let start = Instant::now();
        assert!(send(&post, HelpPost::Alive { session: "s".into() }, &shared).is_none());
        assert!(start.elapsed() < Duration::from_secs(2));
    }

    #[test]
    fn a_guest_gives_no_more_than_watching_unless_they_tick() {
        for mouse in [false, true] {
            let options = options_for(Access::Guest { mouse });
            let of = |key: &str| options.iter().find(|o| o.0 == key).map(|o| o.1);
            assert_eq!(of("enable-keyboard"), Some(if mouse { "" } else { "N" }));
            // Files, clipboard, sound, terminal, camera, tunnel, restart,
            // recording, blocked input, privacy mode, settings from afar.
            for never in [
                "enable-file-transfer", "enable-clipboard", "enable-audio", "enable-terminal", "enable-camera", "enable-tunnel",
                "enable-remote-restart", "enable-record-session", "allow-auto-record-incoming", "enable-block-input",
                "enable-privacy-mode", "allow-remote-config-modification", "enable-remote-printer",
            ] {
                assert_eq!(of(never), Some("N"), "{never}");
            }
            assert_eq!((of("access-mode"), of("approve-mode")), (Some(""), Some("password")));
        }
        // A friend's session is as it was.
        let friend = options_for(Access::Friend);
        assert!(friend.contains(&("enable-keyboard", "")) && !friend.iter().any(|o| o.0 == "enable-clipboard"));
    }

    /// A guest's session against a site that answers `status`.
    fn guest_watch(connected: bool, status: u16, timing: &Timing) -> Over {
        let shared = Arc::new(Shared::default());
        let post: Post = Arc::new(move |_| Ok(status));
        let mut desk = Fake::new(if connected { std::iter::once(0..20_000).collect() } else { vec![] });
        watch(&mut desk, "s", &post, &shared, &|_| {}, timing)
    }

    #[test]
    fn a_guests_session_ends_when_the_site_refuses_it_goes_silent_or_after_its_time() {
        const GUEST: Timing = Timing { longest: Duration::from_secs(10), strict: Some(Duration::from_millis(600)), ..FAST };
        // Closed, removed or forgotten ends it, even with Thomas connected.
        for status in [403, 404, 409, 410] {
            let start = Instant::now();
            assert_eq!(guest_watch(true, status, &GUEST), Over::Finished, "{status}");
            assert!(start.elapsed() < Duration::from_millis(500), "{status}");
        }
        // A site that stops taking "still here".
        let start = Instant::now();
        assert_eq!(guest_watch(true, 503, &GUEST), Over::Finished);
        assert!(start.elapsed() >= Duration::from_millis(600) && start.elapsed() < Duration::from_secs(3));
        let start = Instant::now();
        assert_eq!(guest_watch(true, 200, &Timing { longest: Duration::from_millis(900), ..GUEST }), Over::Finished);
        assert!(start.elapsed() >= Duration::from_millis(900) && start.elapsed() < Duration::from_secs(3));
        assert_eq!(Timing::GUEST.longest, Duration::from_secs(3600));
        assert!(Timing::GUEST.strict.is_some() && Timing::REAL.strict.is_none());
    }
}

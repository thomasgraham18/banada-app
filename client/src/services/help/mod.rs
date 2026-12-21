//! "Request help": one click, and the owner can see and control this PC
//! until either side ends it.
//!
//! The click is the friend's consent. A worker thread gets RustDesk ready
//! (downloading it the first time), starts it with a password made for this
//! session only, and tells Banada's own site how to reach this PC
//! (`POST /help`; the password goes nowhere else and is never logged). It
//! then watches the session. Stop, the owner finishing, or Banada closing
//! ends RustDesk, and the password with it.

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
}

impl Default for Shared {
    fn default() -> Self {
        Shared { state: Mutex::new(State::Idle), stop: AtomicBool::new(false) }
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
            let over = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| run(&shared, &set, &mut session)))
                .unwrap_or_else(|_| Over::Failed("Something went wrong inside Banada. Try again.".into()));
            log::info(format!("help session over: {over:?}"));
            // RustDesk is closed by now (that cut the owner off); the goodbye
            // to the site comes last, since it may be slow.
            set(State::Over(over));
            if let Some(session) = session {
                let _ = post_help(&HelpPost::End { session });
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

/// Sends one `/help` post; gives the site's HTTP status.
type Post = Arc<dyn Fn(&HelpPost) -> Result<u16, Error> + Send + Sync>;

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
    thread::spawn(|| {
        let Ok(dir) = data_dir() else { return };
        loop {
            rustdesk::clean_up(&dir);
            thread::sleep(Duration::from_secs(20));
        }
    });
}

const SITE_OFF: &str = "Couldn't reach the server, so nobody was told. It may be off right now. Try again later.";

fn post_help(post: &HelpPost) -> Result<u16, Error> {
    let body = serde_json::to_value(post).unwrap_or_default();
    super::server()?.post_status("/help", &body)
}

/// The whole session, from the click to the end. `asked` is set once the
/// site may know about it.
fn run(shared: &Shared, set: &dyn Fn(State), asked: &mut Option<String>) -> Over {
    // First see that there is anyone to ask, and that this PC may, before
    // downloading anything.
    match super::server().and_then(|s| s.fetch_catalog()) {
        Ok(_) => {}
        Err(e @ Error::NotApproved) => return Over::Failed(e.user_message()),
        Err(e) => {
            log::error(format!("help: the site can't be reached: {e}"));
            return Over::Failed(SITE_OFF.into());
        }
    }
    let data = match data_dir() {
        Ok(dir) => dir,
        Err(e) => return Over::Failed(e.user_message()),
    };
    if let Err(e) = std::fs::create_dir_all(&data) {
        return Over::Failed(Error::io(&data, e).user_message());
    }
    let mut done = 0u64;
    let mut on_bytes = |n: u64| {
        done += n;
        set(State::Preparing(Some((done as f32 / remote_help::SIZE as f32).min(1.0))));
    };
    let exe = match remote_help::ensure(&data, &shared.stop, &mut on_bytes) {
        Ok(exe) => exe,
        Err(_) if shared.stopping() => return Over::Stopped,
        Err(e) => {
            log::error(format!("help: couldn't get RustDesk: {e}"));
            return Over::Failed(e.user_message());
        }
    };
    set(State::Preparing(None));
    if shared.stopping() {
        return Over::Stopped;
    }

    let password = match remote_help::new_password() {
        Ok(p) => p,
        Err(e) => return Over::Failed(e.user_message()),
    };
    let mut host = match rustdesk::Host::start(&exe, &data, &password, &shared.stop) {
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
    let Some(remote_id) = host.id(&shared.stop) else {
        if shared.stopping() {
            return Over::Stopped;
        }
        return Over::Failed("The remote help program didn't answer. Try again.".into());
    };

    let session = remote_help::new_session();
    let post: Post = Arc::new(post_help);
    *asked = Some(session.clone());
    let ask = HelpPost::Ask { session: session.clone(), remote_id, password };
    match send(&post, ask, shared) {
        None => Over::Stopped,
        Some(Ok(200)) => {
            log::info("help requested");
            watch(&mut host, &session, &post, shared, set, &Timing::REAL)
        }
        Some(Ok(403)) => Over::Failed(Error::NotApproved.user_message()),
        Some(Ok(404 | 405)) => Over::Failed("The server doesn't know about help requests yet. Tell the person who runs it.".into()),
        Some(Ok(429)) => Over::Failed("That's a lot of requests. Wait a little and try again.".into()),
        Some(answer) => {
            log::error(format!("help: the request failed: {answer:?}"));
            Over::Failed(SITE_OFF.into())
        }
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

struct Timing {
    tick: Duration,
    alive_every: Duration,
    /// Give up when nobody has connected by then.
    longest_wait: Duration,
    /// The owner may drop out and come back (a network blip) for this long.
    grace: Duration,
}

impl Timing {
    const REAL: Timing = Timing {
        tick: Duration::from_millis(250),
        alive_every: Duration::from_secs(remote_help::ALIVE_EVERY_SECS),
        longest_wait: Duration::from_secs(30 * 60),
        grace: Duration::from_secs(30),
    };
}

/// From "the owner was told" to the end.
fn watch(desk: &mut dyn Desk, session: &str, post: &Post, shared: &Shared, set: &dyn Fn(State), timing: &Timing) -> Over {
    let asked = Instant::now();
    let mut last_alive = Instant::now();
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
}

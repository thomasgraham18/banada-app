//! Listening for the site's doorbell (`banada_core::doorbell`): one quiet
//! question always waits at the site, from start to quit, also while
//! Banada is in the tray. When the owner publishes, releases or sends a gift,
//! the site answers at once, and the shell fetches what changed the usual
//! way. The timers stay as a back-up, slower while the doorbell works.
//!
//! The site is often off, or older than the doorbell: then this waits a
//! while and tries again, and the timers do the work.

use std::{
    sync::{
        atomic::{AtomicU64, Ordering},
        mpsc::{self, Receiver, Sender},
        Arc,
    },
    thread,
    time::{Duration, Instant},
};

use banada_core::doorbell::{Answer, Ring};

use super::{account, log};

/// After no answer (the site or the connection is off).
const AFTER_FAILURE: [Duration; 4] = [
    Duration::from_secs(10),
    Duration::from_secs(30),
    Duration::from_secs(60),
    Duration::from_secs(5 * 60),
];
/// The site doesn't have a doorbell (older), or this PC isn't a friend yet.
const AFTER_NO_BELL: Duration = Duration::from_secs(10 * 60);
/// The site had too many waiting.
const AFTER_LATER: Duration = Duration::from_secs(60);
/// Never ask more often than this, whatever the site answers.
const AT_MOST_EVERY: Duration = Duration::from_secs(2);

/// What one question to the site gave.
enum Heard {
    Answer(Answer),
    /// 404 (no doorbell there), 401/403 (not a friend there, or signed out).
    NoBell,
    Failed(String),
}

type Ask = Arc<dyn Fn(Option<&str>) -> Heard + Send + Sync>;

pub struct Doorbell {
    ask: Ask,
    started: bool,
    tx: Sender<Vec<Ring>>,
    rx: Receiver<Vec<Ring>>,
    /// Ends a wait between two questions.
    poke: Sender<()>,
    poked: Option<Receiver<()>>,
    /// When the site last answered (seconds since start, 0 = never).
    last_answer: Arc<AtomicU64>,
    since: Instant,
}

impl Default for Doorbell {
    fn default() -> Self {
        Self::with(Arc::new(|had| {
            let (server, turn) = match account::social_server() {
                Ok(s) => s,
                Err(e) => return Heard::Failed(e.to_string()),
            };
            match server.wait_for_ring(had) {
                Ok((200, bytes)) => match serde_json::from_slice(&bytes) {
                    Ok(answer) => Heard::Answer(answer),
                    Err(_) => Heard::Failed("the answer makes no sense".into()),
                },
                Ok((status @ (401 | 403 | 404), _)) => {
                    account::heard(status, turn);
                    Heard::NoBell
                }
                Ok((status, _)) => Heard::Failed(format!("the site answered {status}")),
                Err(e) => Heard::Failed(e.to_string()),
            }
        }))
    }
}

impl Doorbell {
    fn with(ask: Ask) -> Self {
        let (tx, rx) = mpsc::channel();
        let (poke, poked) = mpsc::channel();
        Doorbell {
            ask,
            started: false,
            tx,
            rx,
            poke,
            poked: Some(poked),
            last_answer: Arc::new(AtomicU64::new(0)),
            since: Instant::now(),
        }
    }

    /// Start listening (once). `wake` is called when it rang.
    pub fn start(&mut self, wake: impl Fn() + Send + 'static) {
        if std::mem::replace(&mut self.started, true) {
            return;
        }
        let Some(poked) = self.poked.take() else {
            return;
        };
        let (ask, tx, last, since) = (
            self.ask.clone(),
            self.tx.clone(),
            self.last_answer.clone(),
            self.since,
        );
        let spawned = thread::Builder::new()
            .name("doorbell".into())
            .spawn(move || listen(&ask, &tx, &poked, &last, since, &wake));
        if let Err(e) = spawned {
            log::error(format!("doorbell: couldn't start: {e}"));
        }
    }

    /// Ask again now: this PC was just let in, and the site may have told us
    /// to stay away for a while before that.
    pub fn ask_again(&self) {
        let _ = self.poke.send(());
    }

    /// What rang since the last call.
    pub fn rings(&mut self) -> Vec<Ring> {
        let mut all = Vec::new();
        while let Ok(rings) = self.rx.try_recv() {
            for ring in rings {
                if !all.contains(&ring) {
                    all.push(ring);
                }
            }
        }
        all
    }

    /// Is the site listening to us right now? (It answered in the last few
    /// minutes.) Then the timers can take it easy.
    pub fn works(&self) -> bool {
        let last = self.last_answer.load(Ordering::Relaxed);
        last > 0
            && self.since.elapsed().as_secs().saturating_sub(last)
                < banada_core::doorbell::ASK_TIMEOUT_SECS * 2
    }
}

fn listen(
    ask: &Ask,
    tx: &Sender<Vec<Ring>>,
    poked: &Receiver<()>,
    last: &AtomicU64,
    since: Instant,
    wake: &dyn Fn(),
) {
    let mut had: Option<String> = None;
    let mut failures = 0usize;
    loop {
        let asked = Instant::now();
        let heard = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| ask(had.as_deref())))
            .unwrap_or_else(|_| Heard::Failed("stopped unexpectedly".into()));
        let pause = match heard {
            Heard::Answer(answer) => {
                failures = 0;
                last.store(since.elapsed().as_secs().max(1), Ordering::Relaxed);
                if !answer.ring.is_empty() {
                    if tx.send(answer.ring).is_err() {
                        return; // Banada is closing.
                    }
                    wake();
                }
                had = Some(answer.stamp);
                if answer.later {
                    AFTER_LATER
                } else {
                    Duration::ZERO
                }
            }
            Heard::NoBell => {
                had = None;
                AFTER_NO_BELL
            }
            Heard::Failed(why) => {
                if failures == 0 {
                    log::info(format!(
                        "doorbell: no answer (the server may be off): {why}"
                    ));
                }
                let pause = AFTER_FAILURE[failures.min(AFTER_FAILURE.len() - 1)];
                failures += 1;
                // Start afresh: whatever changed meanwhile, the timers fetch.
                had = None;
                pause
            }
        };
        thread::sleep(AT_MOST_EVERY.saturating_sub(asked.elapsed()));
        let rest = pause;
        match poked.recv_timeout(rest) {
            // Several at once are one.
            Ok(()) => while poked.try_recv().is_ok() {},
            Err(mpsc::RecvTimeoutError::Timeout) => {}
            Err(mpsc::RecvTimeoutError::Disconnected) => thread::sleep(rest),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    #[test]
    fn being_let_in_ends_a_long_wait() {
        let (tx, rx) = mpsc::channel();
        let mut bell = Doorbell::with(Arc::new(move |_: Option<&str>| {
            let _ = tx.send(());
            Heard::NoBell
        }));
        bell.start(|| {});
        rx.recv_timeout(Duration::from_secs(10)).unwrap();
        bell.ask_again();
        rx.recv_timeout(Duration::from_secs(10)).unwrap();
    }

    #[test]
    fn it_passes_on_what_rang_and_keeps_the_stamp() {
        let asked: Arc<Mutex<Vec<Option<String>>>> = Arc::default();
        let log = asked.clone();
        let mut bell = Doorbell::with(Arc::new(move |had: Option<&str>| {
            let mut log = log.lock().unwrap();
            log.push(had.map(str::to_owned));
            match log.len() {
                1 => Heard::Answer(Answer {
                    stamp: "1-1-0".into(),
                    ..Answer::default()
                }),
                2 => Heard::Answer(Answer {
                    stamp: "1-1-5".into(),
                    ring: vec![Ring::Gifts],
                    later: false,
                }),
                _ => {
                    drop(log);
                    thread::sleep(Duration::from_secs(60));
                    Heard::NoBell
                }
            }
        }));
        assert!(!bell.works());
        let (tx, rx) = mpsc::channel();
        bell.start(move || {
            let _ = tx.send(());
        });
        rx.recv_timeout(Duration::from_secs(10)).unwrap();
        assert_eq!(bell.rings(), [Ring::Gifts]);
        assert!(bell.rings().is_empty());
        assert!(bell.works());
        thread::sleep(Duration::from_millis(2500));
        let asked = asked.lock().unwrap().clone();
        assert_eq!(
            asked[..3],
            [None, Some("1-1-0".into()), Some("1-1-5".into())]
        );
    }
}

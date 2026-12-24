//! "Closed for work": asking the site whether the owner has shut Banada for a
//! while, and what he says. The shell then shows only that.
//!
//! A site that can't be reached, or is older than the question, means open:
//! nothing is ever shut on a guess. The owner's PCs are always told "open".

use std::{
    sync::mpsc::{self, Receiver, Sender},
    thread,
    time::Duration,
};

/// How often to ask. Sooner once closed, so opening is noticed quickly.
const WHILE_OPEN: Duration = Duration::from_secs(5 * 60);
const WHILE_CLOSED: Duration = Duration::from_secs(60);

#[derive(Default)]
pub struct Closed {
    message: Option<String>,
    link: Option<(Receiver<Option<String>>, Sender<()>)>,
}

impl Closed {
    /// Start asking (once); `wake` is called when the answer changes.
    pub fn start(&mut self, wake: impl Fn() + Send + 'static) {
        if self.link.is_some() {
            return;
        }
        let (tx, rx) = mpsc::channel();
        let (poke, poked) = mpsc::channel();
        self.link = Some((rx, poke));
        thread::spawn(move || {
            let mut last: Option<String> = None;
            loop {
                // No answer: leave things as they are.
                if let Ok(now) = super::server().and_then(|s| s.closed_message()) {
                    if now != last {
                        last = now.clone();
                        if tx.send(now).is_err() {
                            return;
                        }
                        wake();
                    }
                }
                let wait = if last.is_some() {
                    WHILE_CLOSED
                } else {
                    WHILE_OPEN
                };
                if poked.recv_timeout(wait) == Err(mpsc::RecvTimeoutError::Disconnected) {
                    return;
                }
            }
        });
    }

    /// Ask now (the site's doorbell rang: closing changes the pack list).
    pub fn ask_again(&self) {
        if let Some((_, poke)) = &self.link {
            let _ = poke.send(());
        }
    }

    /// The owner's message while Banada is closed to this PC.
    pub fn message(&mut self) -> Option<&str> {
        if let Some((rx, _)) = &self.link {
            while let Ok(now) = rx.try_recv() {
                self.message = now;
            }
        }
        self.message.as_deref()
    }
}

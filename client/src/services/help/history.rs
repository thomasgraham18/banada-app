//! "Help from Thomas": the player's own past help sessions, as the site keeps
//! them (`POST /help/history`). Asked for only while the page that shows them
//! is open, at most every few minutes, and again after a session ends. The
//! answer isn't signed: it is only ever shown. A site that is off or too old
//! to know shows nothing new.

use std::{
    sync::mpsc::{self, Receiver},
    thread,
    time::{Duration, Instant},
};

use banada_core::remote_help::{parse_history, HelpSession};

use super::super::{account, log};

const EVERY: Duration = Duration::from_secs(5 * 60);

/// What the site's answer means: the list to show from now on, or `None` to
/// keep what there is (it is in trouble, or said something odd).
fn read(status: u16, body: &[u8]) -> Option<Vec<HelpSession>> {
    match status {
        200 => parse_history(body),
        // A site from before this (404), or one that won't show this PC any.
        401 | 403 | 404 | 405 => Some(Vec::new()),
        _ => None,
    }
}

/// Is it time to ask? `since`: how long ago the last time was.
fn due(since: Option<Duration>) -> bool {
    since.is_none_or(|t| t >= EVERY)
}

fn ask() -> (u64, Option<Vec<HelpSession>>) {
    let asked = account::social_server().and_then(|(server, turn)| {
        Ok((
            server.post_answer("/help/history", &serde_json::json!({}))?,
            turn,
        ))
    });
    match asked {
        Ok(((status, body), turn)) => {
            account::heard(status, turn);
            (turn, read(status, &body))
        }
        Err(e) => {
            log::info(format!("past help: no answer (the server may be off): {e}"));
            (0, None)
        }
    }
}

#[derive(Default)]
pub struct History {
    sessions: Vec<HelpSession>,
    asked: Option<Instant>,
    answer: Option<Receiver<(u64, Option<Vec<HelpSession>>)>>,
}

impl History {
    /// Newest first.
    pub fn sessions(&self) -> &[HelpSession] {
        &self.sessions
    }

    /// Every frame the list is on screen.
    pub fn look(&mut self, repaint: impl Fn() + Send + 'static) {
        if let Some(rx) = &self.answer {
            match rx.try_recv() {
                Ok((turn, list)) => {
                    // An answer for an earlier sign-in says nothing now.
                    if let Some(list) = list.filter(|_| account::is_current(turn)) {
                        self.sessions = list;
                    }
                    self.answer = None;
                }
                Err(mpsc::TryRecvError::Disconnected) => self.answer = None,
                Err(mpsc::TryRecvError::Empty) => {}
            }
        }
        if self.answer.is_some() || !due(self.asked.map(|t| t.elapsed())) {
            return;
        }
        self.asked = Some(Instant::now());
        let (tx, rx) = mpsc::channel();
        self.answer = Some(rx);
        thread::spawn(move || {
            let _ = tx.send(ask());
            repaint();
        });
    }

    /// A session just ended: ask again at the next look, whatever the time.
    pub fn stale(&mut self) {
        self.asked = None;
        // An answer on its way may be from before the end.
        self.answer = None;
    }

    /// Somebody else is signed in now, or nobody.
    pub fn forget(&mut self) {
        *self = History::default();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_the_site_says() {
        let body = br#"{"sessions":[{"id":"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa","asked":1,"connected":2,"ended":200,"helper":"Thomas"}]}"#;
        assert_eq!(read(200, body).unwrap().len(), 1);
        assert_eq!(read(404, b"not found"), Some(Vec::new()), "an older site");
        assert_eq!(read(403, b""), Some(Vec::new()));
        assert_eq!(read(503, b""), None);
        assert_eq!(read(429, b""), None);
        assert_eq!(read(200, b"<html>"), None);
    }

    #[test]
    fn asked_at_most_every_few_minutes() {
        assert!(due(None));
        assert!(!due(Some(Duration::from_secs(60))));
        assert!(due(Some(EVERY)));
    }
}

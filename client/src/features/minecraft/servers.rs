//! Are the packs' Minecraft servers up, and who is playing? Each is asked
//! about once a minute, on its own background thread, the way the game's
//! server list asks (`mccp_core::mcping`).

use std::{
    collections::HashMap,
    sync::mpsc::{self, Receiver, TryRecvError},
    thread,
    time::{Duration, Instant},
};

use eframe::egui;
use mccp_core::mcping::{ping, Online};

const EVERY: Duration = Duration::from_secs(60);
/// After no answer: soon again, it may have been a hiccup.
const RETRY: Duration = Duration::from_secs(15);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    Online(Online),
    Offline,
}

impl State {
    /// "Online, 3 playing".
    pub fn text(self) -> String {
        match self {
            State::Offline => "Server offline".to_owned(),
            // The server hides how many play.
            State::Online(Online { players: 0, max: 0 }) => "Online".to_owned(),
            State::Online(Online { players: 0, .. }) => "Online, nobody playing".to_owned(),
            State::Online(Online { players, .. }) => format!("Online, {players} playing"),
        }
    }

}

#[derive(Default)]
struct Look {
    /// `None` until the first answer.
    state: Option<State>,
    asking: Option<Receiver<Option<Online>>>,
    next: Option<Instant>,
    /// Tries without an answer since the last one.
    missed: u32,
}

impl Look {
    /// One missed answer doesn't make a server that was up go offline.
    fn heard(&mut self, answer: Option<Online>) {
        match answer {
            Some(online) => {
                self.state = Some(State::Online(online));
                self.missed = 0;
            }
            None => {
                self.missed += 1;
                if self.missed > 1 || self.state.is_none() {
                    self.state = Some(State::Offline);
                }
            }
        }
        self.next = Some(Instant::now() + if self.missed == 1 { RETRY } else { EVERY });
    }
}

/// What we know about each server, by address.
#[derive(Default)]
pub struct Servers(HashMap<String, Look>);

impl Servers {
    /// A made-up answer, for the screen tests.
    #[cfg(any(test, feature = "ui-testing"))]
    pub fn pretend(&mut self, address: &str, state: State) {
        self.0.entry(address.to_owned()).or_default().state = Some(state);
    }

    pub fn get(&self, address: &str) -> Option<State> {
        self.0.get(address)?.state
    }

    /// Every frame: take in answers, and ask the servers whose turn it is.
    pub fn poll<'a>(&mut self, wanted: impl Iterator<Item = &'a str>, ctx: &egui::Context) {
        for address in wanted {
            if !self.0.contains_key(address) {
                self.0.insert(address.to_owned(), Look::default());
            }
        }
        for (address, look) in &mut self.0 {
            if let Some(rx) = &look.asking {
                match rx.try_recv() {
                    Ok(answer) => {
                        look.asking = None;
                        look.heard(answer);
                    }
                    Err(TryRecvError::Empty) => continue,
                    Err(TryRecvError::Disconnected) => {
                        look.asking = None;
                        look.heard(None);
                    }
                }
            }
            let wait = look.next.and_then(|at| at.checked_duration_since(Instant::now()));
            if let Some(wait) = wait {
                ctx.request_repaint_after(wait);
                continue;
            }
            let (tx, rx) = mpsc::channel();
            let (address, ctx) = (address.clone(), ctx.clone());
            thread::spawn(move || {
                let _ = tx.send(ping(&address).ok());
                ctx.request_repaint();
            });
            look.asking = Some(rx);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn says_it_plainly() {
        let online = |players, max| State::Online(Online { players, max }).text();
        assert_eq!(online(3, 20), "Online, 3 playing");
        assert_eq!(online(0, 20), "Online, nobody playing");
        assert_eq!(online(0, 0), "Online");
        assert_eq!(State::Offline.text(), "Server offline");
    }

    #[test]
    fn one_missed_answer_is_forgiven() {
        let up = Online { players: 1, max: 5 };
        let mut look = Look::default();
        look.heard(Some(up));
        look.heard(None);
        assert_eq!(look.state, Some(State::Online(up)));
        look.heard(None);
        assert_eq!(look.state, Some(State::Offline));
        look.heard(Some(up));
        assert_eq!((look.state, look.missed), (Some(State::Online(up)), 0));
        // Never heard from: offline at the first try.
        let mut new = Look::default();
        new.heard(None);
        assert_eq!(new.state, Some(State::Offline));
    }
}

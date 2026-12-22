//! The three shapes of a hatch, asked of the site (`POST /hatch`,
//! `banada_core::hatch`). One thread for the one question, never the UI's.

use std::{
    sync::mpsc::{self, Receiver},
    thread,
};

use banada_core::{
    buddy::Species,
    hatch::{Answer, Ask},
};

use super::{account, log};

/// The question that is out.
pub struct Asking(Receiver<Option<Vec<Species>>>);

impl Asking {
    pub fn start(can: &[Species], repaint: impl Fn() + Send + 'static) -> Asking {
        let (tx, rx) = mpsc::channel();
        let ask = Ask::new(can);
        thread::spawn(move || {
            let _ = tx.send(post(&ask));
            repaint();
        });
        Asking(rx)
    }

    /// `None`: still out. `Some(None)`: the site didn't say.
    pub fn poll(&self) -> Option<Option<Vec<Species>>> {
        match self.0.try_recv() {
            Ok(done) => Some(done),
            Err(mpsc::TryRecvError::Empty) => None,
            Err(mpsc::TryRecvError::Disconnected) => Some(None),
        }
    }
}

fn post(ask: &Ask) -> Option<Vec<Species>> {
    let body = serde_json::to_value(ask).ok()?;
    let (server, turn) = account::social_server().ok()?;
    match server.post_answer("/hatch", &body) {
        Ok((status, answer)) => {
            account::heard(status, turn);
            if status != 200 {
                log::info(format!("hatch: the site answered {status}"));
                return None;
            }
            let shapes = serde_json::from_slice::<Answer>(&answer).ok()?.species();
            Some(shapes).filter(|s| !s.is_empty())
        }
        Err(e) => {
            log::info(format!("hatch: no answer: {e}"));
            None
        }
    }
}

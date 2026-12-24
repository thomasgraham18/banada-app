//! The time a friend has been on the owner's own Minecraft server, from the
//! world's statistics. It is all Admin can honestly say: Banada never sends a
//! friend's game hours. Read off the UI thread, and only while their card
//! shows.

use std::{
    path::PathBuf,
    sync::mpsc,
    time::{Duration, Instant},
};

use banada_ui::format::thousands;
use eframe::egui;
use mccp_core::{mcask, mcserver};

/// The server saves its statistics every few minutes at most.
const AGAIN: Duration = Duration::from_secs(60);

/// (server folder, Minecraft name)
type Who = (PathBuf, String);

#[derive(Default)]
pub struct Hours {
    who: Option<Who>,
    minutes: Option<u64>,
    asking: Option<mpsc::Receiver<Option<u64>>>,
    asked: Option<Instant>,
}

impl Hours {
    /// What to say on the card; nothing while unknown.
    pub fn words(&mut self, ctx: &egui::Context, server: PathBuf, name: &str) -> Option<String> {
        let who = (server, name.to_owned());
        if self.who.as_ref() != Some(&who) {
            *self = Hours { who: Some(who.clone()), ..Hours::default() };
        }
        if let Some(rx) = &self.asking {
            match rx.try_recv() {
                Ok(minutes) => (self.minutes, self.asking) = (minutes, None),
                Err(mpsc::TryRecvError::Disconnected) => self.asking = None,
                Err(mpsc::TryRecvError::Empty) => {}
            }
        } else if self.asked.is_none_or(|at| at.elapsed() >= AGAIN) {
            self.asked = Some(Instant::now());
            let (tx, rx) = mpsc::channel();
            self.asking = Some(rx);
            let ctx = ctx.clone();
            std::thread::spawn(move || {
                let (server, name) = who;
                let level = mcserver::level_name(&server);
                let _ = tx.send(level.ok().and_then(|level| mcask::minutes_played(&server, &level, &name)));
                ctx.request_repaint();
            });
        }
        self.minutes.map(words)
    }
}

fn words(minutes: u64) -> String {
    let time = match minutes / 60 {
        0 => "Less than an hour".to_owned(),
        1 => "1 hour".to_owned(),
        hours => format!("{} hours", thousands(u32::try_from(hours).unwrap_or(u32::MAX))),
    };
    format!("{time} on your Minecraft server")
}

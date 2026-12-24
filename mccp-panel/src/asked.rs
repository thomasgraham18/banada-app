//! What the app asks of a running server from outside the panel: a line said
//! in the game, and a restart that warns whoever is on first.

use std::time::{Duration, Instant};

use mccp_core::{mcplayers, mcprocess};

use crate::{backups, McServerUi, Settings};

const A_MINUTE: Duration = Duration::from_secs(60);

/// A restart that was asked for and hasn't happened yet.
pub(crate) struct Restart {
    at: Instant,
    warned_minute: bool,
    backup: bool,
}

fn minutes(left: Duration) -> String {
    match left.as_secs().div_ceil(60) {
        1 => "1 minute".to_owned(),
        n => format!("{n} minutes"),
    }
}

impl McServerUi {
    /// Say one line to everyone on the server.
    pub fn say(&self, words: &str) -> Result<(), String> {
        match &self.process {
            Some(p) => p.send(&mcplayers::say(words)).map_err(|e| e.to_string()),
            None => Err("The server isn't running.".to_owned()),
        }
    }

    /// Restart after `delay`, with a warning in the game when there is one and
    /// another at one minute. `backup`: the world is backed up first.
    pub fn restart_in(&mut self, delay: Duration, backup: bool) -> Result<(), String> {
        if self.state() != Some(mcprocess::State::Running) {
            return Err("The server isn't running.".to_owned());
        }
        if !delay.is_zero() {
            self.say(&format!("The server restarts in {}.", minutes(delay)))?;
        }
        self.asked = Some(Restart { at: Instant::now() + delay, warned_minute: delay <= A_MINUTE, backup });
        Ok(())
    }

    /// How long until the restart that was asked for.
    pub fn restart_due(&self) -> Option<Duration> {
        self.asked.as_ref().map(|r| r.at.saturating_duration_since(Instant::now()))
    }

    pub fn call_off_restart(&mut self) {
        if self.asked.take().is_some() {
            // Nobody on to hear it is fine.
            let _ = self.say("The restart is off.");
        }
    }
}

pub(crate) fn tick(page: &mut McServerUi, s: &mut Settings) {
    let Some(&Restart { at, warned_minute, backup }) = page.asked.as_ref() else { return };
    // Stopped or restarting some other way: nothing is owed any more.
    if page.state() != Some(mcprocess::State::Running) {
        page.asked = None;
        return;
    }
    page.egui.request_repaint_after(Duration::from_secs(1));
    let left = at.saturating_duration_since(Instant::now());
    if left <= A_MINUTE && !warned_minute && !left.is_zero() {
        let _ = page.say("The server restarts in 1 minute.");
        if let Some(r) = &mut page.asked {
            r.warned_minute = true;
        }
    }
    if !left.is_zero() {
        return;
    }
    page.asked = None;
    let _ = page.say("Restarting now. Back in a minute!");
    crate::log::info("restarting the Minecraft server, as asked");
    if backup {
        page.live.restart_after_backup = true;
        // Never a second backup over one under way: restart when that's done.
        if !page.backups.busy() {
            backups::start(page, s, true);
            if !page.backups.busy() {
                page.live.restart_after_backup = false;
                crate::perform(page, s, crate::Do::Restart);
            }
        }
    } else {
        crate::perform(page, s, crate::Do::Restart);
    }
}

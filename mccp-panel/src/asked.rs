//! What the app asks of a running server from outside the panel: a line said
//! in the game, and a restart that warns whoever is on first.

use std::time::Duration;

use mccp_core::mcplayers;

use crate::McServerUi;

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
        crate::live::plan_restart(self, delay, backup)
    }

    /// How long until the restart that was asked for, on whichever page.
    pub fn restart_due(&self) -> Option<Duration> {
        self.live.asked_left()
    }

    pub fn call_off_restart(&mut self) {
        if self.live.asked_left().is_some() {
            self.live.call_off();
            // Nobody on to hear it is fine.
            let _ = self.say("The restart is called off.");
        }
    }
}

//! "Play in voice": asks the site to have Banada Bot play the song on the
//! music player in the voice channel the player is in (`core::voice`). Only a
//! press of the button sends anything.

use std::{
    sync::mpsc::{self, Receiver, TryRecvError},
    thread,
    time::{Duration, Instant},
};

use banada_core::voice::{VoiceAnswer, VoicePlay, VoiceResult};
use eframe::egui;

use super::{account, log};

/// How long the music player says what happened.
const SHOWN: Duration = Duration::from_secs(8);

/// What the music player says about the last press.
struct Note {
    words: &'static str,
    at: Instant,
}

/// What came back: the answer's status (0: none) and the bot's answer.
type Reply = (u16, Option<VoiceResult>);

#[derive(Default)]
pub struct Voice {
    asking: Option<(Receiver<Reply>, VoicePlay)>,
    note: Option<Note>,
}

impl Voice {
    /// Is the last press still waiting for its answer?
    pub fn busy(&self) -> bool {
        self.asking.is_some()
    }

    pub fn note(&self) -> Option<&'static str> {
        self.note
            .as_ref()
            .filter(|n| n.at.elapsed() < SHOWN)
            .map(|n| n.words)
    }

    /// Send the song, on a thread of its own.
    pub fn ask(&mut self, song: VoicePlay, ctx: &egui::Context) {
        if self.busy() {
            return;
        }
        let (tell, told) = mpsc::channel();
        let (sent, ctx) = (song.clone(), ctx.clone());
        let started = thread::Builder::new().name("voice".into()).spawn(move || {
            let _ = tell.send(post(&sent));
            ctx.request_repaint();
        });
        if started.is_ok() {
            self.asking = Some((told, song));
            self.say("Asking Banada Bot…");
        }
    }

    /// The song the bot has just taken, once: so this PC's player can stop.
    pub fn poll(&mut self, ctx: &egui::Context) -> Option<VoicePlay> {
        if let Some(note) = &self.note {
            match SHOWN.checked_sub(note.at.elapsed()) {
                Some(left) => ctx.request_repaint_after(left),
                None => self.note = None,
            }
        }
        let (told, _) = self.asking.as_ref()?;
        let (status, result) = match told.try_recv() {
            Ok(reply) => reply,
            Err(TryRecvError::Empty) => return None,
            Err(TryRecvError::Disconnected) => (0, None),
        };
        let (_, song) = self.asking.take()?;
        self.say(words(status, result));
        matches!(result, Some(VoiceResult::Playing | VoiceResult::Queued)).then_some(song)
    }

    fn say(&mut self, words: &'static str) {
        self.note = Some(Note {
            words,
            at: Instant::now(),
        });
    }
}

fn post(song: &VoicePlay) -> Reply {
    let answer = account::social_server().and_then(|(server, turn)| {
        let (status, body) =
            server.post_answer("/voice", &serde_json::to_value(song).unwrap_or_default())?;
        account::heard(status, turn);
        Ok((status, body))
    });
    match answer {
        Ok((status, body)) => (
            status,
            serde_json::from_slice::<VoiceAnswer>(&body)
                .ok()
                .filter(|_| status == 200)
                .map(|a| a.result),
        ),
        Err(e) => {
            log::info(format!("play in voice: {e}"));
            (0, None)
        }
    }
}

fn words(status: u16, result: Option<VoiceResult>) -> &'static str {
    match (result, status) {
        (Some(VoiceResult::Playing), _) => "Banada Bot is playing it in your channel",
        (Some(VoiceResult::Queued), _) => "Added to Banada Bot's queue",
        (Some(VoiceResult::NotInVoice), _) => "Join a Discord voice channel first",
        (Some(VoiceResult::Busy), _) => "Banada Bot is busy in another channel",
        (Some(VoiceResult::NoAccess), _) => "Banada Bot isn't allowed in your channel",
        (None, 401) => "Sign in again in Settings",
        (None, 403) => "You're not let in yet",
        // A site from before this, or one without the bot.
        (None, 404 | 405) => "Play in voice isn't set up yet",
        (None, 429) => "Too many at once, try again in a minute",
        (None, _) => "Couldn't reach Banada Bot",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_song_the_bot_took_stops_the_player() {
        let ctx = egui::Context::default();
        for (result, taken) in [
            (VoiceResult::Playing, true),
            (VoiceResult::Queued, true),
            (VoiceResult::NotInVoice, false),
        ] {
            let (tell, told) = mpsc::channel();
            let mut voice = Voice {
                asking: Some((told, VoicePlay::default())),
                note: None,
            };
            assert_eq!(voice.poll(&ctx), None);
            assert!(voice.busy());
            tell.send((200, Some(result))).unwrap();
            assert_eq!(voice.poll(&ctx).is_some(), taken);
            assert!(!voice.busy() && voice.note().is_some());
        }
        assert_eq!(words(502, None), "Couldn't reach Banada Bot");
    }
}

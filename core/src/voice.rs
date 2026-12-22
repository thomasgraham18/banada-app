//! "Play in voice": the music player's button. The app says which song it is
//! and how far in; the site adds who is asking (from their sign-in, never from
//! the app) and passes it to Banada Bot, which plays it in the voice channel
//! that friend is in. Only ever sent when the button is pressed.

use serde::{Deserialize, Serialize};

/// The longest title or artist that is passed on, in characters.
const MAX_CHARS: usize = 200;
/// The longest song anyone can be this far into, in seconds.
const MAX_POSITION: u64 = 36_000;

/// The `POST /voice` body.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct VoicePlay {
    pub title: String,
    #[serde(default)]
    pub artist: String,
    /// Seconds into the song.
    #[serde(default)]
    pub position: u64,
}

impl VoicePlay {
    /// One line of a sensible length each; `None` without a title.
    pub fn cleaned(&self) -> Option<VoicePlay> {
        let line = |words: &str| -> String {
            let plain: String = words.chars().map(|c| if c.is_control() { ' ' } else { c }).collect();
            plain.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(MAX_CHARS).collect()
        };
        let (title, artist) = (line(&self.title), line(&self.artist));
        (!title.is_empty()).then_some(VoicePlay { title, artist, position: self.position.min(MAX_POSITION) })
    }
}

/// What the bot did with it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum VoiceResult {
    Playing,
    /// Music was already on there: it waits its turn.
    Queued,
    NotInVoice,
    /// Music is on in another voice channel.
    Busy,
    /// The bot may not join or speak there.
    NoAccess,
}

/// The answer to `POST /voice`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct VoiceAnswer {
    pub result: VoiceResult,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_passed_on_is_one_short_line() {
        let asked = VoicePlay { title: " Night\r\nDrive ".into(), artist: "x".repeat(500), position: u64::MAX };
        let cleaned = asked.cleaned().unwrap();
        assert_eq!((cleaned.title.as_str(), cleaned.artist.len(), cleaned.position), ("Night Drive", 200, 36_000));
        assert_eq!(VoicePlay { title: " \t".into(), ..VoicePlay::default() }.cleaned(), None);
        assert_eq!(serde_json::to_string(&VoiceAnswer { result: VoiceResult::NotInVoice }).unwrap(), r#"{"result":"not_in_voice"}"#);
    }
}

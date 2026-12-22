//! The song a friend is listening to: **opt-in and off until the player turns it
//! on** (Settings), sent only with the buddy's card (`POST /buddies`). The site
//! holds it in memory while that PC is here and never writes it down.

use serde::{Deserialize, Deserializer, Serialize};

use crate::pc_card::plain;

/// Longest title or artist.
const NAME_CHARS: usize = 80;

#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub struct Song {
    pub title: String,
    pub artist: String,
}

impl Song {
    /// Safe to store and show, or `None` without both a title and an artist.
    pub fn cleaned(&self) -> Option<Song> {
        let song = Song { title: plain(&self.title, NAME_CHARS), artist: plain(&self.artist, NAME_CHARS) };
        (!song.title.is_empty() && !song.artist.is_empty()).then_some(song)
    }

    /// "Sam is listening to Drake - One Dance".
    pub fn line(&self, who: &str) -> String {
        let is = if who == "You" { "are" } else { "is" };
        format!("{who} {is} listening to {} - {}", self.artist, self.title)
    }
}

/// A song that can't be read is no song, never a refused post or a lost friend.
pub fn lenient_song<'de, D: Deserializer<'de>>(d: D) -> Result<Option<Song>, D::Error> {
    let value = serde_json::Value::deserialize(d)?;
    Ok(Song::deserialize(value).ok())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cleaned_and_said() {
        let song = |title: &str, artist: &str| Song { title: title.into(), artist: artist.into() }.cleaned();
        let one = song(" One\n Dance\u{202e}", "Drake").unwrap();
        assert_eq!(one.line("Sam"), "Sam is listening to Drake - One Dance");
        assert!(one.line("You").starts_with("You are listening"));
        assert_eq!(song("", "Drake"), None);
        assert_eq!(song("One Dance", " \t"), None);
        assert_eq!(song(&"a".repeat(500), "b").unwrap().title.len(), NAME_CHARS);
    }
}

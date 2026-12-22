//! A Spotify Jam a friend is hosting. The host copies the invite link in
//! Spotify and shares it from the music player; it goes with the buddy's card
//! (`POST /buddies`), and the site holds it in memory only.
//!
//! **A friend's link is opened on other PCs**, so only a [`JamLink`] is ever
//! opened, and the only ways to make one are [`JamLink::parse`] and reading one
//! (which parses). It is rebuilt from its checked parts, never passed through.

use serde::{Deserialize, Deserializer, Serialize};

/// The longest link worth reading.
const MAX_LINK: usize = 300;
/// The longest session id or short code.
const MAX_ID: usize = 64;

#[derive(Clone, PartialEq, Eq, Debug, Serialize)]
#[serde(transparent)]
pub struct JamLink(String);

impl JamLink {
    /// A Spotify Jam invite over https and nothing else: the long
    /// `open.spotify.com/socialsession/…` link (also as `spotify:…`), or the
    /// `spotify.link/…` short one Spotify's phones share. A short link can't
    /// be told from one to a song without asking Spotify, but it only ever
    /// goes to Spotify's own site.
    pub fn parse(text: &str) -> Option<JamLink> {
        if text.len() > MAX_LINK {
            return None;
        }
        let id = |s: &str| (!s.is_empty() && s.len() <= MAX_ID && s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')).then(|| s.to_owned());
        if let Some(session) = text.strip_prefix("spotify:socialsession:") {
            return id(session).map(|s| JamLink(format!("https://open.spotify.com/socialsession/{s}")));
        }
        let rest = text.strip_prefix("https://")?;
        let rest = rest.split('#').next().unwrap_or_default();
        let (path, query) = rest.split_once('?').unwrap_or((rest, ""));
        let mut parts: Vec<&str> = path.split('/').collect();
        if parts.last() == Some(&"") {
            parts.pop();
        }
        let link = match parts.as_slice() {
            ["spotify.link", code] => format!("https://spotify.link/{}", id(code)?),
            ["open.spotify.com", "socialsession", session] => format!("https://open.spotify.com/socialsession/{}", id(session)?),
            // "intl-de" and the like.
            ["open.spotify.com", lang, "socialsession", session] if lang.starts_with("intl-") && id(lang).is_some() => {
                format!("https://open.spotify.com/socialsession/{}", id(session)?)
            }
            _ => return None,
        };
        // Spotify's own parameters (`si` lets a friend in) are kept; anything
        // unusual is dropped.
        let plain = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_alphanumeric() || b"-_.".contains(&b));
        let kept: Vec<&str> = query.split('&').filter(|p| p.split_once('=').is_some_and(|(k, v)| plain(k) && plain(v))).collect();
        let link = if kept.is_empty() { link } else { format!("{link}?{}", kept.join("&")) };
        (link.len() <= MAX_LINK).then_some(JamLink(link))
    }

    /// The first Jam link in what was copied: a phone's share may say more
    /// than the link.
    pub fn find(copied: &str) -> Option<JamLink> {
        copied.split_whitespace().take(40).find_map(JamLink::parse)
    }

    pub fn url(&self) -> &str {
        &self.0
    }
}

impl<'de> Deserialize<'de> for JamLink {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        JamLink::parse(&String::deserialize(d)?).ok_or_else(|| serde::de::Error::custom("not a Spotify Jam link"))
    }
}

/// A link that isn't a Jam's is no Jam, never a refused post or a lost friend.
pub fn lenient_jam<'de, D: Deserializer<'de>>(d: D) -> Result<Option<JamLink>, D::Error> {
    let value = serde_json::Value::deserialize(d)?;
    Ok(JamLink::deserialize(value).ok())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn url(text: &str) -> Option<String> {
        JamLink::parse(text).map(|l| l.url().to_owned())
    }

    #[test]
    fn spotify_jam_links_are_taken_and_tidied() {
        let long = "https://open.spotify.com/socialsession/5Kj2aB_c-9?si=ab12&pt=Zz_1.0";
        assert_eq!(url(long).as_deref(), Some(long));
        assert_eq!(url("https://open.spotify.com/intl-de/socialsession/abc/#x").as_deref(), Some("https://open.spotify.com/socialsession/abc"));
        assert_eq!(url("spotify:socialsession:abc").as_deref(), Some("https://open.spotify.com/socialsession/abc"));
        assert_eq!(url("https://spotify.link/AbC123").as_deref(), Some("https://spotify.link/AbC123"));
        // Anything odd in the parameters is left behind.
        assert_eq!(url("https://spotify.link/a?si=1&x=%26calc&y=\"&z").as_deref(), Some("https://spotify.link/a?si=1"));
        assert_eq!(JamLink::find("Join my Jam:\n https://spotify.link/AbC ok").unwrap().url(), "https://spotify.link/AbC");
    }

    #[test]
    fn nothing_else_is() {
        for bad in [
            "",
            "http://open.spotify.com/socialsession/abc",
            "open.spotify.com/socialsession/abc",
            "https://open.spotify.com/track/abc",
            "https://open.spotify.com/socialsession/",
            "https://open.spotify.com/socialsession/abc/more",
            "https://open.spotify.com/socialsession/a%2e%2e",
            "https://open.spotify.com/socialsession/a\"&calc",
            "https://open.spotify.com.evil.com/socialsession/abc",
            "https://evil.com/open.spotify.com/socialsession/abc",
            "https://evil.com?https://spotify.link/abc",
            "https://open.spotify.com@evil.com/socialsession/abc",
            "https://user@spotify.link/abc",
            "https://spotify.link:8080/abc",
            "https://spotify.link\\@evil.com/abc",
            "https://SPOTIFY.LINK/abc",
            "file:///c:/windows/system32/calc.exe",
            "spotify:track:abc",
            "spotify:socialsession:a:b",
            " https://spotify.link/abc",
        ] {
            assert_eq!(url(bad), None, "{bad}");
        }
        assert_eq!(url(&format!("https://spotify.link/{}", "a".repeat(MAX_ID + 1))), None);
        assert_eq!(url(&format!("https://spotify.link/a?si={}", "a".repeat(MAX_LINK))), None);
        assert!(serde_json::from_str::<JamLink>(r#""https://evil.com""#).is_err());
    }
}

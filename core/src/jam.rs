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
/// The most a short link is followed.
const HOPS: usize = 6;
/// The only places a short link may lead through.
const WAY: [&str; 3] = ["https://spotify.link/", "https://spotify.app.link/", "https://open.spotify.com/"];

/// A Jam's own `https://open.spotify.com/socialsession/…` link.
#[derive(Clone, PartialEq, Eq, Debug, Serialize)]
#[serde(transparent)]
pub struct JamLink(String);

/// What was copied: a Jam's link, or the `spotify.link` short one Spotify also
/// shares, which may lead anywhere in Spotify until it has been followed
/// ([`follow`]).
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Copied {
    Jam(JamLink),
    Short(ShortLink),
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct ShortLink(String);

fn id(s: &str) -> Option<&str> {
    (!s.is_empty() && s.len() <= MAX_ID && s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')).then_some(s)
}

/// The path's parts and the query of an https address.
fn split(text: &str) -> Option<(Vec<&str>, &str)> {
    if text.len() > MAX_LINK {
        return None;
    }
    let rest = text.strip_prefix("https://")?.split('#').next().unwrap_or_default();
    let (path, query) = rest.split_once('?').unwrap_or((rest, ""));
    let mut parts: Vec<&str> = path.split('/').collect();
    if parts.last() == Some(&"") {
        parts.pop();
    }
    Some((parts, query))
}

impl JamLink {
    /// A Spotify Jam invite over https (or as `spotify:…`) and nothing else.
    pub fn parse(text: &str) -> Option<JamLink> {
        if let Some(session) = text.strip_prefix("spotify:socialsession:") {
            return id(session).map(|s| JamLink(format!("https://open.spotify.com/socialsession/{s}")));
        }
        let (parts, query) = split(text)?;
        let session = match parts.as_slice() {
            ["open.spotify.com", "socialsession", session] => session,
            // "intl-de" and the like.
            ["open.spotify.com", lang, "socialsession", session] if lang.starts_with("intl-") && id(lang).is_some() => session,
            _ => return None,
        };
        let link = format!("https://open.spotify.com/socialsession/{}", id(session)?);
        // Spotify's own parameters (`si` lets a friend in) are kept; anything
        // unusual is dropped.
        let plain = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_alphanumeric() || b"-_.".contains(&b));
        let kept: Vec<&str> = query.split('&').filter(|p| p.split_once('=').is_some_and(|(k, v)| plain(k) && plain(v))).collect();
        let link = if kept.is_empty() { link } else { format!("{link}?{}", kept.join("&")) };
        (link.len() <= MAX_LINK).then_some(JamLink(link))
    }

    pub fn url(&self) -> &str {
        &self.0
    }
}

impl Copied {
    /// The first Jam or short link in what was copied: a phone's share may say
    /// more than the link.
    pub fn find(copied: &str) -> Option<Copied> {
        copied.split_whitespace().take(40).find_map(|word| {
            if let Some(link) = JamLink::parse(word) {
                return Some(Copied::Jam(link));
            }
            let (parts, _) = split(word)?;
            match parts.as_slice() {
                ["spotify.link", code] => Some(Copied::Short(ShortLink(format!("https://spotify.link/{}", id(code)?)))),
                _ => None,
            }
        })
    }
}

/// Where a short link leads, if that is a Jam. `next` asks for one address and
/// says where it sends on to; only Spotify's own are ever asked.
pub fn follow(short: &ShortLink, next: impl Fn(&str) -> Option<String>) -> Option<JamLink> {
    let mut at = short.0.clone();
    for _ in 0..HOPS {
        let to = next(&at)?;
        if let Some(link) = JamLink::parse(&to) {
            return Some(link);
        }
        if !WAY.iter().any(|w| to.starts_with(w)) {
            return None;
        }
        at = to;
    }
    None
}

/// Where Spotify sends on from `url`: no Banada headers, no redirect followed,
/// no page read.
pub fn location(url: &str) -> Option<String> {
    let client = reqwest::blocking::Client::builder()
        .connect_timeout(std::time::Duration::from_secs(5))
        .timeout(std::time::Duration::from_secs(8))
        .redirect(reqwest::redirect::Policy::none())
        // Without a browser's name the short link answers with a page.
        .user_agent("Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/126.0 Safari/537.36")
        .build()
        .ok()?;
    let answer = client.get(url).send().ok()?;
    answer.headers().get(reqwest::header::LOCATION)?.to_str().ok().map(str::to_owned)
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
        // Anything odd in the parameters is left behind.
        assert_eq!(url("https://open.spotify.com/socialsession/a?si=1&x=%26calc&y=\"&z").as_deref(), Some("https://open.spotify.com/socialsession/a?si=1"));
        let found = Copied::find("Join my Jam:\n https://spotify.link/AbC?x=1 ok");
        assert_eq!(found, Some(Copied::Short(ShortLink("https://spotify.link/AbC".into()))));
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
            "https://open.spotify.com@evil.com/socialsession/abc",
            "https://spotify.link/abc",
            "file:///c:/windows/system32/calc.exe",
            "spotify:track:abc",
            "spotify:socialsession:a:b",
            " https://open.spotify.com/socialsession/abc",
        ] {
            assert_eq!(url(bad), None, "{bad}");
        }
        for bad in ["https://spotify.link:8080/abc", "https://user@spotify.link/abc", "https://evil.com?https://spotify.link/abc", "https://spotify.link\\@evil.com/abc", "https://SPOTIFY.LINK/abc"] {
            assert_eq!(Copied::find(bad), None, "{bad}");
        }
        assert_eq!(url(&format!("https://open.spotify.com/socialsession/{}", "a".repeat(MAX_ID + 1))), None);
        assert_eq!(url(&format!("https://open.spotify.com/socialsession/a?si={}", "a".repeat(MAX_LINK))), None);
        assert!(serde_json::from_str::<JamLink>(r#""https://spotify.link/abc""#).is_err());
    }

    #[test]
    fn a_short_link_is_only_a_jam_if_it_leads_to_one() {
        let short = ShortLink("https://spotify.link/abc".into());
        let asked = std::cell::RefCell::new(Vec::new());
        let lead = |hops: &[&str]| {
            asked.borrow_mut().clear();
            follow(&short, |url| {
                asked.borrow_mut().push(url.to_owned());
                hops.get(asked.borrow().len() - 1).map(|h| (*h).to_owned())
            })
        };
        let jam = "https://open.spotify.com/socialsession/xyz?si=1";
        assert_eq!(lead(&["https://spotify.app.link/abc", jam]).unwrap().url(), jam);
        assert_eq!(lead(&["https://open.spotify.com/track/abc"]), None);
        // Never asked of anyone but Spotify.
        assert_eq!(lead(&["https://evil.com/x", jam]), None);
        assert_eq!(asked.borrow().len(), 1);
        assert_eq!(lead(&["https://spotify.link/abc"; 20]), None);
        assert_eq!(asked.borrow().len(), HOPS);
    }
}

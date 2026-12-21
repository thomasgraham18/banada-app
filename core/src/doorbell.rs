//! The doorbell: how an open Banada hears at once that something changed on
//! the site, instead of checking on a timer. Shared by both sides.
//!
//! The app asks `GET /wait?had=<stamp>` and the site holds the question for
//! up to `HOLD_SECS`. As soon as its own stamp differs from the app's it
//! answers with the new stamp and what rang (`Ring`); otherwise it answers
//! with nothing rung when the time is up, and the app asks again. Without
//! `had` it answers at once with the stamp, to start from.
//!
//! The bell only ever says *that* something changed, never what: the app then
//! fetches the usual way (the signed pack list, the signed app feed, the
//! friends' lineup), so nothing the bell says is trusted or acted on beyond
//! "look now".

use serde::{Deserialize, Serialize};

/// How long the site holds a question. Cloudflare gives up on an answer that
/// takes 100 seconds, so well under that.
pub const HOLD_SECS: u64 = 75;
/// How long the app waits for an answer before giving up on it.
pub const ASK_TIMEOUT_SECS: u64 = HOLD_SECS + 20;

/// What changed.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Ring {
    /// The pack list (new versions, the owner's message, hand-picked buddies).
    Catalog,
    /// The app update feed: a new Banada.
    App,
    /// The owner sent this friend's igloo something (`buddy::Gift`).
    Gifts,
    /// A friend's buddy came over (`visit::Visit`). Older apps skip the word.
    Visits,
}

/// Where the site is: one number per thing that can ring. Only ever
/// compared for being equal. Only the site reads the word: an app sends back
/// what it got (`had`), so a number can be added at the end.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Stamp {
    pub catalog: u64,
    pub app: u64,
    pub gifts: u64,
    pub visits: u64,
}

impl Stamp {
    pub fn word(&self) -> String {
        format!("{:x}-{:x}-{:x}-{:x}", self.catalog, self.app, self.gifts, self.visits)
    }

    /// Also a word of three numbers, from a site before visits.
    pub fn parse(word: &str) -> Option<Stamp> {
        let mut parts = word.split('-').map(|p| u64::from_str_radix(p, 16).ok());
        let (catalog, app, gifts) = (parts.next()??, parts.next()??, parts.next()??);
        let visits = match parts.next() {
            Some(n) => n?,
            None => 0,
        };
        let stamp = Stamp { catalog, app, gifts, visits };
        parts.next().is_none().then_some(stamp)
    }

    /// What is different in `now`.
    pub fn rings(&self, now: &Stamp) -> Vec<Ring> {
        let changes = [
            (self.catalog != now.catalog, Ring::Catalog),
            (self.app != now.app, Ring::App),
            (self.gifts != now.gifts, Ring::Gifts),
            (self.visits != now.visits, Ring::Visits),
        ];
        changes
            .into_iter()
            .filter_map(|(changed, ring)| changed.then_some(ring))
            .collect()
    }
}

/// The site's answer.
#[derive(Clone, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Answer {
    pub stamp: String,
    /// Words this version doesn't know are left out.
    #[serde(deserialize_with = "known_rings")]
    pub ring: Vec<Ring>,
    /// The site has too many waiting: ask again in a while, not right away.
    pub later: bool,
}

fn known_rings<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Vec<Ring>, D::Error> {
    Ok(Vec::<serde_json::Value>::deserialize(d)?.into_iter().filter_map(|v| serde_json::from_value(v).ok()).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_stamp_goes_there_and_back_and_says_what_changed() {
        let a = Stamp { catalog: 0x1234, app: 0, gifts: u64::MAX, visits: 3 };
        assert_eq!(Stamp::parse(&a.word()), Some(a));
        for bad in ["", "1-2", "1-2-3-4-5", "1-2-3-", "1-2-3-x", "x-1-2", "-1-2"] {
            assert_eq!(Stamp::parse(bad), None, "{bad}");
        }
        // The three numbers of a site from before visits still read.
        assert_eq!(Stamp::parse("1-2-3"), Some(Stamp { catalog: 1, app: 2, gifts: 3, visits: 0 }));
        assert_eq!(Stamp::parse("1-2-3-4"), Some(Stamp { catalog: 1, app: 2, gifts: 3, visits: 4 }));
        assert_eq!(a.rings(&Stamp { visits: 4, ..a }), [Ring::Visits]);
        let b = Stamp { gifts: 7, ..a };
        assert_eq!(a.rings(&b), [Ring::Gifts]);
        assert_eq!(a.rings(&Stamp::default()), [Ring::Catalog, Ring::Gifts, Ring::Visits]);
        assert!(a.rings(&a).is_empty());
        let answer: Answer = serde_json::from_str(r#"{"stamp":"1-2-3","ring":["gifts","something_new"]}"#).unwrap();
        assert_eq!((answer.ring, answer.later), (vec![Ring::Gifts], false));
    }
}

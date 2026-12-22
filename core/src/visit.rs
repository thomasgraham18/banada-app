//! Buddy visits, shared by the site and the app.
//!
//! A friend sends their buddy over (`POST /visit`), or one wanders off by
//! itself. The **site** decides whether that may happen and what it leaves
//! behind; the app only asks, and gets the visit with the friends' lineup
//! until it says it `got` it (like the owner's gifts). Nothing is ever taken
//! from the visitor, and nothing in a visit is free text.
//!
//! Two things answer a visit. The sender hears that their buddy is back once
//! the host's app has it, and the host can wave back, once (`Back`). And the
//! visitor can bring a treat the sender paid for (`Treat`): a few a week, the
//! site counts them. Shells never move between friends.

use serde::{Deserialize, Deserializer, Serialize};

/// The most shells and sardines one visit can leave. The app clamps what it
/// is given to these again.
pub const MIN_SHELLS: u32 = 3;
pub const MAX_SHELLS: u32 = 8;
pub const MAX_SARDINES: u32 = 1;
/// Treats one friend can send along in seven days.
pub const TREATS_A_WEEK: usize = 3;
pub const WEEK_SECS: u64 = 7 * 24 * 60 * 60;
/// The longest `/visit` body taken.
pub const MAX_ASK_BYTES: usize = 256;
/// The longest lineup key (`Friend::key` is shorter).
pub const MAX_KEY: usize = 64;

/// How it came about.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    /// The friend sent it.
    #[default]
    Sent,
    /// It went for a walk by itself.
    Wander,
}

/// One from a newer version counts as sent: the visit still arrives.
fn known_kind<'de, D: Deserializer<'de>>(d: D) -> Result<Kind, D::Error> {
    Ok(serde_json::from_value(serde_json::Value::deserialize(d)?).unwrap_or_default())
}

/// A treat the sender's buddy brings along. Never aurora jelly, which can
/// only be found, and never shells.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Treat {
    Sardine,
    Salmon,
}

impl Treat {
    /// "a sardine".
    pub fn words(self) -> &'static str {
        match self {
            Treat::Sardine => "a sardine",
            Treat::Salmon => "a salmon",
        }
    }
}

/// One from a newer version is no treat: the visit still arrives.
fn known_treat<'de, D: Deserializer<'de>>(d: D) -> Result<Option<Treat>, D::Error> {
    Ok(serde_json::from_value(serde_json::Value::deserialize(d)?).unwrap_or_default())
}

/// What a visit left behind.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Left {
    pub shells: u32,
    pub sardines: u32,
}

impl Left {
    /// The site's table, by a random number: a quarter only footprints, a
    /// quarter a sardine, half a few shells (`MIN_SHELLS` to `MAX_SHELLS`).
    pub fn surprise(roll: u64) -> Left {
        match roll % 12 {
            0..=2 => Left::default(),
            3..=5 => Left { shells: 0, sardines: 1 },
            n => Left { shells: MIN_SHELLS + (n - 6) as u32, sardines: 0 },
        }
    }

    pub fn clamped(self) -> Left {
        Left { shells: self.shells.min(MAX_SHELLS), sardines: self.sardines.min(MAX_SARDINES) }
    }

    pub fn is_footprints(self) -> bool {
        self == Left::default()
    }

    /// "5 shells", "a sardine", or nothing for footprints.
    pub fn words(self) -> Option<String> {
        let mut all = Vec::new();
        if self.shells > 0 {
            all.push(if self.shells == 1 { "1 shell".to_owned() } else { format!("{} shells", self.shells) });
        }
        if self.sardines > 0 {
            all.push(if self.sardines == 1 { "a sardine".to_owned() } else { format!("{} sardines", self.sardines) });
        }
        (!all.is_empty()).then(|| all.join(" and "))
    }
}

/// One visit, as the site sends it to the host (`visits` in the lineup answer).
#[derive(Clone, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Visit {
    /// Starts with `v`; goes back in `CardPost::got`.
    pub id: String,
    /// The visitor's `Friend::key`.
    pub from: String,
    #[serde(deserialize_with = "known_kind")]
    pub kind: Kind,
    pub left: Left,
    /// What the sender sent along for the host.
    #[serde(deserialize_with = "known_treat", skip_serializing_if = "Option::is_none")]
    pub treat: Option<Treat>,
    /// When (seconds since 1970).
    pub made: u64,
}

/// News for the sender, as the site sends it (`backs` in the lineup answer)
/// until the app returns the id in `got`.
#[derive(Clone, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Back {
    /// Starts with `h`.
    pub id: String,
    /// The host's `Friend::key`.
    pub host: String,
    #[serde(deserialize_with = "known_kind")]
    pub kind: Kind,
    /// False: the buddy got there and is back. True: the host waved.
    pub waved: bool,
    pub made: u64,
}

fn is_id(id: &str, first: char) -> bool {
    id.len() <= 40 && id.len() > 1 && id.starts_with(first) && id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
}

/// The id of a `Back`.
pub fn is_back_id(id: &str) -> bool {
    is_id(id, 'h')
}

/// The news in the site's answer to `POST /buddies`.
pub fn parse_backs(bytes: &[u8]) -> Vec<Back> {
    #[derive(Deserialize)]
    struct Answer {
        #[serde(default)]
        backs: Vec<serde_json::Value>,
    }
    let Ok(answer) = serde_json::from_slice::<Answer>(bytes) else { return Vec::new() };
    answer
        .backs
        .into_iter()
        .filter_map(|v| serde_json::from_value::<Back>(v).ok())
        .filter(|b| is_back_id(&b.id) && b.host.len() <= MAX_KEY)
        .collect()
}

/// A visit's id, as opposed to a gift's.
pub fn is_visit_id(id: &str) -> bool {
    is_id(id, 'v')
}

impl Visit {
    /// A visit as it may travel, or `None` for one that makes no sense.
    pub fn cleaned(mut self) -> Option<Visit> {
        if !is_visit_id(&self.id) || self.from.len() > MAX_KEY {
            return None;
        }
        self.left = self.left.clamped();
        Some(self)
    }
}

/// The visits in the site's answer to `POST /buddies`; none from a site from
/// before them.
pub fn parse_visits(bytes: &[u8]) -> Vec<Visit> {
    #[derive(Deserialize)]
    struct Answer {
        #[serde(default)]
        visits: Vec<serde_json::Value>,
    }
    let Ok(answer) = serde_json::from_slice::<Answer>(bytes) else { return Vec::new() };
    answer.visits.into_iter().filter_map(|v| serde_json::from_value::<Visit>(v).ok()?.cleaned()).collect()
}

/// The `POST /visit` body: send the buddy over (`to`), or wave back at a
/// visitor (`wave`).
#[derive(Clone, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Ask {
    /// The host's `Friend::key`.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub to: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub treat: Option<Treat>,
    /// The `Visit::id` waved at.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub wave: String,
}

/// The site's answer to it.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Word {
    Ok,
    /// Been there today, or enough visits for one day.
    Already,
    /// Not possible right now. (Also every unknown key.)
    No,
    /// The host's Banada can't take treats yet. Nothing was sent.
    NoTreat,
    /// This week's treats are used up. Nothing was sent.
    Enough,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub struct Reply {
    pub visit: Word,
    /// The treat went along. Only then does the app take the shells (a site
    /// from before treats sends the visit and drops the treat).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub treat: bool,
}

/// The reply's word; `None` for anything this version doesn't know.
pub fn parse_reply(bytes: &[u8]) -> Option<Reply> {
    serde_json::from_slice(bytes).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_table_is_small_and_a_quarter_footprints() {
        let all: Vec<Left> = (0..12).map(Left::surprise).collect();
        assert_eq!(all.iter().filter(|l| l.is_footprints()).count(), 3);
        assert_eq!(all.iter().filter(|l| l.sardines == 1 && l.shells == 0).count(), 3);
        let mut shells: Vec<u32> = all.iter().map(|l| l.shells).filter(|s| *s > 0).collect();
        shells.sort_unstable();
        assert_eq!(shells, [3, 4, 5, 6, 7, 8]);
        assert!((0..1000).all(|r| Left::surprise(r) == Left::surprise(r).clamped()));
        assert!(Left::surprise(u64::MAX).shells <= MAX_SHELLS);
    }

    #[test]
    fn what_arrives_is_clamped_and_unknown_things_are_tolerated() {
        let answer = br#"{"friends":[],"visits":[
            {"id":"v1-1","from":"abc","kind":"parachute","left":{"shells":4000000,"sardines":9,"gold":1},"made":5,"note":"hi"},
            {"id":"g1-1","from":"abc"}, {"id":"v 2","from":"abc"}, 7, {"id":"v3","from":"abc","left":{"shells":-1}}]}"#;
        let visits = parse_visits(answer);
        assert_eq!(visits, [Visit { id: "v1-1".into(), from: "abc".into(), kind: Kind::Sent, left: Left { shells: 8, sardines: 1 }, treat: None, made: 5 }]);
        assert!(parse_visits(br#"{"friends":[]}"#).is_empty());
        assert_eq!(parse_reply(br#"{"visit":"already"}"#), Some(Reply { visit: Word::Already, treat: false }));
        assert_eq!(parse_reply(b"ok"), None);
        assert_eq!(Left { shells: 5, sardines: 1 }.words().as_deref(), Some("5 shells and a sardine"));
        assert_eq!(Left::default().words(), None);
    }

    #[test]
    fn a_treat_is_one_of_two_and_news_is_checked() {
        let answer = br#"{"visits":[{"id":"v1","from":"a","treat":"salmon"},{"id":"v2","from":"a","treat":"jelly"}],
            "backs":[{"id":"h1","host":"a","waved":true,"made":4},{"id":"v3","host":"a"},{"id":"h 2"},7]}"#;
        assert_eq!(parse_visits(answer).iter().map(|v| v.treat).collect::<Vec<_>>(), [Some(Treat::Salmon), None]);
        assert_eq!(parse_backs(answer), [Back { id: "h1".into(), host: "a".into(), kind: Kind::Sent, waved: true, made: 4 }]);
        assert!(parse_backs(br#"{"friends":[]}"#).is_empty());
        let ask = serde_json::to_string(&Ask { to: "a".into(), ..Ask::default() }).unwrap();
        assert_eq!(ask, r#"{"to":"a"}"#);
    }
}

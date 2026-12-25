//! "Sign in with Discord": what the app and the site share about it.
//!
//! The app opens Discord's own page in the browser and gets a one-time code
//! back on this PC (`REDIRECT`). It hands that to Banada's site
//! (`POST /auth/discord`), which asks Discord who it is and answers with a
//! session token. Only what the friends share needs it (the buddy and the
//! lineup, Request help, Send files); packs and updates never do.
//!
//! The code alone is worth nothing to anyone who sees it: Discord only
//! accepts it with the `code_verifier` this app made up (PKCE), and only
//! from the site, which knows the application's secret.

use std::cmp::Ordering;

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::{
    aura::Aura,
    buddy::{most_extra, or_default, possible_days, Buddy, Card, Feat, Made, Reroll, EXTRA_A_DAY, NAME_CHARS},
    identity::clean_name,
    naming,
    pc::days_since_1970,
};

/// The owner's Discord application "Banada". Its id is public.
pub const APPLICATION: &str = "1584468600264327220";
/// Where the browser brings the code: this PC only. Discord only accepts an
/// address it was told about, port included, so it can't change by itself.
pub const PORT: u16 = 53134;
pub const REDIRECT: &str = "http://127.0.0.1:53134/callback";

/// Longest `/auth/...` body accepted.
pub const MAX_AUTH_BYTES: usize = 2048;

/// `POST /auth/discord`.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SignIn {
    pub code: String,
    pub code_verifier: String,
    pub redirect_uri: String,
}

/// Its answer.
#[derive(Clone, PartialEq, Serialize, Deserialize)]
pub struct SignedIn {
    /// Works like a password: never logged, never in `settings.json`.
    pub token: String,
    pub me: Me,
}

/// The player as the site knows them.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub struct Me {
    /// Their `Friend::key` in the lineup (`public_key`).
    pub key: String,
    /// Their name on Discord.
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub avatar: Option<String>,
    /// Let in by the owner, or by having the role he chose in his Discord server.
    #[serde(default)]
    pub approved: bool,
    /// The buddy that belongs to the account, whichever PC it is on.
    pub buddy: Buddy,
    /// `buddy::pick_key` for the owner's hand-picks.
    #[serde(default)]
    pub pick_key: String,
    /// For the "Name your buddy" field.
    #[serde(default)]
    pub suggested_name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub keep: Option<Keep>,
    /// Set while the owner whitelists friends on his Minecraft server.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub minecraft: Option<MinecraftMe>,
}

/// What the app shows about the Minecraft server.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct MinecraftMe {
    /// The name they linked.
    #[serde(default)]
    pub name: Option<String>,
    /// Approved by the owner himself, or by the role he chose.
    #[serde(default)]
    pub may_join: bool,
}

/// Fetch a picture `Me::avatar` names: a small PNG from Discord's own picture
/// server, and from nowhere else.
pub fn fetch_avatar(url: &str) -> Option<Vec<u8>> {
    use std::{io::Read, time::Duration};
    const MOST: u64 = 512 * 1024;
    if !url.starts_with("https://cdn.discordapp.com/avatars/") {
        return None;
    }
    let client = reqwest::blocking::Client::builder()
        .timeout(Duration::from_secs(15))
        .redirect(reqwest::redirect::Policy::none())
        .build()
        .ok()?;
    let response = client.get(url).send().ok()?.error_for_status().ok()?;
    let mut bytes = Vec::new();
    response.take(MOST + 1).read_to_end(&mut bytes).ok()?;
    (bytes.len() as u64 <= MOST).then_some(bytes)
}

/// 32 random bytes as URL-safe text: a `state`, a `code_verifier`. Unlike an
/// install id, one of these must never be guessable, so no fallback.
pub fn random_secret() -> std::io::Result<String> {
    let mut bytes = [0u8; 32];
    getrandom::fill(&mut bytes).map_err(|_| std::io::Error::other("Windows has no random numbers"))?;
    Ok(base64url(&bytes))
}

fn base64url(bytes: &[u8]) -> String {
    const LETTERS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let n = chunk.iter().fold(0u32, |n, b| n << 8 | u32::from(*b)) << (8 * (3 - chunk.len()));
        for i in 0..=chunk.len() {
            out.push(char::from(LETTERS[(n >> (18 - 6 * i)) as usize & 63]));
        }
    }
    out
}

/// PKCE's S256: what Discord's page is told about the `code_verifier`.
pub fn challenge(verifier: &str) -> String {
    base64url(&Sha256::digest(verifier.as_bytes()))
}

/// Discord's page for signing in. `identify` is all it asks for: the name
/// and picture, no e-mail, servers or messages.
pub fn authorize_url(state: &str, verifier: &str) -> String {
    format!(
        "https://discord.com/oauth2/authorize?response_type=code&client_id={APPLICATION}&scope=identify&state={state}\
         &redirect_uri=http%3A%2F%2F127.0.0.1%3A{PORT}%2Fcallback&code_challenge={}&code_challenge_method=S256",
        challenge(verifier)
    )
}

/// What came back to `REDIRECT`.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Callback {
    Code(String),
    /// "Cancel" on Discord's page.
    Declined,
}

/// Read the browser's request line ("GET /callback?code=..&state=.. HTTP/1.1").
/// `None` unless it is the answer to our own `state`: any page open in the
/// browser can send requests here, and those must change nothing.
pub fn read_callback(request_line: &str, state: &str) -> Option<Callback> {
    let mut words = request_line.split(' ');
    let (method, target) = (words.next()?, words.next()?);
    let query = target.strip_prefix("/callback?").filter(|_| method == "GET")?;
    let field = |name: &str| query.split('&').filter_map(|p| p.split_once('=')).find(|(k, _)| *k == name).map(|(_, v)| v);
    if state.is_empty() || field("state") != Some(state) {
        return None;
    }
    match field("code") {
        Some(code) if is_code(code) => Some(Callback::Code(code.to_owned())),
        _ => field("error").map(|_| Callback::Declined),
    }
}

/// The shape of Discord's codes and our own secrets: letters, digits and a
/// few signs, so one can never smuggle in anything else.
pub fn is_code(text: &str) -> bool {
    (1..=512).contains(&text.len()) && text.bytes().all(|b| b.is_ascii_alphanumeric() || b"-._~".contains(&b))
}

#[cfg(test)]
mod keep_tests {
    use super::*;
    use crate::buddy::{Species, Stage};

    #[test]
    fn a_hat_taken_away_stays_away_and_the_newest_change_wins() {
        let had = Keep { hats: vec!["toque".into(), "goggles".into()], ..Keep::default() };
        let edited = Keep { hats: vec!["goggles".into()], hats_set: 5, made: Made { at: 5, buddy: None, stage: Some(Stage::Elder), worn: None }, ..Keep::default() };
        // Whichever way round two PCs meet.
        for (mut a, b) in [(had.clone(), edited.clone()), (edited.clone(), had.clone())] {
            a.merge(&b);
            assert_eq!((a.hats.clone(), a.made.stage), (vec!["goggles".to_owned()], Some(Stage::Elder)));
        }
        // One reroll: the first offer stays, and a choice beats none.
        let offer = |offer, done| Keep { reroll: Some(Reroll { offer, done }), ..Keep::default() };
        let mut first = offer(Species::Seal, false);
        first.merge(&offer(Species::Owl, false));
        assert_eq!(first.reroll, Some(Reroll { offer: Species::Seal, done: false }));
        first.merge(&offer(Species::Seal, true));
        first.merge(&offer(Species::Owl, false));
        assert_eq!(first.reroll, Some(Reroll { offer: Species::Seal, done: true }));
    }

    #[test]
    fn an_animal_from_a_newer_banada_costs_only_what_names_it() {
        let text = r#"{"name":"Pixel","days":5,"reroll":{"offer":"unicorn"},"made":{"at":7,"buddy":{"species":"unicorn"}},
            "met":{"own":{"species":"unicorn"},"aura":null}}"#;
        let keep: Keep = serde_json::from_str(text).unwrap();
        assert_eq!(keep, Keep { name: "Pixel".into(), days: 5, ..Keep::default() });
    }
}

/// How an account goes by in the lineup: a hash, so friends don't get each
/// other's Discord ids from it.
pub fn public_key(discord_id: &str) -> String {
    let hash = Sha256::digest(format!("banada-account:{discord_id}").as_bytes());
    hash[..16].iter().map(|b| format!("{b:02x}")).collect()
}

/// What moves with the account from PC to PC: the buddy's name, hats and how
/// far it is.
#[derive(Clone, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Keep {
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub wearing: Option<String>,
    /// The skin it wears (`skins`), 0 for none; goes with `styled`.
    pub skin: u8,
    /// The second skin was paid for: once on any PC is for good.
    pub skin_bought: bool,
    /// When the player last chose its name, hat or skin (seconds since 1970).
    pub styled: u64,
    pub since: String,
    pub days: u32,
    /// The last day that counted, and what counted on it.
    pub last_day: String,
    pub today: Vec<String>,
    pub today_extra: u32,
    pub extra: u32,
    /// The week (of its days, from 1) treats last brought a bonus day: one a
    /// week, on all PCs together. Its points are in `extra`.
    pub bonus_week: u32,
    /// How many of those it had.
    pub bonus_days: u32,
    pub hats: Vec<String>,
    pub feats: Vec<String>,
    pub tools: Vec<String>,
    pub best: u32,
    pub brought: u32,
    pub played: u32,
    pub fish: u32,
    pub slides: u32,
    /// `None`: the four questions were neither answered nor skipped yet.
    #[serde(deserialize_with = "or_default", skip_serializing_if = "Option::is_none")]
    pub met: Option<Outcome>,
    /// What it was changed to since; the newest wins.
    #[serde(deserialize_with = "or_default", skip_serializing_if = "Made::is_unset")]
    pub made: Made,
    /// When the owner last set the hats by hand: a list from before that no
    /// longer counts, so a hat taken away stays away.
    pub hats_set: u64,
    /// The one reroll, once used.
    #[serde(deserialize_with = "or_default", skip_serializing_if = "Option::is_none")]
    pub reroll: Option<Reroll>,
    /// `Some(true)`: its games and shop open as it grows. `Some(false)`: it
    /// was here before that and keeps everything. `None`: not known.
    #[serde(deserialize_with = "or_default", skip_serializing_if = "Option::is_none")]
    pub gradual: Option<bool>,
    /// It was picked from the three shapes in the ice.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub chosen: bool,
    /// Buddies from before a reset: they live in the village now.
    #[serde(deserialize_with = "or_default", skip_serializing_if = "Vec::is_empty")]
    pub residents: Vec<Resident>,
    /// Set by the site in what it sends: the buddy resets this is from after.
    /// A PC that hasn't been through them must not mix its buddy into it.
    #[serde(skip_serializing_if = "is_none_yet")]
    pub wipe: u32,
    /// Mr. Walrus has paid this buddy for his tour.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub toured: bool,
}

fn is_none_yet(n: &u32) -> bool {
    *n == 0
}

/// A buddy from before a reset.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub struct Resident {
    pub name: String,
    pub buddy: Buddy,
}

/// The most that are kept; the oldest goes.
pub const MAX_RESIDENTS: usize = 6;

/// Put `theirs` after `mine`, each once.
pub fn move_in(mine: &mut Vec<Resident>, theirs: &[Resident]) {
    for new in theirs {
        if !mine.iter().any(|r| r.name == new.name && r.buddy.species == new.buddy.species) {
            mine.push(new.clone());
        }
    }
    let over = mine.len().saturating_sub(MAX_RESIDENTS);
    mine.drain(..over);
}

/// What came of the four questions before the hatch. The answers themselves
/// stay on the PC they were given on.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub struct Outcome {
    /// Who hatched because of them. `None`: `Me::buddy`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub own: Option<Buddy>,
    pub aura: Aura,
}

fn join(mine: &mut Vec<String>, theirs: &[String]) {
    for word in theirs {
        if !mine.contains(word) {
            mine.push(word.clone());
        }
    }
}

impl Keep {
    /// What a card alone says (an app that isn't signed in sends only that).
    pub fn of_card(card: &Card) -> Keep {
        Keep {
            name: card.name.clone(),
            wearing: card.hat.clone(),
            days: card.days,
            extra: card.extra,
            best: card.best,
            hats: card.hat.iter().cloned().collect(),
            feats: card.feats.clone(),
            ..Keep::default()
        }
    }

    /// Bring in what another PC knows. Numbers only ever go up, and the same
    /// day on two PCs is one day; the newest name and hat win.
    pub fn merge(&mut self, other: &Keep) {
        if !other.name.is_empty() && (self.name.is_empty() || other.styled > self.styled) {
            self.name = other.name.clone();
            self.wearing = other.wearing.clone();
            self.skin = other.skin;
            self.styled = other.styled;
        }
        if !other.since.is_empty() && (self.since.is_empty() || other.since < self.since) {
            self.since = other.since.clone();
        }
        // "YYYY-MM-DD" sorts by date.
        if other.last_day > self.last_day {
            self.last_day = other.last_day.clone();
            self.today = other.today.clone();
            self.today_extra = other.today_extra;
        } else if other.last_day == self.last_day {
            join(&mut self.today, &other.today);
            self.today_extra = self.today_extra.max(other.today_extra);
        }
        // Asked once: whoever was first stays.
        self.met = self.met.or(other.met);
        match other.hats_set.cmp(&self.hats_set) {
            Ordering::Greater => (self.hats, self.hats_set) = (other.hats.clone(), other.hats_set),
            Ordering::Equal => join(&mut self.hats, &other.hats),
            Ordering::Less => {}
        }
        if other.made.at > self.made.at {
            self.made = other.made;
        }
        // One ever: the first offer stays, and a choice beats none.
        self.reroll = match (self.reroll, other.reroll) {
            (Some(mine), Some(theirs)) if theirs.done && !mine.done => Some(theirs),
            (mine, theirs) => mine.or(theirs),
        };
        // Keeping everything wins: nothing open is ever closed again.
        self.gradual = match (self.gradual, other.gradual) {
            (Some(false), _) | (_, Some(false)) => Some(false),
            (mine, theirs) => mine.or(theirs),
        };
        self.chosen |= other.chosen;
        self.toured |= other.toured;
        self.skin_bought |= other.skin_bought;
        move_in(&mut self.residents, &other.residents);
        join(&mut self.feats, &other.feats);
        join(&mut self.tools, &other.tools);
        for (mine, theirs) in [
            (&mut self.days, other.days),
            (&mut self.extra, other.extra),
            (&mut self.bonus_week, other.bonus_week),
            (&mut self.bonus_days, other.bonus_days),
            (&mut self.best, other.best),
            (&mut self.brought, other.brought),
            (&mut self.played, other.played),
            (&mut self.fish, other.fish),
            (&mut self.slides, other.slides),
        ] {
            *mine = (*mine).max(theirs);
        }
    }

    /// For the site: only what is possible at `now` (as `Card::honest`), and
    /// nothing long or odd. `None` without a usable name.
    pub fn cleaned(mut self, now: u64) -> Option<Keep> {
        const MOST: u32 = 9_999_999;
        let name: String = clean_name(&self.name)?.chars().take(NAME_CHARS).collect();
        self.name = naming::shown(name.trim().to_owned());
        self.styled = self.styled.min(now);
        self.days = self.days.min(possible_days(now));
        self.extra = self.extra.min(most_extra(self.days));
        self.bonus_week = self.bonus_week.min(self.days.div_ceil(7));
        self.bonus_days = self.bonus_days.min(self.bonus_week);
        self.today_extra = self.today_extra.min(EXTRA_A_DAY);
        let day = |d: String| if d.len() == 10 && days_since_1970(&d).is_some() { d } else { String::new() };
        self.since = day(self.since);
        self.last_day = day(self.last_day);
        // A day far ahead would stop every later one from counting.
        if days_since_1970(&self.last_day).is_some_and(|d| d > now / 86_400 + 1) {
            self.last_day.clear();
        }
        let plain = |w: &String| (1..=24).contains(&w.len()) && w.bytes().all(|b| b.is_ascii_lowercase() || b == b'_' || b == b'-');
        self.hats.retain(plain);
        self.hats.truncate(24);
        self.tools.retain(plain);
        self.tools.truncate(24);
        self.wearing = self.wearing.filter(plain);
        self.feats.retain(|w| Feat::of(w).is_some());
        self.feats.truncate(Feat::ALL.len());
        self.today.retain(|w| w.len() <= 100 && !w.chars().any(char::is_control));
        self.today.truncate(40);
        for n in [&mut self.best, &mut self.brought, &mut self.played, &mut self.fish, &mut self.slides] {
            *n = (*n).min(MOST);
        }
        self.met = self.met.map(|m| Outcome { own: m.own.map(|b| Buddy { aura: None, ..b }), aura: m.aura.tidy() });
        self.made.at = self.made.at.min(now);
        self.made.buddy = self.made.buddy.map(|b| Buddy { aura: b.aura.map(Aura::tidy), ..b });
        self.hats_set = self.hats_set.min(now);
        self.residents.truncate(MAX_RESIDENTS);
        self.residents.retain_mut(|r| {
            r.name = clean_name(&r.name).map_or_else(String::new, |n| naming::shown(n.chars().take(NAME_CHARS).collect::<String>().trim().to_owned()));
            r.buddy.aura = r.buddy.aura.map(Aura::tidy);
            !r.name.is_empty()
        });
        Some(self)
    }
}

/// The site's answer to `GET /auth/discord`: can friends sign in yet? Only
/// once the owner saved the Discord client secret. `None`: not that answer.
pub fn parse_ready(answer: &[u8]) -> Option<bool> {
    serde_json::from_slice::<serde_json::Value>(answer).ok()?.get("signin")?.as_bool()
}

/// The part of the site's `POST /buddies` answer about the player. `None`
/// from an older site, or while not signed in.
pub fn parse_me(answer: &[u8]) -> Option<Me> {
    let mut answer: serde_json::Value = serde_json::from_slice(answer).ok()?;
    serde_json::from_value(answer.get_mut("me")?.take()).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pkce_as_the_standard_says() {
        // RFC 7636, appendix B.
        assert_eq!(challenge("dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk"), "E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM");
        assert_eq!(base64url(b"f"), "Zg");
        assert_eq!(base64url(b"fo"), "Zm8");
        assert_eq!(base64url(b"foobar"), "Zm9vYmFy");
        let (a, b) = (random_secret().unwrap(), random_secret().unwrap());
        assert!(a != b && a.len() == 43 && is_code(&a));
        let url = authorize_url("st", &a);
        assert!(url.contains(&challenge(&a)) && !url.contains(&a), "the verifier itself never leaves the app this way");
        assert!(url.contains("scope=identify&") && url.contains("code_challenge_method=S256"));
        assert!(REDIRECT.contains(&PORT.to_string()));
    }

    #[test]
    fn only_the_answer_to_our_own_question_counts() {
        let read = |line: &str| read_callback(line, "abc");
        assert_eq!(read("GET /callback?code=x1&state=abc HTTP/1.1"), Some(Callback::Code("x1".into())));
        assert_eq!(read("GET /callback?error=access_denied&state=abc HTTP/1.1"), Some(Callback::Declined));
        for other in [
            "GET /callback?code=x1&state=abd HTTP/1.1",
            "GET /callback?code=x1 HTTP/1.1",
            "GET /callback?error=access_denied HTTP/1.1",
            "GET /callback?code=x%0d%0a&state=abc HTTP/1.1",
            "GET /favicon.ico HTTP/1.1",
            "POST /callback?code=x1&state=abc HTTP/1.1",
            "",
        ] {
            assert_eq!(read(other), None, "{other}");
        }
        assert_eq!(read_callback("GET /callback?code=x1&state= HTTP/1.1", ""), None);
    }

    #[test]
    fn two_pcs_make_one_buddy() {
        let words = |w: &[&str]| w.iter().map(|w| (*w).to_owned()).collect::<Vec<_>>();
        let mut desk = Keep {
            name: "Pixel".into(),
            styled: 5,
            days: 12,
            extra: 30,
            last_day: "2027-01-05".into(),
            today: words(&["slide"]),
            today_extra: 1,
            hats: words(&["toque"]),
            ..Keep::default()
        };
        let laptop = Keep {
            name: "Bolt".into(),
            styled: 9,
            wearing: Some("goggles".into()),
            days: 4,
            last_day: "2027-01-05".into(),
            today: words(&["tool:check-pc", "slide"]),
            today_extra: 3,
            hats: words(&["goggles"]),
            best: 900,
            ..Keep::default()
        };
        let outcome = |id: &str| Some(Outcome { own: Some(Buddy::of(id)), aura: Aura::of(id) });
        let laptop = Keep { met: outcome("laptop"), ..laptop };
        desk.merge(&laptop);
        assert_eq!(desk.met, outcome("laptop"));
        desk.merge(&Keep { met: outcome("another"), ..Keep::default() });
        assert_eq!(desk.met, outcome("laptop"), "asked once");
        assert_eq!((desk.name.as_str(), desk.wearing.as_deref()), ("Bolt", Some("goggles")), "the newest choice");
        assert_eq!((desk.days, desk.extra, desk.best), (12, 30, 900), "never down");
        assert_eq!((desk.today, desk.today_extra), (words(&["slide", "tool:check-pc"]), 3));
        assert_eq!(desk.hats, words(&["toque", "goggles"]));
        // Merging again changes nothing more.
        let mut again = laptop.clone();
        again.merge(&laptop);
        assert_eq!(again, laptop);
    }

    #[test]
    fn the_site_keeps_only_what_can_be() {
        let now = 1_797_724_800 + 30 * 86_400;
        let wild = Keep {
            name: " Pixel\u{7} the very long ".into(),
            styled: u64::MAX,
            days: 9000,
            extra: 90_000,
            last_day: "2099-01-01".into(),
            since: "nonsense".into(),
            hats: vec!["toque".into(), "<b>".into()],
            feats: vec!["handy".into(), "wizard".into()],
            today: vec!["x".repeat(500)],
            ..Keep::default()
        };
        let kept = wild.cleaned(now).unwrap();
        assert_eq!((kept.name.as_str(), kept.styled, kept.days, kept.extra), ("Pixel the very", now, 32, 370));
        assert_eq!((kept.since.as_str(), kept.last_day.as_str()), ("", ""));
        assert_eq!((kept.hats.len(), kept.feats.len(), kept.today.len()), (1, 1, 0));
        assert_eq!(Keep::default().cleaned(now), None);
    }
}

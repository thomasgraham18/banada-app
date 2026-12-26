//! The link to the owner's Discord bot (Banada Bot, `github.com/thomasgraham18/banada-bot`),
//! so friends hear about things even when Banada is closed:
//!
//! * **Pack updates:** after a publish, each pack that got a new version is
//!   posted in the bot's updates channel, with its "what's new" note.
//! * **New buddies:** when a friend's buddy hatches, the bot welcomes it there too
//!   (`buddies`; also sent by the site server).
//! * **Buddy replies:** the site server tells the bot whose buddy is whose (`faces`), so it
//!   can answer a friend as their buddy (off until the owner turns it on in Discord).
//! * **Help alerts:** "Request help", a "Send to Thomas" report or a failed install makes the
//!   bot DM the owner (sent by the site server, `banada-server`, as it stores them).
//! * **Signing in:** the site server asks whether someone is in the owner's Discord server
//!   and which roles they have: the role he chose lets them in without waiting (`accounts`).
//! * **Server status:** the admin tells the bot whether the Minecraft server
//!   is up and who's on, for the bot's `/server` command.
//!
//! The bot runs on the same PC (Docker, `127.0.0.1:3000`). Its address and
//! the bot's "Banada link token" live in `<workspace>\discord.json`, beside
//! `site\` (never served), so the admin GUI and the background site server
//! read the same file. No file, or an empty address, means the link is off.
//!
//! Nothing here may hold up a publish or a friend's request for long: every
//! call has a short timeout, and failures come back as plain words.

use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
    sync::{
        mpsc::{sync_channel, SyncSender},
        Arc, Mutex, OnceLock,
    },
    time::{Duration, Instant},
};

use banada_core::{
    buddy::{Buddy, Card, Species},
    catalog::{Catalog, Experience},
    gamenight_result::NightGame,
    voice::{VoiceAnswer, VoicePlay},
};
use mccp_core::mchelper::{self, Progress, Why};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::{
    accounts::{ChosenRole, People},
    buddies::{Lineup, News, What},
    gamenight::Post as NightPost,
    inbox::Post,
    publish::{PackStatus, PublishReport},
};

const FILE: &str = "discord.json";
const TIMEOUT: Duration = Duration::from_secs(5);
/// The bot's own limit on what it posts; longer notes are cut here first.
const MAX_NOTES_CHARS: usize = 3000;

/// The admin's settings for the bot link.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BotLink {
    /// e.g. `http://127.0.0.1:3000`. Empty: the link is off.
    #[serde(default)]
    pub url: String,
    /// The bot's "Banada link token" (it prints it when it starts).
    #[serde(default)]
    pub token: String,
    /// Post pack updates.
    #[serde(default = "yes")]
    pub announce: bool,
    /// Welcome a friend's new buddy.
    #[serde(default = "yes")]
    pub hatches: bool,
    /// DM the owner about reports and failed installs.
    #[serde(default = "yes")]
    pub alerts: bool,
    /// Send the Minecraft server's status for `/server`.
    #[serde(default = "yes")]
    pub status: bool,
}

fn yes() -> bool {
    true
}

impl Default for BotLink {
    fn default() -> Self {
        BotLink {
            url: "http://127.0.0.1:3000".to_owned(),
            token: String::new(),
            announce: true,
            hatches: true,
            alerts: true,
            status: true,
        }
    }
}

/// `<workspace>\discord.json`.
pub fn path(workspace: &Path) -> PathBuf {
    workspace.join(FILE)
}

/// The workspace a site folder belongs to (`<workspace>\site`).
pub fn workspace_of_site(site: &Path) -> &Path {
    site.parent().unwrap_or(site)
}

/// The saved settings (defaults when there is no readable file).
pub fn load(workspace: &Path) -> BotLink {
    fs::read(path(workspace))
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_default()
}

pub fn save(workspace: &Path, link: &BotLink) -> std::io::Result<()> {
    let json = serde_json::to_vec_pretty(link).map_err(std::io::Error::other)?;
    let file = path(workspace);
    let temp = file.with_extension("json.tmp");
    fs::write(&temp, json)?;
    fs::rename(&temp, &file)
}

impl BotLink {
    /// Is there enough to reach the bot?
    pub fn is_set_up(&self) -> bool {
        !self.url.trim().is_empty() && !self.token.trim().is_empty()
    }

    fn endpoint(&self, route: &str) -> String {
        format!("{}/api/banada/{route}", self.url.trim().trim_end_matches('/'))
    }

    /// One call to the bot. `Ok` is its JSON answer; `Err` is plain words.
    fn call(&self, method: reqwest::Method, route: &str, body: Option<&Value>) -> Result<Value, String> {
        if !self.is_set_up() {
            return Err("The Discord bot isn't set up (address and token, on the Bot page).".into());
        }
        let client = reqwest::blocking::Client::builder()
            .timeout(TIMEOUT)
            .build()
            .map_err(|e| format!("Couldn't start a connection: {e}"))?;
        let mut request = client.request(method, self.endpoint(route)).bearer_auth(self.token.trim());
        if let Some(body) = body {
            request = request.header("Content-Type", "application/json").body(body.to_string());
        }
        let response = request.send().map_err(|e| {
            if e.is_connect() || e.is_timeout() {
                "Couldn't reach the Discord bot. Is it running?".to_owned()
            } else {
                format!("Couldn't reach the Discord bot: {e}")
            }
        })?;
        let status = response.status();
        let answer: Value = response.text().ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or(Value::Null);
        if status.is_success() {
            return Ok(answer);
        }
        if status.as_u16() == 401 {
            return Err("The Discord bot refused the token. Copy the \"Banada link token\" from the bot's log again.".into());
        }
        if status.as_u16() == 404 {
            return Err("The Discord bot doesn't know Banada yet. Update and restart the bot.".into());
        }
        Err(answer["error"].as_str().map(str::to_owned).unwrap_or_else(|| format!("The Discord bot answered {status}.")))
    }

    /// Was the panel password typed where the link token goes? Only the
    /// password opens `/api/status`. `false` when the bot can't be asked.
    pub fn has_panel_password(&self) -> bool {
        if !self.is_set_up() {
            return false;
        }
        let url = format!("{}/api/status", self.url.trim().trim_end_matches('/'));
        reqwest::blocking::Client::builder()
            .timeout(std::time::Duration::from_secs(3))
            .redirect(reqwest::redirect::Policy::none())
            .build()
            .and_then(|client| client.get(url).bearer_auth(self.token.trim()).send())
            .is_ok_and(|answer| answer.status().is_success())
    }

    /// Check the link. `Ok` says which bot answered and whether it has a channel.
    pub fn hello(&self) -> Result<String, String> {
        let answer = self.call(reqwest::Method::GET, "hello", None)?;
        let bot = answer["bot"].as_str().unwrap_or("The bot");
        Ok(if answer["channel"].is_string() {
            format!("Connected to {bot}.")
        } else {
            format!("Connected to {bot}, but it has no updates channel yet: run /banada-updates in Discord.")
        })
    }

    /// Post a test update (it pings nobody).
    pub fn test_post(&self) -> Result<String, String> {
        let body = json!({
            "pack": "Banada", "kind": "mods", "test": true,
            "notes": "If you can read this, Banada Admin can post pack updates here.",
        });
        let answer = self.call(reqwest::Method::POST, "announce", Some(&body))?;
        Ok(format!("Posted a test in #{}.", answer["channel"].as_str().unwrap_or("the updates channel")))
    }

    /// Play a friend's song in the voice channel they are in.
    pub fn play(&self, discord_id: &str, song: &VoicePlay) -> Result<VoiceAnswer, String> {
        let body = json!({ "discordId": discord_id, "title": song.title, "artist": song.artist, "position": song.position });
        let answer = self.call(reqwest::Method::POST, "play", Some(&body))?;
        serde_json::from_value(answer).map_err(|_| "The Discord bot's answer makes no sense.".into())
    }

    /// Is this Discord user in the owner's server, and with which roles?
    /// `Err`: the bot is off, or can't tell.
    pub fn member(&self, discord_id: &str) -> Result<Member, String> {
        let answer = self.call(reqwest::Method::GET, &format!("member/{discord_id}"), None)?;
        serde_json::from_value(answer).map_err(|_| "The Discord bot's answer makes no sense.".into())
    }

    /// Everyone in the owner's server, bots left out.
    pub fn members(&self) -> Result<Vec<crate::community::Member>, String> {
        let answer = self.call(reqwest::Method::GET, "members", None).map_err(|why| {
            if why.contains("doesn't know Banada yet") {
                "The Discord bot can't list members yet. Update and restart the bot.".to_owned()
            } else {
                why
            }
        })?;
        serde_json::from_value(answer).map_err(|_| "The Discord bot's answer makes no sense.".into())
    }

    /// The roles of the owner's server, highest first.
    pub fn roles(&self) -> Result<Vec<GuildRole>, String> {
        let answer = self.call(reqwest::Method::GET, "roles", None).map_err(|why| {
            if why.contains("doesn't know Banada yet") {
                "The Discord bot can't list roles yet. Update and restart the bot.".to_owned()
            } else {
                why
            }
        })?;
        serde_json::from_value(answer).map_err(|_| "The Discord bot's answer makes no sense.".into())
    }

    pub fn announce(&self, a: &Announcement) -> Result<(), String> {
        self.call(reqwest::Method::POST, "announce", Some(&serde_json::to_value(a).map_err(|e| e.to_string())?))
            .map(|_| ())
    }

    pub fn hatch(&self, h: &HatchPost) -> Result<(), String> {
        self.call(reqwest::Method::POST, "hatch", Some(&serde_json::to_value(h).map_err(|e| e.to_string())?))
            .map(|_| ())
    }

    pub fn buddy_news(&self, n: &BuddyPost) -> Result<(), String> {
        self.call(reqwest::Method::POST, "buddy", Some(&serde_json::to_value(n).map_err(|e| e.to_string())?))
            .map(|_| ())
    }

    /// Game Night's announcement or its winner; `edit`: a post to change.
    /// Returns the post's id.
    pub fn night(&self, text: &str, edit: Option<&str>) -> Result<String, String> {
        let answer = self.call(reqwest::Method::POST, "night", Some(&json!({ "text": text, "edit": edit })))?;
        Ok(answer["messageId"].as_str().unwrap_or_default().to_owned())
    }

    pub fn faces(&self, faces: &[Face]) -> Result<(), String> {
        self.call(reqwest::Method::PUT, "faces", Some(&json!({ "faces": faces }))).map(|_| ())
    }

    /// Who is signed in and waiting to be let in, for the helper.
    pub fn waiting(&self, list: &WaitingList) -> Result<(), String> {
        self.call(reqwest::Method::PUT, "waiting", Some(&serde_json::to_value(list).map_err(|e| e.to_string())?))
            .map(|_| ())
    }

    /// A restart the helper asked for and nobody has answered yet. An id that
    /// isn't one of the bot's is refused, so it never reaches a URL or a file.
    pub fn asks(&self) -> Result<Option<RestartAsk>, String> {
        #[derive(Deserialize)]
        struct Asks {
            restart: Option<RestartAsk>,
        }
        let nonsense = || "The Discord bot's answer makes no sense.".to_owned();
        let asks: Asks = serde_json::from_value(self.call(reqwest::Method::GET, "asks", None)?).map_err(|_| nonsense())?;
        match asks.restart {
            Some(ask) if !mchelper::valid_id(&ask.id) => Err(nonsense()),
            ask => Ok(ask),
        }
    }

    /// What became of an ask.
    pub fn answer_ask(&self, id: &str, state: Progress, why: Option<Why>) -> Result<(), String> {
        if !mchelper::valid_id(id) {
            return Err("That isn't one of the bot's asks.".into());
        }
        let mut body = json!({ "state": state });
        if let Some(why) = why {
            body["why"] = json!(why);
        }
        self.call(reqwest::Method::PUT, &format!("asks/{id}"), Some(&body)).map(|_| ())
    }

    pub fn alert(&self, a: &Alert) -> Result<(), String> {
        self.call(reqwest::Method::POST, "alert", Some(&serde_json::to_value(a).map_err(|e| e.to_string())?))
            .map(|_| ())
    }

    pub fn send_status(&self, s: &ServerStatus) -> Result<(), String> {
        self.call(reqwest::Method::PUT, "status", Some(&serde_json::to_value(s).map_err(|e| e.to_string())?))
            .map(|_| ())
    }
}

/// Did a call fail because the bot is from before it knew the route?
pub fn is_old_bot(why: &str) -> bool {
    why.contains("doesn't know Banada yet")
}

/// The accounts waiting to be let in, and the role that lets them.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct WaitingList {
    pub role: Option<ChosenRole>,
    pub people: Vec<Newcomer>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Newcomer {
    #[serde(rename = "discordId")]
    pub discord_id: String,
    pub name: String,
    pub username: String,
}

/// A restart asked for in Discord.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct RestartAsk {
    pub id: String,
    /// Unix seconds.
    pub at: u64,
}

/// What the bot knows about one Discord user.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Member {
    pub member: bool,
    /// The ids of their roles. `None`: they aren't a member, or the bot is too
    /// old to say, which is never the same as having none.
    #[serde(default)]
    pub roles: Option<Vec<String>>,
}

/// A role of the owner's server.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct GuildRole {
    pub id: String,
    pub name: String,
    /// "#rrggbb".
    #[serde(default)]
    pub color: String,
    /// Members can get it by themselves through the bot.
    #[serde(default, rename = "selfAssign")]
    pub self_assign: bool,
}

// ---------------------------------------------------------------- pack updates

/// One "pack updated" post.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Announcement {
    pub pack: String,
    pub version: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub notes: String,
    /// "mods", "files" or "minecraft".
    pub kind: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub game: String,
}

/// The posts for a publish: every pack that is new or got a new version,
/// with its name and notes as friends now see them in the signed catalog.
pub fn announcements(site: &Path, report: &PublishReport) -> Vec<Announcement> {
    let changed: Vec<&str> = report
        .packs
        .iter()
        .filter(|p| !matches!(p.status, PackStatus::Unchanged { .. }))
        .map(|p| p.id.as_str())
        .collect();
    if changed.is_empty() {
        return Vec::new();
    }
    let Some(catalog) = fs::read(site.join("catalog.json")).ok().and_then(|b| Catalog::parse(&b).ok()) else {
        return Vec::new();
    };
    catalog
        .entries
        .iter()
        .filter(|e| changed.contains(&e.id.as_str()))
        .filter_map(|e| {
            let kind = match &e.experience {
                Experience::Mods => "mods",
                Experience::Files => "files",
                Experience::Minecraft => "minecraft",
                Experience::Other(_) => return None,
            };
            Some(Announcement {
                pack: e.name.clone(),
                version: e.version.clone(),
                notes: e.notes.as_deref().unwrap_or("").chars().take(MAX_NOTES_CHARS).collect(),
                kind: kind.to_owned(),
                game: if kind == "mods" { e.game_name().to_owned() } else { String::new() },
            })
        })
        .collect()
}

/// After a publish: post its updates, if the link is on. Returns a short
/// line for the status bar ("Posted in Discord."), or `None` when there was
/// nothing to post or the link is off.
pub fn announce_publish(site: &Path, report: &PublishReport) -> Option<String> {
    let link = load(workspace_of_site(site));
    if !link.announce || !link.is_set_up() {
        return None;
    }
    let posts = announcements(site, report);
    if posts.is_empty() {
        return None;
    }
    let failed: Vec<String> = posts.iter().filter_map(|a| link.announce(a).err()).collect();
    Some(match failed.first() {
        None => "Posted in Discord.".to_owned(),
        Some(why) => format!("Not posted in Discord: {why}"),
    })
}

// ---------------------------------------------------------------- new buddies

/// "Sam just moved in, and a violet arctic fox followed them."
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct HatchPost {
    /// The friend's first name, if the owner gave one.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub friend: String,
    pub buddy: String,
    /// "arctic fox".
    pub species: String,
    /// "violet".
    pub color: String,
    /// The name of its aura ("Ribbon").
    #[serde(skip_serializing_if = "Option::is_none")]
    pub aura: Option<&'static str>,
    /// Buddies in the igloo now.
    pub count: usize,
    /// Its picture in `assets/buddies/`, without ".png".
    pub picture: String,
}

/// "Pixel grew up", "Pixel earned Handy", or both at once.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct BuddyPost {
    #[serde(skip_serializing_if = "String::is_empty")]
    pub friend: String,
    pub buddy: String,
    pub species: String,
    pub color: String,
    pub picture: String,
    /// The stage it reached ("Yearling"), and what that brings.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stage: Option<Earned>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub achievements: Vec<Earned>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Earned {
    pub name: &'static str,
    pub how: &'static str,
}

fn picture(b: &Buddy) -> String {
    format!("{}-{}-{}", b.species.word(), b.glow.word(), b.accent.word())
}

fn tell(link: &BotLink, news: &News) -> Result<(), String> {
    let b = &news.card.buddy;
    let (friend, buddy) = (news.owner.clone(), news.card.name.clone());
    let (species, color) = (b.species.in_words(), b.glow.label().to_lowercase());
    let picture = picture(b);
    match &news.what {
        What::Hatched { count } => {
            link.hatch(&HatchPost { friend, buddy, species, color, aura: b.aura.map(|a| a.shape.label()), count: *count, picture })
        }
        What::Grew { stage, feats } => link.buddy_news(&BuddyPost {
            friend,
            buddy,
            species,
            color,
            picture,
            stage: stage.map(|s| Earned { name: s.name(b.species), how: s.brings() }),
            achievements: feats.iter().map(|f| Earned { name: f.label(), how: f.how() }).collect(),
        }),
    }
}

/// Called by the site server after it took `key`'s buddy card: if the buddy is
/// new, grew up or achieved something, the bot says so, on a thread of its own. A bot that is off is
/// told again later (`Lineup::news`).
pub fn welcome(usage: &Path, lineup: &Arc<Lineup>, key: &str, people: &People, now: u64) {
    if !lineup.maybe_news(key) {
        return;
    }
    let link = load(usage.parent().unwrap_or(usage));
    if !link.hatches || !link.is_set_up() {
        return;
    }
    let Some(news) = lineup.news(key, people, now) else { return };
    let lineup = lineup.clone();
    std::thread::spawn(move || {
        if tell(&link, &news).is_ok() {
            lineup.told(&news);
        }
    });
}

// ---------------------------------------------------------------- buddy replies

/// One friend's buddy, as the bot needs it to answer them as it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Face {
    #[serde(rename = "discordId")]
    pub discord_id: String,
    pub name: String,
    /// Its species word ("kraken"): the bot has each one's voice.
    pub species: &'static str,
    /// How it talks ("sleepy").
    pub temper: &'static str,
    /// Its picture in `assets/buddies/`, without ".png".
    pub picture: String,
    /// One of the friends' series (Out of the Ice).
    pub legend: bool,
}

impl Face {
    pub fn of(discord_id: &str, card: &Card) -> Face {
        let b = &card.buddy;
        Face {
            discord_id: discord_id.to_owned(),
            name: card.name.clone(),
            species: b.species.word(),
            temper: b.temper.word(),
            picture: picture(b),
            legend: Species::ICE.contains(&b.species),
        }
    }
}

/// A list the bot didn't take is offered again after this long.
const FACES_AGAIN: Duration = Duration::from_secs(300);

/// What was last sent to a bot, per usage folder: the list, when, and whether
/// it arrived (or is still on its way).
type SentFaces = Mutex<BTreeMap<PathBuf, (Vec<Face>, Instant, bool)>>;

fn sent_faces() -> &'static SentFaces {
    static SENT: OnceLock<SentFaces> = OnceLock::new();
    SENT.get_or_init(SentFaces::default)
}

/// Called by the site server after a buddy card: if anyone's buddy, name or
/// picture changed, the bot gets the whole list, on a thread of its own. What
/// it does with it (nothing, until the owner turns replies on) is its own.
pub fn faces(usage: &Path, lineup: &Arc<Lineup>, people: &People) {
    let link = load(usage.parent().unwrap_or(usage));
    if !link.is_set_up() {
        return;
    }
    let faces = lineup.faces(people);
    {
        let mut sent = sent_faces().lock().unwrap_or_else(|e| e.into_inner());
        if sent.get(usage).is_some_and(|(was, at, ok)| *was == faces && (*ok || at.elapsed() < FACES_AGAIN)) {
            return;
        }
        sent.insert(usage.to_owned(), (faces.clone(), Instant::now(), true));
    }
    let usage = usage.to_owned();
    std::thread::spawn(move || {
        if link.faces(&faces).is_err() {
            let mut sent = sent_faces().lock().unwrap_or_else(|e| e.into_inner());
            if let Some((was, at, ok)) = sent.get_mut(&usage) {
                if *was == faces {
                    (*at, *ok) = (Instant::now(), false);
                }
            }
        }
    });
}

// ---------------------------------------------------------------- game night

/// A night's post is tried this often, this far apart, while the bot is off.
const NIGHT_TRIES: u32 = 12;
const NIGHT_AGAIN: Duration = Duration::from_secs(300);

/// A name with nothing in it that Discord would read as formatting.
fn plain(name: &str) -> String {
    name.chars().filter(|c| !c.is_control() && !"*_~`|<>@#[]()\\".contains(*c)).take(40).collect()
}

/// What a night's post says. `names`: each friend's buddy and own name.
pub fn night_text(post: &NightPost, names: &BTreeMap<String, (String, String)>) -> String {
    let who = |key: &str| match names.get(key) {
        Some((buddy, friend)) => format!("{} ({})", plain(buddy), plain(friend)),
        None => "A friend".to_owned(),
    };
    let buddy = |key: &str| names.get(key).map_or_else(|| "A buddy".to_owned(), |n| plain(&n.0));
    match post {
        NightPost::Called { at, caller } => format!(
            "Game night! {} is setting the table for <t:{at}:F>, <t:{at}:R>. Open Banada, go to Mr. Walrus's game room, pull up a chair and vote.",
            who(caller)
        ),
        NightPost::Changed { at: Some(at), caller, .. } => format!(
            "Game night! {} moved it to <t:{at}:F>, <t:{at}:R>. Open Banada, go to Mr. Walrus's game room, pull up a chair and vote.",
            who(caller)
        ),
        NightPost::Changed { at: None, was, caller, .. } => {
            format!("Game night on <t:{was}:F> is off. {} is putting the chairs away.", buddy(caller))
        }
        NightPost::Won { game, winners, table } => {
            let game = match game {
                NightGame::Igloo21 => "Igloo 21",
                NightGame::Holdem => "Igloo Hold'em",
                other => banada_core::rooms::kind(*other).map_or("the table", |k| k.name),
            };
            let at: Vec<String> = table.iter().map(|k| buddy(k)).collect();
            let head = match winners.as_slice() {
                [one] => format!("{} won game night at {game} and wears the Night Crown until the next one.", who(one)),
                _ => format!("{} share the Night Crown after {game}.", winners.iter().map(|k| buddy(k)).collect::<Vec<_>>().join(" and ")),
            };
            format!("{head} At the table: {}.", at.join(", "))
        }
    }
}

/// A post waiting its turn.
struct Waiting {
    link: BotLink,
    post: NightPost,
    text: String,
    announced: Box<dyn Fn(u64, String) + Send>,
}

/// The most posts kept while the bot is off; more are dropped.
const NIGHT_QUEUE: usize = 16;

/// One thread says them all, so that "it's off" never comes before the call.
fn night_queue() -> &'static SyncSender<Waiting> {
    static QUEUE: OnceLock<SyncSender<Waiting>> = OnceLock::new();
    QUEUE.get_or_init(|| {
        let (tell, posts) = sync_channel::<Waiting>(NIGHT_QUEUE);
        std::thread::spawn(move || {
            // The announcement last made, for a change asked for before the
            // book had heard its id.
            let mut last = None;
            for Waiting { link, post, text, announced } in posts {
                let edit = match &post {
                    NightPost::Changed { message, .. } => message.clone().or_else(|| last.clone()),
                    _ => None,
                };
                for attempt in 1..=NIGHT_TRIES {
                    if let Ok(id) = link.night(&text, edit.as_deref()) {
                        if let NightPost::Called { at, .. } = post {
                            last = Some(id.clone());
                            announced(at, id);
                        }
                        break;
                    }
                    if attempt < NIGHT_TRIES {
                        std::thread::sleep(NIGHT_AGAIN);
                    }
                }
            }
        });
        tell
    })
}

/// Say what happened to Game Night, in order. `announced` is told the
/// announcement's id, so that a move can change it.
pub fn night(usage: &Path, posts: Vec<NightPost>, names: BTreeMap<String, (String, String)>, announced: impl Fn(u64, String) + Send + Clone + 'static) {
    let link = load(usage.parent().unwrap_or(usage));
    if posts.is_empty() || !link.is_set_up() {
        return;
    }
    for post in posts {
        let text = night_text(&post, &names);
        let _ = night_queue().try_send(Waiting { link: link.clone(), post, text, announced: Box::new(announced.clone()) });
    }
}

// ---------------------------------------------------------------- help alerts

/// A DM to the owner.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Alert {
    pub title: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub text: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub friend: String,
}

/// What a stored post from a friend's app is worth a DM about: a new help
/// request, every report, and outcomes that failed. `friend` is the name the owner gave the install
/// on the Usage page, if any. `body` was already accepted by `inbox::accept`.
pub fn alert_for(post: Post, body: &[u8], friend: Option<&str>) -> Option<Alert> {
    let v: Value = serde_json::from_slice(body).ok()?;
    let who = friend.map(str::to_owned).unwrap_or_else(|| "A friend".to_owned());
    let words = |key: &str, max: usize| -> String {
        v[key].as_str().unwrap_or("").chars().filter(|c| !c.is_control() || *c == '\n').take(max).collect::<String>().trim().to_owned()
    };
    match post {
        Post::Report => {
            let note = words("note", 500);
            Some(Alert {
                title: format!("{who} sent you a report"),
                text: if note.is_empty() { "No note. The details are on the Friends page.".into() } else { format!("\u{201c}{note}\u{201d}") },
                friend: friend.unwrap_or("").to_owned(),
            })
        }
        Post::Buddies | Post::Visit | Post::Hands | Post::Table | Post::Holdem | Post::Room | Post::Talk | Post::Diag => None,
        // Only the "please help" itself (never "still here" or the end), and
        // never anything from the body: it holds the session's password.
        Post::Help => (v["do"].as_str() == Some("ask")).then(|| Alert {
            title: format!("{who} is asking for help"),
            text: "Open Banada Admin to connect to their screen.".into(),
            friend: friend.unwrap_or("").to_owned(),
        }),
        Post::Event => {
            if v["ok"].as_bool() != Some(false) {
                return None;
            }
            let (action, pack) = (words("action", 20), words("pack", 64));
            let error = words("error", 300);
            Some(Alert {
                title: format!("{who}'s {action} of {pack} failed"),
                text: if error.is_empty() { "No details. See the Friends page.".into() } else { error },
                friend: friend.unwrap_or("").to_owned(),
            })
        }
    }
}

/// Called by the site server after it stored a post (`usage` is the inbox
/// folder): DMs the owner, on a thread of its own so the friend's app gets
/// its answer at once.
pub fn alert_after_post(usage: &Path, post: Post, body: &[u8], install_id: Option<&str>) {
    let workspace = usage.parent().unwrap_or(usage);
    let link = load(workspace);
    if !link.alerts || !link.is_set_up() {
        return;
    }
    let friend = install_id.and_then(|id| crate::usage::load_labels(usage).get(id).cloned());
    let Some(alert) = alert_for(post, body, friend.as_deref()) else { return };
    std::thread::spawn(move || {
        let _ = link.alert(&alert);
    });
}

/// A stranger's words made plain: nothing that can mention anybody, hide a
/// link or format the message.
fn unmarked(text: &str) -> String {
    text.chars()
        .filter(|c| (!c.is_control() || *c == '\n') && !"*_~`|<>#[]()\\".contains(*c))
        .collect::<String>()
        .replace('@', " at ")
        .replace("://", " : ")
}

/// What a playtester wrote, as the DM to the owner. Never the picture.
fn playtest_alert(name: &str, place: banada_core::playtest::Place, text: &str) -> Alert {
    Alert {
        title: format!("Playtest: {} ({})", unmarked(name), place.words()),
        text: unmarked(text),
        friend: String::new(),
    }
}

/// Messages about playtest notes in one hour, from everybody together. Later
/// notes are only on the owner's page.
const PLAYTEST_DMS_AN_HOUR: u32 = 20;

/// May one more message go out? `sent`: (the hour, messages in it).
fn under_the_hour(sent: &mut (u64, u32), now: u64) -> bool {
    if sent.0 != now / 3600 {
        *sent = (now / 3600, 0);
    }
    let may = sent.1 < PLAYTEST_DMS_AN_HOUR;
    sent.1 += u32::from(may);
    may
}

/// A new playtest note: DM the owner at once, if he wants alerts.
pub fn alert_playtest_note(usage: &Path, name: &str, place: banada_core::playtest::Place, text: &str) {
    let link = load(usage.parent().unwrap_or(usage));
    if !link.alerts || !link.is_set_up() {
        return;
    }
    static SENT: std::sync::Mutex<(u64, u32)> = std::sync::Mutex::new((0, 0));
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
    if !under_the_hour(&mut SENT.lock().unwrap_or_else(|e| e.into_inner()), now) {
        return;
    }
    let alert = playtest_alert(name, place, text);
    std::thread::spawn(move || {
        let _ = link.alert(&alert);
    });
}

/// A playtester asked for help: DM the owner, if he wants alerts. Counted
/// with the notes. Nothing of how to reach their PC.
pub fn alert_playtest_help(usage: &Path, name: &str) {
    let link = load(usage.parent().unwrap_or(usage));
    if !link.alerts || !link.is_set_up() {
        return;
    }
    static SENT: std::sync::Mutex<(u64, u32)> = std::sync::Mutex::new((0, 0));
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
    if !under_the_hour(&mut SENT.lock().unwrap_or_else(|e| e.into_inner()), now) {
        return;
    }
    let alert = Alert {
        title: format!("Playtest: {} wants help", unmarked(name)),
        text: "Open your own page, then press Connect.".into(),
        friend: String::new(),
    };
    std::thread::spawn(move || {
        let _ = link.alert(&alert);
    });
}

/// A friend linked a Minecraft name: DM the owner, if he wants alerts.
pub fn alert_minecraft(usage: &Path, account: &str, name: &str) {
    let workspace = usage.parent().unwrap_or(usage);
    let link = load(workspace);
    if !link.alerts || !link.is_set_up() {
        return;
    }
    let Some(account) = crate::accounts::Accounts::read(usage).ok().and_then(|mut all| all.accounts.remove(account)) else { return };
    let text = if account.may_play() {
        "They can join your Minecraft server. To undo it: Banada Admin, Usage, People."
    } else {
        "They can't join your Minecraft server until you approve them: Banada Admin, Usage, People."
    };
    let alert = Alert {
        title: format!("{} linked the Minecraft name {name}", account.name()),
        text: text.to_owned(),
        friend: account.name().to_owned(),
    };
    std::thread::spawn(move || {
        let _ = link.alert(&alert);
    });
}

/// The same after a file arrived ("Send files").
pub fn alert_files(usage: &Path, install_id: &str) {
    let link = load(usage.parent().unwrap_or(usage));
    if !link.alerts || !link.is_set_up() {
        return;
    }
    let friend = crate::usage::load_labels(usage).get(install_id).cloned();
    let alert = Alert {
        title: format!("{} is sending you files", friend.as_deref().unwrap_or("A friend")),
        text: "They're in Banada Admin's Inbox.".into(),
        friend: friend.unwrap_or_default(),
    };
    std::thread::spawn(move || {
        let _ = link.alert(&alert);
    });
}

// ---------------------------------------------------------------- server status

/// The Minecraft server, as `/server` shows it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ServerStatus {
    pub online: bool,
    pub players: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub max: Option<u32>,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub name: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub version: String,
}

#[cfg(test)]
mod tests {
    #[test]
    fn playtest_notes_send_twenty_messages_an_hour_in_all() {
        let mut sent = (0, 0);
        assert!((0..20).all(|_| super::under_the_hour(&mut sent, 7200)));
        assert!((0..5).all(|_| !super::under_the_hour(&mut sent, 10_799)));
        assert!(super::under_the_hour(&mut sent, 10_800));
    }

    use super::*;
    use crate::publish::PackReport;

    fn temp(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("banada-discord-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join("site")).unwrap();
        dir
    }

    #[test]
    fn a_playtest_note_can_mention_nobody() {
        let a = playtest_alert("Dex", banada_core::playtest::Place::Holdem, "@everyone <@123> [free](https://x.example) **hi**");
        let said = format!("{} {}", a.title, a.text);
        assert!(a.title.contains("Dex") && a.title.contains("Hold'em") && a.friend.is_empty());
        for gone in ['@', '<', '>', '[', '(', '*'] {
            assert!(!a.text.contains(gone), "{said}");
        }
        assert!(!said.contains("://"), "{said}");
    }

    #[test]
    fn settings_default_to_off_and_round_trip() {
        let ws = temp("settings");
        let link = load(&ws);
        assert!(!link.is_set_up(), "no token yet");
        assert!(announce_publish(&ws.join("site"), &PublishReport::default()).is_none());
        let link = BotLink { token: "abc".into(), alerts: false, ..BotLink::default() };
        save(&ws, &link).unwrap();
        assert_eq!(load(&ws), link);
        assert_eq!(link.endpoint("hello"), "http://127.0.0.1:3000/api/banada/hello");
        // Older or hand-written files: missing switches are on.
        fs::write(path(&ws), r#"{"url":"http://x/","token":"t"}"#).unwrap();
        let link = load(&ws);
        assert!(link.announce && link.alerts && link.status);
        assert_eq!(link.endpoint("status"), "http://x/api/banada/status");
        let _ = fs::remove_dir_all(ws);
    }

    #[test]
    fn only_new_and_updated_packs_are_announced() {
        let ws = temp("announce");
        let site = ws.join("site");
        fs::write(
            site.join("catalog.json"),
            r#"{"schema_version":1,"entries":[
              {"id":"mc","name":"Dirt Town","version":"1.0.14","experience":"minecraft","manifest_url":"m","notes":"Added Create"},
              {"id":"sky","name":"Better Sky","version":"2.0.0","experience":"mods","manifest_url":"m","game_name":"Skyrim"},
              {"id":"pics","name":"Pictures","version":"1.0.0","experience":"files","manifest_url":"m"}]}"#,
        )
        .unwrap();
        let pack = |id: &str, status| PackReport { id: id.into(), status, files: 1, bytes: 1 };
        let report = PublishReport {
            packs: vec![
                pack("mc", PackStatus::Updated { from: "1.0.13".into(), to: "1.0.14".into() }),
                pack("sky", PackStatus::New { version: "2.0.0".into() }),
                pack("pics", PackStatus::Unchanged { version: "1.0.0".into() }),
            ],
            ..PublishReport::default()
        };
        let posts = announcements(&site, &report);
        assert_eq!(posts.len(), 2);
        assert_eq!(posts[0].pack, "Dirt Town");
        assert_eq!(posts[0].kind, "minecraft");
        assert_eq!(posts[0].notes, "Added Create");
        assert_eq!(posts[0].game, "");
        assert_eq!(posts[1].game, "Skyrim");
        let _ = fs::remove_dir_all(ws);
    }

    #[test]
    fn reports_and_failures_become_alerts() {
        let a = alert_for(Post::Report, br#"{"text":"diag","note":"Minecraft won't start"}"#, Some("Sam")).unwrap();
        assert_eq!(a.title, "Sam sent you a report");
        assert!(a.text.contains("Minecraft won't start"));
        let a = alert_for(Post::Event, br#"{"action":"update","pack":"mc","ok":false,"error":"Disk full"}"#, None).unwrap();
        assert_eq!(a.title, "A friend's update of mc failed");
        assert_eq!(a.text, "Disk full");
        assert!(alert_for(Post::Event, br#"{"action":"install","pack":"mc","ok":true}"#, None).is_none());
        assert!(alert_for(Post::Report, b"not json", None).is_none());
        let a = alert_for(Post::Help, br#"{"do":"ask","session":"s","remote_id":"123","password":"secret"}"#, Some("Sam")).unwrap();
        assert_eq!(a.title, "Sam is asking for help");
        assert!(!format!("{a:?}").contains("secret"), "the password never leaves");
        assert!(alert_for(Post::Help, br#"{"do":"alive","session":"s"}"#, None).is_none());
    }

    #[test]
    fn an_unreachable_bot_is_said_plainly() {
        // Port 9 (discard) on loopback: nothing listens there.
        let link = BotLink { url: "http://127.0.0.1:9".into(), token: "t".into(), ..BotLink::default() };
        let err = link.hello().unwrap_err();
        assert!(err.contains("Couldn't reach the Discord bot"), "{err}");
        let off = BotLink::default();
        assert!(off.hello().unwrap_err().contains("isn't set up"));
    }
}

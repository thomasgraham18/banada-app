//! Banada Bot's web panel, as the Bot page sees it: the calls and what came
//! back. `pages::bot` draws it.
//!
//! Everything goes through the panel's API (`banada_admin::botpanel`), each
//! call on its own thread; answers come back through one channel and are
//! looked at once a frame. The page draws from what has arrived and asks for
//! what is missing. A call that failed isn't repeated until "Try again", or
//! until the page or server shown changes.

pub mod overview;
pub mod roles;
pub mod settings;

use std::{
    collections::{HashMap, HashSet},
    sync::mpsc,
    time::{Duration, Instant},
};

use banada_admin::botpanel::{self, CallError, Panel};
use eframe::egui;
use serde_json::Value;

use crate::config;

/// How often the status (and the music) is asked for while the page shows.
const STATUS_EVERY: Duration = Duration::from_secs(5);

/// What an answer is for. One call per tag runs at a time.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Tag {
    /// The first call with a pasted link: saved only if it works.
    Connect,
    Status,
    Music,
    Updates,
    SetUpdates,
    /// (server, "roles" | "channels" | "emojis" | "commandpaths")
    Refs(String, &'static str),
    Board(String),
    BoardSave,
    BoardRun,
    Preview,
    Template,
    Job,
    Activity,
    Schema,
    /// (server, package)
    Package(String, String),
    /// A change to a settings section (its index).
    Write(usize),
    Level,
    OAuth(String),
    ScriptPreview(String),
    Members(String),
    BotSettings,
    SaveBotSettings,
    CommandList,
}

type Answer = Result<Value, CallError>;

/// Calls in flight, and which have failed.
struct Calls {
    tx: mpsc::Sender<(u32, Tag, Answer)>,
    rx: mpsc::Receiver<(u32, Tag, Answer)>,
    pending: HashSet<Tag>,
    failed: HashSet<Tag>,
    /// Goes up when the connection changes, so older answers are dropped.
    generation: u32,
}

impl Default for Calls {
    fn default() -> Self {
        let (tx, rx) = mpsc::channel();
        Calls { tx, rx, pending: HashSet::new(), failed: HashSet::new(), generation: 0 }
    }
}

/// What one server has, for the pickers.
#[derive(Default)]
pub struct Refs {
    pub roles: Option<Vec<Value>>,
    pub channels: Option<Vec<Value>>,
    pub emojis: Option<Vec<Value>>,
    pub paths: Option<Value>,
}

/// A server the bot is in.
#[derive(Clone)]
pub struct Guild {
    pub id: String,
    pub name: String,
}

#[derive(Default)]
pub struct BotUi {
    read: bool,
    /// Bot > Music's "Add a song".
    pub(crate) song: crate::pages::bot::Song,
    panel: Option<Panel>,
    /// A pasted link being tried.
    trying: Option<Panel>,
    pub(crate) link_box: String,
    calls: Calls,
    /// The last `/api/status`.
    pub(crate) status: Option<Value>,
    asked_status: Option<Instant>,
    /// Why the bot can't be used right now.
    pub(crate) down: Option<CallError>,
    /// The chosen server.
    pub(crate) guild: String,
    pub(crate) refs: HashMap<String, Refs>,
    /// The last thing to tell: (went well, words).
    pub(crate) said: Option<(bool, String)>,
    /// A question that is open, and the key of the one answered with yes.
    pub(crate) confirm: Option<Confirm>,
    pub(crate) confirmed: Option<String>,
    /// The pop-up that is open (`pages::bot::Pop`).
    pub(crate) pop: Option<crate::pages::bot::Pop>,
    pub(crate) overview: overview::State,
    pub(crate) roles: roles::State,
    pub(crate) settings: settings::State,
}

impl BotUi {
    /// See [`Panel::is_password`].
    pub fn is_panel_password(&self, typed: &str) -> bool {
        self.panel.as_ref().is_some_and(|p| p.is_password(typed))
    }

    /// Start a call unless the same one is already running.
    pub(crate) fn ask(&mut self, egui: &egui::Context, tag: Tag, method: &'static str, path: String, body: Option<Value>) {
        let Some(panel) = self.trying.clone().or_else(|| self.panel.clone()) else { return };
        if !self.calls.pending.insert(tag.clone()) {
            return;
        }
        self.calls.failed.remove(&tag);
        let (tx, egui, generation) = (self.calls.tx.clone(), egui.clone(), self.calls.generation);
        std::thread::spawn(move || {
            let answer = panel.call(method, &path, body.as_ref());
            let _ = tx.send((generation, tag, answer));
            egui.request_repaint();
        });
    }

    /// Fetch something the page needs: once, until it fails and is asked again.
    pub(crate) fn want(&mut self, egui: &egui::Context, tag: Tag, path: String) {
        if !self.calls.failed.contains(&tag) {
            self.ask(egui, tag, "GET", path, None);
        }
    }

    /// What the last tab had to say or ask doesn't follow to the next.
    pub fn leave_tab(&mut self) {
        self.calls.failed.clear();
        self.confirm = None;
        self.confirmed = None;
        self.pop = None;
        self.said = None;
    }

    pub(crate) fn busy(&self, tag: &Tag) -> bool {
        self.calls.pending.contains(tag)
    }

    /// Ask for the server's roles, channels and so on, as far as missing.
    pub(crate) fn want_refs(&mut self, egui: &egui::Context) {
        let g = self.guild.clone();
        if g.is_empty() {
            return;
        }
        let have = self.refs.entry(g.clone()).or_default();
        let missing = [
            (have.roles.is_none(), "roles", "roles"),
            (have.channels.is_none(), "channels", "channels?all=1"),
            (have.emojis.is_none(), "emojis", "emojis"),
            (have.paths.is_none(), "commandpaths", "commandpaths"),
        ];
        for (needed, what, path) in missing {
            if needed {
                self.want(egui, Tag::Refs(g.clone(), what), format!("/api/guilds/{g}/{path}"));
            }
        }
    }

    pub fn guilds(&self) -> Vec<Guild> {
        self.status
            .as_ref()
            .and_then(|s| s["guilds"].as_array())
            .map(|list| list.iter().map(|g| Guild { id: text(&g["id"]), name: text(&g["name"]) }).collect())
            .unwrap_or_default()
    }

    /// Forget everything that came from the bot.
    fn reset(&mut self) {
        self.calls.generation += 1;
        self.calls.pending.clear();
        self.calls.failed.clear();
        self.status = None;
        self.asked_status = None;
        self.down = None;
        self.guild.clear();
        self.refs.clear();
        self.confirm = None;
        self.overview = Default::default();
        self.roles = Default::default();
        self.settings = Default::default();
        self.pop = None;
        self.confirmed = None;
    }

    fn receive(&mut self, egui: &egui::Context) {
        while let Ok((generation, tag, answer)) = self.calls.rx.try_recv() {
            if generation != self.calls.generation {
                continue;
            }
            self.calls.pending.remove(&tag);
            if answer.is_err() {
                self.calls.failed.insert(tag.clone());
            }
            self.answered(egui, tag, answer);
        }
    }

    fn answered(&mut self, egui: &egui::Context, tag: Tag, answer: Answer) {
        if tag == Tag::Connect {
            let trying = self.trying.take();
            match (answer, trying) {
                (Ok(status), Some(panel)) => {
                    match config::dir().ok_or_else(|| std::io::Error::other("no settings folder")).and_then(|d| botpanel::save(&d, &panel)) {
                        Ok(()) => self.said = Some((true, "Connected.".into())),
                        Err(e) => self.said = Some((false, format!("Connected, but it couldn't be saved: {e}"))),
                    }
                    self.reset();
                    self.panel = Some(panel);
                    self.link_box.clear();
                    self.take_status(status);
                }
                (Err(why), _) => self.said = Some((false, why.to_string())),
                (Ok(_), None) => {}
            }
            return;
        }
        let answer = match answer {
            Ok(v) => v,
            Err(why) => {
                match why {
                    CallError::Offline | CallError::Refused => self.down = Some(why),
                    // An older bot has no channel route; the page says so there.
                    CallError::TooOld if tag == Tag::Updates => {}
                    why => self.said = Some((false, why.to_string())),
                }
                return;
            }
        };
        match tag {
            Tag::Status | Tag::Music => {
                if tag == Tag::Status {
                    self.take_status(answer);
                } else {
                    self.asked_status = None;
                }
            }
            Tag::Refs(g, what) => {
                let refs = self.refs.entry(g).or_default();
                let list = || answer.as_array().cloned().unwrap_or_default();
                match what {
                    "roles" => refs.roles = Some(list()),
                    "channels" => refs.channels = Some(list()),
                    "emojis" => refs.emojis = Some(list()),
                    _ => refs.paths = Some(answer),
                }
            }
            Tag::Updates | Tag::SetUpdates => overview::answered(self, tag, answer),
            Tag::Board(_) | Tag::BoardSave | Tag::BoardRun | Tag::Preview | Tag::Template | Tag::Job | Tag::Activity => {
                roles::answered(self, egui, tag, answer)
            }
            Tag::Connect => {}
            _ => settings::answered(self, tag, answer),
        }
    }

    fn take_status(&mut self, status: Value) {
        self.down = None;
        self.status = Some(status);
        let guilds = self.guilds();
        if !guilds.iter().any(|g| g.id == self.guild) {
            self.guild = guilds.first().map(|g| g.id.clone()).unwrap_or_default();
        }
    }

    /// A button that asks first: `clicked` opens the question, and this is
    /// `true` once it was answered with yes.
    pub(crate) fn sure(&mut self, key: &str, clicked: bool, title: &str, words: &str, yes: &str) -> bool {
        if clicked {
            self.confirm = Some(Confirm { key: key.to_owned(), title: title.to_owned(), words: words.to_owned(), yes: yes.to_owned() });
        }
        if self.confirmed.as_deref() == Some(key) {
            self.confirmed = None;
            return true;
        }
        false
    }

    /// Forget the password and everything that came with it.
    pub(crate) fn disconnect(&mut self) {
        match config::dir().map(|d| botpanel::forget(&d)) {
            Some(Err(e)) => self.said = Some((false, format!("Couldn't forget the password: {e}"))),
            _ => {
                self.reset();
                self.panel = None;
                self.said = Some((true, "Disconnected. The password is gone from this PC's settings.".into()));
            }
        }
    }

    /// Try the pasted link. It is kept only once the bot has answered to it.
    pub(crate) fn connect(&mut self, egui: &egui::Context) {
        if self.busy(&Tag::Connect) || self.link_box.trim().is_empty() {
            return;
        }
        match Panel::from_link(&self.link_box) {
            Ok(panel) => {
                self.said = None;
                self.trying = Some(panel);
                self.ask(egui, Tag::Connect, "GET", "/api/status".into(), None);
            }
            Err(why) => self.said = Some((false, why)),
        }
    }

    pub(crate) fn try_again(&mut self, egui: &egui::Context) {
        self.calls.failed.clear();
        self.asked_status = Some(Instant::now());
        self.ask(egui, Tag::Status, "GET", "/api/status".into(), None);
    }

    /// Did the last call for `tag` fail? Nothing repeats it until `forget_failures`.
    pub(crate) fn failed(&self, tag: &Tag) -> bool {
        self.calls.failed.contains(tag)
    }

    pub(crate) fn forget_failures(&mut self) {
        self.calls.failed.clear();
    }

    /// Where the web panel is (without the password).
    pub(crate) fn web_url(&self) -> Option<String> {
        self.panel.as_ref().map(Panel::web_url)
    }

    pub(crate) fn connected(&self) -> bool {
        self.panel.is_some()
    }
}

/// A question waiting for its answer (the page draws it).
pub(crate) struct Confirm {
    pub key: String,
    pub title: String,
    pub words: String,
    pub yes: String,
}

/// Read the saved connection once, take in what has arrived and keep the
/// status fresh. Called while the Bot page shows.
pub(crate) fn pump(bot: &mut BotUi, egui: &egui::Context) {
    if !bot.read {
        bot.read = true;
        bot.panel = config::dir().and_then(|d| botpanel::load(&d));
    }
    bot.receive(egui);
    if bot.panel.is_some() && bot.trying.is_none() {
        // While it is down, only "Try again" asks.
        if bot.down.is_none() && bot.asked_status.is_none_or(|t| t.elapsed() >= STATUS_EVERY) {
            bot.asked_status = Some(Instant::now());
            bot.ask(egui, Tag::Status, "GET", "/api/status".into(), None);
        }
        egui.request_repaint_after(STATUS_EVERY);
    }
}

/// A JSON string or number as words.
pub fn text(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        Value::Null => String::new(),
        other => other.to_string(),
    }
}

/// Channels of one kind ("text", "voice", "category") as choices.
pub fn channel_choices(refs: Option<&Refs>, kind: &str) -> Vec<(String, String)> {
    let hash = if kind == "category" { "" } else { "#" };
    refs.and_then(|r| r.channels.as_ref())
        .map(|list| {
            list.iter()
                .filter(|c| c["kind"] == kind)
                .map(|c| (text(&c["id"]), format!("{hash}{}", text(&c["name"]))))
                .collect()
        })
        .unwrap_or_default()
}

/// Roles members can be given (not the ones Discord manages).
pub fn role_choices(refs: Option<&Refs>) -> Vec<(String, String)> {
    refs.and_then(|r| r.roles.as_ref())
        .map(|list| list.iter().filter(|r| r["managed"] != true).map(|r| (text(&r["id"]), text(&r["name"]))).collect())
        .unwrap_or_default()
}


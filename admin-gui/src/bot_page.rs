//! The Bot page: Banada Bot's web panel, inside Admin. Overview (music and
//! what the bot posts), Role menus and the per-server Settings.
//!
//! Everything goes through the panel's API (`banada_admin::botpanel`), each
//! call on its own thread; answers come back through one channel and are
//! looked at once a frame. The page draws from what has arrived and asks for
//! what is missing. A call that failed isn't repeated until "Try again", or
//! until the page or server shown changes.

mod overview;
mod roles;
mod settings;

use std::{
    collections::{HashMap, HashSet},
    sync::mpsc,
    time::{Duration, Instant},
};

use banada_admin::botpanel::{self, CallError, Panel};
use banada_ui as kit;
use eframe::egui::{self, Margin, RichText};
use serde_json::Value;

use crate::{
    app::{chrome, App, Screen},
    config,
    theme::*,
};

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

#[derive(Default, Clone, Copy, PartialEq, Eq)]
enum Tab {
    #[default]
    Overview,
    Roles,
    Settings,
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
    panel: Option<Panel>,
    /// A pasted link being tried.
    trying: Option<Panel>,
    link_box: String,
    calls: Calls,
    tab: Tab,
    /// The last `/api/status`.
    status: Option<Value>,
    asked_status: Option<Instant>,
    /// Why the bot can't be used right now.
    down: Option<CallError>,
    /// The chosen server.
    guild: String,
    refs: HashMap<String, Refs>,
    /// The last thing to tell: (went well, words).
    said: Option<(bool, String)>,
    /// A button waiting for a second press ("Really remove?").
    confirm: Option<String>,
    overview: overview::State,
    roles: roles::State,
    settings: settings::State,
}

impl BotUi {
    /// See [`Panel::is_password`].
    pub fn is_panel_password(&self, typed: &str) -> bool {
        self.panel.as_ref().is_some_and(|p| p.is_password(typed))
    }

    /// Start a call unless the same one is already running.
    fn ask(&mut self, egui: &egui::Context, tag: Tag, method: &'static str, path: String, body: Option<Value>) {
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
    fn want(&mut self, egui: &egui::Context, tag: Tag, path: String) {
        if !self.calls.failed.contains(&tag) {
            self.ask(egui, tag, "GET", path, None);
        }
    }

    fn busy(&self, tag: &Tag) -> bool {
        self.calls.pending.contains(tag)
    }

    /// Ask for the server's roles, channels and so on, as far as missing.
    fn want_refs(&mut self, egui: &egui::Context) {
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

    /// A button that asks twice. `true` on the second press.
    fn sure(&mut self, ui: &mut egui::Ui, key: &str, label: &str, enabled: bool) -> bool {
        let asked = self.confirm.as_deref() == Some(key);
        let shown = if asked { format!("Really {}?", label.to_lowercase()) } else { label.to_owned() };
        if !kit::small_button(ui, &shown, enabled) {
            return false;
        }
        self.confirm = (!asked).then(|| key.to_owned());
        asked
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

/// A dropdown over (value, label) pairs, sized to `width`. `true` on a change.
pub fn pick(ui: &mut egui::Ui, id: impl std::hash::Hash + std::fmt::Debug, value: &mut String, choices: &[(String, String)], width: f32) -> bool {
    let shown = choices
        .iter()
        .find(|(v, _)| v == value)
        .map(|(_, l)| l.clone())
        .unwrap_or_else(|| if value.is_empty() { "Choose…".into() } else { value.clone() });
    let mut changed = false;
    egui::ComboBox::from_id_salt(id).width(width).selected_text(shown).show_ui(ui, |ui| {
        for (v, label) in choices {
            if ui.selectable_label(value == v, label).clicked() && value != v {
                v.clone_into(value);
                changed = true;
            }
        }
    });
    changed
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

/// A multi-line box filling the row.
pub fn text_box(ui: &mut egui::Ui, value: &mut String, rows: usize) -> egui::Response {
    let width = ui.available_width();
    ui.add(egui::TextEdit::multiline(value).desired_width(width).desired_rows(rows).margin(Margin::symmetric(14, 9)))
}

pub fn draw(app: &mut App, ui: &mut egui::Ui) {
    chrome(ui, app, Screen::Bot);
    let egui = ui.ctx().clone();
    let bot = &mut app.bot;
    if !bot.read {
        bot.read = true;
        bot.panel = config::dir().and_then(|d| botpanel::load(&d));
    }
    bot.receive(&egui);
    if bot.panel.is_some() && bot.trying.is_none() {
        // While it is down, only "Try again" asks.
        if bot.down.is_none() && bot.asked_status.is_none_or(|t| t.elapsed() >= STATUS_EVERY) {
            bot.asked_status = Some(Instant::now());
            bot.ask(&egui, Tag::Status, "GET", "/api/status".into(), None);
        }
        egui.request_repaint_after(STATUS_EVERY);
    }

    egui::CentralPanel::default()
        .frame(egui::Frame::new().fill(BG).inner_margin(Margin { left: 32, right: 32, top: 24, bottom: 12 }))
        .show(ui, |ui| {
            header(app, ui);
            egui::ScrollArea::vertical().id_salt("bot").auto_shrink([false, false]).show(ui, |ui| {
                // Clear of the scroll bar.
                ui.set_max_width((ui.available_width() - 12.0).min(1100.0));
                body(app, ui);
            });
        });
}

/// The title, the three tabs and whether the bot is there.
fn header(app: &mut App, ui: &mut egui::Ui) {
    ui.horizontal_wrapped(|ui| {
        kit::heading(ui, "Bot");
        ui.add_space(16.0);
        let bot = &mut app.bot;
        if bot.panel.is_some() {
            let chosen = bot.tab as usize;
            if let Some(i) = kit::segmented(ui, ["Overview", "Role menus", "Settings"], chosen, [ACCENT; 3], true) {
                bot.tab = [Tab::Overview, Tab::Roles, Tab::Settings][i];
                bot.calls.failed.clear();
                bot.confirm = None;
                bot.said = None;
            }
            ui.add_space(16.0);
            let (color, words) = match (&bot.down, &bot.status) {
                (Some(_), _) => (kit::pal::amber(), "Not connected".to_owned()),
                (None, Some(s)) if s["ready"] == true => {
                    // The uptime is left out where it would wrap.
                    let up = if ui.available_width() > 200.0 { format!(" · up {}", uptime(&s["uptimeMs"])) } else { String::new() };
                    (kit::pal::mint(), format!("Online{up}"))
                }
                (None, Some(_)) => (kit::pal::amber(), "The bot is starting".to_owned()),
                (None, None) => (kit::pal::muted(), "Asking the bot…".to_owned()),
            };
            kit::dot(ui, color, 8.0);
            let tag = bot.status.as_ref().map(|s| text(&s["user"]["tag"])).unwrap_or_default();
            ui.label(RichText::new(words).color(kit::pal::text_body())).on_hover_text(tag);
        }
    });
    ui.add_space(12.0);
}

fn uptime(ms: &Value) -> String {
    let s = ms.as_u64().unwrap_or(0) / 1000;
    let (d, h, m) = (s / 86_400, s % 86_400 / 3600, s % 3600 / 60);
    if d > 0 {
        format!("{d} d {h} h")
    } else {
        format!("{h} h {m} min")
    }
}

fn body(app: &mut App, ui: &mut egui::Ui) {
    let egui = ui.ctx().clone();
    if let Some((ok, words)) = app.bot.said.clone() {
        ui.label(RichText::new(words).color(if ok { kit::pal::mint() } else { kit::pal::error() }));
        ui.add_space(8.0);
    }
    if app.bot.panel.is_none() {
        connect_card(&mut app.bot, ui);
        ui.add_space(12.0);
        // The link token settings work without the panel.
        crate::discord_card::draw(app, ui);
        return;
    }
    if let Some(why) = app.bot.down.clone() {
        kit::card(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                kit::dot(ui, kit::pal::amber(), 8.0);
                ui.label(RichText::new(why.to_string()).color(kit::pal::amber()));
            });
            ui.add_space(6.0);
            if outline_button(ui, "Try again", !app.bot.busy(&Tag::Status)) {
                app.bot.calls.failed.clear();
                app.bot.asked_status = Some(Instant::now());
                app.bot.ask(&egui, Tag::Status, "GET", "/api/status".into(), None);
            }
        });
        ui.add_space(12.0);
        if why == CallError::Refused {
            connect_card(&mut app.bot, ui);
            ui.add_space(12.0);
        }
        crate::discord_card::draw(app, ui);
        return;
    }
    if app.bot.status.is_none() {
        ui.spinner();
        return;
    }
    match app.bot.tab {
        Tab::Overview => overview::draw(app, ui),
        Tab::Roles => roles::draw(&mut app.bot, ui),
        Tab::Settings => settings::draw(&mut app.bot, ui),
    }
}

fn connect_card(bot: &mut BotUi, ui: &mut egui::Ui) {
    let egui = ui.ctx().clone();
    kit::card(ui, |ui| {
        ui.label(RichText::new("Connect Admin to the bot").font(bold(16.0)).color(kit::pal::text()));
        ui.label(
            RichText::new(
                "You do this once. The bot prints a panel link when it starts (docker compose logs banadabot, the line \
                 with \"Web panel\"). Paste it here.",
            )
            .color(kit::pal::text_body()),
        );
        ui.add_space(8.0);
        let label = field_label(ui, "Panel link");
        let width = ui.available_width();
        let entered = ui
            .add(
                egui::TextEdit::singleline(&mut bot.link_box)
                    .password(true)
                    .hint_text("http://127.0.0.1:3000/#token=…")
                    .desired_width(width)
                    .margin(Margin::symmetric(14, 11)),
            )
            .labelled_by(label.id)
            .lost_focus()
            && ui.input(|i| i.key_pressed(egui::Key::Enter));
        ui.add_space(8.0);
        let busy = bot.busy(&Tag::Connect);
        if (primary_button(ui, "Connect", !busy && !bot.link_box.trim().is_empty()) || entered) && !busy {
            match Panel::from_link(&bot.link_box) {
                Ok(panel) => {
                    bot.said = None;
                    bot.trying = Some(panel);
                    bot.ask(&egui, Tag::Connect, "GET", "/api/status".into(), None);
                }
                Err(why) => bot.said = Some((false, why)),
            }
        }
        ui.add_space(6.0);
        ui.label(
            RichText::new("The password is stored encrypted on this PC and only ever sent to this PC.").color(kit::pal::muted()),
        );
    });
}

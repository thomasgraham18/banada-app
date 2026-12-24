//! Bot: Banada Bot in Discord. The calls and their answers are in
//! `bot_page`; here they are drawn.

use banada_ui::tip::Tip as _;
use banada_admin::botpanel::CallError;
use banada_ui::{
    panes::{self, Page, Place, CY, ER, MI, MUT},
    sticker::Sticker,
};
use eframe::egui;
use serde_json::Value;

use crate::{
    app::{App, Screen},
    bot_page::{self, text},
};

mod botwide;
mod connect;
mod fields;
mod link;
mod music;
mod popups;
mod posts;
mod roles;
mod roles_group;
mod roles_side;
mod sections;
mod settings;
mod song;

pub use popups::Pop;
pub use song::Song;

#[derive(Clone, Copy, PartialEq, Eq, Default)]
pub enum BotTab {
    #[default]
    Music,
    Posts,
    Roles,
    Settings,
}

impl BotTab {
    pub const ALL: [BotTab; 4] = [BotTab::Music, BotTab::Posts, BotTab::Roles, BotTab::Settings];
}

pub fn draw(app: &mut App, ui: &mut egui::Ui) {
    let egui = ui.ctx().clone();
    bot_page::pump(&mut app.bot, &egui);
    let id = ["bot-music", "bot-posts", "bot-roles", "bot-settings"][app.bot_tab as usize];
    panes::page(ui, id, |ui, p| {
        bar(app, ui, p);
        if !app.bot.connected() || app.bot.down.is_some() {
            connect::draw(app, ui, p);
        } else if app.bot.status.is_none() {
            panes::loading(ui, p.k, "Asking the bot\u{2026}");
        } else {
            match app.bot_tab {
                BotTab::Music => music::draw(app, ui, p),
                BotTab::Posts => posts::draw(app, ui, p),
                BotTab::Roles => roles::draw(app, ui, p),
                BotTab::Settings => settings::draw(app, ui, p),
            }
        }
    });
    popups::draw(app, &egui);
    // While connected, what was done shows at the foot; before that, beside
    // the link box.
    if app.bot.connected() && app.bot.down.is_none() {
        if let Some((ok, words)) = app.bot.said.take() {
            app.toast.say(words, !ok);
        }
    }
}

/// The tabs, with whether the bot is there at the right.
fn bar(app: &mut App, ui: &mut egui::Ui, p: Page) {
    let places = [
        Place::new("Music", Sticker::Bandstand),
        Place::new("Posts", Sticker::Mailbox),
        Place::new("Role menus", Sticker::FlagMint),
        Place::new("Settings", Sticker::Plinth),
    ];
    let chosen = app.bot_tab as usize;
    let mut picked = None;
    let k = p.k;
    let bot = &app.bot;
    let (color, words) = match (&bot.down, &bot.status) {
        _ if !bot.connected() => (ER, "Not connected".to_owned()),
        (Some(CallError::Refused), _) => (ER, "Password not accepted".to_owned()),
        (Some(_), _) => (ER, "Not connected".to_owned()),
        (None, Some(s)) if s["ready"] == true => (MI, format!("Up {}", uptime(&s["uptimeMs"]))),
        (None, Some(_)) => (panes::AM, "The bot is starting".to_owned()),
        (None, None) => (MUT, "Asking the bot\u{2026}".to_owned()),
    };
    let tag = bot.status.as_ref().map(|s| text(&s["user"]["tag"])).unwrap_or_default();
    let url = bot.web_url().filter(|_| bot.down.is_none());
    panes::bar(
        ui,
        p,
        |ui| picked = panes::places(ui, p, &places, chosen),
        |ui| {
            let status = panes::st(ui, k, color, &words);
            if !tag.is_empty() {
                status.tip(tag);
            }
            if let Some(url) = url {
                if panes::lk_in(ui, k, CY, "Open the web panel").clicked() {
                    open_panel(&url);
                }
            }
        },
    );
    if let Some(i) = picked {
        app.go_to(Screen::Bot, super::Tab::Bot(BotTab::ALL[i]));
    }
}

/// Without the password: it must not reach a command line. The browser
/// remembers it from the bot's own link.
fn open_panel(url: &str) {
    let _ = std::process::Command::new("explorer.exe").arg(url).spawn();
}

fn uptime(ms: &Value) -> String {
    let s = ms.as_u64().unwrap_or(0) / 1000;
    let (d, h, m) = (s / 86_400, s % 86_400 / 3600, s % 3600 / 60);
    match () {
        _ if d > 0 => banada_ui::plural(d as usize, "day"),
        _ if h > 0 => format!("{h} h {m} min"),
        _ => format!("{m} min"),
    }
}

/// A drop-down over (value, label) pairs. A value the list doesn't have stays
/// in it as it is. `true` on a change.
fn choose(ui: &mut egui::Ui, k: panes::K, label: &str, value: &mut String, choices: &[(String, String)]) -> bool {
    let mut names: Vec<String> = choices.iter().map(|c| c.1.clone()).collect();
    let chosen = match choices.iter().position(|c| c.0 == *value) {
        Some(i) => i,
        None => {
            names.push(if value.is_empty() { "Choose\u{2026}".to_owned() } else { value.clone() });
            names.len() - 1
        }
    };
    match panes::pick(ui, k, label, &names, chosen).and_then(|i| choices.get(i)) {
        Some((v, _)) if v != value => {
            v.clone_into(value);
            true
        }
        _ => false,
    }
}

/// The server picker of a tab, when the bot is in several. `true` on a change.
fn server_pick(app: &mut App, ui: &mut egui::Ui, k: panes::K) -> bool {
    let guilds = app.bot.guilds();
    if guilds.len() < 2 {
        return false;
    }
    let choices: Vec<_> = guilds.iter().map(|g| (g.id.clone(), g.name.clone())).collect();
    let changed = choose(ui, k, "Server", &mut app.bot.guild, &choices);
    if changed {
        app.bot.forget_failures();
    }
    changed
}

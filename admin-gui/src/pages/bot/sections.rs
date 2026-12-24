//! The settings sections that aren't a form: lists, read-only views, command
//! levels and Discord's command menu.

use banada_ui::panes::{self, Btn, Row, CY};
use eframe::egui;
use serde_json::{json, Value};

use super::{choose, fields, open_panel};
use crate::{
    app::App,
    bot_page::{
        settings::{self, ROWS},
        text, BotUi, Tag,
    },
};

pub fn panel_path(bot: &BotUi, page: &str, i: usize) -> String {
    format!("/api/guilds/{}/panel/{page}/{i}", bot.guild)
}

/// A list's or view's rows: the first column as the name, the rest under it.
/// Returns (the row to edit, the key of the row to remove).
#[allow(clippy::too_many_arguments)] // one list, drawn for two kinds of section
fn rows(app: &mut App, ui: &mut egui::Ui, k: panes::K, key: &str, columns: &[(String, String, String)], data: &Value, edit: bool, remove: bool) -> (Option<Value>, Option<Value>) {
    let empty = Vec::new();
    let rows = data["rows"].as_array().unwrap_or(&empty);
    let (mut to_edit, mut to_remove) = (None, None);
    if rows.is_empty() {
        panes::fade(ui, k, "Nothing here yet.");
    }
    for (n, row) in rows.iter().take(ROWS).enumerate() {
        let mut cells = columns.iter().map(|(col, label, kind)| (label, settings::cell(&row[col], kind, &data["labels"])));
        let name = cells.next().map(|c| c.1).unwrap_or_default();
        let sub = cells.map(|(label, value)| format!("{label}: {value}")).collect::<Vec<_>>().join("  \u{b7}  ");
        let mut pressed = false;
        ui.push_id(n, |ui| {
            Row::new(&name).sub(&sub).thin().show_with(ui, k, |ui| {
                if edit && panes::btn(ui, k, Btn::Quiet, "Edit").clicked() {
                    to_edit = Some(row.clone());
                }
                pressed = remove && panes::btn(ui, k, Btn::Quiet, "Remove").clicked();
            });
        });
        let id = format!("row-{key}-{}", row["_key"]);
        if remove && app.bot.sure(&id, pressed, "Remove this one?", &format!("\u{201c}{name}\u{201d} is removed from the bot's settings."), "Remove it") {
            to_remove = Some(row["_key"].clone());
        }
    }
    if rows.len() > ROWS {
        panes::fade(ui, k, &format!("And {} more, in the web panel.", rows.len() - ROWS));
    }
    (to_edit, to_remove)
}

fn delete(app: &mut App, egui: &egui::Context, page: &str, i: usize, key: Value) {
    let path = format!("{}/delete", panel_path(&app.bot, page, i));
    app.bot.ask(egui, Tag::Write(i), "POST", path, Some(json!({ "key": key })));
}

pub fn list(app: &mut App, ui: &mut egui::Ui, k: panes::K, page: &str, i: usize, section: &Value, data: &Value) {
    let egui = ui.ctx().clone();
    let fields = settings::fields(section);
    let columns: Vec<_> = fields.iter().map(|f| (text(&f["name"]), text(&f["label"]), text(&f["type"]))).collect();
    let (edit, remove) = rows(app, ui, k, &format!("{page}-{i}"), &columns, data, true, true);
    if let Some(row) = edit {
        app.bot.settings.forms.insert(i, settings::form_from(&fields, &row));
        app.bot.settings.dirty.insert(i);
    }
    if let Some(key) = remove {
        delete(app, &egui, page, i, key);
    }
    let store = egui::Id::unique(("bot-add", page, i));
    let open = app.bot.settings.dirty.contains(&i) || ui.data(|d| d.get_temp(store)).unwrap_or(false);
    if !open {
        panes::bt(ui, k, |ui| {
            if panes::btn(ui, k, Btn::Line(CY), "Add one").clicked() {
                ui.data_mut(|d| d.insert_temp(store, true));
            }
        });
        return;
    }
    let form = fields::inputs(app, ui, k, i, &fields, &Value::Null);
    let busy = app.bot.busy(&Tag::Write(i));
    panes::bt(ui, k, |ui| {
        if panes::btn(ui, k, if busy { Btn::Off } else { Btn::Line(CY) }, "Add / update").clicked() {
            let path = format!("{}/rows", panel_path(&app.bot, page, i));
            let body = json!({ "values": settings::to_send(&fields, &form) });
            app.bot.ask(&egui, Tag::Write(i), "POST", path, Some(body));
        }
        if panes::btn(ui, k, Btn::Quiet, "Clear").clicked() {
            app.bot.settings.dirty.remove(&i);
            app.bot.settings.forms.remove(&i);
            ui.data_mut(|d| d.remove::<bool>(store));
        }
    });
}

pub fn view(app: &mut App, ui: &mut egui::Ui, k: panes::K, page: &str, i: usize, section: &Value, data: &Value) {
    let egui = ui.ctx().clone();
    let columns: Vec<_> = section["columns"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|c| (text(&c["col"]), text(&c["label"]), text(&c["type"])))
        .collect();
    let removable = section["removable"] == true;
    let (_, remove) = rows(app, ui, k, &format!("{page}-{i}"), &columns, data, false, removable);
    if let Some(key) = remove {
        delete(app, &egui, page, i, key);
    }
}

fn level_name(level: &str) -> &str {
    match level {
        "member" => "Members",
        "mod" => "Moderators",
        "admin" => "Admins",
        "owner" => "Only you",
        "mixed" => "Mixed",
        other => other,
    }
}

/// Who may run one command; "" keeps the default.
fn level_pick(app: &mut App, ui: &mut egui::Ui, k: panes::K, path: &str, level: &Value, default: &Value) {
    let egui = ui.ctx().clone();
    let mut value = text(level);
    let mut choices = vec![(String::new(), format!("Default ({})", level_name(&text(default))))];
    choices.extend(["member", "mod", "admin", "owner"].map(|l| (l.to_owned(), level_name(l).to_owned())));
    if choose(ui, k, "", &mut value, &choices) {
        let body = json!({ "command": path, "level": value });
        app.bot.ask(&egui, Tag::Level, "PUT", format!("/api/guilds/{}/command-levels", app.bot.guild), Some(body));
    }
}

pub fn levels(app: &mut App, ui: &mut egui::Ui, k: panes::K, data: &Value) {
    panes::input(ui, k, &mut app.bot.settings.filter, panes::Field { hint: "Find a command", ..Default::default() });
    let filter = app.bot.settings.filter.trim().trim_start_matches('/').to_lowercase();
    for command in data["commands"].as_array().into_iter().flatten() {
        let name = text(&command["name"]);
        if !name.contains(&filter) {
            continue;
        }
        let subs = command["subs"].as_array().cloned().unwrap_or_default();
        let store = egui::Id::unique(("bot-subs", &name));
        let open: bool = ui.data(|d| d.get_temp(store)).unwrap_or(false);
        let (title, about) = (format!("/{name}"), text(&command["description"]));
        ui.push_id(&name, |ui| {
            Row::new(&title).sub(&about).thin().show_with(ui, k, |ui| {
                if !subs.is_empty() {
                    let words = banada_ui::plural(subs.len(), "subcommand");
                    if panes::lk(ui, k, &words).clicked() {
                        ui.data_mut(|d| d.insert_temp(store, !open));
                    }
                }
                level_pick(app, ui, k, &name, &command["override"], &command["default"]);
            });
            if open {
                for sub in &subs {
                    let path = text(&sub["path"]);
                    let title = format!("/{path}");
                    ui.push_id(&path, |ui| {
                        Row::new(&title).thin().indent(1).show_with(ui, k, |ui| level_pick(app, ui, k, &path, &sub["override"], &sub["default"]));
                    });
                }
            }
        });
    }
}

/// Connecting Discord's command menu needs a browser: it stays in the web panel.
pub fn oauth(app: &mut App, ui: &mut egui::Ui, k: panes::K) {
    let egui = ui.ctx().clone();
    let guild = app.bot.guild.clone();
    if !app.bot.settings.oauth.contains_key(&guild) {
        app.bot.want(&egui, Tag::OAuth(guild.clone()), format!("/api/guilds/{guild}/oauth"));
    }
    let words = match app.bot.settings.oauth.get(&guild) {
        Some(state) if state["connected"] == true => format!("Connected as {}", text(&state["user"])),
        Some(_) => "Not connected".to_owned(),
        None => "Asking the bot\u{2026}".to_owned(),
    };
    Row::new(&words).sub("Set this up in the web panel (Server, Permissions)").thin().show_with(ui, k, |ui| {
        if panes::btn(ui, k, Btn::Quiet, "Open the web panel").clicked() {
            if let Some(url) = app.bot.web_url() {
                open_panel(&url);
            }
        }
    });
}

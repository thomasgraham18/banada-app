//! Bot > Settings: the per-server feature settings, drawn from what the bot
//! says it has (`GET /api/panel/schema`, `web/panelSchema.js`), so a new
//! setting in the bot shows up here without a new Admin. Values are edited as
//! words; the bot checks and converts them, as it does for its web panel.

use std::collections::{HashMap, HashSet};

use banada_ui::{self as kit, neon};
use eframe::egui::{self, RichText};
use serde_json::{json, Map, Value};

use super::{channel_choices, pick, role_choices, text, text_box, BotUi, Refs, Tag};
use crate::{layout, theme::*};

/// The pages shown straight away, with their names here. The rest (and any the
/// bot adds later) are under "More".
const PAGES: [(&str, &str); 9] = [
    ("config", "Welcome and sticky"),
    ("autorole", "Auto roles"),
    ("levels", "Levels"),
    ("starboard", "Starboard"),
    ("voicemaster", "Voice channels"),
    ("giveaways", "Giveaways"),
    ("server-admin", "Moderation and logs"),
    ("permissions", "Permissions"),
    ("bot", "Music and bot"),
];
/// Rows of a list shown at once.
const ROWS: usize = 40;

type Form = HashMap<String, String>;

#[derive(Default)]
pub struct State {
    schema: Option<Vec<Value>>,
    page: String,
    /// The server and page `sections` belong to.
    shown: Option<(String, String)>,
    sections: Vec<Value>,
    /// Ask again (something was changed).
    stale: bool,
    /// What is being typed, per section.
    forms: HashMap<usize, Form>,
    /// Sections edited since they were read.
    dirty: HashSet<usize>,
    /// Script previews, by section and field.
    previews: HashMap<String, Value>,
    /// Member search answers, by what was typed.
    members: HashMap<String, Vec<Value>>,
    oauth: HashMap<String, Value>,
    filter: String,
    /// The bot-wide settings being edited, and as saved.
    bot: Option<(Value, Value)>,
}

pub(super) fn answered(bot: &mut BotUi, tag: Tag, answer: Value) {
    let guild = bot.guild.clone();
    let s = &mut bot.settings;
    match tag {
        Tag::Schema => s.schema = answer.as_array().cloned(),
        Tag::Package(g, page) if g == guild && page == s.page => {
            let key = (g, page);
            if s.shown.as_ref() != Some(&key) {
                s.forms.clear();
                s.dirty.clear();
                s.previews.clear();
            }
            s.shown = Some(key);
            s.stale = false;
            s.sections = answer["sections"].as_array().cloned().unwrap_or_default();
            // Fresh values everywhere nothing is half typed.
            s.forms.retain(|i, _| s.dirty.contains(i));
        }
        Tag::Write(i) => {
            s.dirty.remove(&i);
            s.forms.remove(&i);
            s.stale = true;
            bot.said = Some(match answer["warning"].as_str() {
                Some(warning) => (false, warning.to_owned()),
                None => (true, "Saved.".into()),
            });
        }
        Tag::Level => {
            s.stale = true;
            bot.said = Some((true, "Saved.".into()));
        }
        Tag::OAuth(g) => {
            s.oauth.insert(g, answer);
        }
        Tag::ScriptPreview(key) => {
            s.previews.insert(key, answer);
        }
        Tag::Members(q) => {
            s.members.insert(q, answer.as_array().cloned().unwrap_or_default());
        }
        Tag::BotSettings | Tag::SaveBotSettings => {
            s.bot = Some((answer.clone(), answer));
            if tag == Tag::SaveBotSettings {
                bot.said = Some((true, "Saved and applied.".into()));
            }
        }
        Tag::CommandList => bot.said = Some((true, "Command list posted.".into())),
        _ => {}
    }
}

fn label_of(schema: &Value) -> String {
    let id = text(&schema["id"]);
    PAGES.iter().find(|(p, _)| *p == id).map_or_else(|| text(&schema["title"]), |(_, l)| (*l).to_owned())
}

pub(super) fn draw(bot: &mut BotUi, ui: &mut egui::Ui) {
    let egui = ui.ctx().clone();
    let guilds = bot.guilds();
    if guilds.is_empty() {
        ui.label(RichText::new("The bot is not in any server yet.").color(kit::pal::muted()));
        return;
    }
    if bot.settings.schema.is_none() {
        bot.want(&egui, Tag::Schema, "/api/panel/schema".into());
    }
    let Some(schema) = bot.settings.schema.clone() else {
        ui.spinner();
        return;
    };
    if !schema.iter().any(|p| p["id"] == bot.settings.page.as_str()) {
        let first = schema.iter().find(|p| p["id"] == PAGES[0].0).or_else(|| schema.first());
        bot.settings.page = first.map(|p| text(&p["id"])).unwrap_or_default();
    }
    bot.want_refs(&egui);

    if ui.available_width() >= 700.0 {
        ui.horizontal_top(|ui| {
            ui.allocate_ui_with_layout(egui::vec2(190.0, 0.0), egui::Layout::top_down(egui::Align::Min), |ui| {
                menu(bot, ui, &schema);
            });
            ui.add_space(14.0);
            let width = ui.available_width();
            ui.allocate_ui_with_layout(egui::vec2(width, 0.0), egui::Layout::top_down(egui::Align::Min), |ui| {
                page(bot, ui, &schema, &guilds);
            });
        });
    } else {
        let choices: Vec<_> = schema.iter().map(|p| (text(&p["id"]), label_of(p))).collect();
        let mut chosen = bot.settings.page.clone();
        if pick(ui, "bot-page", &mut chosen, &choices, 260.0) {
            open(bot, chosen);
        }
        page(bot, ui, &schema, &guilds);
    }
}

fn open(bot: &mut BotUi, page: String) {
    bot.settings.page = page;
    bot.calls.failed.clear();
    bot.confirm = None;
    bot.said = None;
}

fn menu(bot: &mut BotUi, ui: &mut egui::Ui, schema: &[Value]) {
    let entry = |bot: &mut BotUi, ui: &mut egui::Ui, p: &Value| {
        let id = text(&p["id"]);
        let chosen = bot.settings.page == id;
        if layout::rail_row(ui, kit::pal::cyan(), &label_of(p), "", None, chosen).clicked() && !chosen {
            open(bot, id);
        }
    };
    ui.spacing_mut().item_spacing.y = 2.0;
    for (id, _) in PAGES {
        if let Some(p) = schema.iter().find(|p| p["id"] == id) {
            entry(bot, ui, p);
        }
    }
    let rest: Vec<_> = schema.iter().filter(|p| !PAGES.iter().any(|(id, _)| p["id"] == *id)).collect();
    if !rest.is_empty() {
        kit::divider(ui);
        egui::CollapsingHeader::new(format!("More ({})", rest.len())).id_salt("bot-more").show(ui, |ui| {
            for p in &rest {
                entry(bot, ui, p);
            }
        });
    }
}

fn page(bot: &mut BotUi, ui: &mut egui::Ui, schema: &[Value], guilds: &[super::Guild]) {
    let egui = ui.ctx().clone();
    if guilds.len() > 1 {
        ui.horizontal(|ui| {
            field_label(ui, "Server");
            let choices: Vec<_> = guilds.iter().map(|g| (g.id.clone(), g.name.clone())).collect();
            if pick(ui, "bot-settings-server", &mut bot.guild, &choices, 240.0) {
                bot.calls.failed.clear();
            }
        });
    }
    let (guild, id) = (bot.guild.clone(), bot.settings.page.clone());
    let current = bot.settings.shown.as_ref() == Some(&(guild.clone(), id.clone()));
    if !current || bot.settings.stale {
        bot.want(&egui, Tag::Package(guild.clone(), id.clone()), format!("/api/guilds/{guild}/panel/{id}"));
    }
    // Every server's settings come first on the bot's own page.
    let wide = usize::from(id == "bot");
    let package = if current { schema.iter().find(|p| p["id"] == id.as_str()) } else { None };
    let shown: Vec<Value> = package.and_then(|p| p["sections"].as_array().cloned()).unwrap_or_default();
    let count = wide + shown.len();
    let across = (((ui.available_width() + neon::column_gap()) / (360.0 + neon::column_gap())) as usize).clamp(1, 3).min(count.max(1));
    let parts: Vec<_> = (0..across).map(|i| neon::column(1.0, i % 2)).collect();
    let sections = bot.settings.sections.clone();
    neon::columns(ui, &parts, |ui, column| {
        for n in (0..count).filter(|n| n % across == column) {
            if n < wide {
                bot_wide(bot, ui);
            } else {
                let i = n - wide;
                let section = &shown[i];
                let data = sections.get(i).cloned().unwrap_or_default();
                ui.push_id(("section", &id, i), |ui| {
                    layout::card(ui, &text(&section["title"]), |_| (), |ui| {
                        if let Some(help) = section["help"].as_str() {
                            neon::note(ui, help);
                        }
                        ui.add_space(4.0);
                        match section["kind"].as_str().unwrap_or("") {
                            "config" | "row" => form_section(bot, ui, &id, i, section, &data),
                            "list" => list_section(bot, ui, &id, i, section, &data),
                            "view" => view_section(bot, ui, &id, i, section, &data),
                            "commandLevels" => level_section(bot, ui, &data),
                            "oauth" => oauth_section(bot, ui),
                            _ => {}
                        }
                    });
                });
            }
            ui.add_space(neon::section_gap());
        }
    });
    if !current {
        ui.spinner();
    }
}

fn fields(section: &Value) -> Vec<Value> {
    section["fields"].as_array().cloned().unwrap_or_default()
}

/// A stored value as the words to edit.
fn words(field: &Value, value: &Value) -> String {
    if field["type"] == "bool" && field["optional"] != true {
        return (value == &Value::Bool(true) || value == &json!(1)).to_string();
    }
    text(value)
}

/// What is sent for a form: every field the owner can change; empty is "none".
fn to_send(fields: &[Value], form: &Form) -> Value {
    let values: Map<String, Value> = fields
        .iter()
        .filter(|f| f["type"] != "readonly")
        .map(|f| {
            let name = text(&f["name"]);
            let typed = form.get(&name).map_or("", |v| v.trim());
            let value = if typed.is_empty() { Value::Null } else { Value::String(typed.to_owned()) };
            (name, value)
        })
        .collect();
    Value::Object(values)
}

/// A setting that must have a value but was never set, and is still empty, is
/// left out: the bot then uses its default.
fn without_unset(fields: &[Value], mut send: Value, stored: &Value) -> Value {
    for field in fields.iter().filter(|f| f["optional"] != true) {
        let name = text(&field["name"]);
        if send[&name].is_null() && stored[&name].is_null() {
            if let Some(map) = send.as_object_mut() {
                map.remove(&name);
            }
        }
    }
    send
}

fn form_from(fields: &[Value], values: &Value) -> Form {
    fields.iter().map(|f| (text(&f["name"]), words(f, &values[text(&f["name"])]))).collect()
}

/// Draw the inputs of one form. Returns it as typed now.
fn inputs(bot: &mut BotUi, ui: &mut egui::Ui, i: usize, fields: &[Value], values: &Value) -> Form {
    let mut form = bot.settings.forms.get(&i).cloned().unwrap_or_else(|| form_from(fields, values));
    for field in fields {
        let name = text(&field["name"]);
        let mut value = form.get(&name).cloned().unwrap_or_default();
        let before = value.clone();
        ui.push_id(&name, |ui| input(bot, ui, i, field, &mut value));
        if value != before {
            bot.settings.dirty.insert(i);
        }
        form.insert(name, value);
    }
    bot.settings.forms.insert(i, form.clone());
    form
}

fn input(bot: &mut BotUi, ui: &mut egui::Ui, i: usize, field: &Value, value: &mut String) {
    let egui = ui.ctx().clone();
    let kind = field["type"].as_str().unwrap_or("text");
    let optional = field["optional"] == true;
    let label = text(&field["label"]);
    if kind == "bool" && !optional {
        let mut on = value == "true";
        if ui.checkbox(&mut on, label).changed() {
            *value = on.to_string();
        }
        return;
    }
    field_label(ui, &label);
    let refs: Option<&Refs> = bot.refs.get(&bot.guild);
    // "Nothing" is a choice only where the bot allows it.
    let with_none = |mut list: Vec<(String, String)>| {
        if optional {
            list.insert(0, (String::new(), "None".to_owned()));
        }
        list
    };
    let choose = |ui: &mut egui::Ui, value: &mut String, list: Vec<(String, String)>| {
        pick(ui, "choice", value, &with_none(list), 280.0);
    };
    match kind {
        "bool" => choose(ui, value, vec![("true".into(), "On".into()), ("false".into(), "Off".into())]),
        "role" => choose(ui, value, role_choices(refs)),
        "channel" => choose(ui, value, channel_choices(refs, "text")),
        "voice" | "category" => choose(ui, value, channel_choices(refs, kind)),
        "select" => {
            let list = field["options"].as_array().into_iter().flatten().map(|o| (text(&o["value"]), text(&o["label"])));
            choose(ui, value, list.collect());
        }
        "module" | "commandPath" => {
            let key = if kind == "module" { "modules" } else { "paths" };
            let list = refs.and_then(|r| r.paths.as_ref()).and_then(|p| p[key].as_array()).into_iter().flatten();
            choose(ui, value, list.map(|v| (text(v), text(v))).collect());
        }
        "script" => {
            text_box(ui, value, 3);
            let key = format!("{i}/{}", text(&field["name"]));
            ui.horizontal(|ui| {
                if kit::small_button(ui, "Preview", !value.trim().is_empty()) {
                    let path = format!("/api/guilds/{}/script-preview", bot.guild);
                    let body = json!({ "script": value });
                    bot.ask(&egui, Tag::ScriptPreview(key.clone()), "POST", path, Some(body));
                }
                ui.label(RichText::new("Variables: {user.mention} {user.name} {guild.name} {guild.count}").color(kit::pal::muted()));
            });
            if let Some(shown) = bot.settings.previews.get(&key) {
                preview(ui, shown);
            }
        }
        "emoji" => {
            let emojis = refs.and_then(|r| r.emojis.clone()).unwrap_or_default();
            ui.horizontal(|ui| {
                ui.add(egui::TextEdit::singleline(value).desired_width(180.0));
                if !emojis.is_empty() {
                    ui.menu_button("Server emoji", |ui| {
                        for e in &emojis {
                            if ui.button(format!(":{}:", text(&e["name"]))).clicked() {
                                *value = text(&e["text"]);
                                ui.close();
                            }
                        }
                    });
                }
            });
        }
        "snowflake" => {
            let mut list: Vec<(String, String)> = channel_choices(refs, "text");
            list.extend(channel_choices(refs, "voice"));
            list.extend(role_choices(refs).into_iter().map(|(id, name)| (id, format!("@{name}"))));
            ui.horizontal(|ui| {
                ui.add(egui::TextEdit::singleline(value).hint_text("ID").desired_width(180.0));
                ui.menu_button("Pick", |ui| {
                    egui::ScrollArea::vertical().max_height(260.0).show(ui, |ui| {
                        for (id, name) in &list {
                            if ui.button(name).clicked() {
                                id.clone_into(value);
                                ui.close();
                            }
                        }
                    });
                });
            });
        }
        "member" => member(bot, ui, value),
        "readonly" => {
            let shown = match field["format"].as_str() {
                Some("time") => when(value.parse().unwrap_or(0)),
                _ => value.clone(),
            };
            ui.label(RichText::new(if shown.is_empty() { "—".into() } else { shown }).color(kit::pal::text_body()));
        }
        _ => {
            let hint = match kind {
                "duration" => "10m, 1h30m, 2d",
                "colour" => "#5865F2",
                _ if optional => "(optional)",
                _ => "",
            };
            text_field_hint(ui, value, true, hint);
        }
    }
    ui.add_space(4.0);
}

/// A member's id, or a search by name that fills it in.
fn member(bot: &mut BotUi, ui: &mut egui::Ui, value: &mut String) {
    let egui = ui.ctx().clone();
    let typed = value.trim().to_owned();
    let by_name = typed.chars().count() >= 2 && !typed.chars().all(|c| c.is_ascii_digit());
    ui.horizontal(|ui| {
        ui.add(egui::TextEdit::singleline(value).hint_text("Name or ID").desired_width(220.0));
        if by_name && kit::small_button(ui, "Find", !bot.busy(&Tag::Members(typed.clone()))) {
            let query: String = typed.bytes().map(|b| format!("%{b:02X}")).collect();
            let path = format!("/api/guilds/{}/members?q={query}", bot.guild);
            bot.ask(&egui, Tag::Members(typed.clone()), "GET", path, None);
        }
    });
    if let Some(found) = bot.settings.members.get(&typed) {
        if found.is_empty() {
            ui.label(RichText::new("Nobody by that name.").color(kit::pal::muted()));
        }
        ui.horizontal_wrapped(|ui| {
            for m in found {
                if kit::small_button(ui, &format!("{} (@{})", text(&m["name"]), text(&m["username"])), true) {
                    *value = text(&m["id"]);
                }
            }
        });
    }
}

fn preview(ui: &mut egui::Ui, shown: &Value) {
    let line = |ui: &mut egui::Ui, v: &Value| {
        if v.as_str().is_some_and(|s| !s.is_empty()) {
            ui.label(RichText::new(text(v)).color(kit::pal::text_body()));
        }
    };
    line(ui, &shown["content"]);
    for embed in shown["embeds"].as_array().into_iter().flatten() {
        ui.indent("embed", |ui| {
            line(ui, &embed["title"]);
            line(ui, &embed["description"]);
            for f in embed["fields"].as_array().into_iter().flatten() {
                line(ui, &f["name"]);
                line(ui, &f["value"]);
            }
        });
    }
    for button in shown["buttons"].as_array().into_iter().flatten() {
        ui.label(RichText::new(format!("Button: {}", text(&button["label"]))).color(kit::pal::muted()));
    }
}

fn panel_path(bot: &BotUi, page: &str, i: usize) -> String {
    format!("/api/guilds/{}/panel/{page}/{i}", bot.guild)
}

fn form_section(bot: &mut BotUi, ui: &mut egui::Ui, page: &str, i: usize, section: &Value, data: &Value) {
    let egui = ui.ctx().clone();
    let fields = fields(section);
    let form = inputs(bot, ui, i, &fields, &data["values"]);
    let changed = bot.settings.dirty.contains(&i);
    ui.add_space(4.0);
    if outline_button(ui, "Save", changed && !bot.busy(&Tag::Write(i))) {
        let body = json!({ "values": without_unset(&fields, to_send(&fields, &form), &data["values"]) });
        bot.ask(&egui, Tag::Write(i), "PUT", panel_path(bot, page, i), Some(body));
    }
}

/// Epoch milliseconds as this PC's clock shows them.
fn when(ms: u64) -> String {
    if ms == 0 {
        "—".into()
    } else {
        mccp_core::time::local_words(ms / 1000)
    }
}

fn duration(ms: u64) -> String {
    let mut s = (ms + 500) / 1000;
    let mut out = Vec::new();
    for (unit, size) in [("d", 86_400), ("h", 3600), ("m", 60), ("s", 1)] {
        if s >= size {
            out.push(format!("{}{unit}", s / size));
            s %= size;
        }
    }
    out.truncate(2);
    out.join(" ")
}

/// One stored value, for a row.
fn cell(value: &Value, kind: &str, labels: &Value) -> String {
    let raw = text(value);
    if raw.is_empty() {
        return "—".into();
    }
    if let Some(known) = labels[&raw]["text"].as_str() {
        return known.to_owned();
    }
    match kind {
        "bool" => if value == &Value::Bool(true) || value == &json!(1) { "yes" } else { "no" }.into(),
        "time" => when(value.as_u64().unwrap_or(0)),
        "duration" => value.as_u64().map_or(raw, duration),
        _ if raw.chars().count() > 80 => format!("{}…", raw.chars().take(80).collect::<String>()),
        _ => raw,
    }
}

/// A list's or view's rows. Returns (the row to edit, the row to remove).
fn rows(
    bot: &mut BotUi,
    ui: &mut egui::Ui,
    columns: &[(String, String, String)],
    data: &Value,
    edit: bool,
    remove: bool,
) -> (Option<Value>, Option<Value>) {
    let empty = Vec::new();
    let rows = data["rows"].as_array().unwrap_or(&empty);
    let (mut to_edit, mut to_remove) = (None, None);
    if rows.is_empty() {
        ui.label(RichText::new("Nothing here yet.").color(kit::pal::muted()));
    }
    for (n, row) in rows.iter().take(ROWS).enumerate() {
        let line = columns
            .iter()
            .map(|(col, label, kind)| format!("{label}: {}", cell(&row[col], kind, &data["labels"])))
            .collect::<Vec<_>>()
            .join("  ·  ");
        ui.push_id(n, |ui| {
            kit::split_row(
                ui,
                |ui| ui.label(RichText::new(line).color(kit::pal::text_body())),
                |ui| {
                    if remove && bot.sure(ui, &format!("row-{}", row["_key"]), "Remove", true) {
                        to_remove = Some(row["_key"].clone());
                    }
                    if edit && kit::small_button(ui, "Edit", true) {
                        to_edit = Some(row.clone());
                    }
                },
            );
        });
        kit::divider(ui);
    }
    if rows.len() > ROWS {
        ui.label(RichText::new(format!("And {} more, in the web panel.", rows.len() - ROWS)).color(kit::pal::muted()));
    }
    (to_edit, to_remove)
}

fn list_section(bot: &mut BotUi, ui: &mut egui::Ui, page: &str, i: usize, section: &Value, data: &Value) {
    let egui = ui.ctx().clone();
    let fields = fields(section);
    let columns: Vec<_> = fields.iter().map(|f| (text(&f["name"]), text(&f["label"]), text(&f["type"]))).collect();
    let (edit, remove) = rows(bot, ui, &columns, data, true, true);
    if let Some(row) = edit {
        bot.settings.forms.insert(i, form_from(&fields, &row));
        bot.settings.dirty.insert(i);
    }
    if let Some(key) = remove {
        let path = format!("{}/delete", panel_path(bot, page, i));
        bot.ask(&egui, Tag::Write(i), "POST", path, Some(json!({ "key": key })));
    }
    egui::CollapsingHeader::new("Add or change one")
        .id_salt("add")
        .open(bot.settings.dirty.contains(&i).then_some(true))
        .show(ui, |ui| {
            let form = inputs(bot, ui, i, &fields, &Value::Null);
            ui.horizontal(|ui| {
                if outline_button(ui, "Add / update", !bot.busy(&Tag::Write(i))) {
                    let path = format!("{}/rows", panel_path(bot, page, i));
                    bot.ask(&egui, Tag::Write(i), "POST", path, Some(json!({ "values": to_send(&fields, &form) })));
                }
                if bot.settings.dirty.contains(&i) && kit::small_button(ui, "Clear", true) {
                    bot.settings.dirty.remove(&i);
                    bot.settings.forms.remove(&i);
                }
            });
        });
}

fn view_section(bot: &mut BotUi, ui: &mut egui::Ui, page: &str, i: usize, section: &Value, data: &Value) {
    let egui = ui.ctx().clone();
    let columns: Vec<_> = section["columns"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|c| (text(&c["col"]), text(&c["label"]), text(&c["type"])))
        .collect();
    let removable = section["removable"] == true;
    let (_, remove) = rows(bot, ui, &columns, data, false, removable);
    if let Some(key) = remove {
        let path = format!("{}/delete", panel_path(bot, page, i));
        bot.ask(&egui, Tag::Write(i), "POST", path, Some(json!({ "key": key })));
    }
}

fn level_name(level: &str) -> &str {
    match level {
        "member" => "Members",
        "mod" => "Moderators",
        "admin" => "Admins",
        "owner" => "Owner",
        "mixed" => "Mixed",
        other => other,
    }
}

/// Who may run one command; "" keeps the default.
fn level_pick(bot: &mut BotUi, ui: &mut egui::Ui, path: &str, level: &Value, default: &Value) {
    let egui = ui.ctx().clone();
    let mut value = text(level);
    let mut choices = vec![(String::new(), format!("Default ({})", level_name(&text(default))))];
    choices.extend(["member", "mod", "admin", "owner"].map(|l| (l.to_owned(), level_name(l).to_owned())));
    if pick(ui, ("level", path), &mut value, &choices, 190.0) {
        let body = json!({ "command": path, "level": value });
        bot.ask(&egui, Tag::Level, "PUT", format!("/api/guilds/{}/command-levels", bot.guild), Some(body));
    }
}

fn level_section(bot: &mut BotUi, ui: &mut egui::Ui, data: &Value) {
    text_field_hint(ui, &mut bot.settings.filter, true, "Find a command");
    let filter = bot.settings.filter.trim().trim_start_matches('/').to_lowercase();
    for command in data["commands"].as_array().into_iter().flatten() {
        let name = text(&command["name"]);
        if !name.contains(&filter) {
            continue;
        }
        kit::split_row(
            ui,
            |ui| ui.label(RichText::new(format!("/{name}")).color(kit::pal::text())).on_hover_text(text(&command["description"])),
            |ui| level_pick(bot, ui, &name, &command["override"], &command["default"]),
        );
        let subs = command["subs"].as_array().cloned().unwrap_or_default();
        if !subs.is_empty() {
            egui::CollapsingHeader::new(plural(subs.len(), "subcommand")).id_salt(("subs", &name)).show(ui, |ui| {
                for sub in &subs {
                    let path = text(&sub["path"]);
                    kit::split_row(
                        ui,
                        |ui| ui.label(RichText::new(format!("/{path}")).color(kit::pal::text_body())),
                        |ui| level_pick(bot, ui, &path, &sub["override"], &sub["default"]),
                    );
                }
            });
        }
        kit::divider(ui);
    }
}

/// Connecting Discord's command menu needs a browser: it stays in the web panel.
fn oauth_section(bot: &mut BotUi, ui: &mut egui::Ui) {
    let egui = ui.ctx().clone();
    let guild = bot.guild.clone();
    if !bot.settings.oauth.contains_key(&guild) {
        bot.want(&egui, Tag::OAuth(guild.clone()), format!("/api/guilds/{guild}/oauth"));
    }
    let words = match bot.settings.oauth.get(&guild) {
        Some(state) if state["connected"] == true => format!("Connected as {}.", text(&state["user"])),
        Some(_) => "Not connected.".to_owned(),
        None => "Asking the bot…".to_owned(),
    };
    ui.label(RichText::new(format!("{words} Set this up in the web panel (Server, Permissions).")).color(kit::pal::text_body()));
    if let Some(panel) = &bot.panel {
        if kit::link(ui, "Open the web panel", ACCENT, true) {
            let _ = std::process::Command::new("explorer.exe").arg(panel.web_url()).spawn();
        }
    }
}

/// The settings for every server: the web panel's "Settings" tab.
fn bot_wide(bot: &mut BotUi, ui: &mut egui::Ui) {
    let egui = ui.ctx().clone();
    if bot.settings.bot.is_none() {
        bot.want(&egui, Tag::BotSettings, "/api/settings".into());
        return;
    }
    let channels = {
        let mut list = vec![(String::new(), "None".to_owned())];
        list.extend(channel_choices(bot.refs.get(&bot.guild), "text"));
        list
    };
    let Some((form, saved)) = &mut bot.settings.bot else { return };
    let (mut save, mut post) = (false, false);
    layout::card(ui, "For every server", |_| (), |ui| {
        ui.label(RichText::new("A server's own settings, below, win over these.").color(kit::pal::muted()));
        let check = |ui: &mut egui::Ui, form: &mut Value, key: &str, label: &str| {
            let mut on = form[key] == true;
            if ui.checkbox(&mut on, label).changed() {
                form[key] = on.into();
            }
        };
        let number = |ui: &mut egui::Ui, form: &mut Value, key: &str, label: &str, scale: u64, max: u64| {
            ui.horizontal(|ui| {
                field_label(ui, label);
                let mut n = form[key].as_u64().unwrap_or(0) / scale;
                if ui.add(egui::DragValue::new(&mut n).range(0..=max)).changed() {
                    form[key] = (n * scale).into();
                }
            });
        };
        field_label(ui, "Embed and player colour (6 characters, like 580476)");
        let mut colour = text(&form["colour"]);
        if ui.add(egui::TextEdit::singleline(&mut colour).char_limit(7).desired_width(120.0)).changed() {
            form["colour"] = colour.into();
        }
        number(ui, form, "defaultVolume", "Volume for new queues (%)", 1, 200);
        check(ui, form, "leaveOnEmpty", "Leave voice when nobody is listening");
        number(ui, form, "leaveOnEmptyTime", "…after this many minutes", 60_000, 35_000);
        check(ui, form, "leaveOnFinish", "Leave when the queue finishes");
        check(ui, form, "leaveOnStop", "Leave on /stop");
        check(ui, form, "commandListEnabled", "Post the command list on startup and once a day");
        field_label(ui, "Command list channel");
        let mut channel = text(&form["commandsChannelId"]);
        if pick(ui, "command-list-channel", &mut channel, &channels, 280.0) {
            form["commandsChannelId"] = channel.into();
        }
        number(ui, form, "presenceIntervalSec", "Change the bot's status every (seconds)", 1, 86_400);
        field_label(ui, "Statuses, one per line");
        let mut lines = form["activities"].as_array().into_iter().flatten().map(text).collect::<Vec<_>>().join("\n");
        if text_box(ui, &mut lines, 4).changed() {
            form["activities"] = lines.split('\n').collect::<Vec<_>>().into();
        }
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            save = outline_button(ui, "Save", form != saved);
            post = kit::small_button(ui, "Post command list now", true);
        });
    });
    let body = form.clone();
    if save {
        bot.ask(&egui, Tag::SaveBotSettings, "PUT", "/api/settings".into(), Some(body));
    }
    if post {
        bot.ask(&egui, Tag::CommandList, "POST", "/api/commands/post-list".into(), None);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_typed_is_sent_as_the_bot_expects() {
        let fields = vec![
            json!({ "name": "pingable", "type": "bool" }),
            json!({ "name": "enabled", "type": "bool", "optional": true }),
            json!({ "name": "threshold", "type": "int", "optional": true }),
            json!({ "name": "next", "type": "readonly" }),
        ];
        let form = form_from(&fields, &json!({ "pingable": 1, "enabled": null, "threshold": 3, "next": 5 }));
        assert_eq!(to_send(&fields, &form), json!({ "pingable": "true", "enabled": null, "threshold": "3" }));
        assert_eq!(form_from(&fields, &Value::Null)["pingable"], "false");
        let rate = vec![json!({ "name": "rate", "type": "number" })];
        assert_eq!(without_unset(&rate, json!({ "rate": null }), &json!({ "rate": null })), json!({}));
        assert_eq!(without_unset(&rate, json!({ "rate": null }), &json!({ "rate": 1.5 })), json!({ "rate": null }));
    }

    #[test]
    fn rows_read_as_words() {
        let labels = json!({ "12": { "text": "#updates" } });
        assert_eq!(cell(&json!("12"), "channel", &labels), "#updates");
        assert_eq!(cell(&Value::Null, "text", &labels), "—");
        assert_eq!(cell(&json!(0), "bool", &labels), "no");
        assert_eq!(cell(&json!(5_400_000), "duration", &labels), "1h 30m");
    }
}

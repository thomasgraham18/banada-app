//! The inputs of one settings form, by the field types the bot names.

use banada_ui::panes::{self, Btn, CY, MUT};
use eframe::egui;
use serde_json::{json, Value};

use super::choose;
use crate::{
    app::App,
    bot_page::{
        channel_choices, role_choices,
        settings::{self, Form},
        text, Refs, Tag,
    },
};

/// Draw the inputs of form `i`. Returns it as typed now.
pub fn inputs(app: &mut App, ui: &mut egui::Ui, k: panes::K, i: usize, fields: &[Value], values: &Value) -> Form {
    let mut form = app.bot.settings.forms.get(&i).cloned().unwrap_or_else(|| settings::form_from(fields, values));
    for field in fields {
        let name = text(&field["name"]);
        let mut value = form.get(&name).cloned().unwrap_or_default();
        let before = value.clone();
        ui.push_id(&name, |ui| input(app, ui, k, i, field, &mut value));
        if value != before {
            app.bot.settings.dirty.insert(i);
        }
        form.insert(name, value);
    }
    app.bot.settings.forms.insert(i, form.clone());
    form
}

fn input(app: &mut App, ui: &mut egui::Ui, k: panes::K, i: usize, field: &Value, value: &mut String) {
    let kind = field["type"].as_str().unwrap_or("text");
    let optional = field["optional"] == true;
    let label = text(&field["label"]);
    if kind == "bool" && !optional {
        let mut on = value == "true";
        if panes::sw(ui, k, &mut on, &label, "").clicked() {
            *value = on.to_string();
        }
        return;
    }
    let refs: Option<&Refs> = app.bot.refs.get(&app.bot.guild);
    // "Nothing" is a choice only where the bot allows it.
    let with_none = |ui: &mut egui::Ui, value: &mut String, mut list: Vec<(String, String)>| {
        if optional {
            list.insert(0, (String::new(), "None".to_owned()));
        }
        choose(ui, k, &label, value, &list);
    };
    match kind {
        "bool" => with_none(ui, value, vec![("true".into(), "On".into()), ("false".into(), "Off".into())]),
        "role" => with_none(ui, value, role_choices(refs)),
        "channel" => with_none(ui, value, channel_choices(refs, "text")),
        "voice" | "category" => with_none(ui, value, channel_choices(refs, kind)),
        "select" => {
            let list = field["options"].as_array().into_iter().flatten().map(|o| (text(&o["value"]), text(&o["label"])));
            with_none(ui, value, list.collect());
        }
        "module" | "commandPath" => {
            let key = if kind == "module" { "modules" } else { "paths" };
            let list = refs.and_then(|r| r.paths.as_ref()).and_then(|p| p[key].as_array()).into_iter().flatten();
            with_none(ui, value, list.map(|v| (text(v), text(v))).collect());
        }
        "script" => script(app, ui, k, i, field, &label, value),
        "emoji" => {
            let emojis: Vec<(String, String)> = refs
                .and_then(|r| r.emojis.as_ref())
                .map(|list| list.iter().map(|e| (text(&e["text"]), format!(":{}:", text(&e["name"])))).collect())
                .unwrap_or_default();
            panes::field(ui, k, &label, value, "");
            if !emojis.is_empty() {
                choose(ui, k, "Server emoji", value, &emojis);
            }
        }
        "snowflake" => {
            let mut list: Vec<(String, String)> = channel_choices(refs, "text");
            list.extend(channel_choices(refs, "voice"));
            list.extend(role_choices(refs).into_iter().map(|(id, name)| (id, format!("@{name}"))));
            panes::field(ui, k, &label, value, "ID");
            choose(ui, k, "Or pick", value, &list);
        }
        "member" => member(app, ui, k, &label, value),
        "readonly" => {
            let shown = match field["format"].as_str() {
                Some("time") => settings::when(value.parse().unwrap_or(0)),
                _ => value.clone(),
            };
            panes::Row::new(&label).sub(if shown.is_empty() { "\u{2013}" } else { &shown }).thin().show(ui, k);
        }
        _ => {
            let hint = match kind {
                "duration" => "10m, 1h30m, 2d",
                "colour" => "#5865F2",
                _ if optional => "(optional)",
                _ => "",
            };
            panes::field(ui, k, &label, value, hint);
        }
    }
}

/// A message with variables: the box, what can be put in, and a preview.
fn script(app: &mut App, ui: &mut egui::Ui, k: panes::K, i: usize, field: &Value, label: &str, value: &mut String) {
    let egui = ui.ctx().clone();
    panes::area(ui, k, label, value, "", 3);
    let key = format!("{i}/{}", text(&field["name"]));
    panes::bt(ui, k, |ui| {
        for (words, put) in [("+ their name", "{user.mention}"), ("+ server name", "{guild.name}"), ("+ how many we are", "{guild.count}")] {
            if panes::btn(ui, k, Btn::Quiet, words).clicked() {
                value.push_str(put);
            }
        }
        let ready = !value.trim().is_empty();
        if panes::btn(ui, k, if ready { Btn::Line(CY) } else { Btn::Off }, "Preview").clicked() {
            let path = format!("/api/guilds/{}/script-preview", app.bot.guild);
            let body = json!({ "script": value });
            app.bot.settings.previewed = Some(key.clone());
            app.bot.ask(&egui, Tag::ScriptPreview(key.clone()), "POST", path, Some(body));
        }
    });
    panes::say(ui, k, 13.0, MUT, "Also {user.name} for their name without the ping.");
}

/// A member's id, or a search by name that fills it in.
fn member(app: &mut App, ui: &mut egui::Ui, k: panes::K, label: &str, value: &mut String) {
    let egui = ui.ctx().clone();
    panes::field(ui, k, label, value, "Name or ID");
    let typed = value.trim().to_owned();
    if typed.chars().count() >= 2 && !typed.chars().all(|c| c.is_ascii_digit()) {
        let busy = app.bot.busy(&Tag::Members(typed.clone()));
        panes::bt(ui, k, |ui| {
            if panes::btn(ui, k, if busy { Btn::Off } else { Btn::Line(CY) }, "Find").clicked() {
                let query: String = typed.bytes().map(|b| format!("%{b:02X}")).collect();
                let path = format!("/api/guilds/{}/members?q={query}", app.bot.guild);
                app.bot.ask(&egui, Tag::Members(typed.clone()), "GET", path, None);
            }
        });
    }
    if let Some(found) = app.bot.settings.members.get(&typed) {
        if found.is_empty() {
            panes::fade(ui, k, "Nobody by that name.");
        }
        panes::bt(ui, k, |ui| {
            for m in found {
                let name = format!("{} (@{})", text(&m["name"]), text(&m["username"]));
                if panes::btn(ui, k, Btn::Quiet, &name).clicked() {
                    *value = text(&m["id"]);
                }
            }
        });
    }
}

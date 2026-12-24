//! Bot > Settings: the per-server feature settings, drawn from what the bot
//! says it has (`GET /api/panel/schema`), so a new setting in the bot shows up
//! here without a new Admin. Values are edited as words; the bot checks and
//! converts them, as it does for its web panel.

use banada_ui::{
    panes::{self, Btn, Cell, Cta, Page, Row, Track::*, Tracks, CY, TX},
    sticker::Sticker,
};
use eframe::egui;
use serde_json::{json, Value};

use super::{botwide, fields, sections, server_pick};
use crate::{
    app::App,
    bot_page::{
        settings::{self, without_unset},
        text, Tag,
    },
};

/// The pages shown straight away: (id, name here, what is in it). The rest
/// (and any the bot adds later) are under "More".
const PAGES: [(&str, &str, &str); 9] = [
    ("config", "Welcome", "Hello and pinned messages"),
    ("autorole", "Auto roles", "Given when someone joins"),
    ("levels", "Levels", "For chatting"),
    ("starboard", "Starboard", "The best messages"),
    ("voicemaster", "Voice channels", "Made when needed"),
    ("giveaways", "Giveaways", ""),
    ("server-admin", "Keeping order", "Moderation and logs"),
    ("permissions", "Who may do what", "Commands"),
    ("bot", "Music and the bot", "For every server"),
];

fn name_of(schema: &Value) -> (String, String) {
    let id = text(&schema["id"]);
    PAGES.iter().find(|(p, ..)| *p == id).map_or_else(
        || (text(&schema["title"]), text(&schema["command"])),
        |(_, name, sub)| ((*name).to_owned(), (*sub).to_owned()),
    )
}

pub fn draw(app: &mut App, ui: &mut egui::Ui, p: Page) {
    let k = p.k;
    let egui = ui.ctx().clone();
    if app.bot.guilds().is_empty() {
        panes::fade(ui, k, "The bot is not in any server yet.");
        return;
    }
    if app.bot.settings.schema.is_none() {
        app.bot.want(&egui, Tag::Schema, "/api/panel/schema".into());
    }
    let Some(schema) = app.bot.settings.schema.clone() else {
        if app.bot.failed(&Tag::Schema) {
            panes::fade(ui, k, "Couldn\u{2019}t read what the bot can be set to.");
            panes::bt(ui, k, |ui| {
                if panes::btn(ui, k, Btn::Line(CY), "Try again").clicked() {
                    app.bot.forget_failures();
                }
            });
        } else {
            panes::loading(ui, k, "Asking the bot\u{2026}");
        }
        return;
    };
    if !schema.iter().any(|p| p["id"] == app.bot.settings.page.as_str()) {
        let first = schema.iter().find(|p| p["id"] == PAGES[0].0).or_else(|| schema.first());
        app.bot.settings.page = first.map(|p| text(&p["id"])).unwrap_or_default();
    }
    app.bot.want_refs(&egui);
    let tracks = Tracks::new(&[Fix(340.0), Fr(1.0), Fr(0.7)]).wide(&[Fix(440.0), Fr(1.0), Fr(0.8)]).small(&[Fix(280.0), Fr(1.0)]);
    panes::grid(ui, p, "bot-set-cols", &tracks, &[Cell::scroll(), Cell::scroll(), Cell::span()], |ui, column| match column {
        0 => menu(app, ui, k, &schema),
        1 => page(app, ui, k, &schema),
        _ => looks(app, ui, k),
    });
}

fn open(app: &mut App, page: String) {
    app.bot.leave_tab();
    app.bot.settings.page = page;
}

fn menu(app: &mut App, ui: &mut egui::Ui, k: panes::K, schema: &[Value]) {
    let entry = |app: &mut App, ui: &mut egui::Ui, p: &Value| {
        let id = text(&p["id"]);
        let (name, sub) = name_of(p);
        let chosen = app.bot.settings.page == id;
        if Row::new(&name).sub(&sub).on(chosen).thin().show(ui, k).clicked() && !chosen {
            open(app, id);
        }
    };
    for (id, ..) in PAGES {
        if let Some(p) = schema.iter().find(|p| p["id"] == id) {
            entry(app, ui, p);
        }
    }
    let rest: Vec<_> = schema.iter().filter(|p| !PAGES.iter().any(|(id, ..)| p["id"] == *id)).collect();
    if rest.is_empty() {
        return;
    }
    let inside = rest.iter().any(|p| p["id"] == app.bot.settings.page.as_str());
    let store = egui::Id::unique("bot-more");
    let shown = inside || ui.data(|d| d.get_temp(store)).unwrap_or(false);
    let sub = banada_ui::plural(rest.len(), "smaller one");
    if Row::new("More").sub(&sub).clickable().thin().show(ui, k).clicked() {
        ui.data_mut(|d| d.insert_temp(store, !shown));
    }
    if shown {
        for p in rest {
            entry(app, ui, p);
        }
    }
}

/// The chosen page's sections, with one Save for what was changed in its forms.
fn page(app: &mut App, ui: &mut egui::Ui, k: panes::K, schema: &[Value]) {
    let egui = ui.ctx().clone();
    server_pick(app, ui, k);
    let (guild, id) = (app.bot.guild.clone(), app.bot.settings.page.clone());
    let tag = Tag::Package(guild.clone(), id.clone());
    let current = app.bot.settings.shown.as_ref() == Some(&(guild.clone(), id.clone()));
    if !current || app.bot.settings.stale {
        app.bot.want(&egui, tag.clone(), format!("/api/guilds/{guild}/panel/{id}"));
    }
    if app.bot.failed(&tag) {
        panes::fade(ui, k, "Couldn\u{2019}t read this page.");
        panes::bt(ui, k, |ui| {
            if panes::btn(ui, k, Btn::Line(CY), "Try again").clicked() {
                app.bot.forget_failures();
            }
        });
    }
    // Every server's settings come first on the bot's own page.
    if id == "bot" {
        botwide::draw(app, ui, k);
    }
    if !current {
        if !app.bot.failed(&tag) {
            panes::loading(ui, k, "Reading this page\u{2026}");
        }
        return;
    }
    let shown: Vec<Value> = schema.iter().find(|p| p["id"] == id.as_str()).and_then(|p| p["sections"].as_array().cloned()).unwrap_or_default();
    let data = app.bot.settings.sections.clone();
    let mut forms = Vec::new();
    for (i, section) in shown.iter().enumerate() {
        let values = data.get(i).cloned().unwrap_or_default();
        let help = section["help"].as_str().unwrap_or("");
        ui.push_id(("section", &id, i), |ui| {
            panes::sec(ui, k, &text(&section["title"]), "", |ui| {
                if !help.is_empty() {
                    panes::note(ui, k, help);
                }
                match section["kind"].as_str().unwrap_or("") {
                    "config" | "row" => {
                        let fields = settings::fields(section);
                        let form = fields::inputs(app, ui, k, i, &fields, &values["values"]);
                        forms.push((i, fields, form, values["values"].clone()));
                    }
                    "list" => sections::list(app, ui, k, &id, i, section, &values),
                    "view" => sections::view(app, ui, k, &id, i, section, &values),
                    "commandLevels" => sections::levels(app, ui, k, &values),
                    "oauth" => sections::oauth(app, ui, k),
                    _ => {}
                }
            });
        });
    }
    let bot_dirty = id == "bot" && app.bot.settings.bot.as_ref().is_some_and(|(form, saved)| form != saved);
    if forms.is_empty() && !(id == "bot") {
        return;
    }
    let dirty: Vec<_> = forms.iter().filter(|f| app.bot.settings.dirty.contains(&f.0)).collect();
    let ready = (!dirty.is_empty() || bot_dirty) && !dirty.iter().any(|f| app.bot.busy(&Tag::Write(f.0))) && !app.bot.busy(&Tag::SaveBotSettings);
    let (mut save, mut undo) = (false, false);
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = k.v(10.0, 8.0);
        save = panes::cta(ui, k, Cta::Small, "Save", ready).clicked();
        undo = panes::btn_big(ui, k, if ready { Btn::Quiet } else { Btn::Off }, "Undo").clicked();
    });
    panes::gap(ui, k, 20.0);
    if save {
        for (i, fields, form, stored) in &dirty {
            let body = json!({ "values": without_unset(fields, settings::to_send(fields, form), stored) });
            let path = sections::panel_path(&app.bot, &id, *i);
            app.bot.ask(&egui, Tag::Write(*i), "PUT", path, Some(body));
        }
        if bot_dirty {
            if let Some((form, _)) = &app.bot.settings.bot {
                let body = form.clone();
                app.bot.ask(&egui, Tag::SaveBotSettings, "PUT", "/api/settings".into(), Some(body));
            }
        }
    }
    if undo {
        for f in &forms {
            app.bot.settings.dirty.remove(&f.0);
            app.bot.settings.forms.remove(&f.0);
        }
        if let Some((form, saved)) = app.bot.settings.bot.as_mut().filter(|_| id == "bot") {
            form.clone_from(saved);
        }
    }
}

/// A message as it would look, from the last "Preview" pressed.
fn looks(app: &mut App, ui: &mut egui::Ui, k: panes::K) {
    panes::sec(ui, k, "How it looks", "", |ui| {
        let shown = app.bot.settings.previewed.as_ref().and_then(|key| app.bot.settings.previews.get(key)).cloned();
        let Some(shown) = shown else {
            panes::fade(ui, k, "Press Preview under a message to see it here.");
            return;
        };
        panes::chat(ui, k, Sticker::SnowWalrus, "Banada", "", "", |ui| {
            let line = |ui: &mut egui::Ui, v: &Value| {
                if v.as_str().is_some_and(|s| !s.is_empty()) {
                    panes::say(ui, k, 15.0, TX, &crate::bot_page::roles::drawable(&text(v)));
                }
            };
            line(ui, &shown["content"]);
            for embed in shown["embeds"].as_array().into_iter().flatten() {
                line(ui, &embed["title"]);
                line(ui, &embed["description"]);
                for f in embed["fields"].as_array().into_iter().flatten() {
                    line(ui, &f["name"]);
                    line(ui, &f["value"]);
                }
            }
            for button in shown["buttons"].as_array().into_iter().flatten() {
                panes::say(ui, k, 14.0, panes::MUT, &format!("Button: {}", text(&button["label"])));
            }
        });
    });
    panes::fade(ui, k, "Everything the bot\u{2019}s own panel has for this is listed here by itself, so new settings show up without a new Admin.");
}

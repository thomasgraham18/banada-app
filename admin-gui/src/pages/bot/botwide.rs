//! The settings for every server: the web panel's "Settings" tab. They are
//! saved by the page's own Save.

use banada_ui::panes::{self, Btn, CY};
use eframe::egui;
use serde_json::Value;

use super::choose;
use crate::{
    app::App,
    bot_page::{channel_choices, text, Tag},
};

fn switch(ui: &mut egui::Ui, k: panes::K, form: &mut Value, key: &str, name: &str) {
    let mut on = form[key] == true;
    if panes::sw(ui, k, &mut on, name, "").clicked() {
        form[key] = on.into();
    }
}

/// A whole number, kept `scale` times bigger than it is typed.
fn number(ui: &mut egui::Ui, k: panes::K, form: &mut Value, key: &str, label: &str, scale: u64, most: u64) {
    let now = form[key].as_u64().unwrap_or(0) / scale;
    let mut typed = now.to_string();
    panes::field(ui, k, label, &mut typed, "0");
    let digits: String = typed.chars().filter(char::is_ascii_digit).take(9).collect();
    let next = digits.parse::<u64>().unwrap_or(0).min(most);
    if next != now {
        form[key] = (next * scale).into();
    }
}

pub fn draw(app: &mut App, ui: &mut egui::Ui, k: panes::K) {
    let egui = ui.ctx().clone();
    if app.bot.settings.bot.is_none() {
        app.bot.want(&egui, Tag::BotSettings, "/api/settings".into());
        if app.bot.failed(&Tag::BotSettings) {
            panes::fade(ui, k, "Couldn\u{2019}t read the settings for every server.");
        } else {
            panes::loading(ui, k, "Reading\u{2026}");
        }
        return;
    }
    let mut channels = vec![(String::new(), "None".to_owned())];
    channels.extend(channel_choices(app.bot.refs.get(&app.bot.guild), "text"));
    let Some((form, _)) = &mut app.bot.settings.bot else { return };
    let mut post = false;
    panes::sec(ui, k, "Music, for every server", "A server\u{2019}s own settings win", |ui| {
        let mut volume = form["defaultVolume"].as_f64().unwrap_or(0.0);
        if panes::slide(ui, k, "How loud it starts", &mut volume, 0.0..=200.0, 1.0, "%").changed() {
            form["defaultVolume"] = (volume.round() as u64).into();
        }
        switch(ui, k, form, "leaveOnEmpty", "Leave when nobody listens");
        number(ui, k, form, "leaveOnEmptyTime", "\u{2026}after this many minutes", 60_000, 35_000);
        switch(ui, k, form, "leaveOnFinish", "Leave when the list is done");
        switch(ui, k, form, "leaveOnStop", "Leave on /stop");
    });
    panes::sec(ui, k, "The bot, for every server", "", |ui| {
        let mut colour = text(&form["colour"]);
        let before = colour.clone();
        panes::input(ui, k, &mut colour, panes::Field { label: "Embed and player colour (6 characters, like 580476)", limit: 7, ..Default::default() });
        if colour != before {
            form["colour"] = colour.into();
        }
        let mut lines = form["activities"].as_array().into_iter().flatten().map(text).collect::<Vec<_>>().join("\n");
        if panes::area(ui, k, "What it says it\u{2019}s doing, one a line", &mut lines, "", 4).changed() {
            form["activities"] = lines.split('\n').collect::<Vec<_>>().into();
        }
        number(ui, k, form, "presenceIntervalSec", "Change it every (seconds)", 1, 86_400);
        switch(ui, k, form, "commandListEnabled", "Post the command list on startup and each day");
        let mut channel = text(&form["commandsChannelId"]);
        if choose(ui, k, "Command list channel", &mut channel, &channels) {
            form["commandsChannelId"] = channel.into();
        }
        panes::bt(ui, k, |ui| post = panes::btn(ui, k, Btn::Line(CY), "Post it now").clicked());
    });
    if post {
        app.bot.ask(&egui, Tag::CommandList, "POST", "/api/commands/post-list".into(), None);
    }
}

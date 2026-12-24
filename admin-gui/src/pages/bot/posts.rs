//! Bot > Posts: where Banada posts, how the bot is told, and what.

use banada_ui::{
    panes::{self, Art, Btn, Card, Cell, Cta, Page, Track::*, Tracks, CY, VI},
    sticker::Sticker,
};
use eframe::egui;
use serde_json::json;

use super::{choose, link, server_pick};
use crate::{
    app::App,
    bot_page::{channel_choices, role_choices, Tag},
};

pub fn draw(app: &mut App, ui: &mut egui::Ui, p: Page) {
    let k = p.k;
    let egui = ui.ctx().clone();
    if app.bot.overview.saved.is_none() {
        app.bot.want(&egui, Tag::Updates, "/api/updates".into());
    }
    app.bot.want_refs(&egui);
    let tracks = Tracks::new(&[Fr(1.0), Fix(470.0), Fr(1.0)]).wide(&[Fr(1.0), Fix(580.0), Fr(1.2)]);
    panes::grid(ui, p, "bot-post-cols", &tracks, &[Cell::scroll(), Cell::full(), Cell::span()], |ui, column| match column {
        0 => {
            panes::sec(ui, k, "Where Banada posts", "", |ui| place(app, ui, k));
            panes::sec(ui, k, "How it\u{2019}s hooked up", "", |ui| link::hooked(app, ui, k));
        }
        1 => card(app, ui, p),
        _ => link::switches(app, ui, k),
    });
}

fn place(app: &mut App, ui: &mut egui::Ui, k: panes::K) {
    if app.bot.overview.saved.is_none() {
        if app.bot.failed(&Tag::Updates) {
            panes::fade(ui, k, "Update and restart the bot to pick the channel here. Until then, use /banada-updates in Discord.");
            panes::bt(ui, k, |ui| {
                if panes::btn(ui, k, Btn::Line(CY), "Try again").clicked() {
                    app.bot.forget_failures();
                }
            });
        } else {
            panes::loading(ui, k, "Asking the bot\u{2026}");
        }
        return;
    }
    // The channel can be on any server: its server's members are the ones
    // Banada's sign-in counts.
    server_pick(app, ui, k);
    let refs = app.bot.refs.get(&app.bot.guild);
    let mut channels = vec![(String::new(), "Off: post nothing".to_owned())];
    channels.extend(channel_choices(refs, "text"));
    let mut roles = vec![(String::new(), "Nobody".to_owned())];
    roles.extend(role_choices(refs));
    choose(ui, k, "Channel", &mut app.bot.overview.channel, &channels);
    choose(ui, k, "Who it pings", &mut app.bot.overview.role, &roles);
    panes::fade(ui, k, "Friends who are in this channel\u{2019}s server, with the role under Who gets in, get in without asking.");
    panes::gap(ui, k, 4.0);
}

/// Where the posts go, and the button that keeps a new choice.
fn card(app: &mut App, ui: &mut egui::Ui, p: Page) {
    let k = p.k;
    let egui = ui.ctx().clone();
    let o = &app.bot.overview;
    let channel = |id: &str| {
        channel_choices(app.bot.refs.get(&app.bot.guild), "text").into_iter().find(|c| c.0 == id).map(|c| c.1)
    };
    let line = match &o.saved {
        None => "Where the posts go isn\u{2019}t known yet.".to_owned(),
        Some((id, _)) if id.is_empty() => "Nothing is posted in a channel.".to_owned(),
        Some((id, _)) => channel(id).map_or_else(|| "Posts go to the channel picked at the left.".to_owned(), |c| format!("Posts go to {c}.")),
    };
    let changed = o.saved.as_ref().is_some_and(|s| *s != (o.channel.clone(), o.role.clone()));
    let ready = changed && !app.bot.busy(&Tag::SetUpdates);
    Card::new("In Discord", VI).sub(&line).art(Art::Sticker(Sticker::SnowWalrus)).show(ui, p, |ui| {
        if panes::cta(ui, k, Cta::Full, "Save channel", ready).clicked() {
            let o = &app.bot.overview;
            let body = json!({ "channelId": o.channel, "roleId": if o.channel.is_empty() { "" } else { o.role.as_str() } });
            app.bot.ask(&egui, Tag::SetUpdates, "PUT", "/api/updates".into(), Some(body));
        }
    });
}

//! The link token Banada posts with (`discord_card`): how it is hooked up,
//! what it tells, and the pop-up with the address and the token.

use banada_ui::panes::{self, Btn, Row, CY, ER, MI, MUT};
use eframe::egui;

use super::{popups, Pop};
use crate::{app::App, discord_card};

/// The row that says whether the bot hears Banada, and the way to set it up.
pub fn hooked(app: &mut App, ui: &mut egui::Ui, k: panes::K) {
    if !discord_card::prepare(app) {
        panes::fade(ui, k, "Choose a workspace first.");
        return;
    }
    let d = &app.discord;
    let set_up = d.saved.is_set_up();
    let (color, name, sub) = match &d.result {
        _ if d.asking() => (MUT, "Asking the bot\u{2026}".to_owned(), String::new()),
        Some(Ok(words)) => (MI, "The bot hears Banada".to_owned(), words.clone()),
        Some(Err(why)) => (ER, "That didn\u{2019}t work".to_owned(), why.clone()),
        None if set_up => (MUT, "The link is saved".to_owned(), "Not checked since Admin started".to_owned()),
        None => (MUT, "Not set up".to_owned(), "Off until the address and token are saved".to_owned()),
    };
    let ready = set_up && !d.asking();
    let mut test = false;
    Row::new(&name).sub(&sub).dot(color).show_with(ui, k, |ui| {
        test = panes::btn(ui, k, if ready { Btn::Line(CY) } else { Btn::Off }, "Send a test").clicked();
    });
    panes::bt(ui, k, |ui| {
        if panes::btn(ui, k, Btn::Quiet, "Address and token").clicked() {
            app.bot.pop = Some(Pop::Token);
        }
    });
    panes::gap(ui, k, 18.0);
    if test {
        app.discord.revert();
        discord_card::test(app);
    }
}

/// What the bot is told. Each switch is saved as it is flipped.
pub fn switches(app: &mut App, ui: &mut egui::Ui, k: panes::K) {
    if !discord_card::prepare(app) {
        return;
    }
    let saved = &app.discord.saved;
    let mut now = [saved.announce, saved.hatches, saved.status, saved.alerts];
    let before = now;
    panes::sec(ui, k, "What it tells everyone", "", |ui| {
        panes::sw(ui, k, &mut now[0], "Pack updates", "When you send one");
        panes::sw(ui, k, &mut now[1], "Buddies", "New ones, grown up ones and achievements");
        panes::sw(ui, k, &mut now[2], "How the Minecraft server is doing", "When someone types /server");
    });
    panes::sec(ui, k, "What it tells only you", "", |ui| {
        panes::sw(ui, k, &mut now[3], "Help, reports and failed installs", "In a direct message");
    });
    if now != before {
        app.discord.revert();
        let form = &mut app.discord.form;
        [form.announce, form.hatches, form.status, form.alerts] = now;
        if !discord_card::save_form(app) {
            let why = app.discord.result.clone().and_then(Result::err).unwrap_or_default();
            app.toast.say(why, true);
        }
    }
}

pub fn token_pop(app: &mut App, ctx: &egui::Context) {
    let changed = app.discord.form != app.discord.saved;
    let mut check = false;
    let (closed, save) = popups::form(ctx, "Address and token", "Save", changed, |ui, k| {
        panes::field(ui, k, "The bot\u{2019}s address", &mut app.discord.form.url, "http://127.0.0.1:3000");
        panes::password(ui, k, "Banada link token", &mut app.discord.form.token, "From the bot\u{2019}s log");
        panes::fade(ui, k, "Not the panel password. This one can only post updates and message you.");
        panes::gap(ui, k, 10.0);
        match &app.discord.result {
            _ if app.discord.asking() => panes::loading(ui, k, "Asking the bot\u{2026}"),
            Some(Ok(words)) => {
                panes::st(ui, k, MI, words);
            }
            Some(Err(why)) => {
                panes::say(ui, k, 14.0, ER, why);
            }
            None => {}
        }
        let ready = app.discord.form.is_set_up() && !app.discord.asking();
        panes::bt(ui, k, |ui| check = panes::btn_big(ui, k, if ready { Btn::Line(CY) } else { Btn::Off }, "Check").clicked());
    });
    // Checking saves first: what was checked is what is used.
    if check && discord_card::save_form(app) {
        discord_card::check(app);
    }
    if save && discord_card::save_form(app) {
        app.bot.pop = None;
    } else if closed {
        app.discord.revert();
        app.bot.pop = None;
    }
}

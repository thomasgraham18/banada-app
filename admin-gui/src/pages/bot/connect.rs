//! Not connected: no link pasted yet, or the bot that was connected isn't
//! answering.

use banada_admin::botpanel::CallError;
use banada_ui::{
    panes::{self, Art, Btn, Card, Cell, Cta, Page, Row, Track::*, Tracks, CY, ER, MI, VI},
    sticker::Sticker,
};
use eframe::egui;

use super::link;
use crate::{
    app::App,
    bot_page::Tag,
};

pub fn draw(app: &mut App, ui: &mut egui::Ui, p: Page) {
    let k = p.k;
    let tracks = Tracks::new(&[Fix(580.0), Fr(1.0)]).wide(&[Fix(700.0), Fr(1.0)]).small(&[Fr(1.0), Fr(1.0)]);
    panes::grid(ui, p, "bot-off", &tracks, &[Cell::full(), Cell::scroll()], |ui, i| {
        if i == 0 {
            card(app, ui, p);
            return;
        }
        panes::sec(ui, k, "Where is that link?", "", |ui| {
            Row::new("Open Docker Desktop").sub("The bot lives in there").number("1", MI, 14.0).show(ui, k);
            Row::new("Click banadabot, then Logs").number("2", MI, 14.0).show(ui, k);
            Row::new("Copy the line with \u{201c}Web panel\u{201d}").number("3", MI, 14.0).show(ui, k);
        });
        if let Some(why) = app.bot.down.clone() {
            let egui = ui.ctx().clone();
            let (name, sub) = match why {
                CallError::Offline => ("The bot isn\u{2019}t answering".to_owned(), "Check that Docker Desktop is running".to_owned()),
                CallError::Refused => ("The bot didn\u{2019}t accept the password".to_owned(), "Paste the panel link again".to_owned()),
                other => ("The bot can\u{2019}t be used".to_owned(), other.to_string()),
            };
            panes::sec(ui, k, "It was connected before?", "", |ui| {
                let idle = !app.bot.busy(&Tag::Status);
                Row::new(&name).sub(&sub).dot(ER).show_with(ui, k, |ui| {
                    if panes::btn(ui, k, if idle { Btn::Line(CY) } else { Btn::Off }, "Try again").clicked() {
                        app.bot.try_again(&egui);
                    }
                });
            });
        }
        // Posting works without the panel, so it can be set up from here.
        panes::sec(ui, k, "What Banada tells the bot", "Works without the panel", |ui| {
            link::hooked(app, ui, k);
            link::switches(app, ui, k);
        });
    });
}

/// "Say hello": the one box the panel link is pasted into.
fn card(app: &mut App, ui: &mut egui::Ui, p: Page) {
    let k = p.k;
    let egui = ui.ctx().clone();
    Card::new("Say hello", VI).art(Art::Sticker(Sticker::Bandstand)).show(ui, p, |ui| {
        panes::says(ui, k, "Paste the link the bot shows when it starts. You do this once.", "");
        // The link carries the password: never shown, never in an error.
        let typed = panes::password(ui, k, "The bot\u{2019}s link", &mut app.bot.link_box, "http://127.0.0.1:3000/#token=\u{2026}");
        let entered = typed.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
        if let Some((ok, words)) = &app.bot.said {
            panes::gap(ui, k, 8.0);
            panes::say(ui, k, 14.0, if *ok { MI } else { ER }, words);
        }
        panes::gap(ui, k, 16.0);
        let ready = !app.bot.busy(&Tag::Connect) && !app.bot.link_box.trim().is_empty();
        if panes::cta(ui, k, Cta::Full, "Connect", ready).clicked() || entered {
            app.bot.connect(&egui);
        }
        panes::fade(ui, k, "The password is stored encrypted on this PC and only ever sent to this PC.");
    });
}

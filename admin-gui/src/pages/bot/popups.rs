//! The pop-ups of the Bot page: the questions before something is taken away,
//! and the small forms.

use banada_ui::panes::{self, Btn, Cta, CY, ER, VI};
use eframe::egui;

use super::{link, roles_group};
use crate::app::App;

/// The pop-up that is open, besides a question (`bot_page::Confirm`).
pub enum Pop {
    /// The bot's address and the link token.
    Token,
    NewMenu { name: String, kind: usize },
    /// Which roles may pick from the chosen menu.
    Who,
    /// The emoji of one option: (menu, option).
    Emoji(usize, usize),
}

pub fn draw(app: &mut App, ctx: &egui::Context) {
    question(app, ctx);
    match app.bot.pop {
        Some(Pop::Token) => link::token_pop(app, ctx),
        Some(Pop::NewMenu { .. }) => roles_group::new_menu_pop(app, ctx),
        Some(Pop::Who) => roles_group::who_pop(app, ctx),
        Some(Pop::Emoji(menu, option)) => roles_group::emoji_pop(app, ctx, menu, option),
        None => {}
    }
}

fn question(app: &mut App, ctx: &egui::Context) {
    let Some(ask) = &app.bot.confirm else { return };
    let k = panes::window_scale(ctx);
    let (mut yes, mut no) = (false, false);
    let closed = panes::ask(ctx, k, &ask.title, ER, false, |ui| {
        panes::say(ui, k, 16.0, panes::TX, &ask.words);
        panes::gap(ui, k, 18.0);
        panes::acts(ui, k, |ui| {
            no = panes::btn_big(ui, k, Btn::Quiet, "Not now").clicked();
            yes = panes::btn_big(ui, k, Btn::Line(ER), &ask.yes).clicked();
        });
    });
    if yes {
        app.bot.confirmed = app.bot.confirm.take().map(|a| a.key);
        ctx.request_repaint();
    } else if no || closed {
        app.bot.confirm = None;
    }
}

/// The frame of a form: its body, then "Not now" and the coral button.
/// Returns (closed, pressed).
pub(super) fn form(ctx: &egui::Context, title: &str, yes: &str, ready: bool, body: impl FnOnce(&mut egui::Ui, panes::K)) -> (bool, bool) {
    let k = panes::window_scale(ctx);
    let (mut pressed, mut no) = (false, false);
    let color = if title.starts_with("Address") { CY } else { VI };
    let closed = panes::ask(ctx, k, title, color, false, |ui| {
        body(ui, k);
        panes::gap(ui, k, 18.0);
        panes::acts(ui, k, |ui| {
            no = panes::btn_big(ui, k, Btn::Quiet, "Not now").clicked();
            pressed = panes::cta(ui, k, Cta::Small, yes, ready).clicked();
        });
    });
    (closed || no, pressed)
}

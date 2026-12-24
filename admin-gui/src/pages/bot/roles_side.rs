//! How the menus look in Discord, what is done with them, the bot's log of it
//! and who picked what lately.

use banada_ui::{
    panes::{self, Art, Card, Cta, Page, Row, AM, CY, ER, MUT, TX, VI},
    sticker::Sticker,
};
use eframe::egui::{self, Rect, UiBuilder};

use crate::{
    app::App,
    bot_page::{
        roles::{self, Board},
        text, Tag,
    },
};

pub fn draw(app: &mut App, ui: &mut egui::Ui, p: Page, board: &Board) {
    let k = p.k;
    let egui = ui.ctx().clone();
    let server_roles = app.bot.refs.get(&app.bot.guild).and_then(|r| r.roles.clone()).unwrap_or_default();
    let preview = app.bot.roles.preview.clone();
    let paint = |ui: &mut egui::Ui, rect: Rect| {
        let mut inside = ui.new_child(UiBuilder::new().id_salt("preview").max_rect(rect));
        inside.set_clip_rect(rect.intersect(ui.clip_rect()));
        egui::ScrollArea::vertical().id_salt("preview").auto_shrink([false, false]).show(&mut inside, |ui| {
            ui.spacing_mut().item_spacing = egui::Vec2::ZERO;
            if preview.is_empty() {
                panes::fade(ui, k, "Nothing to post yet.");
                return;
            }
            panes::chat(ui, k, Sticker::SnowWalrus, "Banada", "App", "", |ui| {
                for message in &preview {
                    let words = roles::drawable(&roles::readable(&text(&message["content"]), &server_roles));
                    panes::say(ui, k, 15.0, TX, &words);
                    if message["tooLong"] == true {
                        let words = format!("Too long for Discord ({} of 2000). Split this message.", text(&message["length"]));
                        panes::say(ui, k, 14.0, ER, &words);
                    }
                    panes::gap(ui, k, 14.0);
                }
            });
        });
    };
    let dirty = app.bot.roles.board.as_ref() != app.bot.roles.saved.as_ref() || app.bot.roles.board.as_ref() != Some(board);
    let idle = !app.bot.roles.running() && !app.bot.busy(&Tag::BoardRun) && !app.bot.busy(&Tag::BoardSave);
    let (mut publish, mut save, mut undo, mut create, mut restyle, mut repost) = (false, false, false, false, false, false);
    Card::new("In Discord", VI).title_size(56.0).art(Art::Paint(&paint)).art_high(360.0).show(ui, p, |ui| {
        if dirty {
            panes::say(ui, k, 15.0, AM, "You have changes that aren\u{2019}t in Discord yet.");
            panes::gap(ui, k, 10.0);
        }
        publish = panes::cta(ui, k, Cta::Full, "Publish to Discord", idle).clicked();
        panes::bt(ui, k, |ui| {
            let look = |on: bool| if on { CY } else { MUT };
            save = panes::lk_in(ui, k, look(dirty && idle), "Save").clicked() && dirty && idle;
            if dirty {
                undo = panes::lk_in(ui, k, look(idle), "Undo changes").clicked() && idle;
            }
            create = panes::lk_in(ui, k, look(idle), "Make missing roles").clicked() && idle;
            restyle = panes::lk_in(ui, k, look(idle), "Restyle roles").clicked() && idle;
            repost = panes::lk_in(ui, k, look(idle), "Post all again").clicked() && idle;
        });
    });
    // What is typed this frame is part of what is sent.
    let keep = |app: &mut App| app.bot.roles.board = Some(board.clone());
    if publish {
        keep(app);
        roles::save_and_run(&mut app.bot, &egui, "publish");
    }
    if save {
        keep(app);
        app.bot.roles.then = None;
        roles::save(&mut app.bot, &egui);
    }
    if app.bot.sure("undo-board", undo, "Undo your changes?", "The menus go back to how they were last saved.", "Undo them") {
        app.bot.roles.board = app.bot.roles.saved.clone();
    }
    if create {
        keep(app);
        roles::save_and_run(&mut app.bot, &egui, "create-roles");
    }
    if app.bot.sure("restyle", restyle, "Restyle the roles?", "Every role on the menus gets the colour and icon set here.", "Restyle") {
        roles::save_and_run(&mut app.bot, &egui, "restyle");
    }
    if app.bot.sure("repost", repost, "Post all menus again?", "The old messages go, and new ones take their place. Everyone keeps their roles.", "Post again") {
        roles::save_and_run(&mut app.bot, &egui, "repost");
    }
    panes::gap(ui, k, 20.0);
    log(app, ui, k);
}

fn log(app: &App, ui: &mut egui::Ui, k: panes::K) {
    let job = &app.bot.roles.job;
    if let Some(name) = job["name"].as_str().filter(|n| !n.is_empty()) {
        let running = if app.bot.roles.running() { "Running\u{2026}" } else { "" };
        panes::sec(ui, k, name, running, |ui| {
            let color = if job["ok"] == false { ER } else { TX };
            for line in job["lines"].as_array().into_iter().flatten() {
                panes::say(ui, k, 14.0, color, &roles::drawable(&text(line)));
            }
        });
    }
    panes::sec(ui, k, "Latest picks", "", |ui| {
        if app.bot.roles.activity.is_empty() {
            panes::fade(ui, k, "Nothing yet.");
        }
        let now = banada_admin::usage::now_secs();
        for (i, pick) in app.bot.roles.activity.iter().take(8).enumerate() {
            let words = roles::drawable(&text(&pick["text"]));
            let ago = pick["time"].as_u64().map(|t: u64| banada_admin::usage::format_ago(t / 1000, now)).unwrap_or_default();
            ui.push_id(i, |ui| {
                Row::new(&words).sub(&ago).thin().show(ui, k);
            });
        }
    });
}

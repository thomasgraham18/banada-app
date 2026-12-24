//! Bot > Role menus: the reaction-role board. One board per server; the bot
//! renders the preview and does the posting, this only edits.

use banada_ui::panes::{self, Btn, Cell, Page, Row, Track::*, Tracks, CY};
use eframe::egui;

use super::{choose, popups::Pop, roles_group, roles_side, server_pick};
use crate::{
    app::App,
    bot_page::{
        channel_choices,
        roles::{self, Board, MAX_GROUPS},
        Tag,
    },
};

pub fn draw(app: &mut App, ui: &mut egui::Ui, p: Page) {
    let k = p.k;
    let egui = ui.ctx().clone();
    if app.bot.guilds().is_empty() {
        panes::fade(ui, k, "The bot is not in any server yet.");
        return;
    }
    app.bot.want_refs(&egui);
    let guild = app.bot.guild.clone();
    if app.bot.roles.server != guild {
        app.bot.want(&egui, Tag::Board(guild.clone()), format!("/api/reaction-roles?guild={guild}"));
    }
    roles::poll(&mut app.bot, &egui);
    if app.bot.roles.server != guild || app.bot.roles.board.is_none() {
        // A board with changes keeps its server until they are saved or
        // dropped, so there is always a way back to another one.
        server_pick(app, ui, k);
        if app.bot.failed(&Tag::Board(guild)) {
            panes::fade(ui, k, "Couldn\u{2019}t read this server\u{2019}s menus.");
            panes::bt(ui, k, |ui| {
                if panes::btn(ui, k, Btn::Line(CY), "Try again").clicked() {
                    app.bot.forget_failures();
                }
            });
        } else {
            panes::loading(ui, k, "Reading the menus\u{2026}");
        }
        return;
    }
    let Some(mut board) = app.bot.roles.board.clone() else { return };
    let before = board.clone();
    let tracks = Tracks::new(&[Fix(280.0), Fr(1.2), Fr(1.0)]).wide(&[Fix(380.0), Fr(1.3), Fr(1.0)]);
    panes::grid(ui, p, "bot-role-cols", &tracks, &[Cell::scroll(), Cell::scroll(), Cell::span()], |ui, column| match column {
        0 => list(app, ui, p, &mut board),
        1 => roles_group::draw(app, ui, p, &mut board),
        _ => roles_side::draw(app, ui, p, &board),
    });
    // A server picked just now brings its own board: this one isn't written
    // over it, and "Publish" or "Undo" below already set theirs.
    if board != before && app.bot.roles.board.as_ref() == Some(&before) {
        app.bot.roles.changed_at = Some(std::time::Instant::now());
        app.bot.said = None;
        app.bot.roles.board = Some(board);
    }
}

/// The menus, and where they are.
fn list(app: &mut App, ui: &mut egui::Ui, p: Page, board: &mut Board) {
    let k = p.k;
    let egui = ui.ctx().clone();
    if app.bot.roles.dirty() {
        if app.bot.guilds().len() > 1 {
            panes::fade(ui, k, "Save or undo your changes to pick another server.");
            panes::gap(ui, k, 8.0);
        }
    } else if server_pick(app, ui, k) {
        panes::gap(ui, k, 14.0);
    }
    let at = app.bot.roles.group.min(board.groups.len().saturating_sub(1));
    let mut template = false;
    panes::sec(ui, k, "Menus", "Pick your own role", |ui| {
        if board.groups.is_empty() {
            panes::fade(ui, k, "No menus yet.");
        }
        for (i, group) in board.groups.iter().enumerate() {
            let count: usize = group.menus.iter().map(|m| m.options.len()).sum();
            let name = if group.name.is_empty() { "Unnamed" } else { &group.name };
            let sub = format!("{count} to pick from");
            ui.push_id(i, |ui| {
                if Row::new(name).sub(&sub).on(i == at).show(ui, k).clicked() {
                    app.bot.roles.group = i;
                }
            });
        }
        let busy = app.bot.busy(&Tag::Template);
        panes::bt(ui, k, |ui| {
            let room = board.groups.len() < MAX_GROUPS;
            if panes::btn(ui, k, if room { Btn::Line(CY) } else { Btn::Off }, "Add a menu").clicked() {
                app.bot.pop = Some(Pop::NewMenu { name: String::new(), kind: 0 });
            }
            template = panes::btn(ui, k, if busy { Btn::Off } else { Btn::Quiet }, "Start from an example").clicked();
        });
    });
    if app.bot.sure("template", template, "Start from the example?", "The menus here are replaced by the example ones. Nothing changes in Discord until you publish.", "Use the example") {
        app.bot.ask(&egui, Tag::Template, "GET", "/api/reaction-roles/template".into(), None);
    }
    let channels: Vec<_> = channel_choices(app.bot.refs.get(&app.bot.guild), "text");
    panes::sec(ui, k, "Where they are", "", |ui| {
        choose(ui, k, "Channel", &mut board.channel_id, &channels);
        panes::sw(ui, k, &mut board.remove_unknown, "Remove other reactions", "Ones that aren\u{2019}t on the list");
        panes::sw(ui, k, &mut board.raise_new_roles, "New roles go under the bot\u{2019}s", "So their colours show");
        panes::area(ui, k, "Intro message (optional, posted first)", &mut board.intro.content, "", 3);
    });
}

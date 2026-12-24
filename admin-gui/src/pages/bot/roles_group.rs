//! The chosen role menu: how it works, its messages and what each offers.

use banada_ui::tip::Tip as _;
use banada_ui::panes::{self, Btn, Page, CY, ER, MUT};
use eframe::egui;

use super::{choose, popups, Pop};
use crate::{
    app::App,
    bot_page::{
        role_choices,
        roles::{self, Board, Choice, Group, Menu, MAX_MENUS, MAX_OPTIONS},
        text,
    },
};

const KINDS: [(&str, &str); 3] = [("colour", "Colour roles"), ("icon", "Role icons"), ("plain", "Plain roles")];

pub fn draw(app: &mut App, ui: &mut egui::Ui, p: Page, board: &mut Board) {
    let k = p.k;
    let at = app.bot.roles.group.min(board.groups.len().saturating_sub(1));
    let roles = role_choices(app.bot.refs.get(&app.bot.guild));
    let Some(group) = board.groups.get_mut(at) else {
        panes::fade(ui, k, "Add a menu, or start from an example.");
        return;
    };
    let mut remove_group = false;
    let title = if group.name.is_empty() { "Menu".to_owned() } else { group.name.clone() };
    panes::sec(ui, k, &title, "", |ui| {
        panes::field(ui, k, "Name (only shown here)", &mut group.name, "");
        let kinds: Vec<_> = KINDS.iter().map(|(v, l)| ((*v).to_owned(), (*l).to_owned())).collect();
        choose(ui, k, "Kind", &mut group.kind, &kinds);
        panes::field(ui, k, "Role name prefix", &mut group.role_prefix, "");
        panes::area(ui, k, "Header (above the first message)", &mut group.header, "", 2);
        panes::sw(ui, k, &mut group.exclusive, "Only one at a time", "Picking a new one takes the old one off");
        let who = match group.required_role_ids.len() {
            0 => "Everyone".to_owned(),
            n => banada_ui::plural(n, "role"),
        };
        panes::Row::new("Who may pick").sub(&who).show_with(ui, k, |ui| {
            if panes::btn(ui, k, Btn::Quiet, "Change who may pick").clicked() {
                app.bot.pop = Some(Pop::Who);
            }
        });
    });
    let colour = group.kind == "colour";
    let count = group.menus.len();
    let mut gone = None;
    for (mi, menu) in group.menus.iter_mut().enumerate() {
        let head = format!("Message {}", mi + 1);
        ui.push_id(("menu", menu.id.clone()), |ui| {
            panes::sec(ui, k, &head, "", |ui| {
                panes::field(ui, k, "Title", &mut menu.title, "");
                panes::field(ui, k, "Under the title", &mut menu.description, "");
                panes::field(ui, k, "Note under the list", &mut menu.note, "");
                panes::gap(ui, k, 8.0);
                options(app, ui, k, mi, menu, colour, &roles);
                let mut remove = false;
                panes::bt(ui, k, |ui| {
                    let room = menu.options.len() < MAX_OPTIONS;
                    let words = if colour { "Add a colour" } else { "Add a choice" };
                    if panes::btn(ui, k, if room { Btn::Line(CY) } else { Btn::Off }, words).clicked() {
                        menu.options.push(Choice { id: roles::new_id(), ..Default::default() });
                    }
                    remove = panes::btn(ui, k, Btn::Quiet, "Remove message").clicked();
                });
                let key = format!("remove-menu-{}", menu.id);
                if app.bot.sure(&key, remove, "Remove this message?", "It and its choices go from the menu. Discord changes when you publish.", "Remove it") {
                    gone = Some(mi);
                }
            });
        });
    }
    let mut remove = false;
    panes::bt(ui, k, |ui| {
        if panes::btn(ui, k, if count < MAX_MENUS { Btn::Quiet } else { Btn::Off }, "Add a message").clicked() {
            group.menus.push(Menu { id: roles::new_id(), title: "New menu".into(), ..Default::default() });
        }
        remove = panes::btn(ui, k, Btn::Line(ER), "Remove this menu").clicked();
    });
    if app.bot.sure("remove-group", remove, "Remove this menu?", "All its messages and choices go. Discord changes when you publish.", "Remove it") {
        remove_group = true;
    }
    panes::gap(ui, k, 20.0);
    if let Some(mi) = gone {
        group.menus.remove(mi);
    }
    if remove_group {
        board.groups.remove(at);
        app.bot.roles.group = at.saturating_sub(1);
    }
}

fn colour_button(ui: &mut egui::Ui, value: &mut String, hint: &str) {
    let mut rgb = roles::colour_of(value).unwrap_or([0x80, 0x80, 0x80]);
    let response = ui.color_edit_button_srgb(&mut rgb);
    let name = hint.to_owned();
    ui.ctx().accesskit_node_builder(response.id, |node| node.set_label(name));
    if response.tip(hint).changed() {
        *value = format!("#{:02X}{:02X}{:02X}", rgb[0], rgb[1], rgb[2]);
    }
}

/// One choice: emoji, name, role, code, colours and its place.
fn options(app: &mut App, ui: &mut egui::Ui, k: panes::K, mi: usize, menu: &mut Menu, colour: bool, roles: &[(String, String)]) {
    let count = menu.options.len();
    let (mut swap, mut remove) = (None, None);
    let mut choices = vec![(String::new(), "No role yet".to_owned())];
    choices.extend_from_slice(roles);
    for (i, option) in menu.options.iter_mut().enumerate() {
        ui.push_id(("option", i), |ui| {
            panes::split(ui, k, 2, 10.0, |ui, side| {
                if side == 0 {
                    panes::input(ui, k, &mut option.label, panes::Field { hint: "Name", ..Default::default() });
                } else {
                    panes::gap(ui, k, 3.0);
                    choose(ui, k, "", &mut option.role_id, &choices);
                }
            });
            ui.add_space(k.l(6.0));
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = k.v(8.0, 6.0);
                let emoji = if option.emoji.is_empty() { "Emoji".to_owned() } else { roles::drawable(&option.emoji) };
                if panes::button(ui, k, Btn::Quiet, panes::Size::Usual, &emoji, "Emoji").clicked() {
                    app.bot.pop = Some(Pop::Emoji(mi, i));
                }
                ui.allocate_ui(k.v(80.0, 42.0), |ui| {
                    ui.set_width(k.l(80.0));
                    panes::input(ui, k, &mut option.code, panes::Field { hint: "Code", ..Default::default() });
                });
                if colour {
                    colour_button(ui, &mut option.colour, "Colour");
                    colour_button(ui, &mut option.colour2, "Second colour, for a gradient");
                    if !option.colour2.is_empty() && panes::btn(ui, k, Btn::Quiet, "No gradient").clicked() {
                        option.colour2.clear();
                    }
                    if panes::toggle(ui, k, option.holo, "Holographic") {
                        option.holo = !option.holo;
                    }
                }
                if panes::btn(ui, k, if i > 0 { Btn::Quiet } else { Btn::Off }, "Up").clicked() {
                    swap = Some(i - 1);
                }
                if panes::btn(ui, k, if i + 1 < count { Btn::Quiet } else { Btn::Off }, "Down").clicked() {
                    swap = Some(i);
                }
                if panes::btn(ui, k, Btn::Quiet, "Remove").clicked() {
                    remove = Some(i);
                }
            });
            panes::gap(ui, k, 10.0);
            panes::hair(ui, k);
            panes::gap(ui, k, 10.0);
        });
    }
    if let Some(i) = swap {
        menu.options.swap(i, i + 1);
    }
    if let Some(i) = remove {
        menu.options.remove(i);
    }
}

/// The chosen menu of the board, to be changed from a pop-up.
fn chosen(app: &mut App) -> Option<&mut Group> {
    let at = app.bot.roles.group;
    let groups = &mut app.bot.roles.board.as_mut()?.groups;
    let at = at.min(groups.len().saturating_sub(1));
    groups.get_mut(at)
}

pub fn new_menu_pop(app: &mut App, ctx: &egui::Context) {
    let Some(Pop::NewMenu { name, kind }) = &mut app.bot.pop else { return };
    let ready = !name.trim().is_empty();
    let (closed, add) = popups::form(ctx, "A new menu", "Add it", ready, |ui, k| {
        panes::field(ui, k, "What is it called", name, "Like: Games I play");
        panes::lab(ui, k, "Kind");
        if let Some(i) = panes::seg(ui, k, &["Colours", "Icons", "Plain roles"], *kind) {
            *kind = i;
        }
    });
    if add {
        let (name, kind) = (name.trim().to_owned(), KINDS[(*kind).min(2)].0.to_owned());
        if let Some(board) = &mut app.bot.roles.board {
            board.groups.push(Group { id: roles::new_id(), name, exclusive: kind == "colour", kind, ..Default::default() });
            app.bot.roles.group = board.groups.len() - 1;
            app.bot.roles.changed_at = Some(std::time::Instant::now());
        }
        app.bot.pop = None;
        app.toast.say("Added. It isn\u{2019}t in Discord yet.", false);
    } else if closed {
        app.bot.pop = None;
    }
}

pub fn who_pop(app: &mut App, ctx: &egui::Context) {
    let roles = role_choices(app.bot.refs.get(&app.bot.guild));
    let k = panes::window_scale(ctx);
    let mut done = false;
    let closed = panes::ask(ctx, k, "Who may pick", panes::VI, false, |ui| {
        panes::say(ui, k, 15.0, MUT, "With none switched on, everyone may.");
        let Some(group) = chosen(app) else { return };
        for (id, name) in &roles {
            let mut on = group.required_role_ids.contains(id);
            ui.push_id(id, |ui| {
                if panes::sw(ui, k, &mut on, name, "").clicked() {
                    if on {
                        group.required_role_ids.push(id.clone());
                    } else {
                        group.required_role_ids.retain(|r| r != id);
                    }
                }
            });
        }
        panes::gap(ui, k, 18.0);
        panes::acts(ui, k, |ui| done = panes::btn_big(ui, k, Btn::Line(CY), "Done").clicked());
    });
    if done || closed {
        app.bot.pop = None;
    }
}

pub fn emoji_pop(app: &mut App, ctx: &egui::Context, menu: usize, option: usize) {
    let emojis: Vec<(String, String)> = app
        .bot
        .refs
        .get(&app.bot.guild)
        .and_then(|r| r.emojis.as_ref())
        .map(|list| list.iter().map(|e| (text(&e["text"]), format!(":{}:", text(&e["name"])))).collect())
        .unwrap_or_default();
    let k = panes::window_scale(ctx);
    let mut done = false;
    let closed = panes::ask(ctx, k, "Its emoji", panes::VI, false, |ui| {
        let Some(choice) = chosen(app).and_then(|g| g.menus.get_mut(menu)).and_then(|m| m.options.get_mut(option)) else { return };
        panes::field(ui, k, "Emoji", &mut choice.emoji, "Paste one");
        if !emojis.is_empty() {
            panes::lab(ui, k, "From your server");
            panes::bt(ui, k, |ui| {
                for (value, name) in &emojis {
                    if panes::btn(ui, k, Btn::Quiet, name).clicked() {
                        value.clone_into(&mut choice.emoji);
                        done = true;
                    }
                }
            });
        }
        panes::gap(ui, k, 18.0);
        panes::acts(ui, k, |ui| done |= panes::btn_big(ui, k, Btn::Line(CY), "Done").clicked());
    });
    if done || closed {
        app.bot.roles.changed_at = Some(std::time::Instant::now());
        app.bot.pop = None;
    }
}

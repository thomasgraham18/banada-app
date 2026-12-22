//! Bot > Role menus: the reaction-role board (`utils/reactionRoles.js` in the
//! bot). One board per server; the bot renders the preview and does the
//! posting, this only edits.

use std::time::{Duration, Instant};

use banada_ui::{self as kit, neon};
use eframe::egui::{self, RichText};
use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};

use super::{channel_choices, pick, role_choices, text, text_box, BotUi, Tag};
use crate::{layout, theme::*};

/// The bot's limits.
const MAX_OPTIONS: usize = 20;
const MAX_MENUS: usize = 15;
const MAX_GROUPS: usize = 10;
const JOB_EVERY: Duration = Duration::from_secs(1);
const ACTIVITY_EVERY: Duration = Duration::from_secs(5);
/// How long typing rests before the preview is drawn again.
const PREVIEW_AFTER: Duration = Duration::from_millis(400);

/// Fields this Admin doesn't know are kept (`rest`), so saving can't lose them.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Board {
    guild_id: String,
    channel_id: String,
    remove_unknown: bool,
    raise_new_roles: bool,
    intro: Intro,
    groups: Vec<Group>,
    #[serde(flatten)]
    rest: Map<String, Value>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Intro {
    content: String,
    #[serde(flatten)]
    rest: Map<String, Value>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Group {
    id: String,
    name: String,
    kind: String,
    role_prefix: String,
    exclusive: bool,
    required_role_ids: Vec<String>,
    header: String,
    menus: Vec<Menu>,
    #[serde(flatten)]
    rest: Map<String, Value>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Menu {
    id: String,
    title: String,
    description: String,
    note: String,
    options: Vec<Choice>,
    #[serde(flatten)]
    rest: Map<String, Value>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Choice {
    id: String,
    code: String,
    label: String,
    emoji: String,
    role_id: String,
    colour: String,
    colour2: String,
    holo: bool,
    #[serde(flatten)]
    rest: Map<String, Value>,
}

#[derive(Default)]
pub struct State {
    /// The server whose board `board` is.
    server: String,
    board: Option<Board>,
    saved: Option<Board>,
    group: usize,
    /// The board last sent to be saved.
    sent: Option<Board>,
    /// What to run once the save is through.
    then: Option<&'static str>,
    preview: Vec<Value>,
    previewed: Option<Board>,
    changed_at: Option<Instant>,
    job: Value,
    asked_job: Option<Instant>,
    activity: Vec<Value>,
    asked_activity: Option<Instant>,
}

impl State {
    fn dirty(&self) -> bool {
        self.board != self.saved
    }

    fn running(&self) -> bool {
        self.job["running"] == true
    }
}

pub(super) fn answered(bot: &mut BotUi, egui: &egui::Context, tag: Tag, answer: Value) {
    let r = &mut bot.roles;
    match tag {
        Tag::Board(server) if server == bot.guild => {
            let board: Board = serde_json::from_value(answer).unwrap_or_default();
            r.server = server;
            r.saved = Some(board.clone());
            r.board = Some(board);
            r.group = r.group.min(r.board.as_ref().map_or(0, |b| b.groups.len().saturating_sub(1)));
            r.previewed = None;
        }
        Tag::BoardSave => {
            let board: Board = serde_json::from_value(answer).unwrap_or_default();
            if board.guild_id != r.server {
                return;
            }
            // What was typed while it saved stays, and is still unsaved.
            if r.sent == r.board {
                r.board = Some(board.clone());
            }
            r.saved = Some(board);
            if let Some(action) = r.then.take() {
                run(bot, egui, action);
            } else {
                bot.said = Some((true, "Saved.".into()));
            }
        }
        Tag::BoardRun | Tag::Job => {
            let was = r.running();
            r.job = answer;
            if was && !r.running() {
                // The bot filled in role and message ids: read it again.
                if !r.dirty() {
                    r.server.clear();
                }
                bot.refs.remove(&bot.guild);
            }
        }
        Tag::Preview => r.preview = answer.as_array().cloned().unwrap_or_default(),
        Tag::Template => {
            if let (Some(board), Ok(groups)) = (&mut r.board, serde_json::from_value(answer["groups"].clone())) {
                board.groups = groups;
                r.group = 0;
            }
        }
        Tag::Activity => r.activity = answer.as_array().cloned().unwrap_or_default(),
        _ => {}
    }
}

fn save(bot: &mut BotUi, egui: &egui::Context) {
    let Some(board) = bot.roles.board.clone() else { return };
    let body = serde_json::to_value(&board).unwrap_or_default();
    bot.roles.sent = Some(board);
    bot.ask(egui, Tag::BoardSave, "PUT", "/api/reaction-roles".into(), Some(body));
}

fn run(bot: &mut BotUi, egui: &egui::Context, action: &str) {
    let body = json!({ "guildId": bot.roles.server });
    bot.ask(egui, Tag::BoardRun, "POST", format!("/api/reaction-roles/{action}"), Some(body));
}

/// Save first if anything changed, then do `action`.
fn save_and_run(bot: &mut BotUi, egui: &egui::Context, action: &'static str) {
    if bot.roles.dirty() {
        bot.roles.then = Some(action);
        save(bot, egui);
    } else {
        run(bot, egui, action);
    }
}

/// An id for a new group, menu or option (the bot keeps what it is given).
fn new_id() -> String {
    let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default();
    format!("a{:x}", t.as_nanos() as u64 % 0xfff_ffff_ffff)
}

fn colour_of(hex: &str) -> Option<[u8; 3]> {
    let n = u32::from_str_radix(hex.strip_prefix('#').filter(|h| h.len() == 6)?, 16).ok()?;
    Some([(n >> 16) as u8, (n >> 8) as u8, n as u8])
}

fn colour_button(ui: &mut egui::Ui, value: &mut String, hint: &str) {
    let mut rgb = colour_of(value).unwrap_or([0x80, 0x80, 0x80]);
    if ui.color_edit_button_srgb(&mut rgb).on_hover_text(hint).changed() {
        *value = format!("#{:02X}{:02X}{:02X}", rgb[0], rgb[1], rgb[2]);
    }
}

pub(super) fn draw(bot: &mut BotUi, ui: &mut egui::Ui) {
    let egui = ui.ctx().clone();
    let guilds = bot.guilds();
    if guilds.is_empty() {
        ui.label(RichText::new("The bot is not in any server yet.").color(kit::pal::muted()));
        return;
    }
    bot.want_refs(&egui);
    if bot.roles.server != bot.guild {
        let g = bot.guild.clone();
        bot.want(&egui, Tag::Board(g.clone()), format!("/api/reaction-roles?guild={g}"));
    }
    poll(bot, &egui);

    let dirty = bot.roles.dirty();
    if guilds.len() > 1 {
        ui.horizontal(|ui| {
            field_label(ui, "Server");
            let choices: Vec<_> = guilds.iter().map(|g| (g.id.clone(), g.name.clone())).collect();
            // A board with changes keeps its server until they are saved or dropped.
            ui.add_enabled_ui(!dirty, |ui| {
                if pick(ui, "bot-roles-server", &mut bot.guild, &choices, 240.0) {
                    bot.calls.failed.clear();
                }
            });
        });
    }
    if bot.roles.server != bot.guild || bot.roles.board.is_none() {
        ui.spinner();
        return;
    }
    actions(bot, ui);
    ui.add_space(10.0);
    editor(bot, ui);
}

/// The preview, the publish log and the picks, asked for as they go stale.
fn poll(bot: &mut BotUi, egui: &egui::Context) {
    if bot.roles.asked_job.is_none() || (bot.roles.running() && bot.roles.asked_job.is_some_and(|t| t.elapsed() >= JOB_EVERY)) {
        bot.roles.asked_job = Some(Instant::now());
        bot.ask(egui, Tag::Job, "GET", "/api/reaction-roles/job".into(), None);
    }
    if bot.roles.running() {
        egui.request_repaint_after(JOB_EVERY);
    }
    if bot.roles.asked_activity.is_none_or(|t| t.elapsed() >= ACTIVITY_EVERY) {
        bot.roles.asked_activity = Some(Instant::now());
        bot.ask(egui, Tag::Activity, "GET", "/api/reaction-roles/activity".into(), None);
    }
    if bot.roles.board != bot.roles.previewed {
        let wait = bot.roles.changed_at.map_or(Duration::ZERO, |t| PREVIEW_AFTER.saturating_sub(t.elapsed()));
        if wait.is_zero() && !bot.busy(&Tag::Preview) {
            if let Some(board) = bot.roles.board.clone() {
                let body = serde_json::to_value(&board).unwrap_or_default();
                bot.roles.previewed = Some(board);
                bot.ask(egui, Tag::Preview, "POST", "/api/reaction-roles/preview".into(), Some(body));
            }
        } else {
            egui.request_repaint_after(wait.max(Duration::from_millis(100)));
        }
    }
}

fn actions(bot: &mut BotUi, ui: &mut egui::Ui) {
    let egui = ui.ctx().clone();
    let dirty = bot.roles.dirty();
    let idle = !bot.roles.running() && !bot.busy(&Tag::BoardRun) && !bot.busy(&Tag::BoardSave);
    // The page's one coral button sits at the far right.
    let mut publish = false;
    kit::split_row(ui, |ui| {
        ui.horizontal_wrapped(|ui| {
            if outline_button(ui, "Save", dirty && idle) {
                bot.roles.then = None;
                save(bot, &egui);
            }
            if outline_button(ui, "Create missing roles", idle) {
                save_and_run(bot, &egui, "create-roles");
            }
            if bot.sure(ui, "restyle", "Restyle roles", idle) {
                save_and_run(bot, &egui, "restyle");
            }
            if bot.sure(ui, "repost", "Repost all", idle) {
                save_and_run(bot, &egui, "repost");
            }
            if dirty {
                if bot.sure(ui, "undo-board", "Undo changes", idle) {
                    bot.roles.board = bot.roles.saved.clone();
                }
                ui.label(RichText::new("Unsaved changes").color(kit::pal::amber()));
            }
        });
    }, |ui| publish = primary_button(ui, "Publish to Discord", idle));
    if publish {
        save_and_run(bot, &egui, "publish");
    }
}

fn editor(bot: &mut BotUi, ui: &mut egui::Ui) {
    let egui = ui.ctx().clone();
    let refs = bot.refs.get(&bot.guild);
    let channels = channel_choices(refs, "text");
    let roles = role_choices(refs);
    let emojis: Vec<(String, String)> = refs
        .and_then(|r| r.emojis.as_ref())
        .map(|list| list.iter().map(|e| (text(&e["text"]), format!(":{}:", text(&e["name"])))).collect())
        .unwrap_or_default();
    let Some(mut board) = bot.roles.board.clone() else { return };
    let before = board.clone();
    let mut template = false;

    let at = bot.roles.group.min(board.groups.len().saturating_sub(1));
    let mut remove_group = false;
    let two = board.groups.get(at).is_some_and(|g| g.menus.len() > 1);
    let mut parts = vec![neon::column(1.0, 0), neon::column(1.1, 0)];
    if two {
        parts.push(neon::column(1.1, 0));
    }
    parts.push(neon::column(1.0, 1));
    let last = parts.len() - 1;
    let mut gone = None;
    neon::columns(ui, &parts, |ui, part| {
        if part == last {
            beside(bot, ui);
            return;
        }
        if part == 0 {
            layout::card(ui, "Where it posts", |_| (), |ui| {
                field_label(ui, "Channel to post in");
                pick(ui, "board-channel", &mut board.channel_id, &channels, 260.0);
                ui.checkbox(&mut board.remove_unknown, "Remove reactions that are not one of the options");
                ui.checkbox(&mut board.raise_new_roles, "Put new roles just below the bot's role, so their colour shows");
                field_label(ui, "Intro message (optional, posted first)");
                text_box(ui, &mut board.intro.content, 2);
            });
            ui.add_space(neon::section_gap());
            layout::card(ui, "Groups", |_| (), |ui| {
                let names: Vec<&str> = board.groups.iter().map(|g| g.name.as_str()).collect();
                if let Some(i) = kit::name_tabs(ui, &names, at) {
                    bot.roles.group = i;
                }
                ui.horizontal_wrapped(|ui| {
                    if kit::small_button(ui, "Add group", board.groups.len() < MAX_GROUPS) {
                        board.groups.push(Group {
                            id: new_id(),
                            name: "New group".into(),
                            kind: "colour".into(),
                            exclusive: true,
                            ..Default::default()
                        });
                        bot.roles.group = board.groups.len() - 1;
                    }
                    template = bot.sure(ui, "template", "Load starter template", !bot.busy(&Tag::Template));
                });
                let Some(group) = board.groups.get_mut(at) else { return };
                neon::rule(ui);
                field_label(ui, "Group name (only shown here)");
                text_field(ui, &mut group.name, true);
                ui.horizontal_wrapped(|ui| {
                    field_label(ui, "Type");
                    let kinds = [("colour", "Colour roles"), ("icon", "Role icons"), ("plain", "Plain roles")]
                        .map(|(v, l)| (v.to_owned(), l.to_owned()));
                    pick(ui, "group-kind", &mut group.kind, &kinds, 150.0);
                    field_label(ui, "Role name prefix");
                    ui.add(egui::TextEdit::singleline(&mut group.role_prefix).desired_width(140.0));
                });
                ui.checkbox(&mut group.exclusive, "Members keep only one role from this group");
                egui::CollapsingHeader::new(match group.required_role_ids.len() {
                    0 => "Who may pick: everyone".to_owned(),
                    n => format!("Who may pick: {}", plural(n, "role")),
                })
                .id_salt("group-required")
                .show(ui, |ui| {
                    for (id, name) in &roles {
                        let mut on = group.required_role_ids.contains(id);
                        if ui.checkbox(&mut on, name).changed() {
                            if on {
                                group.required_role_ids.push(id.clone());
                            } else {
                                group.required_role_ids.retain(|r| r != id);
                            }
                        }
                    }
                });
                field_label(ui, "Header (above the first menu)");
                text_box(ui, &mut group.header, 2);
                remove_group = bot.sure(ui, "remove-group", "Remove group", true);
            });
            return;
        }
        // The group's menus, shared out between the middle columns.
        let Some(group) = board.groups.get_mut(at) else { return };
        let colour = group.kind == "colour";
        let across = last - 1;
        let count = group.menus.len();
        for (mi, menu) in group.menus.iter_mut().enumerate().filter(|(mi, _)| mi % across == part - 1) {
            let title = if menu.title.is_empty() { format!("Menu {}", mi + 1) } else { menu.title.clone() };
            layout::card(ui, &title, |_| (), |ui| {
                ui.push_id(("menu", menu.id.clone()), |ui| {
                    field_label(ui, "Menu title");
                    text_field(ui, &mut menu.title, true);
                    field_label(ui, "Description");
                    text_field(ui, &mut menu.description, true);
                    field_label(ui, "Note under the menu");
                    text_field(ui, &mut menu.note, true);
                    ui.add_space(6.0);
                    options(ui, menu, colour, &roles, &emojis);
                    ui.horizontal(|ui| {
                        let room = menu.options.len() < MAX_OPTIONS;
                        if kit::small_button(ui, if colour { "Add colour" } else { "Add option" }, room) {
                            menu.options.push(Choice { id: new_id(), ..Default::default() });
                        }
                        if bot.sure(ui, &format!("remove-menu-{}", menu.id), "Remove menu", true) {
                            gone = Some(mi);
                        }
                    });
                });
            });
            ui.add_space(neon::section_gap());
        }
        if part == 1 && kit::small_button(ui, "Add menu", count < MAX_MENUS) {
            group.menus.push(Menu { id: new_id(), title: "New menu".into(), ..Default::default() });
        }
    });
    if let (Some(mi), Some(group)) = (gone, board.groups.get_mut(at)) {
        group.menus.remove(mi);
    }
    if remove_group {
        board.groups.remove(at);
        bot.roles.group = at.saturating_sub(1);
    }
    if board != before {
        bot.roles.changed_at = Some(Instant::now());
        bot.said = None;
    }
    bot.roles.board = Some(board);
    if template {
        bot.ask(&egui, Tag::Template, "GET", "/api/reaction-roles/template".into(), None);
    }
}

/// One row per option: emoji, code, name, role, colours.
fn options(ui: &mut egui::Ui, menu: &mut Menu, colour: bool, roles: &[(String, String)], emojis: &[(String, String)]) {
    let count = menu.options.len();
    let mut swap = None;
    let mut remove = None;
    for (i, option) in menu.options.iter_mut().enumerate() {
        ui.push_id(("option", i), |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.add(egui::TextEdit::singleline(&mut option.emoji).hint_text("Emoji").desired_width(70.0));
                if !emojis.is_empty() {
                    ui.menu_button("Server emoji", |ui| {
                        for (value, name) in emojis {
                            if ui.button(name).clicked() {
                                value.clone_into(&mut option.emoji);
                                ui.close();
                            }
                        }
                    });
                }
                ui.add(egui::TextEdit::singleline(&mut option.code).hint_text("Code").desired_width(56.0));
                ui.add(egui::TextEdit::singleline(&mut option.label).hint_text("Name").desired_width(130.0));
                let mut choices = vec![(String::new(), "No role yet".to_owned())];
                choices.extend_from_slice(roles);
                pick(ui, "role", &mut option.role_id, &choices, 130.0);
                if colour {
                    colour_button(ui, &mut option.colour, "Colour");
                    colour_button(ui, &mut option.colour2, "Second colour, for a gradient");
                    if !option.colour2.is_empty() && kit::small_button(ui, "No gradient", true) {
                        option.colour2.clear();
                    }
                    ui.checkbox(&mut option.holo, "Holographic");
                }
                if kit::small_button(ui, "Up", i > 0) {
                    swap = Some(i - 1);
                }
                if kit::small_button(ui, "Down", i + 1 < count) {
                    swap = Some(i);
                }
                if kit::small_button(ui, "Remove", true) {
                    remove = Some(i);
                }
            });
            kit::divider(ui);
        });
    }
    if let Some(i) = swap {
        menu.options.swap(i, i + 1);
    }
    if let Some(i) = remove {
        menu.options.remove(i);
    }
}

/// How it will look in Discord, the publish log and who picked what lately.
fn beside(bot: &mut BotUi, ui: &mut egui::Ui) {
    let r = &bot.roles;
    if r.job["name"].as_str().is_some_and(|n| !n.is_empty()) {
        let running = if r.running() { " (running…)" } else { "" };
        layout::card(ui, &format!("{}{running}", text(&r.job["name"])), |_| (), |ui| {
            let color = if r.job["ok"] == false { kit::pal::error() } else { kit::pal::text_body() };
            for line in r.job["lines"].as_array().into_iter().flatten() {
                ui.label(RichText::new(text(line)).color(color));
            }
        });
        ui.add_space(10.0);
    }
    let roles = bot.refs.get(&bot.guild).and_then(|refs| refs.roles.clone()).unwrap_or_default();
    layout::card(ui, "How it looks in Discord", |_| (), |ui| {
        if r.preview.is_empty() {
            ui.label(RichText::new("Nothing to post yet.").color(kit::pal::muted()));
        }
        for message in &r.preview {
            ui.add_space(6.0);
            for line in drawable(&readable(&text(&message["content"]), &roles)).lines() {
                ui.label(RichText::new(line).color(kit::pal::text_body()));
            }
            if message["tooLong"] == true {
                let words = format!("Too long for Discord ({} of 2000). Split this menu.", text(&message["length"]));
                ui.label(RichText::new(words).color(kit::pal::error()));
            }
            kit::divider(ui);
        }
    });
    ui.add_space(10.0);
    layout::card(ui, "Latest picks", |_| (), |ui| {
        if r.activity.is_empty() {
            ui.label(RichText::new("Nothing yet.").color(kit::pal::muted()));
        }
        for pick in r.activity.iter().take(8) {
            ui.label(RichText::new(text(&pick["text"])).color(kit::pal::text_body()));
        }
    });
}

/// Emoji newer than the app's emoji font (orange heart and later) would be
/// empty boxes: a dot stands in.
fn drawable(content: &str) -> String {
    content
        .chars()
        // Joiners and "draw as emoji" marks have no look of their own.
        .filter(|c| !matches!(c, '\u{200D}' | '\u{FE0F}'))
        .map(|c| if matches!(c, '\u{1F900}'..='\u{1FAFF}') { '●' } else { c })
        .collect()
}

/// Discord's markup as plain words: role mentions by name, quote and
/// emphasis marks dropped, a server emoji as `:name:`.
fn readable(content: &str, roles: &[Value]) -> String {
    let mut out = String::new();
    let mut rest = content;
    while let Some(at) = rest.find('<') {
        out.push_str(&rest[..at]);
        rest = &rest[at..];
        let Some(end) = rest.find('>') else { break };
        let tag = &rest[1..end];
        if let Some(id) = tag.strip_prefix("@&") {
            let name = roles.iter().find(|r| r["id"] == id).map(|r| text(&r["name"]));
            out.push('@');
            out.push_str(name.as_deref().unwrap_or("unknown role"));
        } else if let Some(name) = tag.strip_prefix(':').or_else(|| tag.strip_prefix("a:")).and_then(|t| t.split(':').next()) {
            out.push(':');
            out.push_str(name);
            out.push(':');
        } else {
            out.push_str(&rest[..=end]);
        }
        rest = &rest[end + 1..];
    }
    out.push_str(rest);
    out.lines()
        .map(|line| {
            let line = line.strip_prefix('>').map_or(line, str::trim_start);
            let line = line.strip_prefix("-# ").or_else(|| line.strip_prefix("# ")).unwrap_or(line);
            line.replace("**", "").replace("__", "").replace('*', "")
        })
        .collect::<Vec<_>>()
        .join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_board_keeps_what_this_admin_does_not_know() {
        let from_bot = json!({
            "guildId": "1", "channelId": "2", "staleMessageIds": ["3"], "removeUnknown": true, "raiseNewRoles": false,
            "intro": { "content": "hi", "messageId": "4" },
            "groups": [{ "id": "g", "name": "Colours", "kind": "colour", "rolePrefix": "Colour", "exclusive": true,
                "requiredRoleIds": [], "header": "", "new": 1,
                "menus": [{ "id": "m", "title": "One", "description": "", "note": "", "messageId": null,
                    "options": [{ "id": "o", "code": "1", "label": "Red", "emoji": "x", "roleId": "", "colour": "#E74C3C",
                        "colour2": "", "holo": false }] }] }],
        });
        let board: Board = serde_json::from_value(from_bot.clone()).unwrap();
        assert_eq!(serde_json::to_value(&board).unwrap(), from_bot);
    }

    #[test]
    fn discord_markup_reads_as_words() {
        let roles = vec![json!({ "id": "7", "name": "Colour: Red" })];
        assert_eq!(
            readable("> __Basic__\n> x - *<@&7>, Red*\n> <:bear:12> <a:hi:3> <@&9>\n> -# note", &roles),
            "Basic\nx - @Colour: Red, Red\n:bear: :hi: @unknown role\nnote"
        );
        assert_eq!(colour_of("#E74C3C"), Some([0xE7, 0x4C, 0x3C]));
        assert_eq!(colour_of(""), None);
    }
}

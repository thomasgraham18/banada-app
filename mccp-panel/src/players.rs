//! The Players tab: everyone the panel knows by name on the left (online
//! first, so no name is ever typed twice), and buttons for the picked one on
//! the right. The whitelist, operators and bans are read from the server's
//! files; every change goes through the server's own commands, so the server
//! must be running.

use banada_ui::tip::Tip as _;
use std::{
    collections::{BTreeMap, BTreeSet},
    path::Path,
    time::{Duration, Instant},
};

use mccp_core::mcfriends;
use mccp_core::mcactions::{self, Do as Act};
use mccp_core::mcplayers::{self, Action, Online, BANNED, OPS, WHITELIST};
use banada_ui as kit;
use eframe::egui::{self, RichText};

use super::{Do, McServerUi, Settings};
use crate::theme::*;

#[derive(Default)]
pub(super) struct PlayersUi {
    pub online: Online,
    /// When each of them joined, as far as this panel saw.
    pub(super) joined: BTreeMap<String, Instant>,
    /// Filters the list; a new name can be added from it.
    pub(super) name: String,
    /// Whose buttons are on the right.
    pub(super) picked: Option<String>,
    /// Ban or operator, waiting for a yes.
    confirm: Option<(Action, String)>,
    /// Words for "Message" and "Big words".
    pub(super) words: String,
    /// What was last pressed, so a press is seen to do something.
    pub(super) said: Option<String>,
    /// Asked where somebody died: their name, mine, and when.
    death: Option<(String, String, Instant)>,
    /// The server's own `help` answer, for "All commands".
    pub(super) help: BTreeSet<String>,
    help_asked: Option<Instant>,
    pub(super) search: String,
    pub(super) command: String,
    files: Option<Files>,
    /// After a command: read the files often until then, because the server
    /// writes ops.json and the like a moment after it answers.
    watch_until: Option<Instant>,
}

/// How often the player files are read while the tab is open, normally
/// and just after a command.
const READ_EVERY: Duration = Duration::from_secs(2);
const READ_EVERY_AFTER_COMMAND: Duration = Duration::from_millis(400);
const WATCH_AFTER_COMMAND: Duration = Duration::from_secs(8);

/// The names in the server's player files, and when they were read.
#[derive(Clone)]
pub(super) struct Files {
    pub(super) whitelist: Vec<String>,
    pub(super) ops: Vec<String>,
    pub(super) banned: Vec<String>,
    /// What another program asked for, and what we did about it.
    pub(super) friends: mcfriends::Record,
    /// Somebody is asking for friends on the whitelist.
    pub(super) asked: bool,
    /// Those friends' Minecraft names and what to call them.
    pub(super) wanted: Vec<mcfriends::Friend>,
    pub(super) frozen: BTreeSet<String>,
    pub(super) spawn: Option<[i32; 3]>,
    read: Instant,
}

impl PlayersUi {
    /// A new process: nobody is online yet.
    pub(super) fn reset(&mut self) {
        self.online = Online::default();
        self.joined.clear();
        self.files = None;
        self.death = None;
        self.help.clear();
        self.help_asked = None;
        self.said = None;
    }

    /// Show this one's buttons.
    pub(super) fn pick(&mut self, name: &str) {
        self.picked = Some(name.to_owned());
    }

    /// Read the files again soon (after a command changed them).
    pub(super) fn reread(&mut self) {
        self.files = None;
        self.watch_until = Some(Instant::now() + WATCH_AFTER_COMMAND);
    }

    /// How old the files may get before they are read again.
    fn read_every(&self) -> Duration {
        match self.watch_until {
            Some(until) if Instant::now() < until => READ_EVERY_AFTER_COMMAND,
            _ => READ_EVERY,
        }
    }
}

/// How long an answer to a question typed by a button is waited for.
const ANSWER_WITHIN: Duration = Duration::from_secs(5);
/// Who was frozen, kept beside the server so it can be undone after the
/// panel was closed. One name a line.
const FROZEN: &str = "banada-frozen.txt";

fn read_frozen(folder: &Path) -> BTreeSet<String> {
    let text = std::fs::read_to_string(folder.join(FROZEN)).unwrap_or_default();
    text.lines().map(str::trim).filter(|n| mcplayers::valid_name(n)).map(str::to_owned).collect()
}

fn write_frozen(folder: &Path, names: &BTreeSet<String>) -> std::io::Result<()> {
    let text: String = names.iter().map(|n| format!("{n}\n")).collect();
    std::fs::write(folder.join(FROZEN), text)
}

/// Each frame: follow joins and leaves in the console, and catch the answers
/// the buttons asked for.
pub(super) fn tick(page: &mut McServerUi, folder: Option<&Path>) {
    let Some(p) = &page.process else { return };
    let players = &mut page.players;
    let lines = p.with_console(|c| c.since(players.online.seq));
    let mut commands = Vec::new();
    for line in lines {
        players.online.seq = line.seq;
        if let Some(event) = mcplayers::parse_event(&line.text) {
            if matches!(event, mcplayers::PlayerEvent::Joined(_) | mcplayers::PlayerEvent::Left(_)) {
                players.files = None;
            }
            // Somebody still frozen comes back: freeze them again.
            if let (mcplayers::PlayerEvent::Joined(name), Some(folder)) = (&event, folder) {
                if read_frozen(folder).contains(name) {
                    commands.extend(mcactions::commands(Act::Freeze, name, None).unwrap_or_default());
                }
            }
            match &event {
                mcplayers::PlayerEvent::Joined(name) => {
                    players.joined.insert(name.clone(), Instant::now());
                }
                mcplayers::PlayerEvent::Left(name) => {
                    players.joined.remove(name);
                }
                _ => {}
            }
            players.online.apply(event);
        }
        if let Some((name, me, asked)) = &players.death {
            if asked.elapsed() > ANSWER_WITHIN {
                players.death = None;
            } else if let Some(answer) = mcactions::parse_death(&line.text, name) {
                match answer {
                    Some(death) => {
                        players.said = Some(format!("Taking you to where {name} died."));
                        commands.extend(mcactions::go_to_death(me, &death).unwrap_or_default());
                    }
                    None => players.said = Some(format!("{name} hasn't died yet.")),
                }
                players.death = None;
            }
        }
        if players.help_asked.is_some_and(|t| t.elapsed() < ANSWER_WITHIN) {
            if let Some(usage) = mcactions::parse_help(&line.text) {
                players.help.insert(usage.to_owned());
            }
        }
    }
    send(page, &commands);
}

/// Send several commands, one after another.
fn send(page: &mut McServerUi, commands: &[String]) {
    let Some(p) = &page.process else { return };
    for command in commands {
        if let Err(e) = p.send(command) {
            page.message = Some((e.to_string(), true));
            return;
        }
        crate::log::info(format!("player command: {command}"));
    }
}

/// What a press on this tab asks for.
pub(super) enum PlayerDo {
    Button { act: Act, name: String, me: Option<String>, said: String },
    Say { command: String, said: String },
    Death { name: String, me: String },
    Help,
    Me(String),
    UnfreezeAll(Vec<String>),
}

pub(super) fn apply(page: &mut McServerUi, s: &mut Settings, what: PlayerDo) {
    if let PlayerDo::Me(name) = what {
        s.me = name;
        page.settings_changed = true;
        return;
    }
    if !page.alive() {
        return;
    }
    let folder = s.server.clone();
    let freeze = |page: &mut McServerUi, name: &str, on: bool| {
        let Some(folder) = &folder else { return };
        let mut names = read_frozen(folder);
        if on {
            names.insert(name.to_owned());
        } else {
            names.remove(name);
        }
        if let Err(e) = write_frozen(folder, &names) {
            page.message = Some((format!("Couldn't remember who is frozen: {e}"), true));
        }
        page.players.files = None;
    };
    match what {
        PlayerDo::Button { act, name, me, said } => {
            let Some(commands) = mcactions::commands(act, &name, me.as_deref()) else { return };
            if matches!(act, Act::Freeze | Act::Unfreeze) {
                freeze(page, &name, act == Act::Freeze);
            }
            send(page, &commands);
            page.players.said = Some(said);
        }
        PlayerDo::UnfreezeAll(names) => {
            for name in names {
                send(page, &mcactions::commands(Act::Unfreeze, &name, None).unwrap_or_default());
                freeze(page, &name, false);
            }
            page.players.said = Some("Unfroze everyone who is online.".to_owned());
        }
        PlayerDo::Say { command, said } => {
            send(page, std::slice::from_ref(&command));
            page.players.said = Some(said);
        }
        PlayerDo::Death { name, me } => {
            send(page, &mcactions::commands(Act::AskDeath, &name, None).unwrap_or_default());
            page.players.said = Some(format!("Asking where {name} died…"));
            page.players.death = Some((name, me, Instant::now()));
        }
        PlayerDo::Help => {
            page.players.help_asked = Some(Instant::now());
            send(page, &["help".to_owned()]);
        }
        PlayerDo::Me(_) => {}
    }
}

/// Everyone known by name: online first, then by name.
fn known(online: &BTreeSet<String>, files: &Files) -> Vec<String> {
    let mut all: Vec<String> = online.iter().cloned().collect();
    let others = files.whitelist.iter().chain(&files.ops).chain(&files.banned).chain(files.wanted.iter().map(|f| &f.name));
    let mut rest: Vec<String> = others.filter(|n| mcplayers::valid_name(n)).cloned().collect();
    rest.sort_by_key(|n| n.to_lowercase());
    for name in rest {
        if !all.iter().any(|a| a.eq_ignore_ascii_case(&name)) {
            all.push(name);
        }
    }
    all
}

pub(super) fn has(names: &[String], name: &str) -> bool {
    names.iter().any(|n| n.eq_ignore_ascii_case(name))
}

/// What the two columns are drawn from.
pub(super) struct View {
    pub(super) alive: bool,
    pub(super) online: BTreeSet<String>,
    pub(super) files: Files,
    pub(super) all: Vec<String>,
    /// The owner's own player, if picked.
    pub(super) me: Option<String>,
    pub(super) online_mode: bool,
    pub(super) problem: Option<String>,
    pub(super) white_on: bool,
}

impl View {
    pub(super) fn is_online(&self, name: &str) -> bool {
        self.alive && self.online.contains(name)
    }

    pub(super) fn tags(&self, name: &str) -> String {
        let mut tags = Vec::new();
        if self.me.as_deref().is_some_and(|m| m.eq_ignore_ascii_case(name)) {
            tags.push("you".to_owned());
        }
        tags.push(if self.is_online(name) { "online" } else { "offline" }.to_owned());
        if has(&self.files.ops, name) {
            tags.push("operator".to_owned());
        }
        if has(&self.files.whitelist, name) {
            tags.push("whitelisted".to_owned());
        }
        if has(&self.files.banned, name) {
            tags.push("banned".to_owned());
        }
        if self.files.frozen.contains(name) {
            tags.push("frozen".to_owned());
        }
        let friend = self.files.friends.ours.iter().chain(&self.files.wanted).find(|f| f.name.eq_ignore_ascii_case(name));
        if let Some(f) = friend.filter(|f| !f.who.is_empty()) {
            tags.push(format!("Banada · {}", f.who));
        }
        tags.join(" · ")
    }
}

/// A button that acts on `name`, described for the line that says it was done.
fn act(ui: &mut egui::Ui, todo: &mut Option<Do>, view: &View, name: &str, act: Act, label: &str) {
    let me_there = view.me.as_deref().is_some_and(|m| view.is_online(m) && !m.eq_ignore_ascii_case(name));
    let ready = view.is_online(name) && (!act.needs_me() || me_there);
    if kit::small_button(ui, label, ready) {
        let said = format!("{label}: {name}.");
        *todo = Some(Do::Players(PlayerDo::Button { act, name: name.to_owned(), me: view.me.clone(), said }));
    }
}

/// Everyone the tab shows, with the player files read again when they are
/// old, and somebody picked. Both looks of the tab draw from this.
pub(super) fn view(page: &mut McServerUi, s: &Settings, folder: &Path) -> Option<View> {
    let alive = page.alive();
    // egui only redraws on input, so ask for a redraw ourselves: that keeps
    // the lists in step with the files (an op removed from the console, or
    // by our own buttons) without leaving the tab and coming back.
    let every = page.players.read_every();
    page.egui.request_repaint_after(every);
    let level = page.info().and_then(|i| i.properties.as_ref()).and_then(|p| p.get("level-name"));
    let level = level.map_or_else(|| "world".to_owned(), |v| v.to_string());
    let stale = page.players.files.as_ref().is_none_or(|f| f.read.elapsed() >= every);
    if stale {
        page.players.files = Some(Files {
            whitelist: mcplayers::read_names(folder, WHITELIST),
            ops: mcplayers::read_names(folder, OPS),
            banned: mcplayers::read_names(folder, BANNED),
            friends: mcfriends::record(folder).unwrap_or_default(),
            asked: folder.join(mcfriends::WANTED).exists(),
            wanted: mcfriends::wanted(folder).ok().flatten().unwrap_or_default(),
            frozen: read_frozen(folder),
            spawn: mcactions::world_spawn(folder, &level),
            read: Instant::now(),
        });
    }
    let files = page.players.files.clone()?;
    let white_on = page
        .info()
        .and_then(|i| i.properties.as_ref())
        .and_then(|p| p.get("white-list"))
        .is_some_and(|v| v.eq_ignore_ascii_case("true"));
    let online = page.players.online.names.clone();
    let view = View {
        alive,
        all: known(&online, &files),
        online,
        files,
        me: Some(s.me.clone()).filter(|m| mcplayers::valid_name(m)),
        online_mode: super::friends::online_mode(page),
        problem: page.friends.problem.clone(),
        white_on,
    };
    let players = &mut page.players;
    let still = players.picked.as_ref().is_some_and(|p| view.all.contains(p));
    if !still {
        // Somebody other than me first: that is who buttons are for.
        let other = view.all.iter().find(|n| view.me.as_deref() != Some(n.as_str()));
        players.picked = other.or(view.all.first()).cloned();
    }
    Some(view)
}

pub(super) fn draw(ui: &mut egui::Ui, page: &mut McServerUi, s: &Settings, folder: &Path) -> Option<Do> {
    let mut todo = None;
    let view = view(page, s, folder)?;
    let players = &mut page.players;

    egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
        let sides = [(kit::Side::Left, kit::Side::Left), (kit::Side::Right, kit::Side::Right)];
        kit::board(ui, 0.5, &sides, |ui, side| {
            ui.spacing_mut().item_spacing.y = 6.0;
            match side {
                kit::Side::Left => list(ui, players, &view, &mut todo),
                kit::Side::Right => buttons(ui, players, &view, &mut todo),
            }
        });
    });
    todo
}

fn list(ui: &mut egui::Ui, players: &mut PlayersUi, view: &View, todo: &mut Option<Do>) {
    let count = view.online.len();
    let ((), refresh) = kit::split_row(
        ui,
        |ui| kit::section_label(ui, &format!("Players · {count} online")),
        |ui| outline_button(ui, "Ask the server", view.alive),
    );
    if refresh {
        *todo = Some(Do::Send("list".into()));
    }
    if !view.alive {
        ui.label(RichText::new("The server isn't running. Start it to use the buttons.").color(kit::pal::muted()));
    }
    text_field_hint(ui, &mut players.name, true, "Find a player, or type a new name");
    let typed = players.name.trim().to_owned();
    let new = !typed.is_empty() && !has(&view.all, &typed);
    if new && !mcplayers::valid_name(&typed) {
        ui.label(RichText::new("A Minecraft name is 1 to 16 letters, digits or underscores.").color(kit::pal::amber()));
    } else if new {
        ui.horizontal_wrapped(|ui| {
            for action in [Action::WhitelistAdd, Action::Op, Action::Ban] {
                if kit::small_button(ui, action.label(), view.alive) {
                    press(players, todo, action, &typed);
                }
            }
        });
        confirm(ui, players, &typed, todo);
    }
    let needle = typed.to_lowercase();
    for name in view.all.iter().filter(|n| n.to_lowercase().contains(&needle)) {
        kit::divider(ui);
        let was = players.picked.as_ref() == Some(name);
        let pick = std::cell::Cell::new(false);
        ui.push_id(name, |ui| {
            kit::split_row_or_stack(
                ui,
                name,
                |ui| {
                    let colour = if was { kit::accent() } else { kit::pal::text() };
                    let words = RichText::new(name).font(kit::text_medium(15.0)).color(colour);
                    if ui.add(egui::Button::new(words).frame(false)).clicked() {
                        pick.set(true);
                    }
                    ui.label(RichText::new(view.tags(name)).font(mono(11.0)).color(kit::pal::muted()));
                },
                |ui| {
                    // Right to left: the first added sits at the far end.
                    if kit::small_button(ui, "More", true) {
                        pick.set(true);
                    }
                    if view.is_online(name) {
                        if kit::small_button(ui, "Kick", true) {
                            *todo = Some(Do::Player(Action::Kick, name.clone()));
                        }
                        if view.files.frozen.contains(name) {
                            act(ui, todo, view, name, Act::Unfreeze, "Unfreeze");
                        } else {
                            act(ui, todo, view, name, Act::Freeze, "Freeze");
                        }
                        act(ui, todo, view, name, Act::Save, "Save them");
                        act(ui, todo, view, name, Act::ToMe, "To me");
                    }
                },
            );
        });
        if pick.get() {
            players.picked = Some(name.clone());
        }
    }
    kit::divider(ui);
    if view.all.is_empty() {
        ui.label(RichText::new("Nobody yet. Type a name to add them.").color(kit::pal::muted()));
    }
    let frozen: Vec<String> = view.files.frozen.iter().filter(|n| view.is_online(n)).cloned().collect();
    if frozen.len() > 1 && kit::small_button(ui, "Unfreeze everyone", true) {
        *todo = Some(Do::Players(PlayerDo::UnfreezeAll(frozen)));
    }

    ui.add_space(8.0);
    let note = if view.white_on { "Whitelist on: only those on it can join." } else { "Whitelist off (Settings → Whitelist): anyone can join." };
    ui.label(RichText::new(note).color(kit::pal::muted()));
    if view.files.asked {
        let words = "Friends you approve in Banada are added to it. Anyone you add yourself is never removed.";
        ui.add(egui::Label::new(RichText::new(words).color(kit::pal::muted())).wrap());
        if !view.online_mode {
            let words = "Nobody is added while Online mode is off: anyone could use their name.";
            ui.add(egui::Label::new(RichText::new(words).color(kit::pal::amber())).wrap());
        }
        if let Some(problem) = &view.problem {
            ui.add(egui::Label::new(RichText::new(problem).color(kit::pal::error())).wrap());
        }
    }
    if !view.files.friends.kept_out.is_empty() {
        ui.add_space(8.0);
        ui.label(RichText::new("Kept off by you:").color(kit::pal::muted()));
        for f in &view.files.friends.kept_out {
            let ((), pressed) = kit::split_row(
                ui,
                |ui| {
                    ui.label(RichText::new(format!("{} ({})", f.name, f.who)).color(kit::pal::text_body()));
                },
                |ui| ui.push_id(&f.key, |ui| kit::small_button(ui, "Let in again", true)).inner,
            );
            if pressed {
                *todo = Some(Do::LetIn(f.key.clone()));
            }
        }
    }
}

/// Ban and operator ask first; the rest go at once.
fn press(players: &mut PlayersUi, todo: &mut Option<Do>, action: Action, name: &str) {
    if matches!(action, Action::Ban | Action::Op) {
        players.confirm = Some((action, name.to_owned()));
    } else {
        *todo = Some(Do::Player(action, name.to_owned()));
    }
}

fn confirm(ui: &mut egui::Ui, players: &mut PlayersUi, name: &str, todo: &mut Option<Do>) {
    let Some((action, who)) = players.confirm.clone().filter(|c| c.1 == name) else { return };
    let question = if action == Action::Ban {
        format!("Ban {who}? They can't join until you unban them.")
    } else {
        format!("Make {who} an operator? They can use every command.")
    };
    ui.add(egui::Label::new(RichText::new(question).color(kit::pal::amber())).wrap());
    ui.horizontal(|ui| {
        if kit::small_button(ui, "Yes, do it", true) {
            *todo = Some(Do::Player(action, who.clone()));
            players.confirm = None;
        }
        if kit::small_button(ui, "Cancel", true) {
            players.confirm = None;
        }
    });
}

fn buttons(ui: &mut egui::Ui, players: &mut PlayersUi, view: &View, todo: &mut Option<Do>) {
    kit::section_label(ui, "Which one is you");
    ui.horizontal_wrapped(|ui| {
        let chosen = view.me.as_deref().unwrap_or("Pick your name");
        egui::ComboBox::from_id_salt("me").selected_text(chosen).show_ui(ui, |ui| {
            for name in &view.all {
                if ui.selectable_label(view.me.as_deref() == Some(name.as_str()), name).clicked() {
                    *todo = Some(Do::Players(PlayerDo::Me(name.clone())));
                }
            }
        });
        let note = match &view.me {
            None => "Needed for teleporting.",
            Some(me) if !view.is_online(me) => "Join the server to teleport.",
            Some(_) => "",
        };
        ui.label(RichText::new(note).color(kit::pal::muted()));
    });

    if let Some(name) = players.picked.clone() {
        ui.add_space(14.0);
        kit::section_label(ui, &name);
        if !view.is_online(&name) {
            ui.label(RichText::new("Not on the server, so only the list buttons work.").color(kit::pal::muted()));
        }
        if let Some(said) = &players.said {
            ui.label(RichText::new(said).color(kit::pal::cyan()));
        }
        group(ui, "Everyday", |ui| {
            act(ui, todo, view, &name, Act::ToMe, "To me");
            act(ui, todo, view, &name, Act::GoTo, "Take me to them");
            act(ui, todo, view, &name, Act::Food, "Give food");
        });
        text_field_hint(ui, &mut players.words, true, "Words to send them");
        ui.horizontal_wrapped(|ui| {
            let ready = view.is_online(&name) && !players.words.trim().is_empty();
            for (label, command) in [
                ("Message", mcactions::message(&name, &players.words)),
                ("Big words on their screen", mcactions::title(&name, &players.words)),
            ] {
                if kit::small_button(ui, label, ready) {
                    if let Some(command) = command {
                        let said = format!("{label}: {name}.");
                        *todo = Some(Do::Players(PlayerDo::Say { command, said }));
                    }
                }
            }
        });
        group(ui, "Help them", |ui| {
            act(ui, todo, view, &name, Act::Save, "Save them");
            act(ui, todo, view, &name, Act::Unstick, "Get unstuck");
            let me = view.me.clone().filter(|m| view.is_online(m));
            if kit::small_button(ui, "Take me to where they died", view.is_online(&name) && me.is_some()) {
                if let Some(me) = me {
                    *todo = Some(Do::Players(PlayerDo::Death { name: name.clone(), me }));
                }
            }
            match view.files.spawn {
                Some(at) => act(ui, todo, view, &name, Act::ToSpawn(at), "Send to spawn"),
                None => {
                    kit::small_button(ui, "Send to spawn", false);
                }
            }
        });
        group(ui, "Moderation", |ui| {
            if view.files.frozen.contains(&name) {
                act(ui, todo, view, &name, Act::Unfreeze, "Unfreeze");
            } else {
                act(ui, todo, view, &name, Act::Freeze, "Freeze");
            }
            if kit::small_button(ui, "Kick", view.is_online(&name)) {
                *todo = Some(Do::Player(Action::Kick, name.clone()));
            }
            let op = if has(&view.files.ops, &name) { Action::Deop } else { Action::Op };
            let white = if has(&view.files.whitelist, &name) { Action::WhitelistRemove } else { Action::WhitelistAdd };
            let ban = if has(&view.files.banned, &name) { Action::Pardon } else { Action::Ban };
            for action in [op, white, ban] {
                if kit::small_button(ui, action.label(), view.alive) {
                    press(players, todo, action, &name);
                }
            }
        });
        confirm(ui, players, &name, todo);
        group(ui, "Fun", |ui| {
            for (what, label) in [
                (Act::Launch, "Launch"),
                (Act::Tiny, "Tiny"),
                (Act::Giant, "Giant"),
                (Act::MoonJump, "Moon jump"),
                (Act::CreeperHiss, "Creeper hiss"),
                (Act::Fireworks, "Fireworks"),
                (Act::Glow, "Glow"),
                (Act::Normal, "Back to normal"),
            ] {
                act(ui, todo, view, &name, what, label);
            }
        });
    }
    all_commands(ui, players, view, todo);
}

fn group(ui: &mut egui::Ui, title: &str, add: impl FnOnce(&mut egui::Ui)) {
    ui.add_space(6.0);
    ui.label(RichText::new(title).color(kit::pal::muted()));
    ui.horizontal_wrapped(add);
}

/// Every command the server has (mods' too), found by typing, with names to
/// press instead of spelling them.
fn all_commands(ui: &mut egui::Ui, players: &mut PlayersUi, view: &View, todo: &mut Option<Do>) {
    ui.add_space(14.0);
    kit::section_label(ui, "All commands");
    if players.help.is_empty() {
        if outline_button(ui, "Show what the server can do", view.alive) {
            *todo = Some(Do::Players(PlayerDo::Help));
        }
        return;
    }
    text_field_hint(ui, &mut players.search, true, "Search, e.g. time, weather, give");
    let needle = players.search.trim().to_lowercase();
    if !needle.is_empty() {
        egui::ScrollArea::vertical().id_salt("commands").max_height(180.0).show(ui, |ui| {
            // Commands named like that first; then those that only mention it.
            let mut found: Vec<&String> = players.help.iter().filter(|u| u.to_lowercase().contains(&needle)).collect();
            found.sort_by_key(|u| !u.split(' ').next().unwrap_or_default().contains(needle.as_str()));
            for usage in found {
                // One line each: some (gamerule) list hundreds of choices.
                let words = RichText::new(usage).font(mono(12.0)).color(kit::pal::text_body());
                if ui.add(egui::Button::new(words).frame(false).truncate()).tip(usage).clicked() {
                    let word = usage.split(' ').next().unwrap_or_default();
                    players.command = format!("{word} ");
                }
            }
        });
    }
    let field = text_field_hint(ui, &mut players.command, view.alive, "The command to send");
    ui.horizontal_wrapped(|ui| {
        for name in &view.all {
            if kit::small_button(ui, name, true) {
                if !players.command.is_empty() && !players.command.ends_with(' ') {
                    players.command.push(' ');
                }
                players.command.push_str(name);
                players.command.push(' ');
            }
        }
    });
    let enter = field.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
    let ready = view.alive && !players.command.trim().is_empty();
    if (outline_button(ui, "Send command", ready) || enter) && ready {
        let command = std::mem::take(&mut players.command).trim().to_owned();
        players.said = Some(format!("Sent: {command}"));
        *todo = Some(Do::Send(command));
    }
}

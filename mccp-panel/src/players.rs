//! The Players tab: who is online (followed in the console), and the
//! whitelist, operators and bans (read from the server's files). Changes go
//! through the server's own commands, so the server must be running.

use std::{
    path::Path,
    time::{Duration, Instant},
};

use mccp_core::mcfriends;
use mccp_core::mcplayers::{self, Action, Online, BANNED, OPS, WHITELIST};
use banada_ui as kit;
use eframe::egui::{self, RichText};

use super::{Do, McServerUi};
use crate::theme::*;

#[derive(Default)]
pub(super) struct PlayersUi {
    pub online: Online,
    name: String,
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
struct Files {
    whitelist: Vec<String>,
    ops: Vec<String>,
    banned: Vec<String>,
    /// What another program asked for, and what we did about it.
    friends: mcfriends::Record,
    /// Somebody is asking for friends on the whitelist.
    asked: bool,
    read: Instant,
}

impl PlayersUi {
    /// A new process: nobody is online yet.
    pub(super) fn reset(&mut self) {
        self.online = Online::default();
        self.files = None;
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

/// Each frame: follow joins and leaves in the console.
pub(super) fn tick(page: &mut McServerUi) {
    let Some(p) = &page.process else { return };
    let online = &mut page.players.online;
    let lines = p.with_console(|c| c.since(online.seq));
    for line in lines {
        online.seq = line.seq;
        if let Some(event) = mcplayers::parse_event(&line.text) {
            if matches!(event, mcplayers::PlayerEvent::Joined(_) | mcplayers::PlayerEvent::Left(_)) {
                page.players.files = None;
            }
            online.apply(event);
        }
    }
}

pub(super) fn draw(ui: &mut egui::Ui, page: &mut McServerUi, folder: &Path) -> Option<Do> {
    let mut todo = None;
    let alive = page.alive();
    // egui only redraws on input, so ask for a redraw ourselves: that keeps
    // the lists in step with the files (an op removed from the console, or
    // by our own buttons) without leaving the tab and coming back.
    let every = page.players.read_every();
    ui.ctx().request_repaint_after(every);
    let stale = page.players.files.as_ref().is_none_or(|f| f.read.elapsed() >= every);
    if stale {
        page.players.files = Some(Files {
            whitelist: mcplayers::read_names(folder, WHITELIST),
            ops: mcplayers::read_names(folder, OPS),
            banned: mcplayers::read_names(folder, BANNED),
            friends: mcfriends::record(folder).unwrap_or_default(),
            asked: folder.join(mcfriends::WANTED).exists(),
            read: Instant::now(),
        });
    }
    let asked = page.players.files.as_ref().is_some_and(|f| f.asked);
    let (whitelist, ops, banned, friends) =
        page.players.files.clone().map(|f| (f.whitelist, f.ops, f.banned, f.friends)).unwrap_or_default();
    let online_mode = super::friends::online_mode(page);
    let problem = page.friends.problem.clone();
    let players = &mut page.players;
    let white_on = page
        .scan
        .as_ref()
        .and_then(|s| s.info.as_ref().ok())
        .and_then(|i| i.properties.as_ref())
        .and_then(|p| p.get("white-list"))
        .is_some_and(|v| v.eq_ignore_ascii_case("true"));

    egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
        let ((), refresh) = kit::split_row(
            ui,
            |ui| {
                kit::section_label(ui, &format!("Online · {}", players.online.names.len()));
                let note = if alive { "Followed from the console as friends join and leave." } else { "The server isn't running." };
                ui.label(RichText::new(note).color(kit::pal::muted()));
            },
            |ui| outline_button(ui, "Ask the server", alive),
        );
        if refresh {
            todo = Some(Do::Send("list".into()));
        }
        ui.add_space(6.0);
        if players.online.names.is_empty() {
            ui.label(RichText::new("Nobody online.").color(kit::pal::muted()));
        }
        for name in players.online.names.clone() {
            kit::divider(ui);
            if let Some(a) = ui.push_id(&name, |ui| person(ui, &name, None, &[Action::Kick, Action::Op], alive)).inner {
                todo = Some(player(a, &name));
            }
        }
        if !players.online.names.is_empty() {
            kit::divider(ui);
        }

        ui.add_space(20.0);
        kit::section_label(ui, "Add someone");
        ui.add_space(6.0);
        let name = players.name.trim().to_owned();
        let ok = mcplayers::valid_name(&name);
        ui.horizontal_wrapped(|ui| {
            ui.allocate_ui(egui::vec2(260.0, 40.0), |ui| {
                text_field_hint(ui, &mut players.name, true, "Minecraft name, e.g. Steve");
            });
            for action in [Action::WhitelistAdd, Action::Op, Action::Ban] {
                if outline_button(ui, action.label(), alive && ok) {
                    todo = Some(player(action, &name));
                }
            }
        });
        if !name.is_empty() && !ok {
            ui.label(RichText::new("A Minecraft name is 1 to 16 letters, digits or underscores.").color(kit::pal::amber()));
        }
        if !alive {
            ui.label(RichText::new("Start the server to change these: the changes go through its own commands.").color(kit::pal::muted()));
        }

        let lists: [(&str, &Vec<String>, Action, &str); 3] = [
            ("Whitelist", &whitelist, Action::WhitelistRemove, if white_on { "On: only these can join." } else { "Off (Settings → Whitelist): anyone can join." }),
            ("Operators", &ops, Action::Deop, "Can use every command."),
            ("Banned", &banned, Action::Pardon, ""),
        ];
        for (title, names, remove, note) in lists {
            ui.add_space(20.0);
            kit::section_label(ui, &format!("{title} · {}", names.len()));
            if !note.is_empty() {
                ui.label(RichText::new(note).color(kit::pal::muted()));
            }
            let whitelist = remove == Action::WhitelistRemove;
            if whitelist && asked {
                let words = "Friends you approve in Banada are added here. Anyone you add yourself is never removed.";
                ui.add(egui::Label::new(RichText::new(words).color(kit::pal::muted())).wrap());
                if !online_mode {
                    let words = "Nobody is added while Online mode is off: anyone could use their name.";
                    ui.add(egui::Label::new(RichText::new(words).color(kit::pal::amber())).wrap());
                }
                if let Some(problem) = &problem {
                    ui.add(egui::Label::new(RichText::new(problem).color(kit::pal::error())).wrap());
                }
            }
            ui.add_space(4.0);
            for name in names {
                kit::divider(ui);
                let friend = friends.ours.iter().find(|f| whitelist && f.name.eq_ignore_ascii_case(name));
                let tag = friend.map(|f| format!("Banada · {}", f.who));
                if let Some(a) = ui.push_id((title, name), |ui| person(ui, name, tag.as_deref(), &[remove], alive)).inner {
                    todo = Some(player(a, name));
                }
            }
            if !names.is_empty() {
                kit::divider(ui);
            }
            if whitelist && !friends.kept_out.is_empty() {
                ui.add_space(8.0);
                ui.label(RichText::new("Kept off by you:").color(kit::pal::muted()));
                for f in &friends.kept_out {
                    let ((), pressed) = kit::split_row(
                        ui,
                        |ui| {
                            ui.label(RichText::new(format!("{} ({})", f.name, f.who)).color(kit::pal::text_body()));
                        },
                        |ui| ui.push_id(&f.key, |ui| kit::small_button(ui, "Let in again", true)).inner,
                    );
                    if pressed {
                        todo = Some(Do::LetIn(f.key.clone()));
                    }
                }
            }
        }
    });
    todo
}

fn player(action: Action, name: &str) -> Do {
    Do::Player(action, name.to_owned())
}

fn person(ui: &mut egui::Ui, name: &str, tag: Option<&str>, actions: &[Action], enabled: bool) -> Option<Action> {
    kit::split_row(
        ui,
        |ui| {
            ui.add_space(4.0);
            ui.label(RichText::new(name).font(kit::text_medium(15.0)).color(kit::pal::text()));
            if let Some(tag) = tag {
                ui.label(RichText::new(tag).font(mono(11.0)).color(kit::pal::muted()));
            }
        },
        |ui| {
            let mut chosen = None;
            for a in actions.iter().rev() {
                if kit::small_button(ui, a.label(), enabled) {
                    chosen = Some(*a);
                }
            }
            chosen
        },
    )
    .1
}

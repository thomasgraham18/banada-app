//! The Settings tab: `server.properties` as a form. The common settings get
//! proper controls; every other key is still there under "Other settings".
//! Saving rewrites only the changed lines (the old file is kept beside it).

use std::collections::BTreeMap;

use banada_ui::{self as kit, neon};
use eframe::egui::{self, Align, Layout, RichText};

use super::{Do, McServerUi};
use crate::theme::*;

#[derive(Clone, Copy)]
pub(super) enum Kind {
    Text,
    Number,
    Switch,
    Choice(&'static [&'static str]),
}

pub(super) struct Field {
    pub(super) key: &'static str,
    pub(super) label: &'static str,
    pub(super) kind: Kind,
    /// Minecraft's own default, shown when the file doesn't have the key.
    pub(super) default: &'static str,
    pub(super) help: &'static str,
}

const fn f(key: &'static str, label: &'static str, kind: Kind, default: &'static str, help: &'static str) -> Field {
    Field { key, label, kind, default, help }
}

pub(super) const SECTIONS: &[(&str, &[Field])] = &[
    (
        "General",
        &[
            f("max-players", "Max players", Kind::Number, "20", ""),
            f("gamemode", "Game mode", Kind::Choice(&["survival", "creative", "adventure", "spectator"]), "survival", "For players joining for the first time."),
            f("force-gamemode", "Force game mode", Kind::Switch, "false", "Put everyone in the game mode above each time they join."),
            f("difficulty", "Difficulty", Kind::Choice(&["peaceful", "easy", "normal", "hard"]), "easy", ""),
            f("hardcore", "Hardcore", Kind::Switch, "false", "One life: players who die become spectators."),
            f("pvp", "Player vs player", Kind::Switch, "true", ""),
        ],
    ),
    (
        "World",
        &[
            f("level-name", "World folder", Kind::Text, "world", "Changing it starts (or loads) a different world."),
            f("level-seed", "Seed", Kind::Text, "", "Only used when a new world is made."),
            f("allow-nether", "Nether", Kind::Switch, "true", ""),
            f("spawn-protection", "Spawn protection", Kind::Number, "16", "Blocks around spawn only operators can change (0 turns it off)."),
            f("generate-structures", "Structures", Kind::Switch, "true", "Villages, temples and the like, in new chunks."),
        ],
    ),
    (
        "Who can join",
        &[
            f("white-list", "Whitelist", Kind::Switch, "false", "Only players on the whitelist can join."),
            f("enforce-whitelist", "Enforce whitelist", Kind::Switch, "false", "Kick players taken off the whitelist while they're online."),
            f("online-mode", "Online mode", Kind::Switch, "true", "Check accounts with Mojang. Leave on unless you know why not."),
            f("server-port", "Port", Kind::Number, "25565", "Friends connect to this port; the router or tunnel must forward it."),
        ],
    ),
    (
        "Performance",
        &[
            f("view-distance", "View distance", Kind::Number, "10", "Chunks sent to players (lower is lighter on the server)."),
            f("simulation-distance", "Simulation distance", Kind::Number, "10", "Chunks around players where things move and grow."),
            f("allow-flight", "Allow flight", Kind::Switch, "false", "Stops kicking players for flying; mods with jetpacks need it."),
            f("enable-command-block", "Command blocks", Kind::Switch, "false", ""),
        ],
    ),
];

/// The server-list message: edited with the name maker, not as a row.
pub(super) const MOTD: &str = "motd";
pub(super) const MOTD_DEFAULT: &str = "A Minecraft Server";

pub(super) fn known(key: &str) -> bool {
    key == MOTD || SECTIONS.iter().any(|(_, fields)| fields.iter().any(|f| f.key == key))
}

/// The form: what the file says (`saved`) and what is being typed (`values`).
#[derive(Default)]
pub(super) struct SettingsForm {
    /// The server folder these came from.
    folder: Option<std::path::PathBuf>,
    pub(super) saved: BTreeMap<String, String>,
    pub(super) values: BTreeMap<String, String>,
    /// Keys in file order, for "Other settings".
    pub(super) order: Vec<String>,
    pub(super) motd: super::motd::MotdMaker,
}

impl SettingsForm {
    pub(super) fn changes(&self) -> Vec<(String, String)> {
        self.values
            .iter()
            .filter(|(k, v)| match self.saved.get(*k) {
                Some(old) => old != *v,
                None => true,
            })
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect()
    }

    pub(super) fn dirty(&self) -> bool {
        !self.changes().is_empty()
    }

    /// The changes were written: they are what the file says now.
    /// Put every value back to what the file says.
    pub(super) fn undo(&mut self) {
        self.values = self.saved.clone();
    }

    pub(super) fn mark_saved(&mut self) {
        self.saved = self.values.clone();
    }
}

/// Fill the form from the latest reading (unless the owner has unsaved edits
/// to the same server).
pub(super) fn refresh(page: &mut McServerUi) {
    let Some(scan) = &page.scan else { return };
    let Ok(info) = &scan.info else { return };
    let same = page.settings.folder.as_ref() == Some(&scan.folder);
    if same && page.settings.dirty() {
        return;
    }
    let props = info.properties.clone().unwrap_or_default();
    let saved: BTreeMap<String, String> = props.entries.iter().cloned().collect();
    let mut order = Vec::new();
    for (k, _) in &props.entries {
        if !order.contains(k) {
            order.push(k.clone());
        }
    }
    if same && saved == page.settings.saved {
        return;
    }
    page.settings = SettingsForm { folder: Some(scan.folder.clone()), values: saved.clone(), saved, order, ..SettingsForm::default() };
}

pub(super) fn draw(ui: &mut egui::Ui, page: &mut McServerUi) -> Option<Do> {
    refresh(page);
    let alive = page.alive();
    let has_file = page.info().is_some_and(|i| i.properties.is_some());
    let form = &mut page.settings;
    let mut todo = None;

    let dirty = form.dirty();
    let ((), pressed) = kit::split_row(
        ui,
        |ui| {
            kit::section_label(ui, "server.properties");
            let note = if !has_file {
                "There's no server.properties yet: the server writes one the first time it starts. Saving here makes one now."
            } else if alive {
                "The server is running: changes apply the next time it starts."
            } else {
                "Changes apply the next time the server starts. The old file is kept as server.properties.banada-old."
            };
            ui.label(RichText::new(note).color(kit::pal::muted()));
        },
        |ui| {
            let mut d = None;
            if primary_button(ui, "Save settings", dirty) {
                d = Some(Do::SaveSettings(form.changes()));
            }
            if outline_button(ui, "Undo changes", dirty) {
                form.undo();
            }
            d
        },
    );
    if pressed.is_some() {
        todo = pressed;
    }
    ui.add_space(12.0);

    egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
        let parts = [neon::column(1.2, 0), neon::column(1.0, 1), neon::column(1.0, 1)];
        neon::columns(ui, &parts, |ui, part| {
            if part == 0 {
                neon::heading(ui, "Server name", |_| ());
                neon::note(ui, "The message under your server's name in the server list. Build it from pieces, each with its own colour and style.");
                ui.add_space(8.0);
                let mut code = form.values.get(MOTD).cloned().unwrap_or_else(|| MOTD_DEFAULT.to_owned());
                if super::motd::draw(ui, &mut form.motd, &mut code) {
                    form.values.insert(MOTD.to_owned(), code);
                }
                return;
            }
            // Every other group on each side; the first of each starts open.
            for (n, (title, fields)) in SECTIONS.iter().enumerate().skip(part - 1).step_by(2) {
                neon::fold(ui, title, title, &fields.len().to_string(), n < 2, |ui| {
                    for field in *fields {
                        ui.push_id(field.key, |ui| field_row(ui, form, field));
                        ui.add_space(6.0);
                    }
                });
            }
            let others: Vec<String> = form.order.iter().filter(|k| !known(k)).cloned().collect();
            if part == 2 && !others.is_empty() {
                neon::fold(ui, "other-settings", "Other settings", &others.len().to_string(), false, |ui| {
                    for key in others {
                        ui.push_id(&key, |ui| {
                            row(ui, &key, "", |ui| {
                                let value = form.values.entry(key.clone()).or_default();
                                text_field(ui, value, true);
                            });
                        });
                        ui.add_space(4.0);
                    }
                });
            }
        });
    });
    todo
}

/// Label (and help) on the left, the control on the right.
fn row(ui: &mut egui::Ui, label: &str, help: &str, control: impl FnOnce(&mut egui::Ui)) {
    // In a narrow column the control goes under its name.
    let stack = ui.available_width() < 480.0;
    let layout = if stack { Layout::top_down(Align::Min) } else { Layout::left_to_right(Align::Min) };
    ui.with_layout(layout, |ui| {
        let width = if stack { ui.available_width() } else { 260.0 };
        ui.allocate_ui_with_layout(egui::vec2(width, 0.0), Layout::top_down(Align::Min), |ui| {
            ui.set_min_width(width);
            ui.label(RichText::new(label).font(kit::text_medium(14.0)).color(kit::pal::text()));
            if !help.is_empty() {
                ui.add(egui::Label::new(RichText::new(help).font(regular(12.0)).color(kit::pal::muted())).wrap());
            }
        });
        ui.add_space(12.0);
        ui.vertical(|ui| {
            ui.set_max_width(ui.available_width().min(360.0));
            control(ui);
        });
    });
}

fn field_row(ui: &mut egui::Ui, form: &mut SettingsForm, field: &Field) {
    let current = form.values.get(field.key).cloned().unwrap_or_else(|| field.default.to_owned());
    let changed_from_file = form.saved.get(field.key).is_some_and(|v| *v != current)
        || (!form.saved.contains_key(field.key) && form.values.contains_key(field.key));
    let label = if changed_from_file { format!("{} ·", field.label) } else { field.label.to_owned() };
    row(ui, &label, field.help, |ui| match field.kind {
        Kind::Text => {
            let mut text = current.clone();
            if text_field(ui, &mut text, true).changed() {
                form.values.insert(field.key.to_owned(), text);
            }
        }
        Kind::Number => {
            let mut text = current.clone();
            if text_field(ui, &mut text, true).changed() {
                text.retain(|c| c.is_ascii_digit());
                form.values.insert(field.key.to_owned(), text);
            }
        }
        Kind::Switch => {
            let on = current.trim().eq_ignore_ascii_case("true");
            if let Some(side) = kit::segmented(ui, ["On", "Off"], if on { 0 } else { 1 }, [kit::pal::mint(), kit::pal::muted()], true) {
                form.values.insert(field.key.to_owned(), if side == 0 { "true" } else { "false" }.to_owned());
            }
        }
        Kind::Choice(options) => {
            let choices: Vec<(String, String)> = options.iter().map(|o| (o.to_string(), capitalise(o))).collect();
            let mut value = current.clone();
            let label = choices.iter().find(|(v, _)| *v == value).map(|(_, l)| l.clone()).unwrap_or_else(|| value.clone());
            if dropdown(ui, field.key, &label, &choices, &mut value) {
                form.values.insert(field.key.to_owned(), value);
            }
        }
    });
}

fn capitalise(s: &str) -> String {
    let mut c = s.chars();
    c.next().map(|f| f.to_uppercase().chain(c).collect()).unwrap_or_default()
}

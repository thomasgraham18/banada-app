//! The two columns at the right: everything else that is part of the pack, and
//! this update (its version, author, words and what it will do).

use banada_admin::{mcserver::Loader, prism_sync::Look};
use banada_ui::{
    panes::{self, Btn, Page, AM, ER, MI, MUT, TX},
    plural,
};
use eframe::egui;

use crate::{
    app::App,
    minecraft_page::Do,
    prism_page::{self, PrismDo, Running},
};

/// What the columns need to know about the shown pack.
pub(super) struct View<'a> {
    pub id: &'a str,
    pub look: &'a Look,
    pub run: Option<&'a Running>,
    /// Choices can be changed.
    pub enabled: bool,
    pub busy: bool,
    /// A publish still waits.
    pub waiting: bool,
    /// The server is this pack's.
    pub has_server: bool,
    pub alive: bool,
    pub online: &'a [String],
    pub friends_only: Option<String>,
}

/// The lists behind "Everything else", each a pop-up.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Sheet {
    Files,
    Differ,
    Stops,
    Drift,
    Mods,
    Link,
}

pub(super) fn rest(app: &mut App, ui: &mut egui::Ui, p: Page, view: &View<'_>, todo: &mut Vec<Do>) {
    let k = p.k;
    let look = view.look;
    let mut open = None;
    let files = look.added.len() + look.changed.len() + look.removed.len();
    let loader = look.info.loader.clone().unwrap_or_else(|| Loader::Vanilla.label().to_owned());
    let linked = format!("{} {loader}", look.info.minecraft_version);
    panes::sec(ui, k, "Everything else", "", |ui| {
        let mut line = |ui: &mut egui::Ui, name: &str, value: String, color, sheet| {
            if panes::Row::new(name).value(&value, color).clickable().show(ui, k).clicked() {
                open = Some(sheet);
            }
        };
        if files > 0 {
            line(ui, "Quests, menus and settings", plural(files, "file"), MUT, Sheet::Files);
        }
        if !look.settings_differ.is_empty() {
            line(ui, "Different on the server", plural(look.settings_differ.len(), "file"), MUT, Sheet::Differ);
        }
        if !look.stops.is_empty() {
            line(ui, "Will stop shipping", plural(look.stops.len(), "file"), AM, Sheet::Stops);
        }
        if !look.drift.is_empty() {
            line(ui, "Changed on the server", plural(look.drift.len(), "mod"), AM, Sheet::Drift);
        }
        line(ui, "Where each mod goes", plural(look.choices.len(), "mod"), MUT, Sheet::Mods);
        line(ui, "Linked to Prism", linked.clone(), MUT, Sheet::Link);
        panes::bt(ui, k, |ui| {
            let quiet = |on: bool| if on { Btn::Quiet } else { Btn::Off };
            let free = !view.busy && !prism_page::is_looking(&app.prism, view.id) && view.run.is_none();
            if panes::btn(ui, k, quiet(free), "Look again").clicked() {
                todo.push(Do::Prism(PrismDo::Look(view.id.to_owned())));
            }
            if view.waiting && panes::btn(ui, k, quiet(!view.busy), "Publish").clicked() {
                todo.push(Do::Publish(view.id.to_owned()));
            }
        });
    });
    if open.is_some() {
        app.minecraft.sheet = open;
    }
}

/// One of the version and author: its field, and the choice where Prism and
/// Banada both changed it.
fn one(ui: &mut egui::Ui, p: Page, label: &str, enabled: bool, typed: &mut Option<String>, offered: &str, clash: &Option<(String, String)>) {
    let k = p.k;
    let mut text = typed.clone().unwrap_or_else(|| offered.to_owned());
    let how = panes::Field { label, disabled: !enabled, ..Default::default() };
    if panes::input(ui, k, &mut text, how).changed() {
        *typed = Some(text);
    }
    let Some((prisms, ours)) = clash else { return };
    panes::say(ui, k, 13.5, AM, "Changed in both places. Which one?");
    for (whose, value) in [("Prism's", prisms), ("Banada's", ours)] {
        let words = if value.is_empty() { "(empty)" } else { value };
        if panes::lk(ui, k, &format!("{whose}: {words}")).clicked() && enabled {
            *typed = Some(value.clone());
        }
    }
}

pub(super) fn this_update(app: &mut App, ui: &mut egui::Ui, p: Page, view: &View<'_>) {
    let k = p.k;
    let look = view.look;
    if let Some(run) = view.run {
        panes::sec(ui, k, "This update", "", |ui| {
            if look.for_friends() {
                panes::Row::new(&run.version).sub("Version").thin().show(ui, k);
                if !run.author.is_empty() {
                    panes::Row::new(&run.author).sub("By").thin().show(ui, k);
                }
                if !run.notes.is_empty() {
                    panes::Row::new(&run.notes).plain().sub("What\u{2019}s new, for friends").thin().show(ui, k);
                }
            } else {
                panes::note(ui, k, "Only the server is changed.");
            }
        });
    } else if look.in_step() {
        panes::sec(ui, k, "Last update", "", |ui| {
            match &look.details.published {
                Some(version) => {
                    let by = if look.details.author.is_empty() { String::new() } else { format!(" by {}", look.details.author) };
                    panes::Row::new(&format!("Friends have {version}{by}")).sub("Nothing to send").dot(MI).thin().show(ui, k);
                }
                None => panes::note(ui, k, "Nothing was published yet. Nothing to send."),
            }
            warnings(ui, p, view);
        });
    } else {
        panes::sec(ui, k, "This update", "", |ui| {
            if look.for_friends() {
                let prism = &mut app.prism;
                let d = &look.details;
                panes::split(ui, k, 2, 16.0, |ui, i| {
                    if i == 0 {
                        one(ui, p, "Version", view.enabled, &mut prism.typed.version, &d.version, &d.version_clash);
                    } else {
                        one(ui, p, "By", view.enabled, &mut prism.typed.author, &d.author, &d.author_clash);
                    }
                });
                if let Err(why) = prism.typed.chosen(look) {
                    panes::say(ui, k, 14.0, ER, &why);
                }
                let how = panes::Field {
                    label: "What\u{2019}s new, for friends",
                    hint: "Like: added Create",
                    rows: 3,
                    disabled: !view.enabled,
                    ..Default::default()
                };
                panes::input(ui, k, &mut prism.notes, how);
            } else {
                panes::note(ui, k, "Only the server changes: friends have nothing new to get.");
            }
        });
    }
    if view.run.is_none() && !look.in_step() {
        panes::sec(ui, k, "What will happen", "", |ui| {
            for (n, line) in prism_page::will_happen(look, view.alive, view.online).iter().enumerate() {
                panes::Row::new(line).number(&(n + 1).to_string(), MI, 14.0).plain().thin().show(ui, k);
            }
            if let Some(line) = prism_page::safety_line(look) {
                panes::fade(ui, k, line);
            }
            warnings(ui, p, view);
        });
    }
}

/// What else the owner should know before pressing the button.
fn warnings(ui: &mut egui::Ui, p: Page, view: &View<'_>) {
    let k = p.k;
    let look = view.look;
    let say = |ui: &mut egui::Ui, color, words: &str| {
        panes::gap(ui, k, 8.0);
        panes::say(ui, k, 14.0, color, words);
    };
    if let Some(why) = &look.server_blocked {
        say(ui, AM, why);
    } else if let Some(why) = view.friends_only.as_ref().filter(|_| !view.has_server) {
        say(ui, MUT, why);
    }
    if !look.behind.is_empty() {
        say(ui, AM, &format!("Friends don't have what the server has: {}.", look.behind.join(", ")));
    }
    if look.game_open {
        say(ui, MUT, "Minecraft is open. Settings it saves when it closes come along with the next update.");
    }
    if let Some(words) = &look.details.note {
        say(ui, AM, words);
    }
    if look.details.prism_behind() {
        let what = match (&look.details.tell_version, &look.details.tell_author) {
            (Some(v), None) => format!("version {v}"),
            (Some(v), Some(_)) => format!("version {v} and the author"),
            _ => "the author".to_owned(),
        };
        say(ui, TX, &format!("Prism gets {what} once it's closed."));
    }
}

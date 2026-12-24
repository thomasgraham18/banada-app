//! The left column: the mods an update would send and where each goes, or the
//! update's steps while it runs.

use banada_admin::prism_sync::{Change, Dest};
use banada_ui::{
    panes::{self, Page, K, CY, ER, MI, MUT},
    plural,
    sticker::Sticker,
};
use eframe::egui::{self, Color32};

use super::side::View;
use crate::{
    minecraft_page::Do,
    prism_page::{self, PrismDo},
};

/// From this width in units the mods stand in two lists.
const TWO_LISTS: f32 = 700.0;
/// The most files of a kind listed.
const MOST_FILES: usize = 60;

pub(super) fn word(change: Change) -> (&'static str, Color32) {
    match change {
        Change::Added => ("New", MI),
        Change::Updated => ("Update", CY),
        Change::Removed => ("Removed", ER),
        Change::TurnedOn => ("Turned on", MI),
        Change::TurnedOff => ("Turned off", panes::AM),
    }
}

/// A mod's drop-down of where it goes; just the words while it can't change.
#[allow(clippy::too_many_arguments)]
pub(super) fn dest(ui: &mut egui::Ui, k: K, view: &View<'_>, name: &str, key: &str, now: Dest, options: &[Dest], todo: &mut Vec<Do>) {
    if !view.enabled {
        panes::value(ui, k, now.label(), MUT);
        return;
    }
    let words: Vec<&str> = options.iter().map(|d| d.label()).collect();
    let chosen = options.iter().position(|d| *d == now).unwrap_or(0);
    if let Some(i) = panes::pick_named(ui, k, name, &words, chosen) {
        todo.push(Do::Prism(PrismDo::Dest(view.id.to_owned(), key.to_owned(), options[i])));
    }
}

pub(super) fn column(ui: &mut egui::Ui, p: Page, view: &View<'_>, todo: &mut Vec<Do>) {
    let k = p.k;
    let look = view.look;
    if let Some(run) = view.run {
        let (words, at) = prism_page::steps(look, run);
        let steps: Vec<(&str, &str)> = words.iter().map(|w| (w.as_str(), "")).collect();
        let elapsed = match run.elapsed {
            s if s < 60 => format!("{s} s"),
            s => format!("{} min {} s", s / 60, s % 60),
        };
        panes::sec(ui, k, prism_page::updating_words(look), &elapsed, |ui| {
            panes::steps(ui, k, &steps, at, run.undoing);
            // A copy and a backup count as they go; the server's start is timed.
            if !run.progress.is_empty() {
                panes::fade(ui, k, &run.progress);
            }
            if let Some(line) = prism_page::safety_line(look) {
                panes::fade(ui, k, line);
            }
        });
        return;
    }
    if !look.mods.is_empty() {
        let title = format!("{} to send", plural(look.mods.len(), "mod"));
        panes::sec(ui, k, &title, "", |ui| {
            let two = ui.available_width() >= k.l(TWO_LISTS);
            let across = if two { 2 } else { 1 };
            for pair in look.mods.chunks(across) {
                panes::split(ui, k, across, 30.0, |ui, i| {
                    let Some(m) = pair.get(i) else { return };
                    let versions = prism_page::versions(m);
                    let (word, color) = word(m.change);
                    let row = panes::Row::new(&m.name).sub(&versions).tail(word, color).dot(color);
                    // One that is gone from Prism has nowhere left to go.
                    if m.new.is_some() || m.change != Change::Removed {
                        row.show_with(ui, k, |ui| dest(ui, k, view, &m.name, &m.key, m.dest, m.options, todo));
                    } else {
                        row.show(ui, k);
                    }
                });
            }
        });
        return;
    }
    if look.other_files() > 0 {
        let title = format!("{} to send", plural(look.other_files(), "file"));
        panes::sec(ui, k, &title, "", |ui| files(ui, k, view));
        return;
    }
    let (head, line) = if look.in_step() {
        ("Everyone has what\u{2019}s in Prism", "Change and test mods there. What\u{2019}s new shows up here.")
    } else {
        ("Only the version or author changes", "Press the button above to send it.")
    };
    panes::sec(ui, k, if look.in_step() { "Nothing to send" } else { "To send" }, "", |ui| {
        panes::Row::new(head).sub(line).sticker(Sticker::IglooAsleep).show(ui, k);
    });
}

/// The settings and other files that change for friends.
pub(super) fn files(ui: &mut egui::Ui, k: K, view: &View<'_>) {
    let look = view.look;
    for (word, list) in [("New", &look.added), ("Changed", &look.changed), ("Removed", &look.removed)] {
        if list.is_empty() {
            continue;
        }
        panes::lab(ui, k, &format!("{word} \u{b7} {}", plural(list.len(), "file")));
        file_list(ui, k, list, MOST_FILES);
    }
}

pub(super) fn file_list(ui: &mut egui::Ui, k: K, files: &[String], most: usize) {
    for file in files.iter().take(most) {
        // Nearly all are in the game's folder, so its name says nothing.
        let file = file.strip_prefix("minecraft/").or_else(|| file.strip_prefix(".minecraft/")).unwrap_or(file);
        panes::Row::new(file).plain().thin().show(ui, k);
    }
    if files.len() > most {
        panes::fade(ui, k, &format!("and {} more", files.len() - most));
    }
}

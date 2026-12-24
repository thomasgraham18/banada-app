//! Mod settings: the mods with config files, and the chosen file as settings
//! in words, as text, as what differs from how it came, or as its kept
//! copies. Reading, saving and copying are the same code as Banada Panel's;
//! only the look is this one.

use std::path::{Path, PathBuf};

use banada_ui::{
    panes::{self, Btn, Cell, Page, Row, Size, Track::*, Tracks, K},
    sticker::Sticker,
};
use eframe::egui;
use mccp_core::{
    mcprocess::State,
    modconfig::{ConfigFile, Place, Setting, Value},
};

use super::{button, pops::Pop, Cx};
use crate::{
    modsettings::{
        haystack, matches,
        view::{edit_text, field_text, line_changes, question_words, range_words, typed_value},
        Act, Answer, Ask, Group, Open, View,
    },
    ConfigTarget,
};

/// Settings drawn at once (the search box reaches the rest).
const MAX_ROWS: usize = 120;
/// A range wider than this is typed, not slid.
const SLIDES: f64 = 1000.0;

/// What was pressed this frame.
#[derive(Default)]
struct Pressed {
    pick: Option<ConfigFile>,
    answer: Option<Answer>,
    act: Option<Act>,
}

pub(super) fn draw(ui: &mut egui::Ui, p: Page, cx: &mut Cx, folder: &Path, there: &mut Option<&mut dyn ConfigTarget>) {
    crate::modsettings::poll(cx.page, folder);
    let k = p.k;
    let alive = cx.page.alive();
    if alive {
        let needed = cx.page.mod_settings.restart_needed();
        let can = cx.page.state() == Some(State::Running);
        let words = "The server is running. Most mods read their settings only when it starts, and some write their file again when it stops, which can undo a change made now.";
        let restart = panes::warn(ui, k, panes::AM, words, |ui| needed && button(ui, k, can, Btn::Line(panes::AM), "Restart"));
        if restart {
            cx.page.page.pop = Some(Pop::restart());
        }
        panes::gap(ui, k, 14.0);
    }
    // Taken out for the frame, so the list can be read while the page is changed.
    let groups = match cx.page.mod_settings.groups.take() {
        Some(Ok(groups)) => groups,
        Some(Err(e)) => {
            panes::say(ui, k, 15.0, panes::ER, &format!("Couldn't read the config files: {e}"));
            panes::bt(ui, k, |ui| {
                if panes::btn(ui, k, Btn::Line(panes::CY), "Read them again").clicked() {
                    cx.page.mod_settings.reload();
                }
            });
            cx.page.mod_settings.groups = Some(Err(e));
            return;
        }
        None => {
            panes::loading(ui, k, "Reading the mods\u{2019} config files\u{2026}");
            return;
        }
    };
    let mut pressed = Pressed::default();
    if groups.is_empty() {
        panes::empty(ui, k, Sticker::SnowGlobe, "No config files yet", "Mods write them the first time the server starts with them, so start it once and come back.");
    } else {
        let tracks = Tracks::new(&[Fr(0.7), Fr(2.0)]).wide(&[Fr(0.8), Fr(2.0), Fr(0.8)]).tight(&[Fr(1.0)]);
        let columns = if p.wide { 3 } else { 2 };
        let cells = vec![Cell::scroll(); columns];
        let target = there.as_ref().map(|t| t.name());
        panes::grid(ui, p, "mod-settings", &tracks, &cells, |ui, i| match i {
            0 => list(ui, k, cx, &groups, &mut pressed),
            1 => {
                if cx.page.mod_settings.open.is_some() {
                    super::jump_to(ui, p, &mut cx.page.page.mod_jump);
                }
                file(ui, k, cx, &groups, target.as_ref(), &mut pressed);
            }
            _ => changed(ui, k, cx, &groups),
        });
    }
    cx.page.mod_settings.groups = Some(Ok(groups));
    question(ui, k, cx, &mut pressed);
    let Pressed { pick, answer, act } = pressed;
    let there = there.as_mut().map(|t| &mut **t as &mut dyn ConfigTarget);
    if let Some(d) = crate::modsettings::apply(cx.page, folder, alive, (pick, answer, act), there) {
        cx.todo = Some(d);
    }
}

fn words_of(search: &str) -> Vec<String> {
    search.to_lowercase().split_whitespace().map(str::to_owned).collect()
}

fn list(ui: &mut egui::Ui, k: K, cx: &mut Cx, groups: &[Group], pressed: &mut Pressed) {
    panes::srch(ui, k, &mut cx.page.mod_settings.search, "Search every setting", |_| ());
    let words = words_of(&cx.page.mod_settings.search);
    let ms = &cx.page.mod_settings;
    let mut any = false;
    for g in groups {
        let by_name = matches(&g.group.name.to_lowercase(), &words);
        let hits: Vec<usize> = g.index.iter().map(|f| f.iter().filter(|t| matches(t, &words)).count()).collect();
        let total: usize = hits.iter().sum();
        if !words.is_empty() && !by_name && total == 0 {
            continue;
        }
        any = true;
        let on = ms.open.as_ref().is_some_and(|o| g.group.files.iter().any(|f| f.rel == o.file.rel));
        let count = if words.is_empty() {
            banada_ui::plural(g.group.files.len(), "file")
        } else {
            banada_ui::plural(total, "match")
        };
        let count = count.replace("matchs", "matches");
        let row = Row::new(&g.group.name).sub(&count).clickable().on(on);
        let touched = g.group.files.iter().any(|f| ms.changed_since_start.contains(&f.rel));
        let row = if touched { row.value("Changed", panes::AM) } else { row };
        if ui.push_id(&g.group.name, |ui| row.show(ui, k)).inner.clicked() {
            // The first file with a match, else the first file.
            let first = hits.iter().position(|n| *n > 0).filter(|_| !words.is_empty()).unwrap_or(0);
            pressed.pick = g.group.files.get(first).cloned();
            cx.page.page.mod_jump = true;
        }
    }
    if !any {
        panes::note(ui, k, "No setting matches.");
    }
}

fn file(ui: &mut egui::Ui, k: K, cx: &mut Cx, groups: &[Group], target: Option<&Result<String, String>>, pressed: &mut Pressed) {
    let Some(mut open) = cx.page.mod_settings.open.take() else {
        panes::empty(ui, k, Sticker::SnowGlobe, "Pick a mod", "Its settings show here.");
        return;
    };
    let words = words_of(&cx.page.mod_settings.search);
    head(ui, k, cx, groups, &open, pressed);
    let dirty = open.dirty();
    let mut view = cx.page.mod_settings.view;
    let differing = open.differing();
    let changes = if differing.is_empty() { "What changed".to_owned() } else { format!("What changed, {}", differing.len()) };
    let kept = format!("Kept copies, {}", open.backups.len());
    let views: Vec<(View, &str)> = [(View::Form, "Settings"), (View::Text, "As text"), (View::Changes, changes.as_str()), (View::Backups, kept.as_str())]
        .into_iter()
        .filter(|(v, _)| *v != View::Form || open.file.format.has_form())
        .collect();
    let labels: Vec<&str> = views.iter().map(|v| v.1).collect();
    let chosen = views.iter().position(|v| v.0 == view).unwrap_or(0);
    if let Some(i) = panes::seg(ui, k, &labels, chosen) {
        view = views[i].0;
        cx.page.mod_settings.view = view;
    }
    panes::gap(ui, k, 14.0);
    if let Some(problem) = open.problem() {
        panes::say(ui, k, 15.0, panes::ER, &problem);
    }
    if open.file.missing && view != View::Backups {
        panes::note(ui, k, "This file is gone. The mod writes a new one the next time the server starts, or go back to a kept copy.");
    } else {
        let rel = open.file.rel.clone();
        ui.push_id(rel, |ui| match view {
            View::Form => form(ui, k, &mut open, &words, &mut pressed.act),
            View::Text => text(ui, k, &mut open),
            View::Changes => changes_view(ui, k, &open, &differing, &mut pressed.act),
            View::Backups => copies(ui, k, &open, dirty, &mut pressed.act),
        });
    }
    foot(ui, k, &open, target, &mut pressed.act);
    cx.page.mod_settings.open = Some(open);
}

/// The mod's name, Undo and Save, and which of its files is open.
fn head(ui: &mut egui::Ui, k: K, cx: &Cx, groups: &[Group], open: &Open, pressed: &mut Pressed) {
    let group = groups.iter().find(|g| g.group.files.iter().any(|f| f.rel == open.file.rel));
    let name = group.map_or_else(|| open.file.name().to_owned(), |g| g.group.name.clone());
    let dirty = open.dirty();
    let can_save = dirty && open.problem().is_none() && cx.page.hold.is_none();
    Row::new(&name).sub(&open.file.rel).plain().show_with(ui, k, |ui| {
        if button(ui, k, dirty, Btn::Quiet, "Undo") {
            pressed.act = Some(Act::Undo);
        }
        if panes::cta(ui, k, panes::Cta::Small, "Save", can_save).clicked() {
            pressed.act = Some(Act::Save);
        }
    });
    let Some(group) = group.filter(|g| g.group.files.len() > 1) else { return };
    let words = words_of(&cx.page.mod_settings.search);
    let names: Vec<String> = group
        .group
        .files
        .iter()
        .zip(&group.index)
        .map(|(f, index)| {
            let mut label = match f.place {
                Place::Config => f.name().to_owned(),
                place => format!("{} ({})", f.name(), place.label()),
            };
            let hits = index.iter().filter(|t| matches(t, &words)).count();
            if !words.is_empty() && hits > 0 {
                label.push_str(&format!(", {hits} found"));
            }
            label
        })
        .collect();
    let chosen = group.group.files.iter().position(|f| f.rel == open.file.rel).unwrap_or(0);
    if let Some(i) = panes::pick(ui, k, "File", &names, chosen) {
        pressed.pick = group.group.files.get(i).filter(|f| f.rel != open.file.rel).cloned();
    }
    panes::gap(ui, k, 10.0);
}

fn form(ui: &mut egui::Ui, k: K, open: &mut Open, words: &[String], act: &mut Option<Act>) {
    let parsed = match &open.parsed {
        Ok(p) => p.clone(),
        Err(e) => {
            panes::say(ui, k, 15.0, panes::AM, &format!("This file has a mistake, so it can't be shown as settings ({e}). Fix it under As text."));
            return;
        }
    };
    // The setting being typed in stays, even when it stops matching the search.
    let shown: Vec<&Setting> = parsed
        .settings
        .iter()
        .filter(|s| words.is_empty() || open.typing.contains_key(&s.path) || matches(&haystack(s), words))
        .collect();
    if shown.is_empty() {
        panes::note(
            ui,
            k,
            if parsed.settings.is_empty() {
                "There are no settings in this file that can be shown this way. Use As text."
            } else {
                "No setting in this file matches the search."
            },
        );
        return;
    }
    let mut sections: Vec<(String, Vec<&Setting>)> = Vec::new();
    for s in shown.iter().take(MAX_ROWS) {
        let here = s.section();
        match sections.last_mut() {
            Some((name, list)) if *name == here => list.push(s),
            _ => sections.push((here, vec![s])),
        }
    }
    for (here, list) in &sections {
        let title = if here.is_empty() { "General" } else { here.as_str() };
        ui.push_id(title, |ui| {
            panes::sec(ui, k, title, "", |ui| {
                if let Some((_, help)) = parsed.sections.iter().find(|(name, _)| name == here) {
                    panes::note(ui, k, help);
                }
                for s in list {
                    ui.push_id(&s.path, |ui| setting(ui, k, open, s, act));
                }
            });
        });
    }
    if shown.len() > MAX_ROWS {
        panes::note(ui, k, &format!("{} more: search to find them, or use As text.", shown.len() - MAX_ROWS));
    }
}

fn setting(ui: &mut egui::Ui, k: K, open: &mut Open, s: &Setting, act: &mut Option<Act>) {
    let default = open.defaults.of(s).filter(|(d, _)| *d != s.value).map(|(d, _)| d);
    let name = s.name();
    let mut picked = None;
    match &s.value {
        _ if !s.editable => {
            Row::new(name).sub("Change this one under As text").show(ui, k);
        }
        Value::Bool(on) => {
            let mut on = *on;
            if panes::sw(ui, k, &mut on, name, &s.help).changed() {
                picked = Some(Value::Bool(on));
            }
        }
        Value::Str(current) if !s.choices.is_empty() => {
            let chosen = s.choices.iter().position(|c| c == current).unwrap_or(0);
            if let Some(i) = panes::pick(ui, k, name, &s.choices, chosen) {
                picked = s.choices.get(i).map(|c| Value::Str(c.clone()));
            }
            help(ui, k, &s.help);
        }
        value => {
            typed(ui, k, open, s, name, value);
            help(ui, k, &s.help);
        }
    }
    // A switch or drop-down always has a value its format can write.
    if let Some(v) = picked {
        let _ = open.change(s, &v);
    }
    if let Some(default) = default {
        panes::bt(ui, k, |ui| {
            panes::say(ui, k, 13.5, panes::AM, &format!("Came as {}", default.display()));
            if s.editable && panes::lk(ui, k, "Put back").clicked() {
                *act = Some(Act::Put(s.path.clone(), default.clone()));
            }
        });
    }
}

fn help(ui: &mut egui::Ui, k: K, words: &str) {
    if !words.is_empty() {
        panes::fade(ui, k, words);
    }
}

/// A number with two near ends slides; everything else is typed.
fn typed(ui: &mut egui::Ui, k: K, open: &mut Open, s: &Setting, name: &str, value: &Value) {
    let now = match value {
        Value::Int(n) => Some((*n as f64, true)),
        Value::Float(n) => Some((*n, false)),
        _ => None,
    };
    if let (Some((now, whole)), Some((Some(low), Some(high)))) = (now, s.range) {
        if high - low <= SLIDES && high > low && (low..=high).contains(&now) && !open.typing.contains_key(&s.path) {
            let mut new = now;
            let step = if whole { 1.0 } else { ((high - low) / 100.0).max(0.01) };
            if panes::slide(ui, k, name, &mut new, low..=high, step, "").changed() {
                let text = if whole { format!("{new:.0}") } else { format!("{}", (new * 1000.0).round() / 1000.0) };
                if let Ok(v) = typed_value(s, &text) {
                    let _ = open.change(s, &v);
                }
            }
            return;
        }
    }
    let (mut text, error) = open.typing.get(&s.path).cloned().unwrap_or_else(|| (field_text(value), None));
    let label = match s.range {
        Some(range) => format!("{name}, {}", range_words(range)),
        None => name.to_owned(),
    };
    let changed = if matches!(value, Value::List(..)) {
        let rows = text.lines().count().clamp(2, 8);
        panes::area(ui, k, &label, &mut text, "One per line", rows).changed()
    } else {
        panes::field(ui, k, &label, &mut text, "").changed()
    };
    if let Some(e) = &error {
        panes::say(ui, k, 13.5, panes::ER, e);
    }
    if changed {
        let error = typed_value(s, &text).and_then(|v| open.change(s, &v)).err();
        open.typing.insert(s.path.clone(), (text, error));
    }
}

fn text(ui: &mut egui::Ui, k: K, open: &mut Open) {
    let rows = open.working.lines().count().clamp(12, 28);
    edit_text(open, |text| {
        let how = panes::Field { hint: "The file", rows, mono: true, ..Default::default() };
        panes::input(ui, k, text, how).changed()
    });
}

fn changes_view(ui: &mut egui::Ui, k: K, open: &Open, differing: &[(Setting, Value)], act: &mut Option<Act>) {
    let unsaved = open.unsaved();
    if !unsaved.is_empty() {
        panes::sec(ui, k, "Not saved yet", "", |ui| {
            for (s, old) in &unsaved {
                change_row(ui, k, s, old, "Undo", act);
            }
        });
    }
    if !open.file.format.has_form() || open.parsed.is_err() {
        let Some(default) = &open.defaults.text else {
            panes::note(ui, k, "There's nothing to compare this file with.");
            return;
        };
        let (gone, added) = line_changes(default, &open.working);
        if gone.is_empty() && added.is_empty() {
            panes::note(ui, k, "Nothing differs from the copy it is compared with.");
        }
        for (mark, color, lines) in [("-", panes::ER, gone), ("+", panes::MI, added)] {
            for line in lines {
                panes::log_line(ui, k, mark, line, color);
            }
        }
        return;
    }
    let from = match &open.defaults.from {
        Some(from) => format!("Compared with the file's own comments, else {}", from.label()),
        None => "Compared with the file's own comments".to_owned(),
    };
    panes::sec(ui, k, "Not the way it came", "", |ui| {
        panes::note(ui, k, &from);
        if differing.is_empty() {
            panes::note(ui, k, "Nothing differs.");
        }
        for (s, default) in differing {
            change_row(ui, k, s, default, "Put back", act);
        }
        if !differing.is_empty() {
            panes::bt(ui, k, |ui| {
                if panes::btn(ui, k, Btn::Quiet, "Put everything back").clicked() {
                    *act = Some(Act::ResetAll);
                }
            });
        }
    });
}

fn change_row(ui: &mut egui::Ui, k: K, s: &Setting, from: &Value, words: &str, act: &mut Option<Act>) {
    let line = format!("{} \u{2192} {}", from.display(), s.value.display());
    ui.push_id((words, &s.path), |ui| {
        Row::new(&s.key()).sub(&line).show_with(ui, k, |ui| {
            let look = if s.editable { Btn::Line(panes::CY) } else { Btn::Off };
            if panes::button(ui, k, look, Size::Usual, words, &format!("{words}: {}", s.key())).clicked() {
                *act = Some(Act::Put(s.path.clone(), from.clone()));
            }
        });
    });
}

fn copies(ui: &mut egui::Ui, k: K, open: &Open, dirty: bool, act: &mut Option<Act>) {
    panes::sec(ui, k, "Kept copies", "The newest 20", |ui| {
        panes::note(ui, k, "A copy is kept before every change. Going back keeps a copy of the file as it is now, too.");
        if dirty {
            panes::say(ui, k, 14.0, panes::AM, "Save or undo your changes first.");
        }
        if open.backups.is_empty() {
            panes::note(ui, k, "None yet.");
        }
        for b in &open.backups {
            let size = banada_ui::human_size(b.size);
            let path: PathBuf = b.path.clone();
            ui.push_id(&b.path, |ui| {
                Row::new(&b.when).sub(&size).dot(panes::CY).show_with(ui, k, |ui| {
                    let look = if dirty { Btn::Off } else { Btn::Line(panes::CY) };
                    let label = format!("Go back to the copy of {}", b.when);
                    if panes::button(ui, k, look, Size::Usual, "Go back to this", &label).clicked() {
                        *act = Some(Act::Restore(path));
                    }
                });
            });
        }
    });
}

fn foot(ui: &mut egui::Ui, k: K, open: &Open, target: Option<&Result<String, String>>, act: &mut Option<Act>) {
    let dirty = open.dirty();
    let missing = open.file.missing;
    // A world's server configs reach players from the server itself.
    let target = target.filter(|_| open.file.place != Place::ServerConfig);
    panes::gap(ui, k, 10.0);
    panes::bt(ui, k, |ui| {
        if let Some(target) = target {
            let can = target.is_ok() && !dirty && !missing;
            if button(ui, k, can, Btn::Line(panes::CY), "Copy to Prism, for your friends") {
                *act = Some(Act::Push { replace: false, secrets_ok: false });
            }
        }
        // Nothing writes defaultconfigs again by itself.
        if open.file.place != Place::DefaultConfigs && button(ui, k, !dirty && !missing, Btn::Quiet, "Start over\u{2026}") {
            *act = Some(Act::ResetFile);
        }
        if button(ui, k, true, Btn::Quiet, "Open folder") {
            *act = Some(Act::ShowFolder);
        }
    });
    if let Some(Err(why)) = target {
        panes::note(ui, k, why);
    }
}

/// The wide window's third column.
fn changed(ui: &mut egui::Ui, k: K, cx: &Cx, groups: &[Group]) {
    panes::sec(ui, k, "Changed since the server started", "", |ui| {
        let since = &cx.page.mod_settings.changed_since_start;
        if since.is_empty() {
            panes::note(ui, k, "Nothing.");
        }
        for rel in since {
            let name = groups.iter().find(|g| g.group.files.iter().any(|f| &f.rel == rel)).map_or(rel.as_str(), |g| g.group.name.as_str());
            ui.push_id(rel, |ui| Row::new(name).sub(rel).show(ui, k));
        }
    });
}

/// A question about the open file, over the page.
fn question(ui: &mut egui::Ui, k: K, cx: &mut Cx, pressed: &mut Pressed) {
    let (Some(ask), Some(open)) = (&cx.page.mod_settings.ask, &cx.page.mod_settings.open) else { return };
    let (title, words) = question_words(ask, open);
    let closed = panes::ask(ui.ctx(), k, &title, panes::AM, false, |ui| {
        panes::says(ui, k, &words, "");
        panes::gap(ui, k, 16.0);
        panes::acts(ui, k, |ui| {
            if panes::btn_big(ui, k, Btn::Quiet, "Cancel").clicked() {
                pressed.answer = Some(Answer::Cancel);
            }
            match ask {
                Ask::Leave(file) => {
                    if panes::btn_big(ui, k, Btn::Quiet, "Discard").clicked() {
                        pressed.answer = Some(Answer::DropAndOpen(file.clone()));
                    }
                    if panes::cta(ui, k, panes::Cta::Small, "Save and go", true).clicked() {
                        pressed.answer = Some(Answer::SaveAndOpen(file.clone()));
                    }
                }
                Ask::ResetFile => {
                    if panes::btn_big(ui, k, Btn::Line(panes::ER), "Yes, start over").clicked() {
                        pressed.answer = Some(Answer::ResetFile);
                    }
                }
                Ask::ReplaceInPack => {
                    if panes::cta(ui, k, panes::Cta::Small, "Yes, replace it", true).clicked() {
                        pressed.answer = Some(Answer::ReplaceInPack);
                    }
                }
                Ask::PushSecret(_) => {
                    if panes::btn_big(ui, k, Btn::Line(panes::AM), "Copy it anyway").clicked() {
                        pressed.answer = Some(Answer::PushSecret);
                    }
                }
            }
        });
    });
    if closed && pressed.answer.is_none() {
        pressed.answer = Some(Answer::Cancel);
    }
}

//! Drawing the Mod settings tab. Nothing here writes files: presses come
//! back as [`Act`]s and [`Answer`]s.

use std::collections::HashMap;

use banada_ui::{self as kit, neon};
use eframe::egui::{self, Align, Layout, RichText, Sense};
use mccp_core::modconfig::{ConfigFile, Place, Setting, Value};

use super::{haystack, matches, Act, Answer, Ask, Group, Open, View};
use crate::theme::*;

/// Settings drawn at once (the search box reaches the rest).
const MAX_ROWS: usize = 300;

fn note(ui: &mut egui::Ui, text: impl Into<String>, color: egui::Color32) {
    ui.add(egui::Label::new(RichText::new(text).color(color)).wrap());
}

fn small(ui: &mut egui::Ui, text: impl Into<String>, color: egui::Color32) {
    ui.add(egui::Label::new(RichText::new(text).font(regular(12.0)).color(color)).wrap());
}

/// The warning while the server runs. `true`: Restart was pressed.
pub(super) fn running_note(ui: &mut egui::Ui, restart_needed: bool, can_restart: bool) -> bool {
    let ((), pressed) = kit::split_row(
        ui,
        |ui| {
            if restart_needed {
                kit::badge(ui, "Restart needed", kit::Tone::Warn);
            }
            note(
                ui,
                "The server is running. Most mods read their settings only when it starts, and some \
                 write their file again when it stops, which can undo a change made now.",
                kit::pal::amber(),
            );
        },
        |ui| restart_needed && outline_button(ui, "Restart server", can_restart),
    );
    ui.add_space(10.0);
    pressed
}

/// The mods with config files. Returns the file to open.
pub(super) fn mod_list(ui: &mut egui::Ui, groups: &[Group], open: Option<&ConfigFile>, words: &[String]) -> Option<ConfigFile> {
    let mut pick = None;
    let mut any = false;
    for g in groups {
        let by_name = matches(&g.group.name.to_lowercase(), words);
        let hits: Vec<usize> = g.index.iter().map(|f| f.iter().filter(|t| matches(t, words)).count()).collect();
        let total: usize = hits.iter().sum();
        if !words.is_empty() && !by_name && total == 0 {
            continue;
        }
        any = true;
        let chosen = open.is_some_and(|o| g.group.files.iter().any(|f| f.rel == o.rel));
        let count = if words.is_empty() { g.group.files.len() } else { total };
        let (rect, response) = ui.allocate_exact_size(egui::vec2(ui.available_width() - 8.0, 32.0), Sense::click());
        response.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, chosen, &g.group.name));
        let fill = if chosen {
            look().selected
        } else if response.hovered() {
            look().hover
        } else {
            egui::Color32::TRANSPARENT
        };
        ui.painter().rect_filled(rect, 6.0, fill);
        let inner = egui::UiBuilder::new().max_rect(rect.shrink2(egui::vec2(10.0, 0.0))).layout(Layout::right_to_left(Align::Center));
        let mut inner = ui.new_child(inner);
        inner.add(egui::Label::new(RichText::new(count.to_string()).font(mono(11.0)).color(kit::pal::muted())).selectable(false));
        inner.with_layout(Layout::left_to_right(Align::Center), |ui| {
            let color = if chosen { accent() } else { kit::pal::text() };
            ui.add(egui::Label::new(RichText::new(&g.group.name).color(color)).truncate().selectable(false));
        });
        if response.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        if response.clicked() {
            // The first file with a match, else the first file.
            let first = hits.iter().position(|n| *n > 0).filter(|_| !words.is_empty()).unwrap_or(0);
            pick = g.group.files.get(first).cloned();
        }
    }
    if !any {
        note(ui, "No setting matches.", kit::pal::muted());
    }
    pick
}

/// The mod's name and its files, when it has more than one.
pub(super) fn files(ui: &mut egui::Ui, group: &Group, open: &ConfigFile, words: &[String]) -> Option<ConfigFile> {
    let mut pick = None;
    ui.label(RichText::new(&group.group.name).font(bold(18.0)).color(kit::pal::text()));
    if group.group.files.len() > 1 {
        let labels: Vec<String> = group
            .group
            .files
            .iter()
            .zip(&group.index)
            .map(|(f, index)| {
                let mut label = match f.place {
                    Place::Config => f.name().to_owned(),
                    place => format!("{} ({})", f.name(), place.label()),
                };
                let hits = index.iter().filter(|t| matches(t, words)).count();
                if !words.is_empty() && hits > 0 {
                    label.push_str(&format!(" · {hits}"));
                }
                label
            })
            .collect();
        let names: Vec<&str> = labels.iter().map(String::as_str).collect();
        let chosen = group.group.files.iter().position(|f| f.rel == open.rel).unwrap_or(usize::MAX);
        if let Some(i) = ui.push_id("mod-files", |ui| kit::name_tabs(ui, &names, chosen)).inner {
            pick = group.group.files.get(i).filter(|f| f.rel != open.rel).cloned();
        }
        ui.add_space(6.0);
    }
    pick
}

/// What a question says: (title, words).
pub(crate) fn question_words(ask: &Ask, open: &Open) -> (String, String) {
    match ask {
        Ask::Leave(_) => (format!("Save the changes to {}?", open.file.name()), "It has changes that aren't saved yet.".to_owned()),
        Ask::ResetFile => (
            format!("Start {} over?", open.file.name()),
            "The file is backed up, then deleted. The mod writes a new one with its defaults the next time the server starts.".to_owned(),
        ),
        Ask::ReplaceInPack => (
            "Replace Prism's copy?".to_owned(),
            "Your Prism instance has a different version of this file. The old one is kept in the workspace's prism-backups folder.".to_owned(),
        ),
        Ask::PushSecret(key) => (
            "This file may hold a password".to_owned(),
            format!("\"{key}\" looks like a password or token. It goes to friends with the next update, and they could all read it."),
        ),
    }
}

pub(super) fn question(ui: &mut egui::Ui, ask: &Ask, open: &Open) -> Option<Answer> {
    let mut answer = None;
    kit::card(ui, |ui| {
        let (title, text) = question_words(ask, open);
        ui.label(RichText::new(title).font(bold(16.0)).color(kit::pal::text()));
        note(ui, text, kit::pal::text_body());
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            match ask {
                Ask::Leave(file) => {
                    if outline_button(ui, "Save and go", true) {
                        answer = Some(Answer::SaveAndOpen(file.clone()));
                    }
                    if outline_button(ui, "Discard", true) {
                        answer = Some(Answer::DropAndOpen(file.clone()));
                    }
                }
                Ask::ResetFile => {
                    if outline_button(ui, "Yes, start over", true) {
                        answer = Some(Answer::ResetFile);
                    }
                }
                Ask::ReplaceInPack => {
                    if outline_button(ui, "Yes, replace it", true) {
                        answer = Some(Answer::ReplaceInPack);
                    }
                }
                Ask::PushSecret(_) => {
                    if outline_button(ui, "Copy it anyway", true) {
                        answer = Some(Answer::PushSecret);
                    }
                }
            }
            if outline_button(ui, "Cancel", true) {
                answer = Some(Answer::Cancel);
            }
        });
    });
    answer
}

/// The open file: its buttons, the row of views, and the chosen view.
pub(super) fn file_view(
    ui: &mut egui::Ui,
    open: &mut Open,
    view: &mut View,
    words: &[String],
    target: Option<&Result<String, String>>,
) -> Option<Act> {
    let mut act = None;
    let dirty = open.dirty();
    let problem = open.problem();
    let missing = open.file.missing;
    // A world's server configs reach players from the server itself.
    let target = target.filter(|_| open.file.place != Place::ServerConfig);

    ui.horizontal(|ui| {
        if link(ui, "Open folder", accent(), true) {
            act = Some(Act::ShowFolder);
        }
        ui.add(egui::Label::new(RichText::new(&open.file.rel).font(mono(11.0)).color(kit::pal::muted())).truncate());
    });
    ui.add_space(6.0);
    ui.horizontal_wrapped(|ui| {
        if primary_button(ui, "Save", dirty && problem.is_none()) {
            act = Some(Act::Save);
        }
        if outline_button(ui, "Undo", dirty) {
            act = Some(Act::Undo);
        }
        // Nothing writes defaultconfigs again by itself.
        if open.file.place != Place::DefaultConfigs && outline_button(ui, "Start over…", !dirty && !missing) {
            act = Some(Act::ResetFile);
        }
        if let Some(target) = target {
            if outline_button(ui, "Copy to Prism", target.is_ok() && !dirty && !missing) {
                act = Some(Act::Push { replace: false, secrets_ok: false });
            }
        }
    });
    if let Some(Err(why)) = target {
        small(ui, why, kit::pal::muted());
    }
    if let Some(problem) = &problem {
        note(ui, problem, kit::pal::error());
    }
    ui.add_space(8.0);
    let differing = open.differing();
    let changes = if differing.is_empty() { "Changes".to_owned() } else { format!("Changes · {}", differing.len()) };
    let views: Vec<(View, String)> = [
        (View::Form, "Form".to_owned()),
        (View::Text, "Text".to_owned()),
        (View::Changes, changes),
        (View::Backups, format!("Backups · {}", open.backups.len())),
    ]
    .into_iter()
    .filter(|(v, _)| *v != View::Form || open.file.format.has_form())
    .collect();
    let labels: Vec<&str> = views.iter().map(|v| v.1.as_str()).collect();
    let chosen = views.iter().position(|v| v.0 == *view).unwrap_or(usize::MAX);
    if let Some(i) = ui.push_id("mod-views", |ui| kit::tabs(ui, &labels, chosen)).inner {
        *view = views[i].0;
    }
    ui.add_space(8.0);

    egui::ScrollArea::vertical().id_salt(("mod-file", &open.file.rel, *view as u8)).auto_shrink([false, false]).show(ui, |ui| {
        if missing && *view != View::Backups {
            note(ui, "This file is gone. The mod writes a new one the next time the server starts, or restore a backup.", kit::pal::muted());
            return;
        }
        let pressed = match *view {
            View::Form => form(ui, open, words),
            View::Text => {
                text_view(ui, open);
                None
            }
            View::Changes => changes_view(ui, open, &differing),
            View::Backups => backups_view(ui, open, dirty),
        };
        if pressed.is_some() {
            act = pressed;
        }
    });
    act
}

fn form(ui: &mut egui::Ui, open: &mut Open, words: &[String]) -> Option<Act> {
    let parsed = match &open.parsed {
        Ok(p) => p.clone(),
        Err(e) => {
            note(ui, format!("This file has a mistake, so it can't be shown as a form ({e}). Fix it in the text view."), kit::pal::amber());
            return None;
        }
    };
    // The setting being typed in stays, even when it stops matching the search.
    let shown: Vec<&Setting> = parsed
        .settings
        .iter()
        .filter(|s| words.is_empty() || open.typing.contains_key(&s.path) || matches(&haystack(s), words))
        .collect();
    if shown.is_empty() {
        let text = if parsed.settings.is_empty() {
            "There are no settings in this file that a form can show. Use the text view."
        } else {
            "No setting in this file matches the search."
        };
        note(ui, text, kit::pal::muted());
        return None;
    }
    let mut act = None;
    // The settings by section, each section whole in one column.
    let mut sections: Vec<(String, Vec<&Setting>)> = Vec::new();
    for s in shown.iter().take(MAX_ROWS) {
        let here = s.section();
        match sections.last_mut() {
            Some((name, list)) if *name == here => list.push(s),
            _ => sections.push((here, vec![s])),
        }
    }
    let gap = neon::column_gap();
    let across = (((ui.available_width() + gap) / (460.0 + gap)) as usize).clamp(1, 3).min(sections.len().max(1));
    let parts: Vec<_> = (0..across).map(|i| neon::column(1.0, i % 2)).collect();
    neon::columns(ui, &parts, |ui, column| {
        for (here, list) in sections.iter().skip(column).step_by(across) {
            let mut rows = |ui: &mut egui::Ui| {
                if let Some((_, help)) = parsed.sections.iter().find(|(name, _)| name == here) {
                    small(ui, help, kit::pal::muted());
                }
                for s in list {
                    ui.push_id(&s.path, |ui| {
                        if let Some(a) = setting_row(ui, open, s) {
                            act = Some(a);
                        }
                    });
                    neon::rule(ui);
                }
            };
            if here.is_empty() {
                rows(ui);
            } else {
                let count = list.len().to_string();
                neon::fold(ui, here, here, &count, true, rows);
            }
            ui.add_space(14.0);
        }
    });
    if shown.len() > MAX_ROWS {
        ui.add_space(8.0);
        note(ui, format!("{} more: search to find them, or use the text view.", shown.len() - MAX_ROWS), kit::pal::muted());
    }
    act
}

pub(crate) fn range_words(range: (Option<f64>, Option<f64>)) -> String {
    match range {
        (Some(a), Some(b)) => format!("{a} to {b}"),
        (Some(a), None) => format!("{a} or more"),
        (None, Some(b)) => format!("{b} or less"),
        (None, None) => String::new(),
    }
}

/// What was typed for a setting, as a value of its kind.
pub(crate) fn typed_value(s: &Setting, text: &str) -> Result<Value, String> {
    let in_range = |n: f64| match s.range {
        Some(range) if range.0.is_some_and(|a| n < a) || range.1.is_some_and(|b| n > b) => Err(format!("must be {}", range_words(range))),
        _ => Ok(()),
    };
    match &s.value {
        Value::Int(_) => {
            let n: i64 = text.trim().parse().map_err(|_| "needs a whole number".to_owned())?;
            in_range(n as f64)?;
            Ok(Value::Int(n))
        }
        Value::Float(_) => {
            let n = text.trim().parse::<f64>().ok().filter(|n| n.is_finite()).ok_or("needs a number")?;
            in_range(n)?;
            Ok(Value::Float(n))
        }
        Value::List(_, quoted) => {
            let items = text.lines().map(str::trim).filter(|l| !l.is_empty()).map(str::to_owned).collect();
            Ok(Value::List(items, *quoted))
        }
        Value::Raw(_) if text.trim().is_empty() => Err("can't be empty".into()),
        Value::Raw(_) => Ok(Value::Raw(text.trim().to_owned())),
        Value::Str(_) | Value::Bool(_) => Ok(Value::Str(text.to_owned())),
    }
}

/// A setting's value as its text field shows it.
pub(crate) fn field_text(value: &Value) -> String {
    match value {
        Value::List(items, _) => items.join("\n"),
        other => other.plain(),
    }
}

fn setting_row(ui: &mut egui::Ui, open: &mut Open, s: &Setting) -> Option<Act> {
    let mut act = None;
    ui.add_space(6.0);
    ui.horizontal_top(|ui| {
        let left = (ui.available_width() * 0.5).floor();
        ui.allocate_ui_with_layout(egui::vec2(left, 0.0), Layout::top_down(Align::Min), |ui| {
            ui.set_width(left);
            ui.add(egui::Label::new(RichText::new(s.name()).font(kit::text_medium(14.0)).color(kit::pal::text())).wrap());
            if !s.help.is_empty() {
                small(ui, &s.help, kit::pal::muted());
            }
            if let Some(range) = s.range {
                small(ui, format!("Allowed: {}", range_words(range)), kit::pal::muted());
            }
        });
        ui.add_space(12.0);
        ui.vertical(|ui| {
            control(ui, open, s);
            if let Some((default, _)) = open.defaults.of(s).filter(|(d, _)| *d != s.value) {
                ui.horizontal(|ui| {
                    if s.editable && link(ui, "Reset", accent(), true) {
                        act = Some(Act::Put(s.path.clone(), default.clone()));
                    }
                    let text = RichText::new(format!("Default: {}", default.display())).font(regular(12.0)).color(kit::pal::amber());
                    ui.add(egui::Label::new(text).truncate());
                });
            }
        });
    });
    ui.add_space(6.0);
    act
}

fn control(ui: &mut egui::Ui, open: &mut Open, s: &Setting) {
    if !s.editable {
        note(ui, "Change this one in the text view.", kit::pal::muted());
        return;
    }
    let mut picked = None;
    match &s.value {
        Value::Bool(on) => {
            if let Some(side) = kit::segmented(ui, ["On", "Off"], usize::from(!*on), [kit::pal::mint(), kit::pal::muted()], true) {
                picked = Some(Value::Bool(side == 0));
            }
        }
        Value::Str(current) if !s.choices.is_empty() => {
            let choices: Vec<(String, String)> = s.choices.iter().map(|c| (c.clone(), c.clone())).collect();
            let mut value = current.clone();
            if dropdown(ui, "choice", current, &choices, &mut value) {
                picked = Some(Value::Str(value));
            }
        }
        value => {
            let (mut text, error) = open.typing.get(&s.path).cloned().unwrap_or_else(|| (field_text(value), None));
            let changed = if matches!(value, Value::List(..)) {
                let width = ui.available_width();
                let rows = text.lines().count().clamp(2, 8);
                let field = egui::TextEdit::multiline(&mut text)
                    .desired_width(width)
                    .desired_rows(rows)
                    .hint_text(RichText::new("One per line").color(kit::pal::muted()))
                    .margin(egui::Margin::symmetric(14, 11));
                ui.add(field).changed()
            } else {
                text_field(ui, &mut text, true).changed()
            };
            if let Some(e) = &error {
                small(ui, e, kit::pal::error());
            }
            if changed {
                let error = typed_value(s, &text).and_then(|v| open.change(s, &v)).err();
                open.typing.insert(s.path.clone(), (text, error));
            }
        }
    }
    // A switch or dropdown always has a value its format can write.
    if let Some(v) = picked {
        let _ = open.change(s, &v);
    }
}

/// The whole file as text. Line ends stay as the file has them.
fn text_view(ui: &mut egui::Ui, open: &mut Open) {
    edit_text(open, |text| {
        let width = ui.available_width() - 8.0;
        let field = egui::TextEdit::multiline(text)
            .code_editor()
            .font(mono(12.0))
            .desired_width(width)
            .desired_rows(20)
            .margin(egui::Margin::symmetric(12, 10));
        ui.add(field).changed()
    });
}

/// Show the file's text to `edit`, which says whether it changed it.
pub(crate) fn edit_text(open: &mut Open, edit: impl FnOnce(&mut String) -> bool) {
    let returns = open.original.matches("\r\n").count();
    let windows_lines = returns > 0 && open.original.matches('\n').count() == returns;
    let mut text = if windows_lines { open.working.replace("\r\n", "\n") } else { open.working.clone() };
    if edit(&mut text) {
        open.set_text(if windows_lines { text.replace('\n', "\r\n") } else { text });
    }
}

fn changes_view(ui: &mut egui::Ui, open: &Open, differing: &[(Setting, Value)]) -> Option<Act> {
    let mut act = None;
    let unsaved = open.unsaved();
    if !unsaved.is_empty() {
        kit::section_label(ui, "Not saved yet");
        for (s, old) in &unsaved {
            if change_row(ui, s, old, "Undo") {
                act = Some(Act::Put(s.path.clone(), old.clone()));
            }
        }
        ui.add_space(14.0);
    }
    if !open.file.format.has_form() || open.parsed.is_err() {
        let Some(default) = &open.defaults.text else {
            note(ui, "There's nothing to compare this file with.", kit::pal::muted());
            return act;
        };
        let (gone, added) = line_changes(default, &open.working);
        if gone.is_empty() && added.is_empty() {
            note(ui, "Nothing differs from the copy it is compared with.", kit::pal::muted());
        }
        for (mark, color, lines) in [("-", kit::pal::error(), gone), ("+", kit::pal::mint(), added)] {
            for l in lines {
                ui.add(egui::Label::new(RichText::new(format!("{mark} {l}")).font(mono(12.0)).color(color)).wrap());
            }
        }
        return act;
    }
    let ((), all) = kit::split_row(
        ui,
        |ui| {
            kit::section_label(ui, "Different from the default");
            let from = match &open.defaults.from {
                Some(from) => format!("Defaults come from the file's own comments, else from {}.", from.label()),
                None => "Defaults come from the file's own comments.".to_owned(),
            };
            small(ui, from, kit::pal::muted());
        },
        |ui| kit::small_button(ui, "Reset all", !differing.is_empty()),
    );
    if all {
        act = Some(Act::ResetAll);
    }
    if differing.is_empty() {
        note(ui, "Nothing differs.", kit::pal::muted());
    }
    for (s, default) in differing {
        if change_row(ui, s, default, "Reset") {
            act = Some(Act::Put(s.path.clone(), default.clone()));
        }
    }
    act
}

fn change_row(ui: &mut egui::Ui, s: &Setting, from: &Value, action: &str) -> bool {
    kit::divider(ui);
    ui.push_id((action, &s.path), |ui| {
        kit::split_row(
            ui,
            |ui| {
                ui.add(egui::Label::new(RichText::new(s.key()).font(kit::text_medium(14.0)).color(kit::pal::text())).wrap());
                let text = format!("{} → {}", from.display(), s.value.display());
                ui.add(egui::Label::new(RichText::new(text).font(mono(12.0)).color(kit::pal::text_body())).wrap());
            },
            |ui| kit::small_button(ui, action, s.editable),
        )
        .1
    })
    .inner
}

/// Lines only in `then`, and lines only in `now`.
pub(crate) fn line_changes<'a>(then: &'a str, now: &'a str) -> (Vec<&'a str>, Vec<&'a str>) {
    fn only_in<'a>(a: &'a str, b: &str) -> Vec<&'a str> {
        let mut other: HashMap<&str, usize> = HashMap::new();
        for l in b.lines() {
            *other.entry(l).or_default() += 1;
        }
        a.lines()
            .filter(|l| match other.get_mut(l) {
                Some(n) if *n > 0 => {
                    *n -= 1;
                    false
                }
                _ => true,
            })
            .collect()
    }
    (only_in(then, now), only_in(now, then))
}

fn backups_view(ui: &mut egui::Ui, open: &Open, dirty: bool) -> Option<Act> {
    let mut act = None;
    note(ui, "A copy is kept before every change (the newest 20). Restoring keeps a copy of the file as it is now, too.", kit::pal::muted());
    if dirty {
        note(ui, "Save or undo your changes before restoring.", kit::pal::amber());
    }
    if open.backups.is_empty() {
        ui.add_space(6.0);
        note(ui, "None yet.", kit::pal::muted());
    }
    for b in &open.backups {
        kit::divider(ui);
        let row = ui.push_id(&b.path, |ui| {
            kit::split_row(
                ui,
                |ui| {
                    ui.label(RichText::new(&b.when).color(kit::pal::text()));
                    ui.label(RichText::new(human_size(b.size)).font(mono(11.0)).color(kit::pal::muted()));
                },
                |ui| kit::small_button(ui, "Restore", !dirty),
            )
            .1
        });
        if row.inner {
            act = Some(Act::Restore(b.path.clone()));
        }
    }
    act
}

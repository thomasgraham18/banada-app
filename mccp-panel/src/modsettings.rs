//! The Mod settings tab: the mods' config files as forms.
//!
//! The mods with config files are listed on the left. The chosen file shows
//! as a form, as text, as what differs from its defaults, or as its list of
//! backups. The form and the text view edit the same text (`Open::working`):
//! a form control replaces only its own value in it, so the file keeps its
//! comments and layout. Nothing is written until Save, which backs the file
//! up first (`mccp_core::modconfig`).

pub(super) mod view;

use std::{
    collections::{BTreeSet, HashMap},
    path::{Path, PathBuf},
    sync::mpsc::{self, Receiver, TryRecvError},
};

use eframe::egui::{self, Align, Layout, RichText};
use mccp_core::{
    mcprocess::State,
    mcserver::ModInfo,
    modconfig::{self, parse, Backup, ConfigFile, ConfigGroup, Defaults, Format, Parsed, Setting, Value},
};

use super::{ConfigTarget, CopyResult, Do, McServerUi};
use crate::theme::*;
use banada_ui as kit;

const LIST_WIDTH: f32 = 220.0;

#[derive(Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum View {
    #[default]
    Form,
    Text,
    Changes,
    Backups,
}

/// A mod, its files, and what the search box looks through.
pub(crate) struct Group {
    pub(crate) group: ConfigGroup,
    /// For each file, one lower-case text per setting.
    pub(crate) index: Vec<Vec<String>>,
}

/// The open file.
pub(crate) struct Open {
    pub(crate) file: ConfigFile,
    /// What the file says on disk.
    pub(crate) original: String,
    /// The text with the unsaved changes.
    pub(crate) working: String,
    pub(crate) parsed: Result<Parsed, String>,
    pub(crate) defaults: Defaults,
    pub(crate) backups: Vec<Backup>,
    /// What is being typed: (text, what is wrong with it).
    pub(crate) typing: HashMap<Vec<String>, (String, Option<String>)>,
}

/// A question waiting for an answer.
pub(crate) enum Ask {
    /// Unsaved changes, and another file was picked.
    Leave(ConfigFile),
    ResetFile,
    ReplaceInPack,
    /// The file seems to hold a password or token: this setting.
    PushSecret(String),
}

pub(crate) enum Answer {
    Cancel,
    SaveAndOpen(ConfigFile),
    DropAndOpen(ConfigFile),
    ResetFile,
    ReplaceInPack,
    PushSecret,
}

/// What was pressed in the open file's part of the tab.
pub(crate) enum Act {
    Save,
    Undo,
    ResetFile,
    Push { replace: bool, secrets_ok: bool },
    Restore(PathBuf),
    ResetAll,
    Put(Vec<String>, Value),
    ShowFolder,
}

#[derive(Default)]
pub(super) struct ModSettingsUi {
    /// The server folder the list is from.
    folder: Option<PathBuf>,
    pub(crate) groups: Option<Result<Vec<Group>, String>>,
    loading: Option<Receiver<Result<Vec<Group>, String>>>,
    stale: bool,
    pub(crate) search: String,
    pub(crate) view: View,
    pub(crate) open: Option<Open>,
    pub(crate) ask: Option<Ask>,
    /// Files changed since the running server started.
    pub(crate) changed_since_start: BTreeSet<String>,
}

impl ModSettingsUi {
    /// Read the config folders again when the tab shows next.
    pub(super) fn reload(&mut self) {
        self.stale = true;
    }

    /// A config was changed while the server ran.
    pub(super) fn restart_needed(&self) -> bool {
        !self.changed_since_start.is_empty()
    }

    pub(super) fn server_started(&mut self) {
        self.changed_since_start.clear();
    }
}

impl Open {
    fn load(server: &Path, file: ConfigFile) -> Result<Open, String> {
        let original = if file.missing { String::new() } else { modconfig::read(server, &file.rel).map_err(|e| e.to_string())? };
        Ok(Open {
            parsed: parse::parse(file.format, &original),
            defaults: Defaults::load(server, &file),
            backups: modconfig::backups(server, &file.rel),
            working: original.clone(),
            original,
            typing: HashMap::new(),
            file,
        })
    }

    pub(crate) fn dirty(&self) -> bool {
        self.working != self.original || self.typing.values().any(|(_, e)| e.is_some())
    }

    /// Why the file can't be saved as it is now.
    pub(crate) fn problem(&self) -> Option<String> {
        if let Some((path, (_, Some(e)))) = self.typing.iter().find(|(_, (_, e))| e.is_some()) {
            return Some(format!("{}: {e}", path.last().map(String::as_str).unwrap_or_default()));
        }
        // A file that was already broken may still be saved.
        if self.working == self.original || parse::validate(self.file.format, &self.original).is_err() {
            return None;
        }
        parse::validate(self.file.format, &self.working).err()
    }

    /// Replace the whole text (typed in the text view, or undone).
    pub(crate) fn set_text(&mut self, text: String) {
        self.parsed = parse::parse(self.file.format, &text);
        self.working = text;
        self.typing.clear();
    }

    /// Change one setting in the text.
    pub(crate) fn change(&mut self, setting: &Setting, value: &Value) -> Result<(), String> {
        let (text, parsed) = parse::set_checked(self.file.format, &self.working, setting, value)?;
        self.working = text;
        self.parsed = Ok(parsed);
        Ok(())
    }

    /// Change a setting from outside its own control (Reset, Undo).
    fn put(&mut self, path: &[String], value: &Value) -> Result<(), String> {
        let found = self.parsed.as_ref().ok().and_then(|p| p.settings.iter().find(|s| s.path == path)).cloned();
        if let Some(setting) = found {
            self.change(&setting, value)?;
        }
        self.typing.remove(path);
        Ok(())
    }

    /// Settings that differ from their default: (setting, default).
    pub(crate) fn differing(&self) -> Vec<(Setting, Value)> {
        let Ok(parsed) = &self.parsed else { return Vec::new() };
        parsed
            .settings
            .iter()
            .filter_map(|s| self.defaults.of(s).filter(|(d, _)| *d != s.value).map(|(d, _)| (s.clone(), d)))
            .collect()
    }

    /// A setting that looks like a password or token and isn't empty: the
    /// client pack goes to everyone, so pushing it is asked about first.
    fn secret(&self) -> Option<String> {
        let parsed = self.parsed.as_ref().ok()?;
        let secret = |s: &&Setting| {
            let name = s.name().to_lowercase().replace(['-', '_', ' ', '.'], "");
            let named = ["password", "passwd", "token", "secret", "webhook", "apikey"].iter().any(|w| name.contains(w));
            named && matches!(&s.value, Value::Str(v) if !v.trim().is_empty())
        };
        parsed.settings.iter().find(secret).map(Setting::key)
    }

    /// Settings changed but not saved: (setting, the value on disk).
    pub(crate) fn unsaved(&self) -> Vec<(Setting, Value)> {
        let (Ok(now), Ok(then)) = (&self.parsed, parse::parse(self.file.format, &self.original)) else { return Vec::new() };
        let old: HashMap<Vec<String>, Value> = then.settings.into_iter().map(|s| (s.path, s.value)).collect();
        now.settings.iter().filter_map(|s| old.get(&s.path).filter(|v| **v != s.value).map(|v| (s.clone(), v.clone()))).collect()
    }
}

/// Lower-case text the search box looks through for one setting.
pub(crate) fn haystack(s: &Setting) -> String {
    format!("{} {} {}", s.key(), s.help, s.value.plain()).to_lowercase()
}

/// Every word typed is in the text ("spawn rate" finds `spawnRate`).
pub(crate) fn matches(text: &str, words: &[String]) -> bool {
    words.iter().all(|w| text.contains(w.as_str()))
}

fn load_groups(server: &Path, mods: &[ModInfo]) -> Result<Vec<Group>, String> {
    let groups = modconfig::find(server, mods).map_err(|e| e.to_string())?;
    Ok(groups
        .into_iter()
        .map(|group| {
            let index = group
                .files
                .iter()
                .map(|f| {
                    if f.missing || f.too_big() {
                        return Vec::new();
                    }
                    let Ok(text) = modconfig::read(server, &f.rel) else { return Vec::new() };
                    modconfig::remember_first_seen(server, &f.rel, &text);
                    match f.format {
                        Format::Text => vec![text.to_lowercase()],
                        _ => parse::parse(f.format, &text).map(|p| p.settings.iter().map(haystack).collect()).unwrap_or_default(),
                    }
                })
                .collect();
            Group { group, index }
        })
        .collect())
}

/// Start reading the config folders, or take the result.
pub(super) fn poll(page: &mut McServerUi, folder: &Path) {
    let ms = &mut page.mod_settings;
    if ms.folder.as_deref() != Some(folder) {
        *ms = ModSettingsUi { folder: Some(folder.to_path_buf()), stale: true, ..ModSettingsUi::default() };
    }
    if let Some(rx) = &ms.loading {
        match rx.try_recv() {
            Ok(result) => {
                ms.loading = None;
                // Show the open file as it is now, unless it has unsaved changes.
                if let (Ok(groups), Some(open)) = (&result, ms.open.as_ref().filter(|o| !o.dirty())) {
                    let now = groups.iter().flat_map(|g| &g.group.files).find(|f| f.rel == open.file.rel).cloned();
                    ms.open = now.and_then(|f| Open::load(folder, f).ok());
                }
                ms.groups = Some(result);
            }
            Err(TryRecvError::Empty) => {}
            Err(TryRecvError::Disconnected) => {
                ms.loading = None;
                ms.groups = Some(Err("Reading the config files failed unexpectedly. Try Refresh.".into()));
            }
        }
    }
    let scanned = page.loading.is_none() && page.scan.as_ref().is_some_and(|s| s.folder == folder);
    if ms.stale && ms.loading.is_none() && scanned {
        ms.stale = false;
        let mods = page.scan.as_ref().and_then(|s| s.mods.as_ref().ok()).cloned().unwrap_or_default();
        let (tx, rx) = mpsc::channel();
        let (server, egui) = (folder.to_path_buf(), page.egui.clone());
        std::thread::spawn(move || {
            let _ = tx.send(load_groups(&server, &mods));
            egui.request_repaint();
        });
        ms.loading = Some(rx);
    }
}

pub(super) fn draw(ui: &mut egui::Ui, page: &mut McServerUi, folder: &Path, there: Option<&mut dyn ConfigTarget>) -> Option<Do> {
    poll(page, folder);
    let mut todo = None;
    let state = page.state();
    let alive = page.alive();
    let ms = &mut page.mod_settings;

    if alive && view::running_note(ui, ms.restart_needed(), state == Some(State::Running)) {
        todo = Some(Do::Restart);
    }
    let groups = match &ms.groups {
        Some(Ok(g)) => g,
        Some(Err(e)) => {
            ui.label(RichText::new(format!("Couldn't read the config files: {e}")).color(kit::pal::error()));
            return todo;
        }
        None => {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label(RichText::new("Reading the mods' config files…").color(kit::pal::text_body()));
            });
            return todo;
        }
    };
    if groups.is_empty() {
        ui.label(
            RichText::new("No config files yet. Mods write them the first time the server starts with them, so start it once and come back.")
                .color(kit::pal::muted()),
        );
        return todo;
    }

    text_field_hint(ui, &mut ms.search, true, "Search every mod's settings, like \"spawn rate\"");
    ui.add_space(10.0);
    let words: Vec<String> = ms.search.to_lowercase().split_whitespace().map(str::to_owned).collect();

    let mut pick: Option<ConfigFile> = None;
    let mut act: Option<Act> = None;
    let mut answer: Option<Answer> = None;
    ui.horizontal_top(|ui| {
        ui.allocate_ui_with_layout(egui::vec2(LIST_WIDTH, ui.available_height()), Layout::top_down(Align::Min), |ui| {
            ui.set_width(LIST_WIDTH);
            egui::ScrollArea::vertical().id_salt("mod-list").auto_shrink([false, false]).show(ui, |ui| {
                pick = view::mod_list(ui, groups, ms.open.as_ref().map(|o| &o.file), &words);
            });
        });
        ui.add_space(16.0);
        ui.vertical(|ui| {
            let Some(open) = &mut ms.open else {
                ui.label(RichText::new("Pick a mod on the left to change its settings.").color(kit::pal::muted()));
                return;
            };
            if let Some(group) = groups.iter().find(|g| g.group.files.iter().any(|f| f.rel == open.file.rel)) {
                if let Some(f) = view::files(ui, group, &open.file, &words) {
                    pick = Some(f);
                }
            }
            if let Some(ask) = &ms.ask {
                answer = view::question(ui, ask, open);
                ui.add_space(10.0);
            }
            let target = there.as_ref().map(|t| t.name());
            act = view::file_view(ui, open, &mut ms.view, &words, target.as_ref());
        });
    });

    let d = apply(page, folder, alive, (pick, answer, act), there);
    d.or(todo)
}

/// Carry out what was pressed in either look of the tab.
pub(super) fn apply(
    page: &mut McServerUi,
    folder: &Path,
    alive: bool,
    (pick, answer, mut act): (Option<ConfigFile>, Option<Answer>, Option<Act>),
    mut there: Option<&mut dyn ConfigTarget>,
) -> Option<Do> {
    let mut todo = None;
    // Another file: ask first when this one has unsaved changes.
    if let Some(file) = pick {
        if page.mod_settings.open.as_ref().is_some_and(Open::dirty) {
            page.mod_settings.ask = Some(Ask::Leave(file));
        } else {
            open_file(page, folder, file);
        }
    }
    match answer {
        Some(Answer::Cancel) => page.mod_settings.ask = None,
        Some(Answer::SaveAndOpen(file)) => {
            page.mod_settings.ask = None;
            if save(page, folder, alive) {
                open_file(page, folder, file);
            }
        }
        Some(Answer::DropAndOpen(file)) => open_file(page, folder, file),
        Some(Answer::ResetFile) => {
            page.mod_settings.ask = None;
            reset_file(page, folder, alive);
        }
        Some(Answer::ReplaceInPack) => {
            page.mod_settings.ask = None;
            act = Some(Act::Push { replace: true, secrets_ok: true });
        }
        Some(Answer::PushSecret) => {
            page.mod_settings.ask = None;
            act = Some(Act::Push { replace: false, secrets_ok: true });
        }
        None => {}
    }
    match act {
        Some(Act::Save) => {
            save(page, folder, alive);
        }
        Some(Act::Undo) => {
            if let Some(open) = &mut page.mod_settings.open {
                open.set_text(open.original.clone());
            }
        }
        Some(Act::ResetFile) => page.mod_settings.ask = Some(Ask::ResetFile),
        Some(Act::ShowFolder) => {
            if let Some(dir) = page.mod_settings.open.as_ref().and_then(|o| folder.join(&o.file.rel).parent().map(Path::to_path_buf)) {
                todo = Some(Do::OpenFile(dir));
            }
        }
        Some(Act::Restore(path)) => restore(page, folder, &path, alive),
        Some(Act::ResetAll) => {
            if let Some(open) = &mut page.mod_settings.open {
                let failed = open.differing().iter().filter(|(s, d)| !s.editable || open.put(&s.path, d).is_err()).count();
                if failed > 0 {
                    page.message = Some((format!("{} couldn't be reset here. Use the text view.", plural(failed, "setting")), true));
                }
            }
        }
        Some(Act::Put(path, value)) => {
            if let Some(Err(e)) = page.mod_settings.open.as_mut().map(|o| o.put(&path, &value)) {
                page.message = Some((e, true));
            }
        }
        Some(Act::Push { replace, secrets_ok }) => {
            let secret = page.mod_settings.open.as_ref().and_then(Open::secret).filter(|_| !secrets_ok);
            if let Some(key) = secret {
                page.mod_settings.ask = Some(Ask::PushSecret(key));
            } else if let (Some(there), Some(rel)) = (there.as_mut(), page.mod_settings.open.as_ref().map(|o| o.file.rel.clone())) {
                push(page, *there, folder, &rel, replace);
            }
        }
        None => {}
    }
    todo
}

fn open_file(page: &mut McServerUi, folder: &Path, file: ConfigFile) {
    page.mod_settings.ask = None;
    if file.too_big() {
        page.message = Some((format!("{} is too big to open here.", file.name()), true));
        return;
    }
    let (missing, form) = (file.missing, file.format.has_form());
    match Open::load(folder, file) {
        Ok(open) => {
            let readable = form && open.parsed.is_ok();
            page.mod_settings.view = if missing {
                View::Backups
            } else if readable {
                View::Form
            } else {
                View::Text
            };
            page.mod_settings.open = Some(open);
            page.message = None;
        }
        Err(e) => page.message = Some((e, true)),
    }
}

/// The open file was written: read it again and note that the server hasn't.
fn written(page: &mut McServerUi, folder: &Path, alive: bool) {
    let ms = &mut page.mod_settings;
    ms.stale = true;
    let Some(mut file) = ms.open.as_ref().map(|o| o.file.clone()) else { return };
    file.missing = !folder.join(&file.rel).exists();
    if alive {
        ms.changed_since_start.insert(file.rel.clone());
    }
    match Open::load(folder, file) {
        Ok(open) => ms.open = Some(open),
        Err(e) => page.message = Some((e, true)),
    }
}

fn when_it_applies(alive: bool) -> &'static str {
    if alive {
        "Restart the server for it to apply."
    } else {
        "It applies the next time the server starts."
    }
}

fn save(page: &mut McServerUi, folder: &Path, alive: bool) -> bool {
    let Some(open) = &page.mod_settings.open else { return false };
    if let Some(problem) = open.problem() {
        page.message = Some((format!("Not saved. {problem}"), true));
        return false;
    }
    let rel = open.file.rel.clone();
    match modconfig::save(folder, &rel, open.file.format, &open.original, &open.working) {
        Ok(_) => {
            crate::log::info(format!("saved mod config {rel}"));
            page.message = Some((format!("Saved {rel}. {}", when_it_applies(alive)), false));
            written(page, folder, alive);
            true
        }
        Err(e) => {
            crate::log::error(format!("couldn't save mod config {rel}: {e}"));
            page.message = Some((e.to_string(), true));
            false
        }
    }
}

fn restore(page: &mut McServerUi, folder: &Path, backup: &Path, alive: bool) {
    let Some(rel) = page.mod_settings.open.as_ref().map(|o| o.file.rel.clone()) else { return };
    match modconfig::restore(folder, &rel, backup) {
        Ok(()) => {
            crate::log::info(format!("restored mod config {rel} from {}", backup.display()));
            page.message = Some((format!("Restored {rel}. {}", when_it_applies(alive)), false));
            written(page, folder, alive);
        }
        Err(e) => page.message = Some((format!("Couldn't restore {rel}: {e}"), true)),
    }
}

fn reset_file(page: &mut McServerUi, folder: &Path, alive: bool) {
    let Some(rel) = page.mod_settings.open.as_ref().map(|o| o.file.rel.clone()) else { return };
    match modconfig::reset_to_defaults(folder, &rel) {
        Ok(_) => {
            crate::log::info(format!("reset mod config {rel} (backed up and deleted)"));
            page.message = Some((format!("{rel} was backed up and deleted. The mod writes a new one the next time the server starts."), false));
            written(page, folder, alive);
            page.mod_settings.view = View::Backups;
        }
        Err(e) => page.message = Some((format!("Couldn't reset {rel}: {e}"), true)),
    }
}

fn push(page: &mut McServerUi, there: &mut dyn ConfigTarget, folder: &Path, rel: &str, replace: bool) {
    let pack = there.name().unwrap_or_default();
    match there.copy(folder, rel, replace) {
        Ok(CopyResult::Copied) => {
            crate::log::info(format!("copied mod config {rel} into Prism ({pack})"));
            page.message = Some((format!("Copied {rel} into Prism. Friends get it with the next update."), false));
        }
        Ok(CopyResult::Same) => page.message = Some((format!("Prism already has this {rel}."), false)),
        Ok(CopyResult::WouldReplace) => page.mod_settings.ask = Some(Ask::ReplaceInPack),
        Err(e) => page.message = Some((format!("Couldn't copy {rel} to Prism: {e}"), true)),
    }
}

#[cfg(test)]
mod tests;

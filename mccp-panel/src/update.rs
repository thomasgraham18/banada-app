//! "Update Minecraft": pick a newer version, see how each mod stands, then
//! back up and swap (`mccp_core::mcupdate`). And "Undo update".

use std::{
    path::{Path, PathBuf},
    sync::mpsc::{self, Receiver, TryRecvError},
};

use banada_ui as kit;
use eframe::egui::{self, RichText};
use mccp_core::{
    mccreate,
    mcprocess::{self, JavaInstall},
    mcserver::ServerInfo,
    mcupdate::{self, Fit, ModFit},
    time::file_stamp_now,
};

use super::{Do, McServerUi};
use crate::{theme::*, Settings};

/// What [`McServerUi::hold`] says while files are being swapped.
const HOLD: &str = "Minecraft is being updated.";

enum Msg {
    Versions(Result<Vec<String>, String>),
    Fits(String, Result<Vec<ModFit>, String>),
    Step(String),
    Done(Result<String, String>),
}

#[derive(Default)]
pub(super) struct Open {
    pub(super) versions: Option<Result<Vec<String>, String>>,
    pub(super) target: String,
    /// The mods, checked for this version.
    pub(super) fits: Option<(String, Result<Vec<ModFit>, String>)>,
    /// The version being checked.
    pub(super) checking: Option<String>,
}

#[derive(Default)]
pub(super) struct UpdateUi {
    /// The server folder the rest is about.
    folder: PathBuf,
    pub(super) open: Option<Open>,
    rx: Option<Receiver<Msg>>,
    /// Files are being changed: what is happening.
    pub(super) working: Option<String>,
    pub(super) confirm_undo: bool,
    /// The last update that can be taken back: (from, finished).
    last: Option<Option<(String, bool)>>,
    /// The Java to choose once the update worked.
    java_after: Option<PathBuf>,
}

pub(super) enum UpdateDo {
    Open,
    Close,
    Apply,
    AskUndo,
    CancelUndo,
    Undo,
}

/// The versions a server can move to: everything newer than its own, and its
/// own (for a newer loader). Going back is what "Undo update" is for: an older
/// Minecraft can't read a newer world.
pub(super) fn targets(all: &[String], current: &str) -> Vec<String> {
    match all.iter().position(|v| v == current) {
        Some(i) => all[..=i].to_vec(),
        None => Vec::new(),
    }
}

pub(super) fn java_for(minecraft: &str, javas: Option<&[JavaInstall]>) -> Option<PathBuf> {
    let need = mcprocess::required_java(minecraft);
    javas?.iter().find(|j| j.major.is_some_and(|m| m >= need)).map(|j| j.path.clone())
}

fn send(page: &McServerUi, work: impl FnOnce(&dyn Fn(Msg)) + Send + 'static) -> Receiver<Msg> {
    let (tx, rx) = mpsc::channel();
    let egui = page.egui.clone();
    std::thread::spawn(move || {
        work(&|m| {
            let _ = tx.send(m);
            egui.request_repaint();
        })
    });
    rx
}

pub(super) fn tick(page: &mut McServerUi, s: &mut Settings) {
    let Some(rx) = &page.update.rx else { return };
    let msg = match rx.try_recv() {
        Ok(m) => m,
        Err(TryRecvError::Empty) => return,
        Err(TryRecvError::Disconnected) => Msg::Done(Err("The update stopped unexpectedly.".into())),
    };
    let u = &mut page.update;
    match msg {
        Msg::Versions(v) => {
            u.rx = None;
            if let Some(open) = &mut u.open {
                open.versions = Some(v);
            }
        }
        Msg::Fits(version, fits) => {
            u.rx = None;
            if let Some(open) = &mut u.open {
                open.checking = None;
                open.fits = Some((version, fits));
            }
        }
        Msg::Step(step) => u.working = Some(step),
        Msg::Done(result) => {
            u.rx = None;
            u.working = None;
            u.last = None;
            if page.hold.as_deref() == Some(HOLD) {
                page.hold = None;
            }
            let java = page.update.java_after.take();
            page.message = Some(match result {
                Ok(text) => {
                    if java.is_some() {
                        s.java = java;
                        page.settings_changed = true;
                    }
                    page.update.open = None;
                    crate::log::info(text.clone());
                    (text, false)
                }
                Err(e) => {
                    crate::log::error(format!("update: {e}"));
                    (e, true)
                }
            });
            page.backups.reload_list();
            if let Some(folder) = s.server.clone() {
                let egui = page.egui.clone();
                page.rescan(folder, &egui);
            }
        }
    }
}

pub(super) fn perform(page: &mut McServerUi, s: &mut Settings, what: UpdateDo) {
    let Some(folder) = s.server.clone() else { return };
    let Some(info) = page.info().cloned() else { return };
    let busy = page.update.rx.is_some() && page.update.working.is_some();
    match what {
        UpdateDo::Open => {
            page.update.open = Some(Open::default());
            let kind = info.loader;
            page.update.rx = Some(send(page, move |say| {
                say(Msg::Versions(mccreate::versions(kind).map(|v| v.0).map_err(|e| e.to_string())));
            }));
        }
        UpdateDo::Close => {
            if !busy {
                page.update.open = None;
                page.update.rx = None;
            }
        }
        UpdateDo::AskUndo => page.update.confirm_undo = true,
        UpdateDo::CancelUndo => page.update.confirm_undo = false,
        UpdateDo::Apply => {
            if page.alive() || busy || page.busy() {
                return;
            }
            let Some(open) = &page.update.open else { return };
            let Some((target, Ok(fits))) = open.fits.clone() else { return };
            let Some(java) = java_for(&target, page.javas.as_deref()) else { return };
            // A newer Minecraft may need a newer Java than the one chosen.
            if s.java.as_ref().is_some_and(|chosen| {
                let need = mcprocess::required_java(&target);
                page.javas.iter().flatten().any(|j| &j.path == chosen && j.major.is_some_and(|m| m < need))
            }) {
                page.update.java_after = Some(java.clone());
            }
            page.hold = Some(HOLD.to_owned());
            page.update.working = Some("Starting…".into());
            page.update.rx = Some(send(page, move |say| {
                let result = run(&folder, &info, &target, &fits, &java, &mut |step| say(Msg::Step(step.to_owned())));
                say(Msg::Done(result));
            }));
        }
        UpdateDo::Undo => {
            if page.alive() || busy || page.busy() {
                return;
            }
            page.update.confirm_undo = false;
            let level = info
                .properties
                .as_ref()
                .and_then(|p| p.get("level-name"))
                .filter(|n| !n.trim().is_empty())
                .unwrap_or("world")
                .to_owned();
            page.hold = Some(HOLD.to_owned());
            page.update.working = Some("Putting things back…".into());
            page.update.rx = Some(send(page, move |say| {
                say(Msg::Done(
                    mcupdate::undo(&folder, &level, &file_stamp_now())
                        .map(|j| format!("Back on Minecraft {}.", j.from))
                        .map_err(|e| format!("Couldn't undo the update: {e}")),
                ));
            }));
        }
    }
}

fn run(
    folder: &Path,
    info: &ServerInfo,
    target: &str,
    fits: &[ModFit],
    java: &Path,
    progress: &mut dyn FnMut(&str),
) -> Result<String, String> {
    let stamp = file_stamp_now();
    let fail = |e: mccp_core::Error| format!("Couldn't update: {e}");
    let staged = mcupdate::stage(folder, info, target, fits, java, &stamp, progress).map_err(fail)?;
    mcupdate::apply(folder, info, target, staged, fits, &stamp, progress).map_err(fail)?;
    Ok(format!("Updated to Minecraft {target}. Start the server, and use Undo update if something is wrong."))
}

/// Can this server be moved to another Minecraft at all?
pub(super) fn supported(info: &ServerInfo) -> bool {
    mccreate::KINDS.contains(&info.loader) && info.minecraft_version.is_some()
}

/// What there is to show for this server: `None` for nothing, else the last
/// update that can be taken back, as (from, finished).
pub(super) fn state_for(page: &mut McServerUi, info: &ServerInfo) -> Option<Option<(String, bool)>> {
    // A cut-off update can leave no version to read: Undo must still show.
    if !supported(info) && mcupdate::last_update(&info.folder).is_none() {
        return None;
    }
    let u = &mut page.update;
    if u.folder != info.folder {
        // Another server: nothing checked for the last one carries over.
        if u.working.is_none() {
            *u = UpdateUi { folder: info.folder.clone(), ..UpdateUi::default() };
        }
    }
    Some(u.last.get_or_insert_with(|| mcupdate::last_update(&info.folder).map(|(_, j)| (j.from, j.finished))).clone())
}

/// Check the mods for `version`, unless something else is being fetched.
pub(super) fn check_mods(page: &mut McServerUi, info: &ServerInfo, version: String) {
    if page.update.rx.is_some() {
        return;
    }
    if let Some(open) = &mut page.update.open {
        open.checking = Some(version.clone());
    }
    let folder = info.folder.clone();
    let loader = info.loader;
    page.update.rx = Some(send(page, move |say| {
        let fits = mcupdate::check(&folder, loader, &version).map_err(|e| e.to_string());
        say(Msg::Fits(version, fits));
    }));
}

/// The card on Overview.
pub(super) fn draw(ui: &mut egui::Ui, page: &mut McServerUi, info: &ServerInfo) -> Option<Do> {
    use mccp_core::mcserver::Loader;
    let last = state_for(page, info)?;
    let supported = supported(info);
    let current = info.minecraft_version.clone().unwrap_or_default();
    let alive = page.alive() || page.hold.is_some();
    let javas = page.javas.clone();
    let u = &mut page.update;
    let mut todo = None;
    let mut check: Option<String> = None;

    kit::card(ui, |ui| {
        ui.label(RichText::new("Minecraft version").font(bold(16.0)).color(kit::pal::text()));
        ui.label(RichText::new(format!("{} {current}", info.loader.label())).color(kit::pal::text_body()));
        if let Some(step) = &u.working {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label(RichText::new(step).color(kit::pal::text_body()));
            });
            return;
        }
        let Some(open) = &mut u.open else {
            ui.horizontal(|ui| {
                let whole = last.as_ref().is_none_or(|(_, finished)| *finished);
                if supported && whole && outline_button(ui, "Update Minecraft…", !alive) {
                    todo = Some(UpdateDo::Open);
                }
                if let Some((from, _)) = &last {
                    if !u.confirm_undo && outline_button(ui, &format!("Undo update (back to {from})"), !alive) {
                        todo = Some(UpdateDo::AskUndo);
                    }
                }
            });
            if matches!(last, Some((_, false))) {
                ui.label(
                    RichText::new("The last update was cut off part way. Don't start the server: use Undo update first.")
                        .color(kit::pal::amber()),
                );
            }
            if u.confirm_undo {
                ui.label(
                    RichText::new(
                        "This puts back the old version, mods, settings and the world as it was before the update. \
                         Anything built since then moves to banada-backups (nothing is deleted).",
                    )
                    .color(kit::pal::amber()),
                );
                ui.horizontal(|ui| {
                    if outline_button(ui, "Yes, undo it", !alive) {
                        todo = Some(UpdateDo::Undo);
                    }
                    if outline_button(ui, "Cancel", true) {
                        todo = Some(UpdateDo::CancelUndo);
                    }
                });
            }
            if alive {
                ui.label(RichText::new("Stop the server to update.").color(kit::pal::muted()));
            }
            return;
        };

        match &open.versions {
            None => {
                ui.spinner();
            }
            Some(Err(e)) => {
                ui.add(egui::Label::new(RichText::new(e).color(kit::pal::error())).wrap());
            }
            Some(Ok(all)) => {
                let list = targets(all, &current);
                if list.is_empty() {
                    ui.label(RichText::new("There's nothing to move to from this version.").color(kit::pal::muted()));
                } else {
                    if open.target.is_empty() {
                        open.target = list[0].clone();
                    }
                    ui.horizontal(|ui| {
                        kit::mono_label(ui, "Move to", 11.0, kit::pal::muted(), 0.12);
                        ui.add_space(12.0);
                        let choices: Vec<(String, String)> = list.iter().map(|v| (v.clone(), v.clone())).collect();
                        let label = open.target.clone();
                        dropdown(ui, "mc-update-to", &label, &choices, &mut open.target);
                    });
                    let checked = open.fits.as_ref().is_some_and(|(v, _)| *v == open.target);
                    if !checked && open.checking.is_none() {
                        check = Some(open.target.clone());
                    }
                }
            }
        }

        let mut ready = false;
        if open.checking.is_some() {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label(RichText::new("Checking your mods…").color(kit::pal::text_body()));
            });
        } else if let Some((version, fits)) = open.fits.as_ref().filter(|(v, _)| *v == open.target) {
            match fits {
                Err(e) => {
                    ui.add(egui::Label::new(RichText::new(format!("Couldn't check the mods: {e}")).color(kit::pal::error())).wrap());
                }
                Ok(fits) => {
                    ready = true;
                    mod_list(ui, fits, version);
                }
            }
        }
        if info.loader == Loader::Paper {
            ui.label(RichText::new("Plugins aren't checked: look at their pages first.").color(kit::pal::amber()));
        }
        if ready && java_for(&open.target, javas.as_deref()).is_none() {
            ready = false;
            let need = mcprocess::required_java(&open.target);
            ui.label(RichText::new(format!("Minecraft {} needs Java {need}, which isn't on this PC.", open.target)).color(kit::pal::amber()));
        }
        ui.label(
            RichText::new("The world, mods and settings are saved first, and Undo update puts them back.").color(kit::pal::muted()),
        );
        ui.horizontal(|ui| {
            if primary_button(ui, "Back up and update", ready && !alive) {
                todo = Some(UpdateDo::Apply);
            }
            if outline_button(ui, "Cancel", true) {
                todo = Some(UpdateDo::Close);
            }
        });
    });

    if let Some(version) = check {
        check_mods(page, info, version);
    }
    todo.map(Do::Update)
}

/// The mods that need a look first, then a count of the rest.
fn mod_list(ui: &mut egui::Ui, fits: &[ModFit], version: &str) {
    if fits.is_empty() {
        return;
    }
    let count = |f: fn(&Fit) -> bool| fits.iter().filter(|m| f(&m.fit)).count();
    let updates = count(|f| matches!(f, Fit::Update(_)));
    let fine = count(|f| *f == Fit::Fine);
    ui.label(RichText::new(format!("{updates} mods will be updated, {fine} work as they are.")).color(kit::pal::text_body()));
    let not_ready: Vec<&str> = fits.iter().filter(|m| m.fit == Fit::NotReady).map(|m| m.name.as_str()).collect();
    if !not_ready.is_empty() {
        ui.add(
            egui::Label::new(
                RichText::new(format!(
                    "Not ready for {version}: {}. These get turned off, and blocks or items they added would disappear from the world.",
                    not_ready.join(", ")
                ))
                .color(kit::pal::amber()),
            )
            .wrap(),
        );
    }
    let unknown: Vec<&str> = fits.iter().filter(|m| m.fit == Fit::Unknown).map(|m| m.name.as_str()).collect();
    if !unknown.is_empty() {
        ui.add(
            egui::Label::new(
                RichText::new(format!("Not from Modrinth, so left as they are and not checked: {}.", unknown.join(", ")))
                    .color(kit::pal::amber()),
            )
            .wrap(),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_newer_versions_are_offered() {
        let all: Vec<String> = ["26.4.1", "26.4", "26.3"].map(String::from).to_vec();
        assert_eq!(targets(&all, "26.4"), ["26.4.1", "26.4"]);
        assert_eq!(targets(&all, "26.3").len(), 3);
        assert!(targets(&all, "1.2").is_empty());
    }
}

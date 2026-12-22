//! The Pack sync tab: the server's mods next to the Minecraft pack friends
//! install, with buttons to bring the server in line (copy the pack's jars
//! in, use the pack's version, turn a mod on or off). The pack is only read here; Mod
//! settings' "Push to client pack" copies single config files into it.
//!
//! Banada's own tab on the shared Server panel (`mccp_panel::ExtraTab`): the
//! standalone server app has no packs, so it has no such tab.

use std::{
    path::PathBuf,
    sync::mpsc::{self, Receiver, TryRecvError},
};

use banada_admin::{
    mcserver::{self, ModInfo},
    mcsync::{self, SyncReport},
    prism_sync,
    usage::file_stamp_now,
    workspace::Workspace,
};
use banada_ui as kit;
use eframe::egui::{self, RichText};
use mccp_panel::{ExtraTab, PushResult, TabCx};

use crate::{app::App, theme::*};

enum SyncResult {
    Report(Result<SyncReport, String>),
    Changed(String, bool),
}

#[derive(Default)]
pub struct SyncUi {
    report: Option<Result<SyncReport, String>>,
    /// The pack the report is about.
    for_pack: Option<String>,
    busy: Option<String>,
    rx: Option<Receiver<SyncResult>>,
    /// The workspace the packs are in. Set each frame.
    pub ws: Option<Workspace>,
    /// Minecraft packs in the workspace: (id, name, folder). Set each frame.
    pub packs: Vec<(String, String, PathBuf)>,
    /// The pack chosen to compare with (`config.mc_sync_pack`).
    pub chosen: Option<String>,
    /// `chosen` changed: save it in the config.
    pub chosen_changed: bool,
    /// A config was copied into the pack: read the workspace again.
    pub pack_changed: bool,
}

impl ExtraTab for SyncUi {
    fn label(&self) -> &str {
        "Pack sync"
    }

    fn tick(&mut self, cx: &mut TabCx) -> bool {
        let changed = poll(self, cx);
        if changed {
            check(self, cx);
        }
        changed
    }

    fn draw(&mut self, ui: &mut egui::Ui, cx: &mut TabCx) {
        if let Some(d) = draw(ui, self, cx.alive) {
            perform(self, cx, d);
        }
    }

    /// Mod settings' "Push to client pack" copies into the pack chosen here.
    fn push_target(&self) -> Option<Result<String, String>> {
        let chosen = self.packs.iter().find(|(id, _, _)| Some(id) == self.chosen.as_ref());
        Some(match chosen {
            // A linked pack's Prism instance gets the file too.
            Some((id, name, _)) if self.ws.as_ref().is_some_and(|ws| prism_sync::is_linked(ws, id)) => Ok(format!("{name} and Prism")),
            Some((_, name, _)) => Ok(name.clone()),
            None => Err("To push configs to friends, choose a pack on the Pack sync tab first.".into()),
        })
    }

    fn push_config(&mut self, folder: &std::path::Path, rel: &str, replace: bool) -> Result<PushResult, String> {
        let pack = self.chosen.as_ref().filter(|id| self.pack_dir(id).is_some()).ok_or("Choose a pack on the Pack sync tab first.")?;
        let ws = self.ws.as_ref().ok_or("Choose a workspace folder first.")?;
        // A pack linked to a Prism instance: the instance gets it too.
        let done = prism_sync::push_config(ws, pack, folder, rel, replace, &file_stamp_now()).map_err(|e| e.to_string())?;
        self.pack_changed |= done == mcsync::Pushed::Copied;
        Ok(match done {
            mcsync::Pushed::Copied => PushResult::Copied,
            mcsync::Pushed::Same => PushResult::Same,
            mcsync::Pushed::WouldReplace => PushResult::WouldReplace,
        })
    }
}

impl SyncUi {
    fn run(&mut self, label: &str, egui: &egui::Context, job: impl FnOnce() -> SyncResult + Send + 'static) {
        let (tx, rx) = mpsc::channel();
        let egui = egui.clone();
        std::thread::spawn(move || {
            let _ = tx.send(job());
            egui.request_repaint();
        });
        self.busy = Some(label.to_owned());
        self.rx = Some(rx);
    }
}

enum SyncDo {
    ChoosePack(String),
    Check,
    Copy(Vec<String>),
    TurnOn(Vec<String>),
    TurnOff(String),
    UsePack { server_file: String, pack_file: String },
}

/// Minecraft packs in the workspace: (id, name, folder).
pub(super) fn packs(app: &App) -> Vec<(String, String, PathBuf)> {
    let Some(ws) = app.ws.as_ref() else { return Vec::new() };
    app.games
        .iter()
        .flat_map(|g| g.packs.iter())
        .filter(|p| p.config.experience == banada_admin::Experience::Minecraft)
        .map(|p| {
            let name = p.config.name.clone().filter(|n| !n.is_empty()).unwrap_or_else(|| p.id.clone());
            (p.id.clone(), name, banada_admin::minecraft::pack_dir(ws, &p.id))
        })
        .collect()
}

impl SyncUi {
    fn pack_dir(&self, id: &str) -> Option<PathBuf> {
        self.packs.iter().find(|(p, _, _)| p == id).map(|(_, _, dir)| dir.clone())
    }
}

fn draw(ui: &mut egui::Ui, sync: &SyncUi, alive: bool) -> Option<SyncDo> {
    let mut todo = None;
    let chosen = sync.chosen.as_deref();
    let packs: Vec<(String, String)> = sync.packs.iter().map(|(id, name, _)| (id.clone(), name.clone())).collect();
    let busy = sync.busy.is_some();
    let can_change = !alive && !busy;

    kit::section_label(ui, "Pack sync");
    ui.label(
        RichText::new(
            "Friends join with the Minecraft pack they installed from Banada. Their mods must match the server's, \
             or the server turns them away. The pack is only read; changes happen in the server's mods folder.",
        )
        .color(kit::pal::muted()),
    );
    ui.add_space(10.0);
    if packs.is_empty() {
        ui.label(RichText::new("No Minecraft packs yet: import one on the Minecraft page.").color(kit::pal::muted()));
        return None;
    }
    ui.horizontal(|ui| {
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if outline_button(ui, "Compare", chosen.is_some() && !busy) {
                todo = Some(SyncDo::Check);
            }
            let choices: Vec<(String, String)> = packs.clone();
            let mut current = chosen.unwrap_or_default().to_owned();
            let label = packs.iter().find(|(id, _)| Some(id.as_str()) == chosen).map(|(_, n)| n.clone()).unwrap_or_else(|| "Choose a pack".into());
            if dropdown(ui, "sync-pack", &label, &choices, &mut current) {
                todo = Some(SyncDo::ChoosePack(current));
            }
        });
    });
    ui.add_space(8.0);
    if let Some(label) = &sync.busy {
        ui.horizontal(|ui| {
            ui.spinner();
            ui.label(RichText::new(format!("{label}…")).color(kit::pal::text_body()));
        });
    }
    if alive {
        ui.label(RichText::new("Stop the server to change its mods.").color(kit::pal::amber()));
    }
    let Some(report) = sync.report.as_ref().filter(|_| sync.for_pack.as_deref() == chosen) else {
        return todo;
    };
    let report = match report {
        Ok(r) => r,
        Err(e) => {
            ui.label(RichText::new(e).color(kit::pal::error()));
            return todo;
        }
    };
    ui.add_space(8.0);
    egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
        if report.in_step() {
            ui.horizontal(|ui| {
                kit::badge(ui, "In step", kit::Tone::Ok);
                ui.label(RichText::new(format!("{} match.", plural(report.same, "mod"))).color(kit::pal::text_body()));
            });
        } else {
            ui.label(RichText::new(format!("{} match.", plural(report.same, "mod"))).color(kit::pal::text_body()));
        }
        for m in &report.mismatches {
            ui.label(RichText::new(m).color(kit::pal::amber()));
        }

        if !report.missing_on_server.is_empty() {
            let files: Vec<String> = report.missing_on_server.iter().map(|m| m.file.clone()).collect();
            if let Some(d) = group(ui, "Missing on the server", &format!("Copy all {}", files.len()), can_change, |ui| {
                let mut d = None;
                for m in &report.missing_on_server {
                    if row(ui, m, "Copy to server", can_change) {
                        d = Some(SyncDo::Copy(vec![m.file.clone()]));
                    }
                }
                d
            }) {
                todo = Some(d.unwrap_or(SyncDo::Copy(files)));
            }
        }
        if !report.off_on_server.is_empty() {
            let files: Vec<String> = report.off_on_server.iter().map(|m| m.file.clone()).collect();
            if let Some(d) = group(ui, "Turned off on the server", &format!("Turn all on ({})", files.len()), can_change, |ui| {
                let mut d = None;
                for m in &report.off_on_server {
                    if row(ui, m, "Turn on", can_change) {
                        d = Some(SyncDo::TurnOn(vec![m.file.clone()]));
                    }
                }
                d
            }) {
                todo = Some(d.unwrap_or(SyncDo::TurnOn(files)));
            }
        }
        if !report.differs.is_empty() {
            ui.add_space(16.0);
            kit::section_label(ui, "Different versions");
            for d in &report.differs {
                kit::divider(ui);
                let ((), pressed) = kit::split_row(
                    ui,
                    |ui| {
                        ui.label(RichText::new(&d.pack.name).font(kit::text_medium(14.0)).color(kit::pal::text()));
                        ui.label(
                            RichText::new(format!(
                                "pack {} · server {}{}",
                                d.pack.version.as_deref().unwrap_or(&d.pack.file),
                                d.server.version.as_deref().unwrap_or(&d.server.file),
                                if d.pack.version == d.server.version { " · a different build" } else { "" }
                            ))
                            .font(mono(11.0))
                            .color(kit::pal::muted()),
                        );
                    },
                    |ui| kit::small_button(ui, "Use the pack's", can_change),
                );
                if pressed {
                    todo = Some(SyncDo::UsePack { server_file: d.server.file.clone(), pack_file: d.pack.file.clone() });
                }
            }
            kit::divider(ui);
        }
        if !report.only_on_server.is_empty() {
            ui.add_space(16.0);
            kit::section_label(ui, "Only on the server");
            ui.label(RichText::new("Friends don't have these. If the server needs players to have them too, add them to the pack.").color(kit::pal::muted()));
            for m in &report.only_on_server {
                if row(ui, m, "Turn off", can_change) {
                    todo = Some(SyncDo::TurnOff(m.file.clone()));
                }
            }
            kit::divider(ui);
        }
        let fine: Vec<&ModInfo> = report.client_only.iter().chain(report.server_only.iter()).collect();
        if !fine.is_empty() {
            ui.add_space(16.0);
            let names: Vec<&str> = fine.iter().map(|m| m.name.as_str()).collect();
            ui.label(
                RichText::new(format!("Fine as they are (only for players' games, or only for servers): {}.", names.join(", ")))
                    .color(kit::pal::muted()),
            );
        }
    });
    todo
}

/// A heading with an "all" button, then rows. Returns `Some(None)` for the
/// "all" button, `Some(Some(d))` for a row's.
fn group(
    ui: &mut egui::Ui,
    title: &str,
    all: &str,
    enabled: bool,
    rows: impl FnOnce(&mut egui::Ui) -> Option<SyncDo>,
) -> Option<Option<SyncDo>> {
    ui.add_space(16.0);
    let ((), pressed) = kit::split_row(ui, |ui| kit::section_label(ui, title), |ui| outline_button(ui, all, enabled));
    let row = rows(ui);
    kit::divider(ui);
    match (row, pressed) {
        (Some(d), _) => Some(Some(d)),
        (None, true) => Some(None),
        (None, false) => None,
    }
}

fn row(ui: &mut egui::Ui, m: &ModInfo, action: &str, enabled: bool) -> bool {
    kit::divider(ui);
    ui.push_id(&m.file, |ui| {
        kit::split_row(
            ui,
            |ui| {
                ui.horizontal(|ui| {
                    ui.label(RichText::new(&m.name).font(kit::text_medium(14.0)).color(kit::pal::text()));
                    if let Some(v) = &m.version {
                        ui.label(RichText::new(v).font(mono(11.0)).color(kit::pal::muted()));
                    }
                });
                ui.label(RichText::new(&m.file).font(mono(11.0)).color(kit::pal::muted()));
            },
            |ui| kit::small_button(ui, action, enabled),
        )
        .1
    })
    .inner
}

/// Each frame: take a finished job. `true` when it changed the server's mods.
fn poll(sync: &mut SyncUi, cx: &mut TabCx) -> bool {
    let Some(rx) = &sync.rx else { return false };
    let result = match rx.try_recv() {
        Ok(r) => r,
        Err(TryRecvError::Empty) => return false,
        Err(TryRecvError::Disconnected) => SyncResult::Changed("Pack sync stopped unexpectedly.".into(), true),
    };
    sync.rx = None;
    sync.busy = None;
    match result {
        SyncResult::Report(r) => {
            sync.report = Some(r);
            false
        }
        SyncResult::Changed(text, error) => {
            *cx.message = Some((text, error));
            // The folder changed: compare again and read it again.
            true
        }
    }
}

fn perform(sync: &mut SyncUi, cx: &mut TabCx, what: SyncDo) {
    let folder = cx.folder.to_path_buf();
    if let SyncDo::ChoosePack(id) = what {
        sync.chosen = Some(id);
        sync.chosen_changed = true;
        check(sync, cx);
        return;
    }
    let Some(pack) = sync.chosen.clone().and_then(|id| sync.pack_dir(&id)) else { return };
    if sync.busy.is_some() {
        return;
    }
    if !matches!(what, SyncDo::Check) && cx.alive {
        *cx.message = Some(("Stop the server before changing its mods.".into(), true));
        return;
    }
    let egui = cx.egui.clone();
    match what {
        SyncDo::ChoosePack(_) => {}
        SyncDo::Check => check(sync, cx),
        SyncDo::Copy(files) => sync.run("Copying mods to the server", &egui, move || {
            let mut done = 0;
            let mut errors = Vec::new();
            for f in &files {
                match mcsync::copy_to_server(&folder, &pack, f) {
                    Ok(_) => done += 1,
                    Err(e) => errors.push(e.to_string()),
                }
            }
            crate::log::info(format!("copied {done} mod(s) from the pack to the server"));
            changed(format!("Copied {} to the server.", plural(done, "mod")), errors)
        }),
        SyncDo::TurnOn(files) => sync.run("Turning mods on", &egui, move || {
            let mut done = 0;
            let mut errors = Vec::new();
            for f in &files {
                match mcserver::set_mod_enabled(&folder, f, true) {
                    Ok(_) => done += 1,
                    Err(e) => errors.push(e.to_string()),
                }
            }
            changed(format!("Turned on {}.", plural(done, "mod")), errors)
        }),
        SyncDo::TurnOff(file) => sync.run("Turning a mod off", &egui, move || match mcserver::set_mod_enabled(&folder, &file, false) {
            Ok(_) => SyncResult::Changed(format!("Turned off {file}."), false),
            Err(e) => SyncResult::Changed(format!("Couldn't turn off {file}: {e}"), true),
        }),
        SyncDo::UsePack { server_file, pack_file } => sync.run("Using the pack's version", &egui, move || {
            let stamp = file_stamp_now();
            match mcsync::use_pack_version(&folder, &pack, &server_file, &pack_file, &stamp) {
                Ok(name) => {
                    crate::log::info(format!("replaced {server_file} with the pack's {name}"));
                    SyncResult::Changed(format!("The server now has {name}; {server_file} is in mods\\.removed\\{stamp}."), false)
                }
                Err(e) => SyncResult::Changed(format!("Couldn't swap {server_file}: {e}"), true),
            }
        }),
    }
}

fn changed(ok: String, errors: Vec<String>) -> SyncResult {
    if errors.is_empty() {
        SyncResult::Changed(ok, false)
    } else {
        SyncResult::Changed(format!("{ok} {}", errors.join(" ")), true)
    }
}

/// Compare the server with the chosen pack (on a thread).
fn check(sync: &mut SyncUi, cx: &TabCx) {
    let Some(id) = sync.chosen.clone() else { return };
    let Some(pack) = sync.pack_dir(&id) else { return };
    let folder = cx.folder.to_path_buf();
    let Some(info) = cx.info.cloned() else { return };
    sync.for_pack = Some(id);
    sync.run("Comparing the server with the pack", cx.egui, move || {
        SyncResult::Report(mcsync::check(&folder, &info, &pack).map_err(|e| e.to_string()))
    });
}

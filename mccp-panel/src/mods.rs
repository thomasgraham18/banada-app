//! The Mods tab: every jar in the server's `mods` folder by its real name,
//! with an On / Off switch (`.jar.disabled`; nothing is deleted), Modrinth
//! updates (old jars go to `mods/.removed/`), and a Modrinth search to add mods.
//! Everything that talks to Modrinth runs on a thread of its own.

use banada_ui::tip::Tip as _;
use std::{
    path::Path,
    sync::mpsc::{self, Receiver, TryRecvError},
    time::Instant,
};

use mccp_core::{
    mcserver::{Loader, ModInfo},
    modrinth::{self, Hit, UpdateReport, Version},
    time::file_stamp_now,
};
use banada_ui::{self as kit, neon};
use eframe::egui::{self, RichText};

use super::{loader_of, mods_heading, Do, McServerUi};
use crate::{theme::*, Settings};

/// What a Modrinth job came back with.
enum MrResult {
    Report(Result<UpdateReport, String>),
    Hits(Result<Vec<Hit>, String>),
    /// Lines to show; the mods folder changed.
    Changed(Vec<(String, bool)>),
}

impl ModrinthUi {
    /// Mods are being downloaded or changed.
    pub(super) fn working(&self) -> bool {
        self.busy.is_some()
    }
}

#[derive(Default)]
pub(super) struct ModrinthUi {
    pub(super) report: Option<UpdateReport>,
    /// When the report came.
    pub(super) checked: Option<Instant>,
    pub(super) hits: Option<Vec<Hit>>,
    pub(super) query: String,
    /// What is being done ("Checking for updates").
    pub(super) busy: Option<String>,
    rx: Option<Receiver<MrResult>>,
    /// The mods folder changed: read it again.
    rescan: bool,
}

impl ModrinthUi {
    pub(super) fn poll(&mut self, message: &mut Option<(String, bool)>) {
        let Some(rx) = &self.rx else { return };
        let result = match rx.try_recv() {
            Ok(r) => r,
            Err(TryRecvError::Empty) => return,
            Err(TryRecvError::Disconnected) => {
                self.rx = None;
                self.busy = None;
                *message = Some(("Talking to Modrinth failed unexpectedly.".into(), true));
                return;
            }
        };
        self.rx = None;
        self.busy = None;
        match result {
            MrResult::Report(Ok(report)) => {
                let n = report.updates().count();
                *message = Some((
                    match n {
                        0 => "Every mod from Modrinth is up to date.".to_owned(),
                        n => format!("{} on Modrinth.", plural(n, "update")),
                    },
                    false,
                ));
                self.report = Some(report);
                self.checked = Some(Instant::now());
            }
            MrResult::Hits(Ok(hits)) => self.hits = Some(hits),
            MrResult::Report(Err(e)) | MrResult::Hits(Err(e)) => *message = Some((e, true)),
            MrResult::Changed(lines) => {
                let error = lines.iter().any(|(_, e)| *e);
                let text: Vec<String> = lines.into_iter().map(|(t, _)| t).collect();
                *message = Some((text.join(" "), error));
                // Hashes changed: the old report no longer fits.
                self.report = None;
                self.rescan = true;
            }
        }
    }

    pub(super) fn take_rescan(&mut self) -> bool {
        std::mem::take(&mut self.rescan)
    }

    fn run(&mut self, label: &str, egui: &egui::Context, job: impl FnOnce() -> MrResult + Send + 'static) {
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

/// What the owner asked of Modrinth.
pub(super) enum MrDo {
    Check,
    Update(Vec<String>),
    Search,
    Add { project_id: String, title: String },
}

pub(super) fn draw(ui: &mut egui::Ui, page: &mut McServerUi, loading: bool) -> Option<Do> {
    let loader = loader_of(page);
    let alive = page.alive();
    let mr_busy = page.mr.busy.clone();
    let can_change = !loading && !alive && mr_busy.is_none();
    let Some(scan) = &page.scan else { return None };
    let mut todo = None;

    if let Some(label) = &mr_busy {
        ui.horizontal(|ui| {
            ui.spinner();
            ui.label(RichText::new(format!("{label}…")).color(kit::pal::text_body()));
        });
        ui.add_space(8.0);
    }

    let mods = match &scan.mods {
        Ok(mods) => mods.clone(),
        Err(e) => {
            ui.label(RichText::new(format!("Couldn't read the mods folder: {e}")).color(kit::pal::error()));
            return None;
        }
    };
    if mods.is_empty() {
        let text = if loader == Loader::Paper {
            "Paper servers use plugins rather than mods; plugins aren't shown here yet."
        } else if loader.uses_mods() {
            "No mods yet. Add some from Modrinth below, or put mod jars in the server's mods folder and press Refresh."
        } else {
            "No mods folder here. Vanilla servers don't load mods."
        };
        kit::section_label(ui, "Mods");
        ui.add_space(8.0);
        ui.label(RichText::new(text).color(kit::pal::muted()));
    } else {
        let heading = mods_heading(&mods);
        let updates: Vec<String> =
            page.mr.report.as_ref().map(|r| r.updates().map(|u| u.file.clone()).collect()).unwrap_or_default();
        let filter = &mut page.filter;
        let ((), pressed) = kit::split_row(
            ui,
            |ui| kit::section_label(ui, &heading),
            |ui| {
                let mut d = None;
                if !updates.is_empty() && outline_button(ui, &format!("Update all ({})", updates.len()), can_change) {
                    d = Some(MrDo::Update(updates.clone()));
                }
                if modrinth::loader_name(loader).is_some() && outline_button(ui, "Check for updates", mr_busy.is_none()) {
                    d = Some(MrDo::Check);
                }
                if mods.len() > 8 {
                    ui.allocate_ui(egui::vec2(220.0, 40.0), |ui| {
                        text_field_hint(ui, filter, true, "Find a mod");
                    });
                }
                d
            },
        );
        if let Some(d) = pressed {
            todo = Some(Do::Modrinth(d));
        }
        let note = if alive {
            "The server is running: stop it to change mods (Windows keeps loaded jars locked)."
        } else {
            "Turned-off mods stay in the folder as .jar.disabled. Updated mods' old jars go to mods\\.removed. Nothing is deleted."
        };
        ui.label(RichText::new(note).color(kit::pal::muted()));
        ui.add_space(8.0);
    }

    let needle = page.filter.trim().to_lowercase();
    let shown: Vec<&ModInfo> = mods
        .iter()
        .filter(|m| {
            needle.is_empty()
                || m.name.to_lowercase().contains(&needle)
                || m.file.to_lowercase().contains(&needle)
                || m.id.as_deref().is_some_and(|id| id.to_lowercase().contains(&needle))
        })
        .collect();
    ui.add_space(8.0);
    // The installed jars in two lists, and Modrinth beside them.
    let half = shown.len().div_ceil(2);
    let add = modrinth::loader_name(loader).is_some();
    let mut parts = vec![neon::column(1.0, 0), neon::column(1.0, 0)];
    if add {
        parts.push(neon::column(1.0, 1));
    }
    neon::columns(ui, &parts, |ui, part| {
        if part == 2 {
            add_mods(ui, page, can_change, &mut todo);
            return;
        }
        for m in shown.iter().skip(part * half).take(half) {
            let newer = page
                .mr
                .report
                .as_ref()
                .and_then(|r| r.known.iter().find(|u| u.file == m.file))
                .and_then(|u| u.newer.as_ref());
            // Each row's On / Off switch needs its own id.
            if let Some(d) = ui.push_id(&m.file, |ui| mod_row(ui, m, loader, newer, can_change)).inner {
                todo = Some(d);
            }
            neon::rule(ui);
        }
    });
    if let Some(report) = &page.mr.report {
        if !report.unknown.is_empty() {
            ui.add_space(6.0);
            neon::note(
                ui,
                &format!(
                    "Modrinth doesn't know {} (not downloaded from Modrinth), so they're not checked.",
                    plural(report.unknown.len(), "jar")
                ),
            );
        }
    }
    todo
}

/// Search Modrinth and add what it finds.
fn add_mods(ui: &mut egui::Ui, page: &mut McServerUi, can_change: bool, todo: &mut Option<Do>) {
    let mr_busy = page.mr.busy.clone();
    {
        neon::heading(ui, "Add a mod from Modrinth", |_| ());
        ui.add_space(8.0);
        let mut search = false;
        ui.horizontal(|ui| {
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                search = outline_button(ui, "Search", mr_busy.is_none() && !page.mr.query.trim().is_empty());
                let r = text_field_hint(ui, &mut page.mr.query, true, "Search Modrinth, e.g. lithium");
                if r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) && mr_busy.is_none() {
                    search = true;
                }
            });
        });
        if search && !page.mr.query.trim().is_empty() {
            *todo = Some(Do::Modrinth(MrDo::Search));
        }
        if let Some(hits) = &page.mr.hits {
            ui.add_space(8.0);
            if hits.is_empty() {
                ui.label(RichText::new("Nothing found for this loader and Minecraft version.").color(kit::pal::muted()));
            }
            let installed = page.mr.report.as_ref().map(|r| r.project_ids()).unwrap_or_default();
            for hit in hits {
                kit::divider(ui);
                ui.add_space(6.0);
                let have = installed.contains(&hit.project_id);
                let ((), add) = kit::split_row(
                    ui,
                    |ui| {
                        ui.horizontal(|ui| {
                            ui.label(RichText::new(&hit.title).font(kit::text_medium(15.0)).color(kit::pal::text()));
                            ui.label(RichText::new(format!("{} downloads", compact(hit.downloads))).font(mono(11.0)).color(kit::pal::muted()));
                            if hit.client_side == "unsupported" {
                                kit::badge(ui, "Server only", kit::Tone::Accent);
                            }
                        });
                        ui.add(egui::Label::new(RichText::new(&hit.description).color(kit::pal::text_body())).truncate());
                    },
                    |ui| {
                        if have {
                            kit::badge(ui, "Installed", kit::Tone::Ok);
                            false
                        } else {
                            kit::small_button(ui, "Add", can_change)
                        }
                    },
                );
                if add {
                    *todo = Some(Do::Modrinth(MrDo::Add { project_id: hit.project_id.clone(), title: hit.title.clone() }));
                }
                ui.add_space(6.0);
            }
        }
    }
}

/// 1234567 -> "1.2M".
pub(super) fn compact(n: u64) -> String {
    match n {
        0..1000 => n.to_string(),
        1000..1_000_000 => format!("{:.1}k", n as f64 / 1000.0),
        _ => format!("{:.1}M", n as f64 / 1_000_000.0),
    }
}

fn mod_row(ui: &mut egui::Ui, m: &ModInfo, loader: Loader, newer: Option<&Version>, can_change: bool) -> Option<Do> {
    let ((), (update, clicked)) = kit::split_row(
        ui,
        |ui| {
            ui.spacing_mut().item_spacing.y = 2.0;
            ui.horizontal(|ui| {
                let color = if m.enabled { kit::pal::text() } else { kit::pal::muted() };
                ui.label(RichText::new(&m.name).font(kit::text_medium(15.0)).color(color));
                if let Some(v) = &m.version {
                    ui.label(RichText::new(v).font(mono(12.0)).color(kit::pal::muted()));
                }
                if m.fits(loader) == Some(false) {
                    let kinds: Vec<&str> = m.kinds.iter().map(|k| k.label()).collect();
                    kit::badge(ui, &format!("{} mod", kinds.join(" / ")), kit::Tone::Warn)
                        .tip(format!("Made for {}, but this is a {} server.", kinds.join(" or "), loader.label()));
                }
                if let Some(v) = newer {
                    kit::badge(ui, &format!("Update {}", v.version_number), kit::Tone::Warn);
                }
            });
            ui.label(RichText::new(format!("{} · {}", m.file, human_size(m.size))).font(mono(11.0)).color(kit::pal::muted()));
        },
        |ui| {
            let switch = kit::segmented(ui, ["On", "Off"], if m.enabled { 0 } else { 1 }, [kit::pal::mint(), kit::pal::muted()], can_change);
            let update = newer.is_some() && {
                ui.add_space(8.0);
                kit::small_button(ui, "Update", can_change)
            };
            (update, switch)
        },
    );
    if update {
        return Some(Do::Modrinth(MrDo::Update(vec![m.file.clone()])));
    }
    clicked.map(|side| Do::Toggle { file: m.file.clone(), enabled: side == 0 })
}

/// Loader and Minecraft version, as Modrinth names them.
fn target(page: &McServerUi) -> Result<(&'static str, String), String> {
    let info = page.info().ok_or("The server folder hasn't been read yet.")?;
    let loader = modrinth::loader_name(info.loader).ok_or("Modrinth mods need a Fabric, Forge or NeoForge server.")?;
    let mc = info.minecraft_version.clone().ok_or("Couldn't tell this server's Minecraft version, so Modrinth can't be asked.")?;
    Ok((loader, mc))
}

pub(super) fn perform(page: &mut McServerUi, s: &Settings, what: MrDo) {
    let Some(folder) = s.server.clone() else { return };
    if page.mr.busy.is_some() {
        return;
    }
    let (loader, mc) = match target(page) {
        Ok(t) => t,
        Err(e) => {
            page.message = Some((e.to_owned(), true));
            return;
        }
    };
    let egui = page.egui.clone();
    match what {
        MrDo::Check => page.mr.run("Checking Modrinth for updates", &egui, move || {
            MrResult::Report(check(&folder, loader, &mc).map_err(|e| e.to_string()))
        }),
        MrDo::Update(files) => {
            if page.alive() {
                page.message = Some(("Stop the server before updating mods.".into(), true));
                return;
            }
            let Some(report) = &page.mr.report else { return };
            let jobs: Vec<(String, Version)> = files
                .iter()
                .filter_map(|f| report.known.iter().find(|u| &u.file == f).and_then(|u| u.newer.clone().map(|v| (f.clone(), v))))
                .collect();
            let label = format!("Updating {}", plural(jobs.len(), "mod"));
            page.mr.run(&label, &egui, move || MrResult::Changed(update(&folder, jobs)));
        }
        MrDo::Search => {
            let query = page.mr.query.trim().to_owned();
            page.mr.run("Searching Modrinth", &egui, move || {
                MrResult::Hits(modrinth::Client::new().and_then(|c| c.search(&query, loader, &mc)).map_err(|e| e.to_string()))
            });
        }
        MrDo::Add { project_id, title } => {
            if page.alive() {
                page.message = Some(("Stop the server before adding mods.".into(), true));
                return;
            }
            let have = page.mr.report.as_ref().map(|r| r.project_ids());
            page.mr.run(&format!("Adding {title}"), &egui, move || {
                MrResult::Changed(vec![add(&folder, &project_id, &title, loader, &mc, have)])
            });
        }
    }
}

fn check(folder: &Path, loader: &str, mc: &str) -> mccp_core::Result<UpdateReport> {
    let jars = modrinth::hash_mods(folder)?;
    modrinth::Client::new()?.check_updates(&jars, loader, mc)
}

fn update(folder: &Path, jobs: Vec<(String, Version)>) -> Vec<(String, bool)> {
    let client = match modrinth::Client::new() {
        Ok(c) => c,
        Err(e) => return vec![(e.to_string(), true)],
    };
    let stamp = file_stamp_now();
    let mut lines = Vec::new();
    let mut done = 0;
    for (file, version) in jobs {
        match modrinth::apply_update(folder, &file, &version, &stamp, &|url| client.download(url)) {
            Ok(new) => {
                crate::log::info(format!("updated mod {file} -> {new} from Modrinth"));
                done += 1;
            }
            Err(e) => {
                crate::log::error(format!("couldn't update {file}: {e}"));
                lines.push((format!("Couldn't update {file}: {e}."), true));
            }
        }
    }
    if done > 0 {
        lines.insert(0, (format!("Updated {}; the old jars are in mods\\.removed\\{stamp}.", plural(done, "mod")), false));
    }
    lines
}

fn add(folder: &Path, project_id: &str, title: &str, loader: &str, mc: &str, have: Option<Vec<String>>) -> (String, bool) {
    let result = (|| -> mccp_core::Result<String> {
        let client = modrinth::Client::new()?;
        let version = client
            .best_version(project_id, loader, mc)?
            .ok_or_else(|| mccp_core::Error::Invalid(format!("{title} has no version for {loader} {mc}.")))?;
        let file = modrinth::install(folder, &version, &|url| client.download(url))?;
        crate::log::info(format!("added mod {file} ({title}) from Modrinth"));
        let mut text = format!("Added {title} ({file}).");
        // Name what it needs that isn't here (only known after Check for updates).
        let have = have.unwrap_or_default();
        let missing = version.missing_dependencies(&have);
        if !missing.is_empty() {
            let names = client.project_titles(&missing).unwrap_or_default();
            let names = if names.is_empty() { plural(missing.len(), "other mod") } else { names.join(", ") };
            text.push_str(&format!(" It needs {names} too: check they're installed."));
        }
        Ok(text)
    })();
    match result {
        Ok(text) => (text, false),
        Err(e) => (format!("Couldn't add {title}: {e}"), true),
    }
}

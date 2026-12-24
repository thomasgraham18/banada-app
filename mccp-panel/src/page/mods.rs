//! Mods: the jars in the server's `mods` folder, the ones with a newer
//! version first, and Modrinth beside them.

use banada_ui::{
    panes::{self, Btn, Cell, Page, Row, Size, Track::Fr, Tracks, K},
    sticker::Sticker,
};
use eframe::egui;
use mccp_core::{
    mcserver::{Loader, ModInfo},
    modrinth,
};

use super::{button, words, Cx};
use crate::{mods::MrDo, Do};

/// Rows of "The rest" drawn before "Show all".
const FIRST: usize = 24;

pub(super) fn draw(ui: &mut egui::Ui, p: Page, cx: &mut Cx) {
    let k = p.k;
    let loader = crate::loader_of(cx.page);
    let Some(scan) = &cx.page.scan else { return };
    let mods = match &scan.mods {
        Ok(mods) => mods.clone(),
        Err(e) => {
            panes::say(ui, k, 15.0, panes::ER, &format!("Couldn't read the mods folder: {e}"));
            panes::bt(ui, k, |ui| {
                if panes::btn(ui, k, Btn::Line(panes::CY), "Read it again").clicked() {
                    cx.todo = Some(Do::Refresh);
                }
            });
            return;
        }
    };
    let can_change = cx.page.loading.is_none() && !cx.page.alive() && cx.page.mr.busy.is_none();
    if cx.page.alive() && !mods.is_empty() {
        let stop = panes::warn(ui, k, panes::AM, "The server is running. Stop it to change mods: Windows keeps loaded jars locked.", |ui| {
            panes::btn(ui, k, Btn::Line(panes::AM), "Stop it").clicked()
        });
        if stop {
            cx.page.page.pop = Some(super::pops::Pop::Stop);
        }
        panes::gap(ui, k, 14.0);
    }
    if let Some(label) = &cx.page.mr.busy {
        panes::loading(ui, k, &format!("{label}\u{2026}"));
    }
    let add = modrinth::loader_name(loader).is_some();
    if !add {
        list(ui, k, cx, &mods, loader, can_change);
        return;
    }
    let tracks = Tracks::new(&[Fr(1.6), Fr(1.0)]).tight(&[Fr(1.0)]);
    let cells = [Cell::scroll(), Cell::scroll()];
    panes::grid(ui, p, "mods", &tracks, &cells, |ui, i| match i {
        0 => list(ui, k, cx, &mods, loader, can_change),
        _ => search(ui, k, cx, can_change),
    });
}

fn matches(m: &ModInfo, needle: &str) -> bool {
    needle.is_empty()
        || m.name.to_lowercase().contains(needle)
        || m.file.to_lowercase().contains(needle)
        || m.id.as_deref().is_some_and(|id| id.to_lowercase().contains(needle))
}

/// The newer version's number, when the last check found one.
fn newer(cx: &Cx, file: &str) -> Option<String> {
    let report = cx.page.mr.report.as_ref()?;
    Some(report.known.iter().find(|u| u.file == file)?.newer.as_ref()?.version_number.clone())
}

fn list(ui: &mut egui::Ui, k: K, cx: &mut Cx, mods: &[ModInfo], loader: Loader, can_change: bool) {
    if mods.is_empty() {
        let (title, line) = if loader == Loader::Paper {
            ("Plugins, not mods", "Paper servers use plugins rather than mods. Plugins aren't shown here yet.")
        } else if loader.uses_mods() {
            ("No mods yet", "Add some from Modrinth, or put mod jars in the server's mods folder and press Refresh.")
        } else {
            ("No mods here", "Vanilla servers don't load mods.")
        };
        panes::empty(ui, k, Sticker::Spyglass, title, line);
        refresh(ui, k, cx);
        return;
    }
    let (on, off) = mccp_core::mcserver::count_enabled(mods);
    let mut head = format!("{on} on");
    if off > 0 {
        head.push_str(&format!(", {off} off"));
    }
    if let Some(at) = cx.page.mr.checked.filter(|_| cx.page.mr.report.is_some()) {
        head.push_str(&format!(" \u{b7} checked {}", words::ago(at.elapsed())));
    }
    panes::note(ui, k, &head);
    let updates: Vec<String> = cx.page.mr.report.as_ref().map(|r| r.updates().map(|u| u.file.clone()).collect()).unwrap_or_default();
    let mut filter = std::mem::take(&mut cx.page.filter);
    panes::srch(ui, k, &mut filter, "Find a mod", |ui| {
        if modrinth::loader_name(loader).is_some() && button(ui, k, cx.page.mr.busy.is_none(), Btn::Line(panes::CY), "Check for updates") {
            cx.todo = Some(Do::Modrinth(MrDo::Check));
        }
        refresh(ui, k, cx);
    });
    cx.page.filter = filter;
    if !updates.is_empty() {
        let label = format!("Update all ({})", updates.len());
        if panes::cta(ui, k, panes::Cta::Small, &label, can_change).clicked() {
            cx.todo = Some(Do::Modrinth(MrDo::Update(updates.clone())));
        }
        panes::gap(ui, k, 14.0);
    }

    let needle = cx.page.filter.trim().to_lowercase();
    let (with, rest): (Vec<&ModInfo>, Vec<&ModInfo>) =
        mods.iter().filter(|m| matches(m, &needle)).partition(|m| updates.contains(&m.file));
    if !with.is_empty() {
        panes::sec(ui, k, &format!("Can be updated, {}", with.len()), "", |ui| {
            for m in &with {
                row(ui, k, cx, m, loader, can_change);
            }
        });
    }
    let all = cx.page.page.mods_all || !needle.is_empty();
    let title = if with.is_empty() { "Mods" } else { "The rest" };
    panes::sec(ui, k, title, "", |ui| {
        let shown = if all { rest.len() } else { rest.len().min(FIRST) };
        for m in &rest[..shown] {
            row(ui, k, cx, m, loader, can_change);
        }
        if shown < rest.len() && panes::lk(ui, k, &format!("Show all {}", rest.len())).clicked() {
            cx.page.page.mods_all = true;
        }
        if with.is_empty() && rest.is_empty() {
            panes::note(ui, k, "No mod has that in its name.");
        }
    });
    if let Some(report) = cx.page.mr.report.as_ref().filter(|r| !r.unknown.is_empty()) {
        let jars = banada_ui::plural(report.unknown.len(), "jar");
        panes::note(ui, k, &format!("Modrinth doesn't know {jars} (not downloaded from Modrinth), so they're not checked."));
    }
    panes::note(ui, k, "Turned-off mods stay in the folder as .jar.disabled. Updated mods' old jars go to mods\\.removed. Nothing is deleted.");
}

fn refresh(ui: &mut egui::Ui, k: K, cx: &mut Cx) {
    if button(ui, k, cx.page.loading.is_none(), Btn::Quiet, "Refresh") {
        cx.todo = Some(Do::Refresh);
    }
}

fn row(ui: &mut egui::Ui, k: K, cx: &mut Cx, m: &ModInfo, loader: Loader, can_change: bool) {
    let new = newer(cx, &m.file);
    let mut sub: Vec<String> = m.version.iter().cloned().collect();
    sub.push(m.file.clone());
    sub.push(banada_ui::human_size(m.size));
    let sub = sub.join(" \u{b7} ");
    let wrong: Vec<&str> = m.kinds.iter().map(|k| k.label()).collect();
    let warn = match (&new, m.fits(loader)) {
        (_, Some(false)) => Some(format!("Made for {}, but this is a {} server", wrong.join(" or "), loader.label())),
        (Some(v), _) => Some(format!("Version {v} is out")),
        _ => None,
    };
    let row = Row::new(&m.name).sub(&sub).tint(if m.enabled { panes::TX } else { panes::MUT });
    let row = match &warn {
        Some(words) => row.tail(words, panes::AM),
        None => row,
    };
    // The buttons keep their ids by the file, whatever is filtered.
    ui.push_id(&m.file, |ui| {
        row.show_with(ui, k, |ui| {
            if new.is_some() {
                let look = if can_change { Btn::Line(panes::CY) } else { Btn::Off };
                if panes::button(ui, k, look, Size::Usual, "Update", &format!("Update {}", m.name)).clicked() {
                    cx.todo = Some(Do::Modrinth(MrDo::Update(vec![m.file.clone()])));
                }
            }
            let (word, label) = if m.enabled { ("On", format!("{} is on. Turn it off", m.name)) } else { ("Off", format!("{} is off. Turn it on", m.name)) };
            let look = match (can_change, m.enabled) {
                (false, _) => Btn::Off,
                (true, true) => Btn::Line(panes::MI),
                (true, false) => Btn::Quiet,
            };
            if panes::button(ui, k, look, Size::Usual, word, &label).clicked() {
                cx.todo = Some(Do::Toggle { file: m.file.clone(), enabled: !m.enabled });
            }
        });
    });
}

/// Search Modrinth and add what it finds.
fn search(ui: &mut egui::Ui, k: K, cx: &mut Cx, can_change: bool) {
    panes::sec(ui, k, "Add a mod from Modrinth", "", |ui| {
        let ready = cx.page.mr.busy.is_none() && !cx.page.mr.query.trim().is_empty();
        let mut search = false;
        let mut query = std::mem::take(&mut cx.page.mr.query);
        let r = panes::srch(ui, k, &mut query, "Search, like lithium", |ui| {
            search = button(ui, k, ready, Btn::Line(panes::CY), "Search");
        });
        cx.page.mr.query = query;
        if r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
            search = true;
        }
        if search && cx.page.mr.busy.is_none() && !cx.page.mr.query.trim().is_empty() {
            cx.todo = Some(Do::Modrinth(MrDo::Search));
        }
        let Some(hits) = &cx.page.mr.hits else {
            panes::note(ui, k, "Only mods for this server's loader and Minecraft version are found.");
            return;
        };
        if hits.is_empty() {
            panes::note(ui, k, "Nothing found for this loader and Minecraft version.");
        }
        let installed = cx.page.mr.report.as_ref().map(|r| r.project_ids()).unwrap_or_default();
        for hit in hits {
            let have = installed.contains(&hit.project_id);
            let mut sub = format!("{} downloads", crate::mods::compact(hit.downloads));
            if hit.client_side == "unsupported" {
                sub.push_str(", server only");
            }
            let sub = format!("{sub} \u{b7} {}", hit.description);
            ui.push_id(&hit.project_id, |ui| {
                Row::new(&hit.title).sub(&sub).show_with(ui, k, |ui| {
                    if have {
                        panes::tag(ui, k, "Installed", panes::MI);
                    } else {
                        let look = if can_change { Btn::Line(panes::CY) } else { Btn::Off };
                        if panes::button(ui, k, look, Size::Usual, "Add", &format!("Add {}", hit.title)).clicked() {
                            cx.todo = Some(Do::Modrinth(MrDo::Add { project_id: hit.project_id.clone(), title: hit.title.clone() }));
                        }
                    }
                });
            });
        }
    });
}

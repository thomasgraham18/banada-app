//! Updating Minecraft: the row under "What it runs on" and its pop-up.

use banada_ui::panes::{self, Btn, Row, Size, K};
use eframe::egui;
use mccp_core::{
    mcprocess,
    mcserver::ServerInfo,
    mcupdate::{Fit, ModFit},
};

use super::{
    pops::{no, yes, Pop, Then},
    Cx,
};
use crate::{ready::ReadyAsk, update::UpdateDo, Do};

/// The Minecraft version under "What it runs on", with updating and undoing.
pub(super) fn minecraft_row(ui: &mut egui::Ui, k: K, cx: &mut Cx, info: &ServerInfo) {
    let Some(last) = crate::update::state_for(cx.page, info) else { return };
    let alive = cx.page.alive() || cx.page.hold.is_some();
    let current = info.minecraft_version.clone().unwrap_or_default();
    let name = format!("Minecraft {current}");
    let whole = last.as_ref().is_none_or(|(_, finished)| *finished);
    let waiting = cx.s.ready.as_ref().filter(|r| Some(&r.server) == cx.s.server.as_ref());
    let (line, color) = if let Some(step) = &cx.page.update.working {
        (step.clone(), panes::CY)
    } else if !whole {
        ("The last update was cut off part way. Don't start the server: undo it first.".to_owned(), panes::AM)
    } else if let Some(version) = crate::ready::update_ready(cx.s) {
        (format!("Every mod is ready for {version}"), panes::MI)
    } else if let Some(ask) = waiting {
        (format!("Waiting for {} before {}", banada_ui::plural(ask.waiting.len(), "mod"), ask.minecraft), panes::MUT)
    } else {
        (info.loader.label().to_owned(), panes::MUT)
    };
    let row = Row::new(&name);
    let row = if color == panes::MUT { row.sub(&line) } else { row.tail(&line, color) };
    row.show_with(ui, k, |ui| {
        let busy = cx.page.update.working.is_some();
        if crate::update::supported(info) && whole && !busy {
            let look = if alive { Btn::Off } else { Btn::Quiet };
            if panes::button(ui, k, look, Size::Usual, "Update\u{2026}", "Update Minecraft").clicked() {
                cx.todo = Some(Do::Update(UpdateDo::Open));
                cx.page.page.pop = Some(Pop::McUpdate);
            }
        }
        if let Some((from, _)) = last.as_ref().filter(|_| !busy) {
            let look = if alive { Btn::Off } else { Btn::Quiet };
            if panes::button(ui, k, look, Size::Usual, "Undo\u{2026}", &format!("Undo the update, back to {from}")).clicked() {
                cx.page.page.pop = Some(Pop::Undo);
            }
        }
    });
    if alive && crate::update::supported(info) {
        panes::note(ui, k, "Stop the server to update.");
    }
}

pub(super) fn update(ui: &mut egui::Ui, k: K, cx: &mut Cx, then: &mut Then) {
    let Some(info) = cx.page.info().cloned() else {
        *then = Then::Close;
        return;
    };
    if let Some(step) = cx.page.update.working.clone() {
        panes::loading(ui, k, &step);
        return;
    }
    let current = info.minecraft_version.clone().unwrap_or_default();
    let alive = cx.page.alive() || cx.page.hold.is_some();
    let Some(open) = &mut cx.page.update.open else {
        // It worked (or was cancelled), and the line on the page says so.
        if !matches!(cx.todo, Some(Do::Update(UpdateDo::Open))) {
            *then = Then::Close;
        }
        return;
    };
    let mut target = None;
    match &open.versions {
        None => panes::loading(ui, k, "Asking which versions there are\u{2026}"),
        Some(Err(e)) => {
            panes::say(ui, k, 15.0, panes::ER, e);
        }
        Some(Ok(all)) => {
            let list = crate::update::targets(all, &current);
            if list.is_empty() {
                panes::note(ui, k, "There's nothing to move to from this version.");
            } else {
                if open.target.is_empty() {
                    open.target = list[0].clone();
                }
                let at = list.iter().position(|v| *v == open.target).unwrap_or(0);
                if let Some(i) = panes::pick(ui, k, "Move to", &list, at) {
                    open.target = list[i].clone();
                }
                let checked = open.fits.as_ref().is_some_and(|(v, _)| *v == open.target);
                if !checked && open.checking.is_none() {
                    target = Some(open.target.clone());
                }
            }
        }
    }
    let version = open.target.clone();
    let checking = open.checking.is_some();
    let fits = open.fits.clone().filter(|(v, _)| *v == version).map(|(_, f)| f);
    if let Some(v) = target {
        crate::update::check_mods(cx.page, &info, v);
    }
    let mut ready = false;
    if checking {
        panes::loading(ui, k, "Checking your mods\u{2026}");
    } else {
        match &fits {
            Some(Err(e)) => {
                panes::say(ui, k, 15.0, panes::ER, &format!("Couldn't check the mods: {e}"));
            }
            Some(Ok(fits)) => {
                ready = true;
                mod_list(ui, k, cx, fits, &version);
            }
            None => {}
        }
    }
    if info.loader == mccp_core::mcserver::Loader::Paper {
        panes::say(ui, k, 14.0, panes::AM, "Plugins aren't checked: look at their pages first.");
    }
    if ready && crate::update::java_for(&version, cx.page.javas.as_deref()).is_none() {
        ready = false;
        let need = mcprocess::required_java(&version);
        panes::say(ui, k, 14.0, panes::AM, &format!("Minecraft {version} needs Java {need}, which isn't on this PC."));
    }
    panes::fade(ui, k, "The world, mods and settings are saved first, and Undo puts them back.");
    panes::gap(ui, k, 16.0);
    panes::acts(ui, k, |ui| {
        no(ui, k, "Cancel", then);
        if yes(ui, k, "Back up and update", ready && !alive) {
            cx.todo = Some(Do::Update(UpdateDo::Apply));
        }
    });
}

/// How the mods stand for the new version, and the wish to be told.
fn mod_list(ui: &mut egui::Ui, k: K, cx: &mut Cx, fits: &[ModFit], version: &str) {
    if fits.is_empty() {
        return;
    }
    let count = |f: fn(&Fit) -> bool| fits.iter().filter(|m| f(&m.fit)).count();
    let named = |fit: Fit| fits.iter().filter(move |m| m.fit == fit).map(|m| m.name.clone()).collect::<Vec<_>>();
    let fine = count(|f| *f == Fit::Fine);
    let updates = count(|f| matches!(f, Fit::Update(_)));
    Row::new(&format!("{fine} work as they are")).dot(panes::MI).thin().show(ui, k);
    Row::new(&format!("{updates} get an update")).dot(panes::CY).thin().show(ui, k);
    let waiting = named(Fit::NotReady);
    if !waiting.is_empty() {
        let sub = format!("{}. They'd be turned off, and their blocks would vanish from the world.", some_of(&waiting));
        Row::new(&format!("{} not ready for {version}", waiting.len())).sub(&sub).dot(panes::AM).thin().show(ui, k);
        let asked = cx.s.ready.as_ref().is_some_and(|r| r.minecraft == version && Some(&r.server) == cx.s.server.as_ref());
        panes::bt(ui, k, |ui| {
            if asked {
                panes::tag(ui, k, "You'll be told when they're ready", panes::MI);
            } else if panes::btn(ui, k, Btn::Line(panes::CY), "Tell me when they're ready").clicked() {
                if let Some(server) = cx.s.server.clone() {
                    cx.s.ready = Some(ReadyAsk::new(server, version.to_owned(), waiting.clone()));
                    cx.page.settings_changed = true;
                }
            }
        });
    }
    let unknown = named(Fit::Unknown);
    if !unknown.is_empty() {
        let sub = format!("{}. Left as they are.", some_of(&unknown));
        Row::new(&format!("{} not from Modrinth, not checked", unknown.len())).sub(&sub).dot(panes::MUT).thin().show(ui, k);
    }
}

/// Names for a row of the pop-up: a big pack's whole list would bury what
/// stands under it.
fn some_of(names: &[String]) -> String {
    const SHOWN: usize = 12;
    let first = names[..names.len().min(SHOWN)].join(", ");
    match names.len().saturating_sub(SHOWN) {
        0 => first,
        more => format!("{first} and {more} more"),
    }
}

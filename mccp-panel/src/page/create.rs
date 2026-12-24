//! The "New server" pop-up.

use banada_ui::{
    panes::{self, Btn, Cta, Row, Size, K},
    sticker::Sticker,
};
use eframe::egui;
use mccp_core::mcprocess;

use super::{button, Cx};

/// "New server": the same steps as Banada Panel's form.
pub(super) fn create(ctx: &egui::Context, k: K, cx: &mut Cx) {
    let egui = cx.page.egui.clone();
    let javas = cx.page.javas.clone();
    let taken = cx.page.others.ports.clone();
    let others = cx.page.others.folders.clone();
    let mut look_again = false;
    let mut cancel = false;
    let Some(c) = &mut cx.page.create else { return };
    let busy = c.busy();
    c.default_parent(cx.s.server.as_ref(), &others);
    let closed = panes::ask(ctx, k, "A new server", panes::CY, false, |ui| {
        new_server(ui, k, c, javas.as_deref(), &egui, &mut look_again);
        let minecraft = c.minecraft();
        let java = crate::create::java_for(&minecraft, javas.as_deref());
        if let Some(e) = &c.error {
            panes::say(ui, k, 15.0, panes::ER, e);
        }
        panes::gap(ui, k, 16.0);
        if busy {
            panes::loading(ui, k, &c.step);
            return;
        }
        panes::acts(ui, k, |ui| {
            if panes::btn_big(ui, k, Btn::Quiet, "Cancel").clicked() {
                cancel = true;
            }
            if panes::cta(ui, k, Cta::Small, "Create server", c.ready(java.as_ref())).clicked() {
                if let Some(java) = java.clone() {
                    c.begin(java, &taken, &egui);
                }
            }
        });
    });
    if look_again {
        cx.page.find_java(&egui);
    }
    // Closing never stops a server that is being made.
    if cancel || (closed && !busy) {
        cx.page.create = None;
    }
}

fn new_server(
    ui: &mut egui::Ui,
    k: K,
    c: &mut crate::create::CreateUi,
    javas: Option<&[mcprocess::JavaInstall]>,
    egui: &egui::Context,
    look_again: &mut bool,
) {
    use mccp_core::{mccreate, mcserver::Loader};
    let busy = c.busy();
    let kind = c.kind();
    if let Some((_, name, kind, minecraft)) = &c.pack {
        panes::says(ui, k, &format!("From the pack \"{name}\": {} for Minecraft {minecraft}.", kind.label()), "");
    } else {
        let names = mccreate::KINDS.map(Loader::label);
        let chosen = mccreate::KINDS.iter().position(|x| *x == kind).unwrap_or(0);
        if let Some(i) = panes::seg_fill(ui, k, &names, chosen) {
            if !busy {
                c.kind = Some(mccreate::KINDS[i]);
                c.version.clear();
            }
        }
        panes::fade(
            ui,
            k,
            match kind {
                Loader::Vanilla => "Plain Minecraft, from Mojang.",
                Loader::Fabric => "Light and quick to update, for mods.",
                Loader::NeoForge => "For big mod packs.",
                _ => "Runs plugins and is lighter on the PC.",
            },
        );
        let key = c.kind().label();
        c.ask_versions(egui);
        match c.versions.get(key) {
            None => panes::loading(ui, k, "Asking which versions there are\u{2026}"),
            Some(Err(e)) => {
                panes::say(ui, k, 15.0, panes::ER, e);
                if button(ui, k, !busy, Btn::Line(panes::CY), "Try again") {
                    c.versions.remove(key);
                }
            }
            Some(Ok(list)) => {
                if c.version.is_empty() {
                    c.version = list.first().cloned().unwrap_or_default();
                }
                let at = list.iter().position(|v| *v == c.version).unwrap_or(0);
                if let Some(i) = panes::pick(ui, k, "Minecraft", list, at) {
                    if !busy {
                        c.version = list[i].clone();
                    }
                }
            }
        }
    }
    panes::bt(ui, k, |ui| {
        if c.pack.is_some() {
            if button(ui, k, !busy, Btn::Quiet, "Don't use the pack") {
                c.pack = None;
            }
        } else if button(ui, k, !busy, Btn::Quiet, "Start from a Modrinth pack\u{2026}") {
            c.choose_pack();
        }
    });
    let how = panes::Field { label: "Name", hint: "Like The boys", disabled: busy, ..Default::default() };
    panes::input(ui, k, &mut c.name, how);
    let folder = c.folder().map_or_else(|| "Pick where its folder goes".to_owned(), |f| f.display().to_string());
    Row::new("Where").sub(&folder).sticker(Sticker::PlaceDepot).show_with(ui, k, |ui| {
        if panes::button(ui, k, Btn::Quiet, Size::Usual, "Change", "Change where the folder goes").clicked() && !busy {
            c.choose_parent();
        }
    });
    // Java: the newest found that is new enough.
    let minecraft = c.minecraft();
    if !minecraft.is_empty() && javas.is_some() {
        let need = mcprocess::required_java(&minecraft);
        if crate::create::java_for(&minecraft, javas).is_some() {
            panes::say(ui, k, 14.0, panes::MI, &format!("Java {need} or newer is needed, and it's on this PC."));
        } else {
            panes::say(ui, k, 14.0, panes::AM, &format!("This Minecraft needs Java {need}, which isn't on this PC yet."));
            panes::bt(ui, k, |ui| {
                if panes::lk(ui, k, "Get Java from Adoptium").clicked() {
                    ui.ctx().open_url(egui::OpenUrl::new_tab(format!("https://adoptium.net/temurin/releases/?version={need}")));
                }
                *look_again = panes::btn(ui, k, Btn::Quiet, "Look again").clicked();
            });
        }
    }
    let mut eula = c.eula;
    if panes::sw(ui, k, &mut eula, "I accept Minecraft's EULA", "Mojang asks this of every server owner").changed() && !busy {
        c.eula = eula;
    }
    panes::bt(ui, k, |ui| {
        if panes::lk(ui, k, "Read the EULA").clicked() {
            ui.ctx().open_url(egui::OpenUrl::new_tab(crate::EULA_URL));
        }
    });
}

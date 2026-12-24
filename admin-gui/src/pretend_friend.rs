//! "Open a pretend friend": the installed Banada, opened as somebody's very
//! first start, against a pretend site on this PC (`banada_admin::pretend`).
//! The button is in the "Only me" card; the choices are in a pop-up.

use std::{
    path::PathBuf,
    process::{Child, Command},
    time::{Duration, Instant},
};

use banada_admin::{
    accounts::{ChosenRole, SignInSettings},
    pretend::{self, Persona, PretendSite},
};
use banada_ui as kit;
use eframe::egui::{self, RichText};

use crate::{app::App, pretend_buddy, theme::*};

/// Growth points the buddy gets after hatching, and what that looks like.
const AGES: [(&str, u32); 4] = [("Just hatched", 0), ("Young", 200), ("Grown up", 900), ("Elder", 2500)];

#[derive(Default)]
pub struct PretendUi {
    open: bool,
    persona: Option<Persona>,
    /// The roles the owner chose in Banada Admin, as last read.
    roles: Vec<ChosenRole>,
    site: Option<PretendSite>,
    /// The pretend friend's Banada, and when it was started.
    banada: Option<(Child, Instant)>,
    /// What just happened, and whether it went wrong.
    note: Option<(String, bool)>,
}

impl Drop for PretendUi {
    /// Its site goes with Admin, so its window does too.
    fn drop(&mut self) {
        self.close_banada();
    }
}

/// The three ready-made friends.
fn ready_made(roles: &[ChosenRole]) -> Vec<(String, Persona)> {
    let stranger = Persona { name: "Sam Stranger".into(), role: None, signed_in: false, let_in: false, access_control: true, points: 0, chosen: None };
    let mut all = vec![("Brand new stranger".to_owned(), stranger.clone())];
    if let Some(role) = roles.first() {
        let friend = Persona { name: "Robin Friend".into(), role: Some(role.clone()), ..stranger.clone() };
        all.push((format!("Friend: {} role", role.name), friend));
    }
    all.push(("Signed in, waiting for you".into(), Persona { name: "Alex Waiting".into(), signed_in: true, ..stranger }));
    all
}

/// The Banada to open: the installed one. A debug build of Admin may name
/// another (`BANADA_PRETEND_APP`) to try a change before it is released.
fn banada() -> Result<PathBuf, String> {
    let other = std::env::var_os("BANADA_PRETEND_APP").filter(|_| cfg!(debug_assertions)).map(PathBuf::from);
    let exe = match other {
        Some(exe) => exe,
        None => dirs::data_local_dir().ok_or("Windows didn't say where programs are kept.")?.join("Programs").join("Banada").join("banada.exe"),
    };
    if !exe.is_file() {
        return Err("Banada isn't installed on this PC.".into());
    }
    if !pretend::knows_the_switch(&exe) {
        return Err("Your installed Banada is too old for this. It works after the next release.".into());
    }
    Ok(exe)
}

impl PretendUi {
    fn close_banada(&mut self) {
        if let Some((mut child, _)) = self.banada.take() {
            // Only ever the one this started.
            let _ = child.kill();
            let _ = child.wait();
        }
    }

    fn start(&mut self, workspace: &std::path::Path, site: &std::path::Path) -> Result<(), String> {
        let persona = self.persona.clone().ok_or("Pick a pretend friend first.")?;
        let exe = banada()?;
        let work = crate::config::dir().ok_or("Couldn't find Banada Admin's own folder.")?.join("pretend-friend");
        let local = dirs::data_local_dir().ok_or("Windows didn't say where programs keep their data.")?;
        self.close_banada();
        self.site = None;
        let running = pretend::start(site, workspace, &work, &persona).map_err(|e| e.to_string())?;
        pretend::fresh_profile(&local, &running.told(&persona))?;
        let child = Command::new(&exe)
            .arg(banada_core::pretend::FLAG)
            .spawn()
            .map_err(|e| format!("Couldn't open Banada: {e}"))?;
        self.banada = Some((child, Instant::now()));
        self.site = Some(running);
        Ok(())
    }

    /// Notice a window that was closed, or one that never opened.
    fn look(&mut self) {
        let Some((child, since)) = &mut self.banada else { return };
        let Ok(Some(_)) = child.try_wait() else { return };
        if since.elapsed() < Duration::from_secs(5) {
            self.note = Some(("Banada didn't stay open. If a pretend friend's window is still up, close it and try again.".into(), true));
        } else {
            self.note = None;
        }
        self.banada = None;
    }
}

/// The pop-up, while it is open. `ask`: the button was just pressed.
pub fn draw(app: &mut App, ctx: &egui::Context, ask: bool) {
    let Some(ws) = app.ws.as_ref() else { return };
    let (root, site) = (ws.root.clone(), ws.site());
    let state = app.owner.pretend();
    if ask {
        let chosen = SignInSettings::load(&root);
        state.roles = chosen.role.iter().cloned().collect();
        if let Some(role) = chosen.friends_role.filter(|r| !state.roles.iter().any(|a| a.id == r.id)) {
            state.roles.push(role);
        }
        state.persona.get_or_insert_with(|| ready_made(&state.roles).remove(0).1);
        state.open = true;
        state.note = banada().err().map(|why| (why, true));
    }
    state.look();
    if state.banada.is_some() {
        ctx.request_repaint_after(Duration::from_secs(1));
    }
    if !state.open {
        return;
    }
    let mut go = false;
    let closed = egui::Modal::new(egui::Id::unique("pretend-friend")).show(ctx, |ui| {
        ui.set_width(520.0);
        // Scrolls in a short window.
        let room = ui.ctx().content_rect().height() - 60.0;
        egui::ScrollArea::vertical().max_height(room).min_scrolled_height(room).show(ui, |ui| {
            ui.label(RichText::new("Open a pretend friend").font(bold(17.0)).color(kit::pal::text()));
            ui.label(
                RichText::new("Banada opens as their very first start, on a pretend site on this PC. Your real lists, Discord and friends hear nothing of it.")
                    .color(kit::pal::muted()),
            );
            ui.add_space(10.0);
            ui.horizontal_wrapped(|ui| {
                for (label, persona) in ready_made(&state.roles) {
                    if outline_button(ui, &label, true) {
                        state.persona = Some(persona);
                    }
                }
            });
            let Some(persona) = &mut state.persona else { return };
            ui.add_space(10.0);
            let label = field_label(ui, "Name");
            ui.add(egui::TextEdit::singleline(&mut persona.name).char_limit(32).desired_width(f32::INFINITY)).labelled_by(label.id);
            ui.add_space(6.0);
            field_label(ui, "Discord role");
            let none = "No role";
            egui::ComboBox::from_id_salt("pretend-role")
                .selected_text(persona.role.as_ref().map_or(none, |r| r.name.as_str()))
                .width(260.0)
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut persona.role, None, none);
                    for role in &state.roles {
                        ui.selectable_value(&mut persona.role, Some(role.clone()), &role.name);
                    }
                });
            ui.add_space(6.0);
            ui.checkbox(&mut persona.signed_in, "Already signed in when Banada opens");
            ui.checkbox(&mut persona.let_in, "You have already let them in");
            ui.checkbox(&mut persona.access_control, "Only people you let in get packs");
            ui.add_space(6.0);
            let mut pick = persona.chosen.is_some();
            if ui.checkbox(&mut pick, "Choose their buddy and rank (they skip the hatch)").changed() {
                persona.chosen = pick.then(pretend_buddy::first);
            }
            match &mut persona.chosen {
                Some(chosen) => pretend_buddy::draw(ui, chosen),
                None => {
                    field_label(ui, "Their buddy, once hatched");
                    let age = AGES.iter().find(|(_, p)| *p == persona.points).map_or(AGES[0].0, |(name, _)| name);
                    egui::ComboBox::from_id_salt("pretend-age").selected_text(age).width(260.0).show_ui(ui, |ui| {
                        for (name, points) in AGES {
                            ui.selectable_value(&mut persona.points, points, name);
                        }
                    });
                }
            }
            ui.add_space(12.0);
            if let Some((note, bad)) = &state.note {
                ui.label(RichText::new(note).color(if *bad { kit::pal::amber() } else { kit::pal::mint() }));
            }
            ui.horizontal_wrapped(|ui| {
                let words = if state.site.is_some() { "Start over" } else { "Open" };
                go = primary_button(ui, words, !persona.name.trim().is_empty());
                if let Some(running) = state.site.as_ref().filter(|_| state.banada.is_some() && !persona.let_in) {
                    if outline_button(ui, "Let them in now", true) {
                        state.note = Some(match running.let_in() {
                            Ok(()) => ("Let in. Their Banada notices within a minute.".into(), false),
                            Err(why) => (why, true),
                        });
                    }
                }
                if kit::link(ui, "Done", kit::pal::muted(), true) {
                    state.open = false;
                }
            });
        });
    });
    if closed.should_close() {
        state.open = false;
    }
    if go {
        state.note = state.start(&root, &site).err().map(|why| (why, true));
    }
}

//! Packs: Minecraft's, other games' and downloads. A tab of other games or
//! downloads shows one pack's files and words (`builder`, which also has the
//! pack's own screen with every setting).

use banada_ui::{
    panes::{self, Btn, Cta, Page, Place, CY, ER, MUT, TX},
    sticker::Sticker,
};
use eframe::egui;

use crate::{
    app::{App, Screen},
    mods_page::{self, Act},
    server_page,
    worker::Tunnel,
};

pub mod builder;
mod downloads;
mod games;
pub mod minecraft;

#[derive(Clone, Copy, PartialEq, Eq, Default)]
pub enum PacksTab {
    #[default]
    Minecraft,
    Games,
    Downloads,
}

impl PacksTab {
    pub const ALL: [PacksTab; 3] = [PacksTab::Minecraft, PacksTab::Games, PacksTab::Downloads];
}

pub fn draw(app: &mut App, ui: &mut egui::Ui) {
    // Once everything is out, the next send starts with an empty note.
    if app.busy.is_none() && !app.publish_notes.is_empty() && server_page::changes(app).is_empty() {
        app.publish_notes.clear();
    }
    match app.packs_tab {
        PacksTab::Minecraft => minecraft::draw(app, ui),
        PacksTab::Games => games::draw(app, ui),
        PacksTab::Downloads => downloads::draw(app, ui),
    }
    popups(app, ui.ctx());
}

/// The tabs with the page's actions at the right, and under them what the
/// worker says: every tab shows it.
pub fn bar(app: &mut App, ui: &mut egui::Ui, p: Page, say: bool, shows: impl std::hash::Hash + std::fmt::Debug, actions: impl FnOnce(&mut egui::Ui, &mut App)) {
    let places = [
        Place::new("Minecraft", Sticker::SnowFort),
        Place::new("Other games", Sticker::PlaceTower),
        Place::new("Downloads", Sticker::PlaceDepot),
    ];
    let chosen = app.packs_tab as usize;
    let mut picked = None;
    // The line remembers how wide its actions were; when others come, it has
    // to measure them afresh or they are cut.
    ui.push_id(("packs-bar", shows), |ui| {
        panes::bar(ui, p, |ui| picked = panes::places(ui, p, &places, chosen), |ui| actions(ui, app));
    });
    if let Some(i) = picked {
        app.go_to(Screen::Packs, super::Tab::Packs(PacksTab::ALL[i]));
    }
    if say {
        status(app, ui, p.k);
    }
}

/// The message line: progress, the last result, or what is running.
pub fn status(app: &App, ui: &mut egui::Ui, k: panes::K) {
    let busy = app.busy.as_ref();
    let (words, color) = match (&app.progress, &app.status, busy) {
        (Some(p), _, _) => (p.clone(), TX),
        (None, Some((text, bad)), _) => (text.clone(), if *bad { ER } else { TX }),
        (None, None, Some(b)) => (format!("{}\u{2026}", capitalise(b)), MUT),
        _ => return,
    };
    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = k.l(10.0);
        if busy.is_some() {
            ui.add(egui::Spinner::new().size(k.l(16.0)).color(CY));
        }
        panes::say(ui, k, 15.0, color, &words);
    });
    panes::gap(ui, k, 14.0);
}

pub(crate) fn capitalise(s: &str) -> String {
    let mut c = s.chars();
    c.next().map(|f| f.to_uppercase().chain(c).collect()).unwrap_or_default()
}

/// A pop-up's buttons: at the right, with room over them.
pub(crate) fn buttons(ui: &mut egui::Ui, k: panes::K, body: impl FnOnce(&mut egui::Ui)) {
    panes::gap(ui, k, 22.0);
    panes::acts(ui, k, body);
    // Room for the buttons' outline and glow inside the pop-up's scroll.
    panes::gap(ui, k, 6.0);
}

/// "Not now", which Esc and a click outside also are.
pub(crate) fn not_now(ui: &mut egui::Ui, k: panes::K) -> bool {
    panes::btn_big(ui, k, Btn::Quiet, "Not now").clicked()
}

/// A pop-up that only asks for a name. `Some(true)`: go ahead.
pub(crate) fn ask_name(ctx: &egui::Context, title: &str, label: &str, hint: &str, yes: &str, text: &mut String) -> Option<bool> {
    let k = panes::window_scale(ctx);
    let mut out = None;
    let closed = panes::ask(ctx, k, title, CY, false, |ui| {
        let field = panes::field(ui, k, label, text, hint);
        // Typing goes straight into it.
        if ui.memory(|m| m.focused().is_none()) {
            field.request_focus();
        }
        let ready = !text.trim().is_empty();
        let entered = field.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
        buttons(ui, k, |ui| {
            if not_now(ui, k) {
                out = Some(false);
            }
            if panes::cta(ui, k, Cta::Small, yes, ready).clicked() || (entered && ready) {
                out = Some(true);
            }
        });
    });
    out.or(closed.then_some(false))
}

/// A yes or no about something that can't be taken back.
pub(crate) fn ask_danger(ctx: &egui::Context, title: &str, words: &str, yes: &str) -> Option<bool> {
    let k = panes::window_scale(ctx);
    let mut out = None;
    let closed = panes::ask(ctx, k, title, ER, false, |ui| {
        panes::say(ui, k, 16.0, TX, words);
        buttons(ui, k, |ui| {
            if not_now(ui, k) {
                out = Some(false);
            }
            if panes::btn_big(ui, k, Btn::Line(ER), yes).clicked() {
                out = Some(true);
            }
        });
    });
    out.or(closed.then_some(false))
}

/// The pop-ups every tab shares: deleting a pack or a game, and sending
/// everything that changed.
pub(crate) fn popups(app: &mut App, ctx: &egui::Context) {
    if let Some(target) = app.confirm_delete.clone() {
        let title = match &target {
            mods_page::DeleteTarget::Pack(..) => "Delete this pack?",
            mods_page::DeleteTarget::Game(_) => "Delete this game?",
        };
        let words = mods_page::confirm_words(app, &target);
        match ask_danger(ctx, title, &words, "Delete it") {
            Some(true) => {
                // What was typed for the pack that goes is saved first, then
                // the pack is let go of.
                if app.screen == Screen::Builder {
                    app.screen = Screen::Packs;
                }
                builder::save(app);
                builder::forget(app);
                mods_page::perform(app, Act::ConfirmDelete);
            }
            Some(false) => mods_page::perform(app, Act::CancelDelete),
            None => {}
        }
    }
}

/// Whether "Send everything that changed" has anything to do.
pub(crate) fn anything_to_send(app: &App) -> bool {
    !server_page::changes(app).is_empty() || app.tunnel == Some(Tunnel::NotPublished)
}

/// The button beside the tabs, and its question. `open`: whether it is asking.
pub(crate) fn send_everything(app: &mut App, ui: &mut egui::Ui, k: panes::K) {
    let id = egui::Id::unique("packs-send-everything");
    let ready = app.busy.is_none() && anything_to_send(app);
    let look = if ready { Btn::Line(CY) } else { Btn::Off };
    if panes::btn_big(ui, k, look, "Send everything that changed").clicked() {
        ui.data_mut(|d| d.insert_temp(id, true));
    }
    if !ui.data(|d| d.get_temp::<bool>(id).unwrap_or(false)) {
        return;
    }
    let changes = server_page::changes(app);
    let empty = server_page::empty_of(&app.plans);
    let drafts = app.plans.iter().filter(|p| p.state == banada_admin::PackState::Draft).count();
    let blocked = changes.iter().any(|c| c.problem.is_some());
    let busy = app.busy.is_some();
    let ctx = ui.ctx().clone();
    let mut answer = None;
    let closed = panes::ask(&ctx, k, "Send all changes?", CY, false, |ui| {
        if changes.is_empty() {
            panes::say(ui, k, 16.0, TX, "Nothing new: this writes the pack list your site is missing.");
        } else {
            let total: u64 = changes.iter().map(|c| c.bytes).sum();
            let line = format!("{} \u{b7} {} in total", banada_ui::plural(changes.len(), "pack"), banada_ui::human_size(total));
            panes::say(ui, k, 15.0, MUT, &line);
        }
        for c in &changes {
            let sub = format!("{} \u{b7} {}", c.what, banada_ui::human_size(c.bytes));
            let problem = c.problem.as_ref().map(|p| format!("Can't send yet: {p}"));
            let mut row = panes::Row::new(&c.name).sub(&sub).dot(if problem.is_some() { ER } else { panes::AM });
            if let Some(problem) = &problem {
                row = row.tail(problem, ER);
            }
            row.show(ui, k);
        }
        for name in &empty {
            panes::Row::new(&format!("{name} stays here")).sub("It has no files yet").dot(MUT).show(ui, k);
        }
        if drafts > 0 {
            let words = format!("{} not included: open one and press Send when it's ready.", banada_ui::plural(drafts, "draft"));
            panes::fade(ui, k, &words);
        }
        if !changes.is_empty() {
            panes::area(ui, k, "What's new", &mut app.publish_notes, "Friends see this", 2);
        }
        buttons(ui, k, |ui| {
            if not_now(ui, k) {
                answer = Some(false);
            }
            if panes::cta(ui, k, Cta::Small, "Send", !busy && !blocked).clicked() {
                answer = Some(true);
            }
        });
    });
    if answer == Some(true) {
        let notes = Some(app.publish_notes.clone()).filter(|n| !n.trim().is_empty());
        server_page::publish_all(app, notes);
    }
    if answer.is_some() || closed {
        ui.data_mut(|d| d.remove::<bool>(id));
    }
}

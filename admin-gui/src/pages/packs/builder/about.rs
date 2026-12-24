//! "About it" and "Your friends": the pack's words, and sending it out.

use banada_admin::PackState;
use banada_ui::panes::{self, Btn, Cta, Page, Row, AM, ER, MI, MUT};
use eframe::egui;

use super::{
    model::{effective_locations, pack_problems},
    Act,
};
use crate::app::App;

/// The pack's name and words. `screen`: the version and the manifest too.
pub(crate) fn about(app: &mut App, ui: &mut egui::Ui, p: Page, screen: bool, acts: &mut Vec<Act>) {
    let k = p.k;
    let download = super::is_download(app);
    let others: Vec<String> = app
        .games
        .iter()
        .filter(|g| g.slug == app.builder.game)
        .flat_map(|g| g.packs.iter().map(|p| p.id.clone()))
        .filter(|id| *id != app.builder.pack)
        .collect();
    let hint = app.builder.pack.clone();
    let next = app.plan_for(&app.builder.pack).map(|p| p.manifest.version.clone()).unwrap_or_default();
    let has_plan = app.plan_for(&app.builder.pack).is_some();
    let loaded = app.builder.form_loaded;
    let form = &mut app.builder.form;
    panes::sec(ui, k, "About it", "", |ui| {
        if !loaded {
            panes::loading(ui, k, "Reading the pack\u{2026}");
            return;
        }
        panes::field(ui, k, "Name", &mut form.name, &hint);
        panes::area(ui, k, "What it is", &mut form.description, "", 3);
        // Downloads need no other pack, unless one was written by hand.
        if !download || !form.requires.is_empty() {
            let mut choices = vec!["Nothing".to_owned()];
            choices.extend(others.iter().cloned());
            if !form.requires.is_empty() && !others.contains(&form.requires) {
                choices.push(form.requires.clone());
            }
            let chosen = choices.iter().position(|c| *c == form.requires).unwrap_or(0);
            if let Some(i) = panes::pick(ui, k, "Needs this pack first", &choices, chosen) {
                form.requires = if i == 0 { String::new() } else { choices[i].clone() };
            }
        }
        if screen {
            panes::field(ui, k, "Version", &mut form.version, &format!("auto ({next})"));
            panes::bt(ui, k, |ui| {
                if panes::btn(ui, k, if has_plan { Btn::Quiet } else { Btn::Off }, "View manifest").clicked() {
                    acts.push(Act::Preview);
                }
            });
        }
    });
}

/// What friends have, what's new, and the page's one coral button.
pub(crate) fn friends(app: &mut App, ui: &mut egui::Ui, p: Page, acts: &mut Vec<Act>) {
    let k = p.k;
    let busy = app.busy.is_some();
    let locations = effective_locations(app);
    let experience = banada_admin::Experience::from(app.builder.form.experience.clone());
    let problems = app.builder.tree.as_ref().map(|t| pack_problems(t, &locations, &experience)).unwrap_or_default();
    // Only errors stop it; warnings are just shown.
    let first_error = problems.iter().find(|p| p.is_error()).map(|p| p.text.clone());
    let plan = app.plan_for(&app.builder.pack);
    let state = plan.map(|p| p.state.clone());
    let (have, sub, color) = match &state {
        Some(PackState::Live { version }) => (format!("They have version {version}"), "Everything here is out", MI),
        Some(PackState::Modified { published, .. }) => (format!("They have version {published}"), "Changes here aren\u{2019}t sent yet", AM),
        Some(PackState::Unpublished { .. }) => ("They don\u{2019}t have it yet".to_owned(), "It was never sent", AM),
        Some(PackState::Draft) => ("They don\u{2019}t have it yet".to_owned(), "A draft: only you see it", MUT),
        None => ("Nothing to send yet".to_owned(), "Add files first", MUT),
    };
    let words = match &state {
        Some(PackState::Unpublished { next } | PackState::Modified { next, .. }) => format!("Send version {next}"),
        Some(PackState::Live { .. }) => "Send again".to_owned(),
        _ => "Send to friends".to_owned(),
    };
    let notes = &mut app.builder.notes;
    let mut delete = false;
    panes::sec(ui, k, "Your friends", "", |ui| {
        Row::new(&have).sub(sub).dot(color).show(ui, k);
        panes::field(ui, k, "What\u{2019}s new", notes, "Like: fixed the crash at the start");
        if let Some(error) = &first_error {
            panes::gap(ui, k, 8.0);
            panes::say(ui, k, 14.0, ER, &format!("Can\u{2019}t send yet: {error}"));
        }
        panes::bt(ui, k, |ui| {
            if panes::cta(ui, k, Cta::Small, &words, !busy && first_error.is_none()).clicked() {
                acts.push(Act::BuildUpload);
            }
            delete = panes::btn(ui, k, if busy { Btn::Off } else { Btn::Quiet }, "Delete\u{2026}").clicked();
        });
    });
    if delete {
        let target = crate::mods_page::DeleteTarget::Pack(app.builder.game.clone(), app.builder.pack.clone());
        crate::mods_page::perform(app, crate::mods_page::Act::AskDelete(target));
    }
}

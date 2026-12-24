//! Packs > Minecraft: Prism, the server and friends as three stops, what
//! changes between them, and this update. What can be done is in
//! `minecraft_page` and `prism_page`; here it is only drawn.

use banada_admin::{workspace::PackDoc, PackState};
use banada_ui::{
    panes::{self, Art, Btn, Card, Cell, Cta, Page, Stop, Track::Fr, Tracks, AM, CY, ER, MI, MUT, TX},
    sticker::Sticker,
};
use eframe::egui;

use crate::{
    app::App,
    minecraft_page::{self, is_empty_link, is_linked_pack, pack_name, Do},
    prism_page::{self, PrismDo, Seen, Stands},
};

mod popups;
mod side;
mod send;

pub use side::Sheet;

/// Which of the page's shapes a pack has.
enum State {
    /// There is no Minecraft pack.
    None,
    NotLinked,
    Looking,
    Failed(String),
    Linked,
}

fn state_of(app: &App, pack: Option<&PackDoc>) -> State {
    let Some(pack) = pack else { return State::None };
    if app.prism.updating(&pack.id) {
        return State::Linked;
    }
    match app.prism.seen.get(&pack.id) {
        Some(Seen::Linked(_)) => State::Linked,
        Some(Seen::NotLinked) => State::NotLinked,
        Some(Seen::Failed(why)) => State::Failed(why.clone()),
        None => State::Looking,
    }
}

pub fn draw(app: &mut App, ui: &mut egui::Ui) {
    let mut todo: Vec<Do> = Vec::new();
    let busy = app.busy.is_some();
    let packs = minecraft_page::packs(app);
    prism_page::update(app, &packs);
    let shown = app.prism.shown(&packs).and_then(|id| packs.iter().find(|p| p.id == id));
    if let Some(pack) = shown {
        prism_page::typed_for(&mut app.prism, &pack.id);
    }
    let updating = shown.is_some_and(|p| app.prism.updating(&p.id));

    panes::page(ui, "packs-minecraft", |ui, p| {
        // The steps say how an update is going.
        let words = shown.map(|s| (s.id.clone(), prism_page::send_button(app, &s.id, false).map(|w| w.0)));
        super::bar(app, ui, p, !updating, words, |ui, app| head(app, ui, p, &packs, shown, &mut todo));
        if let Some(pack) = shown {
            problems(app, ui, p, &pack.id);
        }
        match state_of(app, shown) {
            State::None | State::NotLinked => first(app, ui, p, shown, busy, &mut todo),
            State::Looking => panes::loading(ui, p.k, "Comparing with Prism\u{2026}"),
            State::Failed(why) => failed(app, ui, p, shown, &why, busy, &mut todo),
            State::Linked => {
                if let Some(pack) = shown {
                    linked(app, ui, p, pack, busy, &mut todo);
                }
            }
        }
    });
    popups::draw(app, ui.ctx(), shown, &mut todo);
    for d in todo {
        minecraft_page::perform(app, d);
    }
}

/// The publish that still waits: normally everything publishes as it saves;
/// this is for a publish that failed (no key, say) or changes made by hand.
fn waiting(app: &App, pack: &str) -> bool {
    !is_empty_link(app, pack)
        && app.plan_for(pack).is_some_and(|p| matches!(p.state, PackState::Modified { .. } | PackState::Unpublished { .. }))
}

/// Beside the tabs: which pack, its details, a new one, and the coral button.
fn head(app: &mut App, ui: &mut egui::Ui, p: Page, packs: &[PackDoc], shown: Option<&PackDoc>, todo: &mut Vec<Do>) {
    let k = p.k;
    let busy = app.busy.is_some();
    let Some(pack) = shown else { return };
    let id = pack.id.clone();
    let names: Vec<String> = packs.iter().map(pack_name).collect();
    let chosen = packs.iter().position(|p| p.id == id).unwrap_or(0);
    if let Some(i) = panes::pick_named(ui, k, "Pack", &names, chosen) {
        todo.push(Do::Prism(PrismDo::Show(packs[i].id.clone())));
    }
    let free = app.minecraft.pending.is_none() && !app.prism.picking();
    if panes::lk_in(ui, k, if busy { MUT } else { CY }, "Details").clicked() && !busy {
        todo.push(Do::Edit(id.clone()));
    }
    if panes::lk_in(ui, k, if busy || !free { MUT } else { CY }, "New pack").clicked() && !busy && free {
        todo.push(Do::Prism(PrismDo::Pick(None)));
    }
    if let Some((words, enabled)) = prism_page::send_button(app, &id, busy) {
        // Updating shows its steps instead of the button.
        if !app.prism.updating(&id) && panes::cta(ui, k, Cta::Small, words, enabled && free).clicked() {
            app.minecraft.asking = Some(id.clone());
        }
    }
}

/// What publishing would stop at, or warns about.
fn problems(app: &App, ui: &mut egui::Ui, p: Page, pack: &str) {
    let Some(plan) = app.plan_for(pack).filter(|_| !is_empty_link(app, pack)) else { return };
    for problem in &plan.problems {
        panes::say(ui, p.k, 15.0, if problem.is_error() { ER } else { AM }, &problem.text);
    }
    if !plan.problems.is_empty() {
        panes::gap(ui, p.k, 12.0);
    }
}

/// No pack yet, or one that isn't linked to Prism.
fn first(app: &mut App, ui: &mut egui::Ui, p: Page, pack: Option<&PackDoc>, busy: bool, todo: &mut Vec<Do>) {
    let k = p.k;
    let free = !busy && app.minecraft.pending.is_none() && !app.prism.picking();
    let tracks = Tracks::new(&[panes::Track::Fix(580.0), Fr(1.0)]).tight(&[Fr(1.0)]);
    panes::grid(ui, p, "first", &tracks, &[Cell::full(), Cell::scroll()], |ui, column| {
        if column == 0 {
            let title = if pack.is_some() { "Not linked yet" } else { "Your first pack" };
            Card::new(title, CY).art(Art::Sticker(Sticker::SnowFort)).show(ui, p, |ui| {
                panes::says(ui, k, "Pick the Prism instance you play in. Banada copies it for your friends.", "");
                panes::gap(ui, k, 16.0);
                if panes::cta(ui, k, Cta::Full, "Pick from Prism", free).clicked() {
                    todo.push(Do::Prism(PrismDo::Pick(pack.map(|p| p.id.clone()))));
                }
                // A zip for a new pack; an existing one has its own on the right.
                if pack.is_none() {
                    panes::gap(ui, k, 10.0);
                    ui.vertical_centered(|ui| {
                        if panes::lk_in(ui, k, if free { CY } else { MUT }, "I have a zip instead").clicked() && free {
                            todo.push(Do::Pick(None));
                        }
                    });
                }
            });
            return;
        }
        if let Some(pack) = pack {
            this_pack(app, ui, p, pack, busy, todo);
        }
        panes::sec(ui, k, "How it goes", "", |ui| {
            for (art, name, sub) in [
                (Sticker::IglooAwake, "1. You play and change mods in Prism", "Nothing leaves your PC yet"),
                (Sticker::SnowFort, "2. Your server gets the same mods", "With a backup first, and back again if it won\u{2019}t start"),
                (Sticker::LongTable, "3. Your friends get them too", "The next time they press Play"),
            ] {
                panes::Row::new(name).sub(sub).sticker(art).show(ui, k);
            }
        });
    });
}

/// A pack that has no link: what friends have of it, and what can be done.
fn this_pack(app: &App, ui: &mut egui::Ui, p: Page, pack: &PackDoc, busy: bool, todo: &mut Vec<Do>) {
    let k = p.k;
    let plan = app.plan_for(&pack.id);
    let have = plan.and_then(|p| match &p.state {
        PackState::Live { version } => Some(version.clone()),
        PackState::Modified { published, .. } => Some(published.clone()),
        _ => None,
    });
    let version = plan.and_then(|p| p.manifest.minecraft.as_ref()).map(|i| format!("Minecraft {}", i.minecraft_version));
    let name = pack_name(pack);
    panes::sec(ui, k, "This pack", "", |ui| {
        let line = match &have {
            Some(v) => format!("Friends have {v}"),
            None => "Friends don\u{2019}t have it yet".to_owned(),
        };
        let server = pack.config.server.as_deref().filter(|s| !s.is_empty()).map(|s| format!("joins {s}"));
        let sub = [Some(line), version, server].into_iter().flatten().collect::<Vec<_>>().join(" \u{b7} ");
        panes::Row::new(&name).sub(&sub).dot(if have.is_some() { MI } else { MUT }).show(ui, k);
        panes::bt(ui, k, |ui| {
            if waiting(app, &pack.id) {
                let look = if busy { Btn::Off } else { Btn::Line(CY) };
                if panes::btn(ui, k, look, "Publish").clicked() {
                    todo.push(Do::Publish(pack.id.clone()));
                }
            }
            // A linked pack comes from Prism: a zip would be undone by the next update.
            if !is_linked_pack(app, &pack.id) {
                let free = !busy && app.minecraft.pending.is_none() && !app.prism.picking();
                if panes::btn(ui, k, if free { Btn::Quiet } else { Btn::Off }, "Import a zip\u{2026}").clicked() {
                    todo.push(Do::Pick(Some(pack.id.clone())));
                }
            }
            if panes::btn(ui, k, if busy { Btn::Off } else { Btn::Quiet }, "Delete pack\u{2026}").clicked() {
                todo.push(Do::Prism(PrismDo::Delete(pack.id.clone())));
            }
        });
    });
}

fn failed(app: &App, ui: &mut egui::Ui, p: Page, pack: Option<&PackDoc>, why: &str, busy: bool, todo: &mut Vec<Do>) {
    let k = p.k;
    let Some(pack) = pack else { return };
    let free = !busy && !prism_page::is_looking(&app.prism, &pack.id);
    let tracks = Tracks::new(&[panes::Track::Fix(580.0), Fr(1.0)]).tight(&[Fr(1.0)]);
    panes::grid(ui, p, "failed", &tracks, &[Cell::full(), Cell::scroll()], |ui, column| {
        if column == 0 {
            Card::new("Can\u{2019}t read it", ER).art(Art::Sticker(Sticker::IglooAsleep)).show(ui, p, |ui| {
                panes::says(ui, k, "Prism couldn\u{2019}t be read.", why);
                panes::gap(ui, k, 16.0);
                if panes::cta(ui, k, Cta::Full, "Look again", free).clicked() {
                    todo.push(Do::Prism(PrismDo::Look(pack.id.clone())));
                }
                panes::bt(ui, k, |ui| {
                    if panes::btn(ui, k, if free && !app.prism.picking() { Btn::Quiet } else { Btn::Off }, "Link again\u{2026}").clicked() {
                        todo.push(Do::Prism(PrismDo::Pick(Some(pack.id.clone()))));
                    }
                    if panes::btn(ui, k, if free { Btn::Quiet } else { Btn::Off }, "Unlink").clicked() {
                        todo.push(Do::Prism(PrismDo::Unlink(pack.id.clone())));
                    }
                });
            });
        } else {
            this_pack(app, ui, p, pack, busy, todo);
        }
    });
}

fn colour(stands: Stands) -> egui::Color32 {
    match stands {
        Stands::Source => CY,
        Stands::Same => MI,
        Stands::Behind | Stands::Changing => AM,
        Stands::Out => MUT,
    }
}

/// The three stops and the three columns under them.
fn linked(app: &mut App, ui: &mut egui::Ui, p: Page, pack: &PackDoc, busy: bool, todo: &mut Vec<Do>) {
    let k = p.k;
    let id = pack.id.as_str();
    let Some(look) = prism_page::shown_look(&app.prism, id) else { return };
    let run = prism_page::running_now(app, id);
    let has_server = prism_page::server_for(app, id);
    let alive = app.mcserver.panel.alive();
    let online = app.mcserver.panel.online();
    let (stops, lit) = prism_page::stops(&look, has_server, alive, online.len(), run.as_ref());
    let pictures = [Sticker::IglooAwake, Sticker::SnowFort, Sticker::LongTable];
    let drawn: Vec<Stop<'_>> = stops
        .iter()
        .zip(pictures)
        .map(|(s, picture)| Stop { color: colour(s.stands), label: s.label, head: &s.head, line: &s.line, picture })
        .collect();
    panes::stops(ui, p, &drawn, &lit, |_, _| ());
    panes::gap(ui, k, if p.small { 14.0 } else { 26.0 });

    let looking = prism_page::is_looking(&app.prism, id);
    let view = side::View {
        id,
        look: &look,
        run: run.as_ref(),
        enabled: !busy && !looking && run.is_none(),
        busy,
        waiting: waiting(app, id),
        has_server,
        alive,
        online: &online,
        // Why this pack's update leaves the server out, when it does.
        friends_only: (!has_server).then(|| match app.prism.server_pack() {
            Some(other) => {
                let name = minecraft_page::packs(app).iter().find(|p| p.id == other).map(pack_name).unwrap_or_else(|| other.to_owned());
                format!("Friends only. Your server goes with {name}. To move it here, unlink that pack, then link this one again.")
            }
            None => "Friends only. To include your server, link this pack again.".to_owned(),
        }),
    };
    if looking {
        panes::say(ui, k, 14.0, TX, "Comparing with Prism\u{2026}");
    }
    let tracks = Tracks::new(&[Fr(1.7), Fr(0.9), Fr(0.9)]).wide(&[Fr(2.2), Fr(0.9), Fr(0.9)]).small(&[Fr(1.5), Fr(1.0)]).tight(&[Fr(1.0)]);
    panes::grid(ui, p, "cols", &tracks, &[Cell::scroll(), Cell::scroll(), Cell::scroll()], |ui, column| match column {
        0 => send::column(ui, p, &view, todo),
        1 => side::rest(app, ui, p, &view, todo),
        _ => side::this_update(app, ui, p, &view),
    });
}

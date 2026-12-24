//! The Minecraft page's pop-ups, one at a time: asking before an update,
//! picking from Prism, a zip being imported, the pack's details and the lists
//! behind "Everything else".

use banada_admin::{minecraft::ExportPreview, workspace::PackDoc};
use banada_ui::{
    human_size,
    panes::{self, Btn, Cta, AM, CY, ER, K, MI, MUT, TX},
    plural,
    sticker::Sticker,
};
use eframe::egui;

use super::{
    send::{self, dest},
    side::{Sheet, View},
};
use crate::{
    app::App,
    minecraft_page::{is_linked_pack, pack_name, Do},
    mods_page::Act,
    pages::packs::{buttons, not_now},
    prism_page::{self, PrismDo},
};

pub(super) fn draw(app: &mut App, ctx: &egui::Context, shown: Option<&PackDoc>, todo: &mut Vec<Do>) {
    // Deleting asks on every tab (`super::super::popups`).
    if app.confirm_delete.is_some() {
        return;
    }
    let k = panes::window_scale(ctx);
    if app.minecraft.asking.is_some() {
        ask_update(app, ctx, k, shown, todo);
    } else if app.minecraft.pending.is_some() {
        import(app, ctx, k, todo);
    } else if app.prism.picking() {
        picker(app, ctx, k, todo);
    } else if app.minecraft.editing.is_some() {
        details(app, ctx, k, todo);
    } else if app.minecraft.sheet.is_some() {
        sheet(app, ctx, k, shown, todo);
    }
}

/// "Update everyone?", before anything is touched.
fn ask_update(app: &mut App, ctx: &egui::Context, k: K, shown: Option<&PackDoc>, todo: &mut Vec<Do>) {
    let Some(id) = app.minecraft.asking.clone() else { return };
    let look = prism_page::shown_look(&app.prism, &id).filter(|_| shown.is_some_and(|p| p.id == id));
    // It may have changed since the button was pressed.
    let Some(look) = look.filter(|l| !l.in_step()) else {
        app.minecraft.asking = None;
        return;
    };
    let words = prism_page::send_words(&look);
    let ready = app.busy.is_none() && (!look.for_friends() || app.prism.typed.chosen(&look).is_ok());
    let alive = app.mcserver.panel.alive();
    let online = app.mcserver.panel.online();
    let mut answer = None;
    let closed = panes::ask(ctx, k, &format!("{words}?"), CY, false, |ui| {
        for line in prism_page::will_happen(&look, alive, &online) {
            panes::say(ui, k, 16.0, TX, &line);
            panes::gap(ui, k, 8.0);
        }
        if let Ok(chosen) = app.prism.typed.chosen(&look) {
            if look.for_friends() {
                panes::say(ui, k, 16.0, TX, &format!("Friends get version {}.", chosen.version));
            }
        }
        if let Some(line) = prism_page::safety_line(&look) {
            panes::fade(ui, k, line);
        }
        buttons(ui, k, |ui| {
            if not_now(ui, k) {
                answer = Some(false);
            }
            // Its own name: the button behind has the same words.
            if panes::cta(ui, k, Cta::Small, &format!("Yes, {}", words.to_lowercase()), ready).clicked() {
                answer = Some(true);
            }
        });
    });
    if answer == Some(true) {
        todo.push(Do::Prism(PrismDo::Sync(id)));
    }
    if answer.is_some() || closed {
        app.minecraft.asking = None;
    }
}

/// Choosing the Prism instance to link.
fn picker(app: &mut App, ctx: &egui::Context, k: K, todo: &mut Vec<Do>) {
    let busy = app.busy.is_some();
    let linking = app.prism.picker.as_ref().and_then(|p| p.pack.clone()).map(|id| {
        crate::minecraft_page::packs(app).iter().find(|p| p.id == id).map(pack_name).unwrap_or(id)
    });
    let Some(picker) = app.prism.picker.as_mut() else { return };
    let title = match &linking {
        Some(name) => format!("Link {name}"),
        None => "Pick from Prism".to_owned(),
    };
    let mut answer = None;
    let closed = panes::ask(ctx, k, &title, CY, false, |ui| {
        if picker.instances.is_empty() {
            panes::say(ui, k, 16.0, AM, "No Prism Launcher instances were found on this PC.");
        } else {
            panes::say(ui, k, 15.0, MUT, "Linking copies nothing yet: you see what would change first.");
            for i in 0..picker.instances.len() {
                let instance = &picker.instances[i];
                let row = panes::Row::new(&instance.name).sub(&instance.summary).sticker(Sticker::IglooAwake).on(picker.chosen == i);
                if row.show(ui, k).clicked() {
                    picker.chosen = i;
                    picker.name = instance.name.clone();
                }
            }
            if picker.pack.is_none() {
                panes::field(ui, k, "What friends call it", &mut picker.name, "");
            }
        }
        let ready = !busy && !picker.instances.is_empty() && !picker.name.trim().is_empty();
        let new = picker.pack.is_none();
        buttons(ui, k, |ui| {
            if new && panes::btn_big(ui, k, if busy { Btn::Off } else { Btn::Quiet }, "I have a zip instead").clicked() {
                answer = Some(PrismDo::ImportZip);
            }
            if not_now(ui, k) {
                answer = Some(PrismDo::CancelPick);
            }
            if panes::cta(ui, k, Cta::Small, "Link", ready).clicked() {
                answer = Some(PrismDo::Link);
            }
        });
    });
    if let Some(answer) = answer.or(closed.then_some(PrismDo::CancelPick)) {
        todo.push(Do::Prism(answer));
    }
}

/// A zip Prism exported, before it is imported and published.
fn import(app: &mut App, ctx: &egui::Context, k: K, todo: &mut Vec<Do>) {
    let busy = app.busy.is_some();
    let Some(pending) = app.minecraft.pending.as_mut() else { return };
    let title = match &pending.into {
        Some(_) => "A newer export",
        None => "A new Minecraft pack",
    };
    let mut answer = None;
    let closed = panes::ask(ctx, k, title, CY, true, |ui| {
        let p = &pending.preview;
        panes::say(ui, k, 13.5, MUT, &pending.zip.display().to_string());
        if let Some(id) = &pending.into {
            panes::say(ui, k, 15.0, TX, &format!("It goes into {id}."));
        }
        match &p.info {
            Ok(info) => panes::say(ui, k, 16.0, TX, &info.summary()),
            Err(why) => panes::say(ui, k, 16.0, ER, &format!("This isn't a Prism instance export: {why}.")),
        };
        panes::gap(ui, k, 12.0);
        panes::split(ui, k, 2, 36.0, |ui, side| {
            if side == 0 {
                let head = format!("Ships {} \u{b7} {}", plural(p.ships.len(), "file"), human_size(p.total_bytes()));
                panes::sec(ui, k, &head, "", |ui| {
                    for (group, n) in ExportPreview::groups(p.ships.keys()) {
                        panes::Row::new(&group).plain().thin().value(&n.to_string(), MI).show(ui, k);
                    }
                });
            } else {
                panes::sec(ui, k, &format!("Never ships {}", plural(p.never.len(), "file")), "", |ui| {
                    panes::note(ui, k, "Worlds and their backups, screenshots, logs, crash reports, Distant Horizons data and map/waypoint data stay with each player.");
                    for (group, n) in ExportPreview::groups(p.never.iter()) {
                        panes::Row::new(&group).plain().thin().value(&n.to_string(), AM).show(ui, k);
                    }
                    for (path, why) in p.ignored.iter().take(10) {
                        panes::fade(ui, k, &format!("Left out: {path} ({why})"));
                    }
                });
            }
        });
        if pending.into.is_none() {
            panes::field(ui, k, "What friends call it", &mut pending.name, "");
        }
        panes::field(ui, k, "What\u{2019}s new (friends see this with the update)", &mut pending.notes, "Like: added Create");
        let ok = p.check().is_ok() && (pending.into.is_some() || !pending.name.trim().is_empty());
        buttons(ui, k, |ui| {
            if not_now(ui, k) {
                answer = Some(Do::CancelImport);
            }
            // Importing also publishes: friends get it straight away.
            if panes::cta(ui, k, Cta::Small, "Import and publish", ok && !busy).clicked() {
                answer = Some(Do::Import);
            }
        });
    });
    todo.extend(answer.or(closed.then_some(Do::CancelImport)));
}

/// The pack's name, description, server, author and version.
fn details(app: &mut App, ctx: &egui::Context, k: K, todo: &mut Vec<Do>) {
    let busy = app.busy.is_some();
    let Some(id) = app.minecraft.editing.as_ref().map(|f| f.id.clone()) else { return };
    let linked = is_linked_pack(app, &id);
    let free = app.minecraft.pending.is_none() && !app.prism.picking();
    let Some(form) = app.minecraft.editing.as_mut() else { return };
    let mut answer = Vec::new();
    let mut away = false;
    let closed = panes::ask(ctx, k, "About this pack", CY, false, |ui| {
        panes::field(ui, k, "Name", &mut form.name, "");
        panes::field(ui, k, "What it is", &mut form.description, "");
        panes::field(ui, k, "Server it joins (optional)", &mut form.server, "play.example.com");
        panes::split(ui, k, 2, 16.0, |ui, i| {
            if i == 0 {
                panes::field(ui, k, "Version", &mut form.version, "Like 2.0");
            } else {
                panes::field(ui, k, "By (optional)", &mut form.author, "");
            }
        });
        panes::field(ui, k, "What\u{2019}s new (optional)", &mut form.notes, "Like: new server address");
        let server = form.server.trim();
        let server_ok = server.is_empty() || banada_admin::is_server_address(server);
        if !server_ok {
            panes::say(ui, k, 14.0, ER, "A server looks like play.example.com or play.example.com:25565.");
        }
        let version = form.new_version();
        if let Err(why) = &version {
            panes::say(ui, k, 14.0, ER, why);
        }
        panes::fade(ui, k, "Friends join the server when they press Play. Saving publishes the change to friends.");
        if form.linked {
            panes::fade(ui, k, "Prism gets the version and author too. To send new mods under a new version, set it under This update instead.");
        }
        panes::bt(ui, k, |ui| {
            let quiet = |on: bool| if on { Btn::Quiet } else { Btn::Off };
            if linked {
                if panes::btn(ui, k, quiet(!busy), "Unlink from Prism").clicked() {
                    answer.push(Do::Prism(PrismDo::Unlink(id.clone())));
                    away = true;
                }
            } else {
                if panes::btn(ui, k, quiet(!busy && free), "Import a zip\u{2026}").clicked() {
                    answer.push(Do::Pick(Some(id.clone())));
                    away = true;
                }
                if panes::btn(ui, k, quiet(!busy && free), "Link to Prism\u{2026}").clicked() {
                    answer.push(Do::Prism(PrismDo::Pick(Some(id.clone()))));
                    away = true;
                }
            }
            if panes::btn(ui, k, if busy { Btn::Off } else { Btn::Line(ER) }, "Delete this pack\u{2026}").clicked() {
                answer.push(Do::Mods(Act::AskDelete(crate::mods_page::DeleteTarget::Pack(banada_admin::MINECRAFT_FOLDER.into(), id.clone()))));
                away = true;
            }
        });
        let ready = server_ok && version.is_ok() && !form.name.trim().is_empty() && !busy;
        buttons(ui, k, |ui| {
            if not_now(ui, k) {
                answer.push(Do::CancelEdit);
            }
            if panes::cta(ui, k, Cta::Small, "Save and send", ready).clicked() {
                answer.push(Do::SaveDetails);
            }
        });
    });
    if away || (closed && answer.is_empty()) {
        answer.push(Do::CancelEdit);
    }
    todo.extend(answer);
}

/// One of the lists behind "Everything else".
fn sheet(app: &mut App, ctx: &egui::Context, k: K, shown: Option<&PackDoc>, todo: &mut Vec<Do>) {
    let Some(which) = app.minecraft.sheet else { return };
    let found = shown.and_then(|p| Some((p, prism_page::shown_look(&app.prism, &p.id)?)));
    let Some((pack, look)) = found else {
        app.minecraft.sheet = None;
        return;
    };
    let id = pack.id.as_str();
    let busy = app.busy.is_some();
    let looking = prism_page::is_looking(&app.prism, id);
    let view = View {
        id,
        look: &look,
        run: None,
        enabled: !busy && !looking && !app.prism.updating(id),
        busy,
        waiting: false,
        has_server: prism_page::server_for(app, id),
        alive: false,
        online: &[],
        friends_only: None,
    };
    let title = match which {
        Sheet::Files => "Quests, menus and settings",
        Sheet::Differ => "Different on the server",
        Sheet::Stops => "Will stop shipping",
        Sheet::Drift => "Changed on the server",
        Sheet::Mods => "Where each mod goes",
        Sheet::Link => "Linked to Prism",
    };
    let name = pack_name(pack);
    let mut close = false;
    let filter = &mut app.prism.filter;
    let closed = panes::ask(ctx, k, title, CY, true, |ui| {
        match which {
            Sheet::Files => send::files(ui, k, &view),
            Sheet::Differ => {
                panes::note(ui, k, "The server's settings count when you play there. Nothing is copied.");
                send::file_list(ui, k, &look.settings_differ, 60);
            }
            Sheet::Stops => {
                panes::note(ui, k, "Friends have these now, but you unticked them in Prism's export list (.packignore).");
                for file in look.stops.iter().take(30) {
                    panes::Row::new(file).plain().thin().show_with(ui, k, |ui| {
                        let how = if view.enabled { Btn::Quiet } else { Btn::Off };
                        if panes::button(ui, k, how, panes::Size::Usual, "Keep", &format!("Keep {file}")).clicked() {
                            todo.push(Do::Prism(PrismDo::Keep(id.to_owned(), vec![file.clone()])));
                        }
                    });
                }
                if look.stops.len() > 30 {
                    panes::fade(ui, k, &format!("and {} more", look.stops.len() - 30));
                }
            }
            Sheet::Drift => {
                panes::note(ui, k, "These stay as they are unless you choose Prism's.");
                for d in &look.drift {
                    let server = d.server.as_deref().unwrap_or("not there");
                    let sub = format!("Prism {} \u{b7} server {server}", d.prism);
                    panes::Row::new(&d.name).sub(&sub).dot(AM).show_with(ui, k, |ui| {
                        let how = if view.enabled { Btn::Quiet } else { Btn::Off };
                        if panes::button(ui, k, how, panes::Size::Usual, "Use Prism\u{2019}s", &format!("Use Prism's {}", d.name)).clicked() {
                            todo.push(Do::Prism(PrismDo::UsePrisms(id.to_owned(), d.key.clone())));
                        }
                    });
                }
            }
            Sheet::Mods => {
                panes::note(ui, k, "Taking the server off a mod leaves the server's own copy where it is.");
                panes::gap(ui, k, 8.0);
                panes::srch(ui, k, filter, "Find a mod", |_| ());
                let find = filter.trim().to_lowercase();
                let found: Vec<_> = look.choices.iter().filter(|m| m.name.to_lowercase().contains(&find)).collect();
                if found.is_empty() {
                    panes::note(ui, k, "No mod is called that.");
                }
                // Only what is in sight is drawn: a pack has hundreds.
                // Never higher than the pop-up has room for, or both would scroll.
                let high = k.l(520.0).min(ui.ctx().content_rect().height() - k.l(340.0));
                egui::ScrollArea::vertical().id_salt(("every-mod", id)).max_height(high).show(ui, |ui| {
                    for m in found {
                        let version = m.version.clone().unwrap_or_default();
                        panes::Row::new(&m.name).sub(&version).thin().show_with(ui, k, |ui| {
                            dest(ui, k, &view, &m.name, &m.key, m.dest, m.options, todo);
                        });
                    }
                });
            }
            Sheet::Link => {
                let loader = look.info.loader.clone().unwrap_or_default();
                let sub = format!("Minecraft {} {loader}", look.info.minecraft_version);
                panes::Row::new(&look.instance_name).sub(&sub).sticker(Sticker::IglooAwake).show(ui, k);
                panes::note(ui, k, &format!("{name} is linked to {}.", look.instance_name));
                panes::bt(ui, k, |ui| {
                    let quiet = |on: bool| if on { Btn::Quiet } else { Btn::Off };
                    if panes::btn(ui, k, quiet(view.enabled), "Link again\u{2026}").clicked() {
                        todo.push(Do::Prism(PrismDo::Pick(Some(id.to_owned()))));
                        close = true;
                    }
                    if panes::btn(ui, k, quiet(view.enabled), "Unlink").clicked() {
                        todo.push(Do::Prism(PrismDo::Unlink(id.to_owned())));
                        close = true;
                    }
                    if panes::btn(ui, k, quiet(!busy), "Delete pack\u{2026}").clicked() {
                        todo.push(Do::Prism(PrismDo::Delete(id.to_owned())));
                        close = true;
                    }
                });
            }
        }
        buttons(ui, k, |ui| {
            if panes::btn_big(ui, k, Btn::Quiet, "Close").clicked() {
                close = true;
            }
        });
    });
    if close || closed {
        app.minecraft.sheet = None;
    }
}

//! The Usage page: which friends use Banada and what they fetched, read from
//! the usage log the server writes (`usage\` beside `site\`). Because it
//! reads the files, it also shows what a separately running server logged.

use banada_admin::{
    access::Access,
    inbox::{self, Report},
    usage::{self, Friend},
};
use banada_ui as kit;
use eframe::egui::{self, Align, Layout, Margin, RichText};

use crate::{
    app::{chrome, App, Screen},
    theme::*,
};

pub fn draw(app: &mut App, ui: &mut egui::Ui) {
    chrome(ui, app, Screen::Usage);
    // Loaded when the page opens and on Refresh; a handful of small files.
    if app.usage.is_none() {
        let (friends, reports, access) = match &app.ws {
            Some(ws) => {
                let dir = usage::dir_for_site(&ws.site());
                (usage::summarize(&dir), inbox::reports(&dir), Access::read(&dir))
            }
            None => (Vec::new(), Vec::new(), Ok(Access::default())),
        };
        app.usage = Some(friends);
        app.reports = reports;
        app.access = access;
    }
    let mut refresh = false;
    // "Clear log" pressed, and the confirmation's answer.
    let mut ask_clear = false;
    let mut clear: Option<bool> = None;
    let confirm_clear = app.confirm_clear;
    // (install id, name) when "Save name" is pressed.
    let mut rename: Option<(String, String)> = None;
    let friends: &[Friend] = app.usage.as_deref().unwrap_or(&[]);
    let reports: &[Report] = &app.reports;
    let names = &mut app.usage_names;
    let mut copy: Option<String> = None;
    let mut copy_id: Option<String> = None;
    // Access control changes, applied after drawing.
    let mut turn_on: Option<bool> = None;
    let mut approve: Option<(String, bool)> = None;
    // Shown as closed with nobody approved when the file couldn't be read,
    // which is also how the server treats it.
    let closed = Access { on: true, ..Access::default() };
    let (access, access_error) = match &app.access {
        Ok(a) => (a, None),
        Err(e) => (&closed, Some(e.as_str())),
    };
    let code = &mut app.approve_code;
    // A friend picked on the Health page: opened and scrolled to, once.
    let focus = app.usage_focus.take();

    egui::CentralPanel::default()
        .frame(egui::Frame::new().fill(BG).inner_margin(Margin { left: 32, right: 32, top: 28, bottom: 16 }))
        .show(ui, |ui| {
            egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                ui.set_max_width(ui.available_width().min(900.0));
                ui.horizontal(|ui| {
                    kit::heading(ui, "Usage");
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        refresh = outline_button(ui, "Refresh", true);
                        ask_clear = outline_button(ui, "Clear log", !confirm_clear);
                    });
                });
                ui.label(
                    RichText::new(
                        "Who has used Banada, from where, and what they did. Each friend's app keeps one random ID \
                         for good, so each card below is one install: name it once and it stays theirs.",
                    )
                    .color(DESC),
                );
                if confirm_clear {
                    ui.add_space(12.0);
                    kit::card(ui, |ui| {
                        ui.label(RichText::new("Clear the usage log?").font(bold(16.0)).color(TEXT));
                        ui.label(
                            RichText::new(
                                "Every visit, download and outcome below is cleared, and the list starts again \
                                 from the next request. Friends' names, approved PCs and reports stay. A copy of \
                                 the old log is kept in a cleared-<date> folder inside usage\\.",
                            )
                            .color(DESC),
                        );
                        ui.add_space(8.0);
                        ui.horizontal(|ui| {
                            if outline_button(ui, "Clear it", true) {
                                clear = Some(true);
                            }
                            if outline_button(ui, "Cancel", true) {
                                clear = Some(false);
                            }
                        });
                    });
                }
                ui.add_space(20.0);
                turn_on = access_card(ui, access, access_error, friends, code, &mut approve);
                ui.add_space(20.0);
                if !reports.is_empty() {
                    ui.label(RichText::new("Reports").font(bold(16.0)));
                    ui.label(RichText::new("Sent with \"Send to\" in a friend's Settings, newest first.").color(DESC));
                    ui.add_space(8.0);
                    let now = usage::now_secs();
                    for (n, r) in reports.iter().take(20).enumerate() {
                        let who = r
                            .id
                            .as_ref()
                            .map(|id| {
                                friends
                                    .iter()
                                    .find(|f| f.id.as_deref() == Some(id.as_str()))
                                    .map_or_else(|| format!("unnamed friend ({})", &id[..8.min(id.len())]), Friend::label)
                            })
                            .unwrap_or_else(|| "someone who doesn't send an ID".to_owned());
                        kit::card(ui, |ui| {
                            ui.horizontal(|ui| {
                                ui.label(RichText::new(&who).font(bold(14.0)));
                                ui.label(RichText::new(usage::format_ago(r.t, now)).color(DESC));
                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    if outline_button(ui, "Copy", true) {
                                        copy = Some(format!("{}\n\n{}", r.note.as_deref().unwrap_or(""), r.text));
                                    }
                                });
                            });
                            if let Some(note) = &r.note {
                                ui.label(RichText::new(format!("\u{201c}{note}\u{201d}")).color(TEXT));
                            }
                            egui::CollapsingHeader::new(RichText::new("Diagnostics").color(DESC))
                                .id_salt(("report", n, r.t))
                                .show(ui, |ui| {
                                    ui.label(RichText::new(&r.text).font(mono(12.0)).color(DESC));
                                });
                        });
                        ui.add_space(8.0);
                    }
                    ui.add_space(12.0);
                }
                if friends.is_empty() {
                    ui.label(RichText::new("Nobody yet. Friends show up here once they open Banada.").color(MUTED));
                }
                for f in friends {
                    let focused = focus.is_some() && f.id == focus;
                    if let Some(r) = friend_card(ui, f, names, focused, &mut copy_id, access, &mut approve) {
                        rename = Some(r);
                    }
                    ui.add_space(12.0);
                }
            });
        });

    if let (Some((id, name)), Some(ws)) = (rename, &app.ws) {
        match usage::set_label(&usage::dir_for_site(&ws.site()), &id, &name) {
            Ok(()) => {
                app.usage_names.remove(&id);
                refresh = true;
            }
            Err(e) => app.status = Some((format!("Couldn't save that name: {e}"), true)),
        }
    }
    if ask_clear {
        app.confirm_clear = true;
    }
    if let Some(yes) = clear {
        app.confirm_clear = false;
        if let (true, Some(ws)) = (yes, &app.ws) {
            match usage::clear(&usage::dir_for_site(&ws.site()), usage::now_secs()) {
                Ok((_, 0)) => app.status = Some(("The usage log was already empty.".to_owned(), false)),
                Ok((backup, _)) => {
                    let name = backup.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                    app.status = Some((format!("Cleared the usage log. A copy is in usage\\{name}."), false));
                    refresh = true;
                }
                Err(e) => app.status = Some((format!("Couldn't clear the usage log: {e}"), true)),
            }
        }
    }
    if turn_on.is_some() || approve.is_some() {
        if let Some(ws) = &app.ws {
            let dir = usage::dir_for_site(&ws.site());
            // Start from the file, so a change made elsewhere isn't lost, and
            // never write over a file that couldn't be read: that would lose
            // the approved list.
            let result = Access::read(&dir).map_err(std::io::Error::other).and_then(|mut access| {
                if let Some(on) = turn_on {
                    access.on = on;
                }
                if let Some((id, yes)) = &approve {
                    access.set_approved(id, *yes)?;
                }
                access.save(&dir)
            });
            if result.is_ok() && approve.as_ref().is_some_and(|(id, _)| *id == app.approve_code.trim().to_ascii_lowercase()) {
                app.approve_code.clear();
            }
            match result {
                Ok(()) => {
                    app.status = Some((
                        match (turn_on, &approve) {
                            (Some(true), _) => "Access control is on: only approved PCs get packs now.".to_owned(),
                            (Some(false), _) => "Access control is off: anyone with the address can get packs.".to_owned(),
                            (None, Some((_, true))) => "Approved. That PC gets packs from its next check.".to_owned(),
                            (None, _) => "Approval removed.".to_owned(),
                        },
                        false,
                    ));
                    refresh = true;
                }
                Err(e) => app.status = Some((format!("Couldn't save who may get packs: {e}"), true)),
            }
        }
    }
    if let Some(text) = copy {
        ui.ctx().copy_text(text);
        app.status = Some(("Copied the report.".to_owned(), false));
    }
    if let Some(id) = copy_id {
        ui.ctx().copy_text(id);
        app.status = Some(("Copied the ID.".to_owned(), false));
    }
    if refresh {
        app.usage = None;
    }
}

/// Access control: on or off, and what it means, plus a field to approve a
/// code a friend sent. Returns the new setting when a button was pressed.
fn access_card(
    ui: &mut egui::Ui,
    access: &Access,
    error: Option<&str>,
    friends: &[Friend],
    code: &mut String,
    approve: &mut Option<(String, bool)>,
) -> Option<bool> {
    let mut pressed = None;
    kit::card(ui, |ui| {
        if let Some(e) = error {
            ui.label(RichText::new(format!("Can't change who gets packs: {e}. The server keeps everyone out until it is fixed.")).color(RED));
            return;
        }
        let waiting = friends.iter().filter(|f| f.id.as_deref().is_some_and(|id| !access.is_approved(id)) && f.refused.is_some()).count();
        let ((), button) = kit::split_row(
            ui,
            |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.label(RichText::new("Who can get packs").font(bold(16.0)).color(TEXT));
                    if access.on {
                        kit::badge(ui, "approved PCs only", kit::Tone::Ok);
                    } else {
                        kit::badge(ui, "anyone with the address", kit::Tone::Warn);
                    }
                });
            },
            |ui| outline_button(ui, if access.on { "Turn off" } else { "Turn on" }, true),
        );
        if button {
            pressed = Some(!access.on);
        }
        let text = if access.on {
            format!(
                "Only the PCs approved below get the pack list and pack files. Installing and updating Banada \
                 itself stays open to everyone. {} approved{}.",
                plural(access.ids.len(), "PC"),
                if waiting > 0 { format!(", {} waiting (refused the pack list)", plural(waiting, "PC")) } else { String::new() }
            )
        } else {
            "Anyone who knows the site's address can list and download every pack. Approve your friends' PCs \
             below first, then turn this on. A new friend's PC shows up here once they open Banada; approve \
             it and it gets packs from its next check."
                .to_owned()
        };
        ui.label(RichText::new(text).color(DESC));
        if !access.on && access.ids.is_empty() {
            ui.label(RichText::new("Nobody is approved yet: turning it on now would lock everyone out.").color(AMBER));
        }
        ui.add_space(8.0);
        // A friend's code from their Settings ("This PC's code").
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let id = code.trim().to_ascii_lowercase();
            let valid = banada_core::identity::is_valid_install_id(&id);
            if outline_button(ui, "Approve code", valid) {
                *approve = Some((id, true));
            }
            text_field_hint(ui, code, true, "Paste a PC's code from a friend's Settings");
        });
    });
    pressed
}

/// A friend's profile: who (name, the full install id), from where (every
/// address it came from), and what they did (visit by visit).
fn friend_card(
    ui: &mut egui::Ui,
    f: &Friend,
    names: &mut std::collections::BTreeMap<String, String>,
    focus: bool,
    copy: &mut Option<String>,
    access: &Access,
    approve: &mut Option<(String, bool)>,
) -> Option<(String, String)> {
    let mut rename = None;
    let now = usage::now_secs();
    let card = kit::card(ui, |ui| {
        let ((), copy_id) = kit::split_row(
            ui,
            |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.label(RichText::new(f.label()).font(bold(17.0)).color(TEXT));
                    if let Some(v) = &f.version {
                        kit::badge(ui, &format!("v{v}"), kit::Tone::Neutral);
                    }
                    if let Some(id) = &f.id {
                        if access.is_approved(id) {
                            kit::badge(ui, "approved", kit::Tone::Ok);
                        } else if access.on {
                            kit::badge(ui, "not approved", kit::Tone::Error);
                        }
                    }
                });
                if let Some(id) = &f.id {
                    ui.label(RichText::new(format!("ID {id}")).font(mono(12.0)).color(MUTED));
                }
            },
            |ui| f.id.is_some() && kit::small_button(ui, "Copy ID", true),
        );
        if copy_id {
            *copy = f.id.clone();
        }
        if let Some(t) = f.refused.filter(|_| f.id.as_deref().is_some_and(|id| !access.is_approved(id))) {
            ui.label(RichText::new(format!("Refused the pack list {}: approve this PC to let it in.", usage::format_ago(t, now))).color(AMBER));
        }
        ui.label(
            RichText::new(format!(
                "First seen {} · last seen {} · opened or checked {} times · downloaded {}",
                usage::format_ago(f.first_seen, now),
                usage::format_ago(f.last_seen, now),
                f.checks,
                usage::human_bytes(f.bytes)
            ))
            .color(DESC),
        );

        ui.add_space(6.0);
        kit::mono_label(ui, &format!("Addresses · {}", f.places.len()), 11.0, kit::CYAN, 0.2);
        if f.places.is_empty() {
            ui.label(RichText::new("None logged yet: addresses are logged from admin 0.8.0 on.").color(MUTED));
        }
        for place in f.places.iter().take(8) {
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new(&place.ip).font(mono(13.0)).color(TEXT));
                if let Some(c) = &place.country {
                    kit::badge(ui, c, kit::Tone::Neutral);
                }
                ui.label(
                    RichText::new(format!(
                        "last seen {} · first seen {} · {}",
                        usage::format_ago(place.last_seen, now),
                        usage::format_ago(place.first_seen, now),
                        plural(place.requests as usize, "request")
                    ))
                    .color(DESC),
                );
            });
        }

        // What the app said happened: the real answer to "did it install?".
        if !f.outcomes.is_empty() {
            ui.add_space(6.0);
            kit::mono_label(ui, "Did", 11.0, kit::CYAN, 0.2);
            for (t, pack, o) in f.outcomes.iter().take(6) {
                let color = if o.ok { GREEN } else { RED };
                ui.label(RichText::new(format!("{} · {}", usage::outcome_line(pack, o), usage::format_ago(*t, now))).color(color));
            }
        }

        if !f.visits.is_empty() {
            ui.add_space(4.0);
            egui::CollapsingHeader::new(RichText::new(format!("Visits ({})", f.visits.len())).color(DESC))
                .id_salt(("visits", f.id.as_deref().unwrap_or(""), f.first_seen))
                .default_open(focus)
                .show(ui, |ui| {
                    for v in &f.visits {
                        ui.label(RichText::new(visit_line(v, now)).color(DESC));
                        for did in &v.did {
                            ui.label(RichText::new(format!("    {did}")).color(TEXT));
                        }
                    }
                });
        }
        // Only "when": the app loads every pack's list each time it opens, so a
        // count here would count app opens, not installs.
        if !f.packs.is_empty() || !f.app_downloads.is_empty() {
            egui::CollapsingHeader::new(RichText::new("Packs and app files").color(DESC))
                .id_salt(("packs", f.id.as_deref().unwrap_or(""), f.first_seen))
                .show(ui, |ui| {
                    for (pack, last) in &f.packs {
                        ui.label(RichText::new(format!("{pack}: last looked at {}", usage::format_ago(*last, now))).color(DESC));
                    }
                    for (file, n) in &f.app_downloads {
                        ui.label(RichText::new(format!("App file {file}: {n} times")).color(DESC));
                    }
                });
        }
        // Only apps that sent an id can be named.
        if let Some(id) = &f.id {
            ui.add_space(8.0);
            // Button first (right to left) so the field takes the rest of the row.
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let text = names.entry(id.clone()).or_insert_with(|| f.name.clone().unwrap_or_default());
                let approved = access.is_approved(id);
                if outline_button(ui, if approved { "Remove approval" } else { "Approve" }, true) {
                    *approve = Some((id.clone(), !approved));
                }
                if outline_button(ui, "Save name", true) {
                    rename = Some((id.clone(), text.clone()));
                }
                text_field_hint(ui, text, true, "Whose is this? e.g. Alex");
            });
        }
    });
    if focus {
        card.response.scroll_to_me(Some(Align::Min));
    }
    rename
}

/// "3 h ago for 40 min · 203.0.113.7 (CA) · 0.7.0 · 4 checks · 12.0 MB".
fn visit_line(v: &usage::Visit, now: u64) -> String {
    let mut parts = vec![usage::format_ago(v.start, now)];
    let minutes = v.end.saturating_sub(v.start) / 60;
    if minutes > 0 {
        parts[0].push_str(&format!(" for {minutes} min"));
    }
    if let Some(ip) = &v.ip {
        parts.push(match &v.country {
            Some(c) => format!("{ip} ({c})"),
            None => ip.clone(),
        });
    }
    if let Some(version) = &v.version {
        parts.push(version.clone());
    }
    if v.checks > 0 {
        parts.push(plural(v.checks as usize, "check"));
    }
    if v.bytes > 0 {
        parts.push(usage::human_bytes(v.bytes));
    }
    parts.join(" · ")
}

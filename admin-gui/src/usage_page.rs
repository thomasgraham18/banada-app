//! The Usage page: which friends use Banada and what they fetched, read from
//! the usage log the server writes (`usage\` beside `site\`). Because it
//! reads the files, it also shows what a separately running server logged.

use banada_admin::{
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
        let (friends, reports) = match &app.ws {
            Some(ws) => {
                let dir = usage::dir_for_site(&ws.site());
                (usage::summarize(&dir), inbox::reports(&dir))
            }
            None => (Vec::new(), Vec::new()),
        };
        app.usage = Some(friends);
        app.reports = reports;
    }
    let mut refresh = false;
    // (install id, name) when "Save name" is pressed.
    let mut rename: Option<(String, String)> = None;
    let friends: &[Friend] = app.usage.as_deref().unwrap_or(&[]);
    let reports: &[Report] = &app.reports;
    let names = &mut app.usage_names;
    let mut copy: Option<String> = None;
    let mut copy_id: Option<String> = None;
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
                    });
                });
                ui.label(
                    RichText::new(
                        "Who has used Banada, from where, and what they did. Each friend's app keeps one random ID \
                         for good, so each card below is one install: name it once and it stays theirs.",
                    )
                    .color(DESC),
                );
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
                    if let Some(r) = friend_card(ui, f, names, focused, &mut copy_id) {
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

/// A friend's profile: who (name, the full install id), from where (every
/// address it came from), and what they did (visit by visit).
fn friend_card(
    ui: &mut egui::Ui,
    f: &Friend,
    names: &mut std::collections::BTreeMap<String, String>,
    focus: bool,
    copy: &mut Option<String>,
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

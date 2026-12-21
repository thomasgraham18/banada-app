//! The Usage page: which friends use Banada and what they fetched, read from
//! the usage log the server writes (`usage\` beside `site\`). Because it
//! reads the files, it also shows what a separately running server logged.

use banada_admin::{
    access::Access,
    usage::{self, Friend},
};
use banada_core::buddy::{pick_key, Buddy, Glow, Picks, Species, Temper};
use banada_ui::{
    self as kit,
    buddy::{paint_buddy, Dressed},
    sprite::Pose,
};
use eframe::egui::{self, vec2, Align, Layout, Margin, RichText, Sense};

use crate::{
    app::{chrome, App, Screen},
    theme::*,
};

pub fn draw(app: &mut App, ui: &mut egui::Ui) {
    chrome(ui, app, Screen::Usage);
    // Loaded when the page opens and on Refresh; a handful of small files.
    if app.usage.is_none() {
        let (friends, access) = match &app.ws {
            Some(ws) => {
                let dir = usage::dir_for_site(&ws.site());
                (usage::summarize(&dir), Access::read(&dir))
            }
            None => (Vec::new(), Ok(Access::default())),
        };
        app.usage = Some(friends);
        app.access = access;
    }
    if app.site.is_none() {
        app.site = Some(crate::server_page::SiteUi::load(app));
    }
    let picks = app.site.as_ref().map(|s| s.saved.buddies.clone()).unwrap_or_default();
    // (install id, the buddy or its own again) once a pick is confirmed.
    let mut pick: Option<(String, Option<Buddy>)> = None;
    let can_send = app.busy.is_none();
    let mut refresh = false;
    // "Clear log" pressed, and the confirmation's answer.
    let mut ask_clear = false;
    let mut clear: Option<bool> = None;
    let confirm_clear = app.confirm_clear;
    // (install id, name) when "Save name" is pressed.
    let mut rename: Option<(String, String)> = None;
    let friends: &[Friend] = app.usage.as_deref().unwrap_or(&[]);
    let names = &mut app.usage_names;
    let picking = &mut app.buddy_pick;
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
            egui::ScrollArea::vertical().id_salt("usage").auto_shrink([false, false]).show(ui, |ui| {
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
                        "Who has used Banada, and what they did. Each friend's app keeps one random ID \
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
                                "Every visit, download and outcome below is cleared (failed installs leave the \
                                 Inbox too), and the list starts again from the next request. Friends' names, \
                                 approved PCs and reports stay. A copy of \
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
                if friends.is_empty() {
                    ui.label(RichText::new("Nobody yet. Friends show up here once they open Banada.").color(MUTED));
                }
                for f in friends {
                    let focused = focus.is_some() && f.id == focus;
                    let buddy = |ui: &mut egui::Ui| {
                        if let Some(id) = &f.id {
                            if let Some(chosen) = buddy_row(ui, id, &picks, picking, can_send) {
                                pick = Some((id.clone(), chosen));
                            }
                        }
                    };
                    if let Some(r) = friend_card(ui, f, names, focused, &mut copy_id, access, &mut approve, buddy) {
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
    if let Some((id, chosen)) = pick {
        app.buddy_pick = None;
        crate::server_page::pick_buddy(app, &id, chosen);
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
        let row = egui::vec2(ui.available_width(), 38.0);
        ui.allocate_ui_with_layout(row, Layout::right_to_left(Align::Center), |ui| {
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

/// A friend's profile: who (name, the full install id), what they did (visit
/// by visit), and, folded away, the addresses they came from.
/// A friend's buddy, and the form to pick one by hand. `Some` once a choice
/// is sent: the buddy, or `None` for the one their id gives them.
fn buddy_row(
    ui: &mut egui::Ui,
    id: &str,
    picks: &Picks,
    picking: &mut Option<(String, Buddy)>,
    can_send: bool,
) -> Option<Option<Buddy>> {
    let picked = picks.get(&pick_key(id)).copied();
    let now = picked.unwrap_or_else(|| Buddy::of(id));
    let mut chosen = None;
    let open = picking.as_ref().is_some_and(|(who, _)| who == id);
    let shown = picking.as_ref().filter(|_| open).map_or(now, |(_, b)| *b);
    ui.add_space(8.0);
    let ((), toggle) = kit::split_row(
        ui,
        |ui| {
            ui.horizontal(|ui| {
                let (rect, _) = ui.allocate_exact_size(vec2(52.0, 52.0), Sense::hover());
                paint_buddy(ui.painter(), &Dressed::plain(shown), rect.center_bottom() - vec2(0.0, 2.0), 44.0, Pose::default(), 0.0);
                ui.add_space(8.0);
                ui.vertical(|ui| {
                    ui.add_space(6.0);
                    let aurora = if shown.aurora { " · aurora" } else { "" };
                    ui.label(
                        RichText::new(format!(
                            "{} · {} and {} · {}{aurora}",
                            shown.species.label(),
                            shown.glow.word(),
                            shown.accent.word(),
                            shown.temper.word()
                        ))
                        .color(TEXT),
                    );
                    ui.label(RichText::new(if picked.is_some() { "Buddy, picked by you" } else { "Buddy, from their ID" }).color(MUTED));
                });
            });
        },
        |ui| kit::small_button(ui, if open { "Cancel" } else { "Pick a buddy" }, true),
    );
    if toggle {
        *picking = (!open).then(|| (id.to_owned(), now));
        return None;
    }
    let (_, b) = picking.as_mut().filter(|_| open)?;
    ui.add_space(6.0);
    ui.horizontal_wrapped(|ui| {
        choice(ui, (id, "species"), &mut b.species, Species::ALL, Species::label);
        choice(ui, (id, "glow"), &mut b.glow, Glow::ALL, |g| g.label());
        choice(ui, (id, "accent"), &mut b.accent, Glow::ALL, |g| g.label());
        choice(ui, (id, "temper"), &mut b.temper, Temper::ALL, Temper::label);
        ui.checkbox(&mut b.aurora, "Aurora");
    });
    ui.add_space(6.0);
    ui.horizontal(|ui| {
        if outline_button(ui, "Send this buddy", can_send && *b != now) {
            chosen = Some(Some(*b));
        }
        if picked.is_some() && outline_button(ui, "Back to their own", can_send) {
            chosen = Some(None);
        }
        ui.label(RichText::new("Goes out with the pack list. Its name, days and hats stay.").color(MUTED));
    });
    chosen
}

fn choice<T: Copy + PartialEq>(ui: &mut egui::Ui, salt: (&str, &str), value: &mut T, all: &[T], label: impl Fn(T) -> &'static str) {
    egui::ComboBox::from_id_salt(salt).width(130.0).selected_text(label(*value)).show_ui(ui, |ui| {
        for option in all {
            ui.selectable_value(value, *option, label(*option));
        }
    });
}

#[allow(clippy::too_many_arguments)]
fn friend_card(
    ui: &mut egui::Ui,
    f: &Friend,
    names: &mut std::collections::BTreeMap<String, String>,
    focus: bool,
    copy: &mut Option<String>,
    access: &Access,
    approve: &mut Option<(String, bool)>,
    buddy: impl FnOnce(&mut egui::Ui),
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

        buddy(ui);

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
        // Logged for the day it matters, and out of the way until then.
        if !f.places.is_empty() {
            egui::CollapsingHeader::new(RichText::new(format!("Addresses ({})", f.places.len())).color(DESC))
                .id_salt(("places", f.id.as_deref().unwrap_or(""), f.first_seen))
                .show(ui, |ui| {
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
                });
        }
        // Only apps that sent an id can be named.
        if let Some(id) = &f.id {
            ui.add_space(8.0);
            // Button first (right to left) so the field takes the rest of the row.
            // Its height is given, or the row takes all that is left of a tall window.
            ui.allocate_ui_with_layout(vec2(ui.available_width(), 40.0), Layout::right_to_left(Align::Center), |ui| {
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

/// "3 h ago for 40 min · 0.7.0 · 4 checks · 12.0 MB".
fn visit_line(v: &usage::Visit, now: u64) -> String {
    let mut parts = vec![usage::format_ago(v.start, now)];
    let minutes = v.end.saturating_sub(v.start) / 60;
    if minutes > 0 {
        parts[0].push_str(&format!(" for {minutes} min"));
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

#[cfg(test)]
mod tests {
    use super::*;

    /// Draw the row and click the text `label` in it (as a real click does).
    fn click(ctx: &egui::Context, label: &str, mut draw: impl FnMut(&mut egui::Ui) -> Option<Option<Buddy>>) -> Option<Option<Buddy>> {
        let mut chosen = None;
        let mut frame = |events: Vec<egui::Event>| {
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(Default::default(), vec2(900.0, 700.0))),
                events,
                ..Default::default()
            };
            let mut out = ctx.run_ui(input, |ui| chosen = draw(ui).or(chosen));
            out.textures_delta.clear();
            out.shapes
        };
        frame(vec![]);
        // Buttons are drawn in capitals.
        let at = frame(vec![])
            .iter()
            .find_map(|s| match &s.shape {
                egui::Shape::Text(t) if t.galley.text().eq_ignore_ascii_case(label) => Some(t.visual_bounding_rect().center()),
                _ => None,
            })
            .unwrap_or_else(|| panic!("no {label:?} on screen"));
        let button = |pressed| egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed, modifiers: Default::default() };
        frame(vec![egui::Event::PointerMoved(at)]);
        frame(vec![button(true)]);
        frame(vec![button(false)]);
        frame(vec![]);
        chosen
    }

    #[test]
    fn a_buddy_is_picked_and_taken_back() {
        let ctx = egui::Context::default();
        kit::setup(&ctx);
        let id = "0123456789abcdef0123456789abcdef";
        let own = Buddy::of(id);
        let (mut picks, mut picking) = (Picks::new(), None);

        assert_eq!(click(&ctx, "Pick a buddy", |ui| buddy_row(ui, id, &picks, &mut picking, true)), None);
        assert_eq!(picking, Some((id.to_owned(), own)), "it starts from the one they have");
        // Nothing changed yet: nothing to send.
        assert_eq!(click(&ctx, "Send this buddy", |ui| buddy_row(ui, id, &picks, &mut picking, true)), None);
        assert_eq!(click(&ctx, "Aurora", |ui| buddy_row(ui, id, &picks, &mut picking, true)), None);
        let sent = click(&ctx, "Send this buddy", |ui| buddy_row(ui, id, &picks, &mut picking, true));
        let wanted = Buddy { aurora: !own.aurora, ..own };
        assert_eq!(sent, Some(Some(wanted)));

        picks.insert(pick_key(id), wanted);
        picking = Some((id.to_owned(), wanted));
        assert_eq!(click(&ctx, "Back to their own", |ui| buddy_row(ui, id, &picks, &mut picking, true)), Some(None));
        assert_eq!(click(&ctx, "Cancel", |ui| buddy_row(ui, id, &picks, &mut picking, true)), None);
        assert_eq!(picking, None);
    }
}

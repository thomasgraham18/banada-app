//! The picked mod's card: its crate (where another can be dropped), what it
//! is, and its buttons or the install under way.

use banada_ui::{
    self as kit,
    crate_art::{self, Stand},
    fit::parts,
    keycap, look, mono, mono_bold, pal,
    pieces::{self, Shape, Size},
    text, text_strong,
    tip::Tip as _,
};
use eframe::egui::{self, pos2, vec2, Align, Color32, FontId, Layout, Rect, Sense, Stroke, StrokeKind, Ui, UiBuilder};

use super::{
    job::{Job, Outcome, STEPS},
    page::{link, link_width, words, Drag},
    view::*,
    Action, Mods, NoteKind, Row,
};

/// A line or more of words in the middle of the card.
fn say(ui: &mut Ui, size: Size, words: &str, of: fn(f32) -> FontId, units: f32, color: Color32) {
    ui.add(egui::Label::new(egui::RichText::new(words).font(size.font(of, units)).color(color)).wrap());
}

pub(super) fn show(mods: &Mods, ui: &mut Ui, size: Size, rows: &[Row], drag: &mut Drag, action: &mut Option<Action>) {
    let Some(row) = rows.iter().find(|r| r.view.entry.id == mods.selected_pack) else { return };
    let color = match status_of(&row.view) {
        Status::Damaged => pal::error(),
        _ => kit::accent(),
    };
    pieces::glow_card(ui, size, color, |ui| {
        ui.vertical_centered(|ui| card(mods, ui, size, row, drag, action));
    });
}

fn card(mods: &Mods, ui: &mut Ui, size: Size, row: &Row, drag: &mut Drag, action: &mut Option<Action>) {
    let view = &row.view;
    let id = &view.entry.id;
    let job = mods.job.as_ref().filter(|j| j.pack_id == *id);
    let running = job.filter(|j| j.running());
    let busy = mods.busy.as_ref().filter(|b| b.game_id == *id);
    let status = status_of(view);
    ui.spacing_mut().item_spacing.y = size.px(if size.narrow() { 10.0 } else { 14.0 });

    hero(mods, ui, size, row, drag);
    say(ui, size, &view.entry.name, text_strong, 28.0, pal::text());
    match &view.info {
        Some(info) if !info.description.is_empty() => say(ui, size, &info.description, text, 17.0, pal::text_body()),
        None => say(ui, size, "This pack isn\u{2019}t available right now.", text, 17.0, pal::amber()),
        _ => {}
    }

    let version = match (&status, &view.latest, &view.installed) {
        (Status::UpdateAvailable { installed, latest }, ..) => Some(format!("{installed} \u{2192} {latest}")),
        (Status::Installed(installed), ..) => Some(installed.clone()),
        (_, Some(latest), _) => Some(latest.clone()),
        (_, None, Some(i)) if !i.version.is_empty() => Some(i.version.clone()),
        _ => None,
    };
    let change = match (&status, &view.changes) {
        (Status::UpdateAvailable { .. }, Some(changes)) => Some(changes.summary()),
        _ => None,
    };
    let version = version.map(|v| format!("Version {v}"));
    let weight = change.or_else(|| view.info.as_ref().map(|i| human_size(i.size)));
    let facts: Vec<String> = version.into_iter().chain(weight).collect();
    // Side by side where they fit, else one under the other.
    let together = facts.join("   ");
    let wide = ui.painter().layout_no_wrap(together.clone(), size.font(mono, 16.0), pal::muted()).size().x;
    if wide <= ui.available_width() {
        if !together.is_empty() {
            say(ui, size, &together, mono, 16.0, pal::muted());
        }
    } else {
        for fact in &facts {
            say(ui, size, fact, mono, 16.0, pal::muted());
        }
    }
    if let Some(also) = view.info.as_ref().and_then(|i| i.installs_to.strip_prefix("game folder + ")) {
        say(ui, size, &format!("Also puts files in {also}"), text, 15.5, pal::muted());
    }

    if let Some(job) = running {
        progress(ui, size, job, mods.log_open, action);
    } else if let Some(busy) = busy {
        ui.add(egui::Spinner::new().color(kit::accent()).size(size.px(24.0)));
        let doing = if busy.cancelling { "Stopping" } else { busy.what };
        say(ui, size, &format!("{doing}\u{2026}"), text, 18.0, pal::text_body());
    } else {
        buttons(mods, ui, size, row, action);
    }

    if let Some((message, kind)) = &row.note {
        let color = match kind {
            NoteKind::Success => pal::mint(),
            NoteKind::Error => pal::error(),
            NoteKind::Info => pal::muted(),
        };
        say(ui, size, message, text, 17.0, color);
    }
    // A failed or cancelled install keeps its log at hand.
    if let Some(job) = job.filter(|j| matches!(j.outcome, Some(Outcome::Failed | Outcome::Cancelled))) {
        let wide = link_width(ui.painter(), size, true, "What it\u{2019}s doing");
        let (rect, _) = ui.allocate_exact_size(vec2(wide, size.px(34.0)), Sense::hover());
        log_link(ui, size, rect.left_center(), Align::Min, mods.log_open, action);
        if mods.log_open {
            log(ui, size, job);
        }
    }
}

/// The picked mod's crate, big. A crate dragged over it lights it up.
fn hero(mods: &Mods, ui: &mut Ui, size: Size, row: &Row, drag: &mut Drag) {
    let side = size.px(match size.shape {
        Shape::Vast => 260.0,
        Shape::Usual => 190.0,
        Shape::Narrow | Shape::Tiny => 110.0,
    });
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), side), Sense::hover());
    drag.drop = rect;
    let held = mods.dragging.is_some() && ui.input(|i| i.pointer.latest_pos()).is_some_and(|p| rect.contains(p));
    if held {
        pieces::dashed(ui.painter(), size, rect, 20.0, Stroke::new(size.px(2.0).max(1.0), pal::mint()));
    }
    let mut stand = Stand::in_rect(Rect::from_center_size(rect.center(), vec2(side, side)));
    if held {
        stand.width *= 1.08;
    }
    crate_art::paint_crate(ui.painter(), stand, &row.view.entry.id, crate_of(row));
}

/// The one coral button (or, when there is nothing to do, Play), Play beside
/// an update, and the quiet ones under them.
fn buttons(mods: &Mods, ui: &mut Ui, size: Size, row: &Row, action: &mut Option<Action>) {
    let view = &row.view;
    let id = &view.entry.id;
    let idle = mods.busy.is_none();
    let status = status_of(view);
    let playable = is_installed(row) && view.info.as_ref().is_some_and(|i| i.steam_app_id.is_some_and(|app| app > 0));
    let main = primary_action(row);
    let beside = playable && matches!(status, Status::UpdateAvailable { .. });

    if let Some((word, act)) = main {
        let high = size.px(if size.narrow() { 54.0 } else { 60.0 });
        let coral = keycap::go_width(ui, size, word);
        let play = if beside { keycap::key_width(ui, size, "Play") } else { 0.0 };
        let gap = if beside { size.px(20.0) } else { 0.0 };
        let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), high + size.px(6.0)), Sense::hover());
        let left = rect.center().x - (coral + gap + play) / 2.0;
        let mut pressed = keycap::go(ui, size, Rect::from_min_size(pos2(left, rect.top()), vec2(coral, high)), word, idle);
        // How much an update downloads.
        if let (Status::UpdateAvailable { .. }, Some(changes)) = (&status, &view.changes) {
            pressed = pressed.tip(format!("{} to download", human_size(changes.bytes)));
        }
        if pressed.clicked() {
            *action = Some(act);
        }
        if beside {
            let at = Rect::from_min_size(pos2(left + coral + gap, rect.top() + size.px(5.0)), vec2(play, size.px(50.0)));
            if keycap::key(ui, size, at, "Play", kit::accent(), idle).clicked() {
                *action = Some(Action::Play(id.clone()));
            }
        }
    } else if playable {
        let wide = keycap::key_width(ui, size, "Play");
        let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), size.px(55.0)), Sense::hover());
        let at = Rect::from_min_size(pos2(rect.center().x - wide / 2.0, rect.top()), vec2(wide, size.px(50.0)));
        let tip = format!("Starts {} through Steam", view.entry.game_name());
        if keycap::key(ui, size, at, "Play", pal::mint(), idle).tip(tip).clicked() {
            *action = Some(Action::Play(id.clone()));
        }
    } else if matches!(status, Status::Installed(_)) {
        say(ui, size, "Installed", mono_bold, 16.0, pal::mint());
    }

    // Repair puts back the installed version, so only while that is the one on offer.
    let whole = matches!(&status, Status::Installed(v) if view.latest.as_ref() == Some(v));
    let mut care = Vec::new();
    if whole {
        care.push((parts::Glyph::Repair, "Repair", Action::AskRepair(id.clone())));
    }
    if is_installed(row) && !matches!(status, Status::Damaged) {
        care.push((parts::Glyph::Bin, "Uninstall", Action::AskUninstall(id.clone())));
    }
    if care.is_empty() {
        return;
    }
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), size.px(34.0)), Sense::hover());
    let gap = size.px(26.0);
    let widths: Vec<f32> = care.iter().map(|c| link_width(ui.painter(), size, true, c.1)).collect();
    let mut x = rect.center().x - (widths.iter().sum::<f32>() + gap * (care.len() - 1) as f32) / 2.0;
    for ((glyph, word, act), wide) in care.into_iter().zip(widths) {
        if link(ui, size, pos2(x, rect.center().y), Align::Min, Some(glyph), word, pal::muted(), idle).clicked() {
            *action = Some(act);
        }
        x += wide + gap;
    }
}

/// The step it is on and how far along, with Cancel and the folded log.
fn progress(ui: &mut Ui, size: Size, job: &Job, open: bool, action: &mut Option<Action>) {
    let step = if job.cancelling { "Stopping\u{2026}" } else { job.step_label(job.phase, false) };
    say(ui, size, step, mono_bold, 16.0, kit::accent());
    let percent = format!("{:.0}%", job.overall_fraction() * 100.0);
    pieces::bar(ui, size, job.overall_fraction(), kit::accent()).tip(percent);

    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), size.px(34.0)), Sense::hover());
    log_link(ui, size, rect.left_center(), Align::Min, open, action);
    if job.can_cancel() && link(ui, size, rect.right_center(), Align::Max, None, "Cancel", pal::muted(), true).clicked() {
        *action = Some(Action::Cancel);
    }
    if open {
        // The five steps, and what each has said.
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = size.px(4.0);
            for i in 0..STEPS.len() {
                let color = match () {
                    _ if i < job.phase => pal::mint(),
                    _ if i == job.phase => pal::text(),
                    _ => pal::muted(),
                };
                let (line, _) = ui.allocate_exact_size(vec2(ui.available_width(), size.px(22.0)), Sense::hover());
                let dot = pos2(line.left() + size.px(6.0), line.center().y);
                if i < job.phase {
                    ui.painter().circle_filled(dot, size.px(5.0), color);
                } else {
                    ui.painter().circle_stroke(dot, size.px(5.0), Stroke::new(size.px(2.0).max(1.0), color));
                }
                words(ui.painter(), size, pos2(line.left() + size.px(22.0), line.center().y), Align::Min, text, 16.0, color, (line.width() / size.u - 22.0).max(1.0), job.step_label(i, false));
            }
        });
        log(ui, size, job);
    }
}

fn log_link(ui: &mut Ui, size: Size, at: egui::Pos2, align: Align, open: bool, action: &mut Option<Action>) {
    let mark = if open { parts::Glyph::Unfolded } else { parts::Glyph::Folded };
    if link(ui, size, at, align, Some(mark), "What it\u{2019}s doing", kit::accent(), true).clicked() {
        *action = Some(Action::ToggleLog);
    }
}

/// The file in hand and the log.
fn log(ui: &mut Ui, size: Size, job: &Job) {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), size.px(130.0)), Sense::hover());
    ui.painter().rect_stroke(rect, size.px(10.0), Stroke::new(1.0, look().line_soft), StrokeKind::Inside);
    let mut child = ui.new_child(UiBuilder::new().max_rect(rect.shrink(size.px(8.0))).layout(Layout::top_down(Align::Min)).id_salt("mods-log"));
    egui::ScrollArea::vertical().max_height(child.max_rect().height()).auto_shrink([false, false]).stick_to_bottom(true).show(&mut child, |ui| {
        let font = size.font(mono, 14.0);
        ui.spacing_mut().item_spacing.y = 3.0;
        // The bar stands over the right edge: the lines stop short of it.
        ui.set_max_width(ui.available_width() - 12.0);
        let line = |ui: &mut Ui, words: String| {
            ui.add(egui::Label::new(egui::RichText::new(words).font(font.clone()).color(pal::muted())).wrap());
        };
        for entry in &job.log {
            line(ui, format!("{}  {}", entry.time, entry.text));
        }
        if job.running() && !job.file.is_empty() {
            line(ui, job.file.clone());
        }
    });
}

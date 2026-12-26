//! The page's questions, one card over the page (`fit::ask`): Prism is open,
//! repair, remove, starting the island over, and the settings to keep, which
//! has its own rows.

use banada_ui::{
    self as kit,
    fit::{
        ask::{ask as card, Answer, Asked},
        Button, Fit, Part,
    },
    pal, text, text_strong,
};
use eframe::egui::{self, vec2, RichText, Sense, Stroke};

use super::{setting_parts, Action, Installed, Job, Minecraft};

pub fn ask(mc: &Minecraft, ui: &mut egui::Ui, action: &mut Option<Action>) {
    if let Some(ask) = &mc.ask_close {
        let new = mc.index_of(&ask.pack).and_then(|i| mc.pack(i)).is_some_and(|p| p.installed == Installed::No);
        let what = match ask.job {
            Job::Remove => "remove",
            Job::Repair => "repair",
            _ if new => "install",
            _ => "update",
        };
        let body = format!("Banada has to close it to {what} the pack. If Minecraft is running, leave your world first.");
        let answers = [("Close Prism and go on", Action::CloseAndContinue), ("Not now", Action::CancelClose)];
        simple(ui, "Prism Launcher is open", &[&body], answers.into(), Action::CancelClose, action);
    } else if let Some(choice) = &mc.choice {
        let start = mc.pressed.as_ref().is_some_and(|(id, c)| *id == choice.pack && c.start) || mc.play_after.as_deref() == Some(choice.pack.as_str());
        settings(ui, &choice.files, if start { "Update and play" } else { "Update" }, action);
    } else if let Some(i) = mc.confirm_repair.as_deref().and_then(|id| mc.index_of(id)) {
        let body = [
            "Repair checks every file and puts back what's missing or damaged. Your worlds and settings stay.",
            "Still broken? Reset the settings too. Banada keeps a copy of yours.",
        ];
        let answers = [("Repair", Action::ConfirmRepair(i, false)), ("Repair and reset settings", Action::ConfirmRepair(i, true)), ("Not now", Action::CancelRepair)];
        simple(ui, "Game crashing or acting strange?", &body, answers.into(), Action::CancelRepair, action);
    } else if let Some((i, pack)) = mc.confirm_remove.as_deref().and_then(|id| mc.index_of(id)).and_then(|i| Some((i, mc.pack(i)?))) {
        let answers = [("Yes, remove", Action::ConfirmRemove(i)), ("Keep it", Action::CancelRemove)];
        let title = format!("Remove {}?", pack.entry.name);
        simple(ui, &title, &["Your worlds and anything you added stay on this PC."], answers.into(), Action::CancelRemove, action);
    }
}

/// "Start over?" the island. `Some(true)`: yes; `Some(false)`: it stays.
pub fn start_over(ui: &mut egui::Ui) -> Option<bool> {
    let fit = Fit::page(ui).fit;
    let answers = [Answer { words: "Start over", lit: true }, Answer { words: "Keep it", lit: false }];
    match card(ui.ctx(), fit, "Start over?", &["Everything you built here goes, and the island is whole again."], &answers, true) {
        Asked::Pressed(i) => Some(i == 0),
        Asked::Left => Some(false),
        Asked::Nothing => None,
    }
}

/// A question of words. The first answer goes on; Escape is `away`.
fn simple(ui: &mut egui::Ui, title: &str, body: &[&str], mut answers: Vec<(&str, Action)>, away: Action, action: &mut Option<Action>) {
    let fit = Fit::page(ui).fit;
    let words: Vec<Answer> = answers.iter().enumerate().map(|(i, a)| Answer { words: a.0, lit: i == 0 }).collect();
    match card(ui.ctx(), fit, title, body, &words, true) {
        Asked::Pressed(i) => *action = Some(answers.swap_remove(i).1),
        Asked::Left => *action = Some(away),
        Asked::Nothing => {}
    }
}

/// The settings the player changed, each with KEEP MINE | REPLACE.
fn settings(ui: &mut egui::Ui, files: &[(String, bool)], go: &str, action: &mut Option<Action>) {
    let ctx = ui.ctx().clone();
    let window = ctx.content_rect().size();
    // The page's own scale, or what the window has room for.
    let by = Fit::page(ui).fit.k.min((window.x - 40.0) / 1020.0).max(0.55);
    let fit = Fit::new(egui::Pos2::ZERO, by);
    let modal = egui::Modal::new(egui::Id::unique("page-question")).frame(kit::fit::ask::card(fit)).show(&ctx, |ui| {
        ui.set_width((918.0 * by).min(window.x - 80.0));
        ui.spacing_mut().item_spacing.y = 24.0 * by;
        ui.style_mut().override_font_id = Some(fit.font(text, 25.5));
        let words = |ui: &mut egui::Ui, words: &str| ui.label(RichText::new(words).color(pal::text_body()));
        ui.add(egui::Label::new(RichText::new("Keep your settings?").font(fit.font(text_strong, 40.0)).color(pal::text())).wrap());
        words(ui, "You changed these since last time. Everything else updates by itself.");
        egui::ScrollArea::vertical().max_height((window.y * 0.4).max(120.0)).auto_shrink([false, true]).show(ui, |ui| {
            for (n, (path, replace)) in files.iter().enumerate() {
                let (name, hint) = setting_parts(path);
                let (row, _) = ui.allocate_exact_size(vec2(ui.available_width(), 96.0 * by), Sense::hover());
                let painter = ui.painter().clone();
                let at = Fit::new(row.min, by);
                let room = row.width() / by - 400.0;
                let line = |y, of: fn(f32) -> egui::FontId, size, color, words: &str| {
                    at.words(&painter, 0.0, y, egui::Align::Min, of, size, 0.0, color, room, words);
                };
                match hint {
                    Some(hint) => {
                        line(30.0, text_strong, 25.5, pal::text(), hint);
                        line(66.0, text, 23.0, pal::muted(), name);
                    }
                    None => line(48.0, text_strong, 25.5, pal::text(), name),
                }
                let switch = egui::Rect::from_min_size(egui::pos2(row.right() - 372.0 * by, row.top() + 16.0 * by), vec2(366.0, 63.0) * by);
                if let Some(side) = ui.push_id(path, |ui| at.segmented(ui, switch, &["Keep mine", "Replace"], &[kit::pal::mint(), kit::pal::amber()], usize::from(*replace))).inner {
                    *action = Some(Action::TickSetting(n, side == 1));
                }
                ui.painter().hline(row.x_range(), row.bottom() - 1.0, Stroke::new(1.0, kit::look().line.gamma_multiply(0.4)));
            }
        });
        words(ui, "Worlds, maps, screenshots and backups are never touched. Banada keeps a copy of what it replaces.");
        ui.horizontal(|ui| {
            if kit::link(ui, "Keep all of mine", kit::accent(), true) {
                *action = Some(Action::TickAllSettings(false));
            }
            if kit::link(ui, "Replace all", kit::accent(), true) {
                *action = Some(Action::TickAllSettings(true));
            }
        });
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(21.0, 15.0) * by;
            for (name, lit, chosen) in [(go, true, Action::UpdateChosen), ("Not now", false, Action::CancelUpdate)] {
                let wide = ui.painter().layout_no_wrap(name.to_uppercase(), fit.font(kit::mono_bold, 27.0), pal::text()).size().x;
                let (rect, _) = ui.allocate_exact_size(vec2(wide * 1.12 + 78.0 * by, 87.0 * by), Sense::hover());
                let parts = [Part::Words(name)];
                let mut button = if lit { Button::lit(name, &parts) } else { Button::outline(name, &parts, kit::accent()) };
                (button.size, button.spacing) = (27.0, 0.06);
                if fit.button(ui, rect, &button).clicked() {
                    *action = Some(chosen);
                }
            }
        });
    });
    if action.is_none() && modal.should_close() {
        *action = Some(Action::CancelUpdate);
    }
}

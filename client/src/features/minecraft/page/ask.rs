//! The page's questions, one box over the page: settings to keep, Prism is
//! open, repair, remove.

use banada_ui::{self as kit, fit::{Button, Fit, Part}, pal, text, text_strong};
use eframe::egui::{self, vec2, Margin, RichText, Sense, Stroke};

use super::{setting_parts, Action, Cx, Job, Minecraft};

struct Choice<'a> {
    words: &'a str,
    /// The one that goes on, filled.
    go: bool,
    action: Action,
}

impl<'a> Choice<'a> {
    fn new(words: &'a str, go: bool, action: Action) -> Self {
        Choice { words, go, action }
    }
}

pub fn ask(mc: &Minecraft, ui: &mut egui::Ui, cx: &Cx, action: &mut Option<Action>) {
    let name = |id: &str| mc.index_of(id).and_then(|i| mc.pack(i)).map(|p| p.entry.name.clone()).unwrap_or_default();
    if let Some(ask) = &mc.ask_close {
        let what = match ask.job {
            Job::Remove => "remove",
            Job::Repair => "repair",
            _ => "update",
        };
        let what = if matches!(mc.index_of(&ask.pack).and_then(|i| mc.pack(i)).map(|p| &p.installed), Some(super::Installed::No)) { "install" } else { what };
        let body = format!("Banada has to close it to {what} the pack. If Minecraft is running, leave your world first.");
        let buttons = [Choice::new("Close Prism and go on", true, Action::CloseAndContinue), Choice::new("Not now", false, Action::CancelClose)];
        frame(ui, "Prism Launcher is open", Action::CancelClose, action, |ui, _, _| words(ui, &body), buttons.into());
    } else if let Some(choice) = &mc.choice {
        let start = mc.pressed.as_ref().is_some_and(|(id, c)| *id == choice.pack && c.start) || mc.play_after.as_deref() == Some(choice.pack.as_str());
        let go = if start { "Update and play" } else { "Update" };
        let buttons = [Choice::new(go, true, Action::UpdateChosen), Choice::new("Not now", false, Action::CancelUpdate)];
        frame(
            ui,
            "Keep your settings?",
            Action::CancelUpdate,
            action,
            |ui, fit, action| {
                words(ui, "You changed these since last time. Everything else updates by itself.");
                let by = fit.k;
                egui::ScrollArea::vertical().max_height((ui.ctx().content_rect().height() * 0.4).max(120.0)).auto_shrink([false, true]).show(ui, |ui| {
                    for (n, (path, replace)) in choice.files.iter().enumerate() {
                        let (name, hint) = setting_parts(path);
                        let (row, _) = ui.allocate_exact_size(vec2(ui.available_width(), 96.0 * by), Sense::hover());
                        let painter = ui.painter().clone();
                        let at = Fit::new(row.min, by);
                        let room = row.width() / by - 400.0;
                        match hint {
                            Some(hint) => {
                                at.words(&painter, 0.0, 30.0, egui::Align::Min, text_strong, 25.5, 0.0, pal::text(), room, hint);
                                at.words(&painter, 0.0, 66.0, egui::Align::Min, text, 23.0, 0.0, pal::muted(), room, name);
                            }
                            None => {
                                at.words(&painter, 0.0, 48.0, egui::Align::Min, text_strong, 25.5, 0.0, pal::text(), room, name);
                            }
                        }
                        let switch = egui::Rect::from_min_size(egui::pos2(row.right() - 372.0 * by, row.top() + 16.0 * by), vec2(366.0, 63.0) * by);
                        let pressed = ui.push_id(path, |ui| at.segmented(ui, switch, &["Keep mine", "Replace"], usize::from(*replace))).inner;
                        if let Some(side) = pressed {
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
            },
            buttons.into(),
        );
    } else if let Some((i, id)) = mc.confirm_repair.as_deref().and_then(|id| Some((mc.index_of(id)?, id))) {
        let _ = (id, cx);
        let buttons = [
            Choice::new("Repair", true, Action::ConfirmRepair(i, false)),
            Choice::new("Repair and reset settings", false, Action::ConfirmRepair(i, true)),
            Choice::new("Not now", false, Action::CancelRepair),
        ];
        frame(
            ui,
            "Game crashing or acting strange?",
            Action::CancelRepair,
            action,
            |ui, _, _| {
                words(ui, "Repair checks every file and puts back what's missing or damaged. Your worlds and settings stay.");
                words(ui, "Still broken? Reset the settings too. Banada keeps a copy of yours.");
            },
            buttons.into(),
        );
    } else if let Some((i, id)) = mc.confirm_remove.as_deref().and_then(|id| Some((mc.index_of(id)?, id))) {
        let buttons = [Choice::new("Yes, remove", true, Action::ConfirmRemove(i)), Choice::new("Keep it", false, Action::CancelRemove)];
        let body = "Your worlds and anything you added stay on this PC.";
        frame(ui, &format!("Remove {}?", name(id)), Action::CancelRemove, action, |ui, _, _| words(ui, body), buttons.into());
    }
}

fn words(ui: &mut egui::Ui, words: &str) {
    ui.label(RichText::new(words).color(pal::text_body()));
}

/// The box: a title, its body and its buttons. Closing it (Escape, a click
/// beside it) is `away`.
fn frame(
    ui: &mut egui::Ui,
    title: &str,
    away: Action,
    action: &mut Option<Action>,
    body: impl FnOnce(&mut egui::Ui, Fit, &mut Option<Action>),
    buttons: Vec<Choice>,
) {
    let ctx = ui.ctx().clone();
    // The page's own scale, or what the window has room for.
    let window = ctx.content_rect().size();
    let by = Fit::page(ui).fit.k.min((window.x - 40.0) / 1020.0).max(0.55);
    let frame = egui::Frame::new()
        .fill(kit::look().surface)
        .stroke(Stroke::new(2.0, pal::cyan()))
        .corner_radius(33.0 * by)
        .inner_margin(Margin::symmetric((51.0 * by) as i8, (45.0 * by) as i8));
    let modal = egui::Modal::new(egui::Id::unique("minecraft-ask")).frame(frame).show(&ctx, |ui| {
        ui.set_width((918.0 * by).min(window.x - 80.0));
        ui.spacing_mut().item_spacing.y = 24.0 * by;
        ui.style_mut().override_font_id = Some(Fit::new(egui::Pos2::ZERO, by).font(text, 25.5));
        ui.add(egui::Label::new(RichText::new(title).font(Fit::new(egui::Pos2::ZERO, by).font(text_strong, 40.0)).color(pal::text())).wrap());
        body(ui, Fit::new(ui.cursor().min, by), action);
        ui.add_space(6.0 * by);
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(21.0, 15.0) * by;
            for choice in buttons {
                let fit = Fit::new(egui::Pos2::ZERO, by);
                let font = fit.font(kit::mono_bold, 27.0);
                let galley = ui.painter().layout_no_wrap(choice.words.to_uppercase(), font, pal::text());
                let wide = (galley.size().x * 1.12 + 78.0 * by).min(ui.max_rect().width());
                let (rect, _) = ui.allocate_exact_size(vec2(wide, 87.0 * by), Sense::hover());
                let parts = [Part::Words(choice.words)];
                let mut button = if choice.go { Button::lit(choice.words, &parts) } else { Button::outline(choice.words, &parts, pal::cyan()) };
                (button.size, button.spacing) = (27.0, 0.06);
                if fit.button(ui, rect, &button).clicked() {
                    *action = Some(choice.action);
                }
            }
        });
    });
    if modal.should_close() && action.is_none() {
        *action = Some(away);
    }
}

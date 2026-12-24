//! What is chosen, the last look before it runs, and the run itself.

use banada_core::winutil::{Lists, PROJECT_URL};
use eframe::emath::GuiRounding;
use banada_ui::{
    self as kit,
    buddy as art,
    sprite::{Play, Pose},
    pieces::{self, Glyph, Press, Shape, Size, Tick},
    text, text_strong,
};
use eframe::egui::{self, pos2, vec2, RichText, Sense, Stroke, Ui, WidgetInfo};

use super::{
    super::{plan, Action, Part, Plan, WinUtil, RESTORE_POINT},
    say,
};
use crate::{features::Cx, services::tasks::Ended, shell::buddy};

/// The last look before anything runs.
pub(super) fn review(ui: &mut Ui, size: Size, plan: &Plan, action: &mut Option<Action>) {
    pieces::glow_card(ui, size, kit::accent(), |ui| {
        ui.add(egui::Label::new(RichText::new(&plan.title).font(size.font(text_strong, 30.0)).color(kit::pal::text())).wrap());
        for (heading, names) in &plan.groups {
            pieces::label(ui, size, &format!("{heading} ({})", names.len()));
            ui.add_space((size.px(4.0) - size.px(14.0)).round());
            say(ui, size, &names.join(", "), 17.0, kit::pal::text());
        }
        for warning in &plan.warnings {
            say(ui, size, warning, 17.0, kit::pal::amber());
        }
        if let Some(on) = plan.restore_point {
            let state = if on { Tick::On } else { Tick::Off };
            if pieces::tick(ui, size, state, "Make a restore point first, so Windows can go back", false, true) {
                *action = Some(Action::RestorePoint(!on));
            }
        }
        say(ui, size, "Windows will ask for permission. WinUtil then does the work in the background.", 17.0, kit::pal::muted());
        ui.horizontal_wrapped(|ui| {
            if pieces::call(ui, size, &plan.go, true) {
                *action = Some(Action::Go);
            }
            if Press::new("Back").quiet().show(ui, size) {
                *action = Some(Action::Review(None));
            }
        });
    });
}

/// How the last run went, in its colour.
fn result(ui: &mut Ui, size: Size, ended: &Ended) {
    let (words, color) = match ended {
        Ended::Finished(m) => (m, kit::pal::mint()),
        Ended::Failed(m) => (m, kit::pal::error()),
        Ended::Cancelled(m) => (m, kit::pal::amber()),
    };
    say(ui, size, words, 17.0, color);
}

/// One step of a run: done, going on, or still to come.
fn step(ui: &mut Ui, size: Size, words: &str, done: bool, now: bool) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = size.px(12.0);
        let (rect, _) = ui.allocate_exact_size(vec2(size.px(13.0), size.px(24.0)), Sense::hover());
        let painter = ui.painter();
        let (at, r) = (rect.center(), size.px(6.5));
        if done {
            pieces::dot(painter, size, at, kit::pal::mint());
        } else {
            let color = if now { kit::accent() } else { kit::look().line };
            painter.circle_stroke(at, r, Stroke::new(size.px(2.0).max(1.0), color));
        }
        let (color, of): (_, fn(f32) -> egui::FontId) = match (done, now) {
            (true, _) => (kit::pal::text(), text),
            (_, true) => (kit::accent(), text_strong),
            _ => (kit::pal::muted(), text),
        };
        ui.add(egui::Label::new(RichText::new(words).font(size.font(of, 17.0)).color(color)).wrap());
    });
}

impl WinUtil {
    /// The buddy walking along the work, the steps, and "Stop".
    pub(super) fn draw_run(&self, ui: &mut Ui, size: Size, cx: &Cx, action: &mut Option<Action>) {
        let Some(task) = self.running.and_then(|id| cx.tasks.get(id)) else { return };
        let face = buddy::has_buddy(cx.settings.get()).then(|| buddy::of(cx.settings.get()));
        let time = face.as_ref().and_then(|d| buddy::alive(ui, d, true));
        pieces::glow_card(ui, size, kit::accent(), |ui| {
            pieces::label(ui, size, "WinUtil is working");
            let along = task.fraction.unwrap_or(0.0);
            pieces::walk(ui, size, along, None, None, |painter, rect| {
                if let Some(d) = &face {
                    let pose = Pose { play: time.map(|t| (Play::Happy, t)), ..Pose::default() };
                    art::paint_buddy(painter, d, pos2(rect.center().x, rect.bottom()), rect.height(), pose);
                }
            });
            let at = task.fraction.map(|f| (f * self.steps.len() as f32) as usize);
            for (n, words) in self.steps.iter().enumerate() {
                step(ui, size, words, at.is_some_and(|at| n < at), at == Some(n));
            }
            say(ui, size, &task.status, 15.5, kit::pal::muted());
            // "Stop" at the far end, the words level with it.
            let line = vec2(ui.available_width(), size.px(44.0).round());
            ui.allocate_ui_with_layout(line, egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if task.cancellable && Press::new("Stop").quiet().show(ui, size) {
                    *action = Some(Action::Stop(task.id));
                }
                ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                    pieces::muted(ui, size, "You can go on with something else.");
                });
            });
        });
    }

    /// The card of what is chosen, with its buttons, and whose WinUtil is.
    pub(super) fn basket(&self, ui: &mut Ui, size: Size, lists: &Lists, action: &mut Option<Action>) {
        let count = self.picks.len();
        if count > 0 {
            pieces::glow_card(ui, size, kit::accent(), |ui| self.chosen(ui, size, lists, count, action));
        } else {
            self.chosen(ui, size, lists, count, action);
        }
        ui.add_space(size.px(16.0).round());
        say(ui, size, "Made by Chris Titus Tech (MIT licence).", 15.5, kit::pal::muted());
        if pieces::link("The project").icon(Glyph::Out).show(ui, size) {
            crate::services::open_link(PROJECT_URL);
        }
    }

    fn chosen(&self, ui: &mut Ui, size: Size, lists: &Lists, count: usize, action: &mut Option<Action>) {
        ui.spacing_mut().item_spacing.y = size.px(12.0);
        let title = if count > 0 { format!("{count} chosen") } else { "Nothing chosen yet".to_owned() };
        pieces::label(ui, size, &title);
        if let Some(ended) = &self.result {
            result(ui, size, ended);
        }
        if count == 0 {
            let words = "Tick apps and tweaks, in any part. You see everything once more before anything happens.";
            say(ui, size, words, 17.0, kit::pal::muted());
            return;
        }
        let apply = plan::apply(&self.picks, lists);
        let mut groups = apply.as_ref().map(|p| p.groups.clone()).unwrap_or_default();
        // A restore point ticked by hand is in no group of the plan.
        if self.picks.ticked.contains(RESTORE_POINT) {
            if let Some(item) = lists.tweaks.iter().find(|t| t.key == RESTORE_POINT) {
                groups.insert(0, ("First".to_owned(), vec![item.name.clone()]));
            }
        }
        let most = if size.narrow() || size.shape == Shape::Tiny { 3 } else { 7 };
        for (heading, names) in &groups {
            ui.scope(|ui| {
                ui.spacing_mut().item_spacing.y = size.px(2.0);
                say(ui, size, heading, 15.5, kit::pal::muted());
                for name in names.iter().take(most) {
                    ui.add_space(size.px(6.0).round());
                    ui.add(egui::Label::new(RichText::new(name).font(size.font(text_strong, 16.5)).color(kit::pal::text())).wrap());
                    ui.add_space(size.px(4.0).round());
                    pieces::rule(ui);
                }
                if names.len() > most {
                    say(ui, size, &format!("and {} more", names.len() - most), 15.5, kit::pal::muted());
                }
            });
        }
        let idle = self.running.is_none();
        if pieces::call_wide(ui, size, "Review", idle && apply.is_some()) {
            *action = Some(Action::Review(apply));
        }
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = size.px(12.0);
            if let Some(undo) = (self.part == Part::Tweaks).then(|| plan::undo(&self.picks, lists)).flatten() {
                if Press::new("Undo ticked").small().enabled(idle).show(ui, size) {
                    *action = Some(Action::Review(Some(undo)));
                }
            }
            if let Some(uninstall) = (self.part == Part::Apps).then(|| plan::uninstall(&self.picks, lists)).flatten() {
                if Press::new("Uninstall ticked").small().enabled(idle).show(ui, size) {
                    *action = Some(Action::Review(Some(uninstall)));
                }
            }
            if Press::new("Clear").small().quiet().show(ui, size) {
                *action = Some(Action::Clear);
            }
        });
    }
}

/// For the accessible name of a painted line of words.
pub(super) fn named(ui: &Ui, rect: egui::Rect, id: egui::Id, words: &str) {
    ui.interact(rect.round_ui(), id, Sense::hover()).widget_info(|| WidgetInfo::labeled(egui::Role::Label, true, words));
}

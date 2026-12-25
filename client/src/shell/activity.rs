//! Activity: work in progress (with Cancel), every notification, and the
//! times the owner helped with this PC.

use banada_core::remote_help::HelpSession;
use banada_ui::{
    self as kit, fit, mono_bold,
    pieces::{self, Plan, RowWords, Shape, Size},
    sticker::{self, Sticker},
    space, text, text_strong, Tone,
};
use eframe::egui::{self, vec2, Painter, Rect, RichText};

use super::{buddy, page_frame};
use crate::{
    features::{files, Cx},
    services::{
        notify::{Level, Notification},
        tasks::TaskInfo,
    },
};

/// From this many notes on, a very wide window has two lists.
const TWO_FROM: usize = 6;

/// A column's content.
#[derive(Clone, Copy, PartialEq)]
enum Part {
    Now,
    Lately,
    /// The older half of what Lately lists, where there is width for two.
    Earlier,
    Help,
}

pub fn show(ui: &mut egui::Ui, cx: &mut Cx, past_help: &[HelpSession], owner: &str) {
    egui::CentralPanel::default().frame(page_frame()).show(ui, |ui| {
        pieces::page_roomy(ui, "activity", |ui, size| {
            let any = !cx.notes.is_empty();
            let clear = pieces::top(
                ui,
                size,
                |ui| drop(pieces::title(ui, size, "Activity")),
                |ui| any && pieces::Press::new("Clear").quiet().show(ui, size),
            );
            if clear {
                cx.notes.clear();
                cx.tasks.clear_ended();
                ui.ctx().request_repaint();
            }
            body(ui, size, cx, past_help, owner);
        });
    });
}

fn body(ui: &mut egui::Ui, size: Size, cx: &mut Cx, past_help: &[HelpSession], owner: &str) {
    let running: Vec<TaskInfo> = cx.tasks.running().cloned().collect();
    let help = !past_help.is_empty();
    // The columns, and what each holds.
    // A very wide window shows a long list as two.
    let halves = size.shape == Shape::Vast && running.is_empty() && cx.notes.len() >= TWO_FROM;
    let (mut columns, mut usual, mut vast): (Vec<Vec<Part>>, Vec<f32>, Vec<f32>) =
        if halves {
            (vec![vec![Part::Lately], vec![Part::Earlier]], vec![1.0, 1.0], vec![1.0, 1.0])
        } else if size.shape == Shape::Vast && !running.is_empty() {
            (vec![vec![Part::Now], vec![Part::Lately]], vec![1.1, 1.1], vec![1.1, 1.1])
        } else {
            (vec![vec![Part::Now, Part::Lately]], vec![1.45], vec![1.5])
        };
    if help {
        columns.push(vec![Part::Help]);
        usual.push(if columns.len() == 3 { 0.8 } else { 1.0 });
        vast.push(if columns.len() == 3 { 0.8 } else { 1.0 });
    }
    let side_by_side: &[(usize, f32)] = if help { &[(0, 1.0), (1, 1.0)] } else { &[(0, 1.0)] };
    let narrow = [side_by_side];
    let plan = Plan { usual: &usual, vast: &vast, narrow: &narrow };
    let first = cx.notes.len().div_ceil(2);
    let mut cancel = None;
    pieces::columns(ui, size, "activity", &plan, |ui, column| {
        for &part in &columns[column] {
            match part {
                Part::Now if !running.is_empty() => {
                    happening(ui, size, cx, &running, &mut cancel);
                    pieces::gap(ui, size);
                }
                Part::Now => {}
                Part::Lately if halves => list(ui, size, "Lately", cx.notes.newest_first().take(first)),
                Part::Lately => lately(ui, size, cx, running.is_empty()),
                Part::Earlier => list(ui, size, "Earlier", cx.notes.newest_first().skip(first)),
                Part::Help => past(ui, size, cx, past_help, owner),
            }
        }
    });
    if let Some(id) = cancel {
        cx.tasks.cancel(id);
    }
}

fn happening(ui: &mut egui::Ui, size: Size, cx: &Cx, running: &[TaskInfo], cancel: &mut Option<crate::services::tasks::TaskId>) {
    pieces::label(ui, size, "Happening now");
    for (n, task) in running.iter().enumerate() {
        ui.push_id(task.id, |ui| {
            if task_card(ui, size, cx, task, n == 0) {
                *cancel = Some(task.id);
            }
        });
    }
}

/// A running task, the buddy walking along the first. True if Cancel was
/// pressed.
fn task_card(ui: &mut egui::Ui, size: Size, cx: &Cx, task: &TaskInfo, walking: bool) -> bool {
    let around = size.px(6.0).round() as i8;
    let inside = egui::Margin::symmetric(size.px(26.0).round() as i8, size.px(20.0).round() as i8);
    let mut pressed = false;
    let shown = egui::Frame::new().outer_margin(egui::Margin::same(around)).inner_margin(inside).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.spacing_mut().item_spacing.y = size.px(8.0);
        ui.horizontal(|ui| {
            // What is at the right first, so the words wrap in what is left.
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                pressed = task.cancellable && pieces::Press::new("Cancel").quiet().small().show(ui, size);
                if let Some(f) = task.fraction {
                    let percent = egui::RichText::new(format!("{:.0}%", f * 100.0)).font(size.font(text_strong, 20.0)).color(kit::accent());
                    ui.add(egui::Label::new(percent).extend());
                }
                ui.with_layout(egui::Layout::top_down(egui::Align::Min), |ui| {
                    ui.spacing_mut().item_spacing.y = 0.0;
                    ui.add(egui::Label::new(RichText::new(&task.name).font(size.font(text_strong, 20.0)).color(kit::pal::text())).wrap());
                    if !task.status.is_empty() {
                        ui.add(egui::Label::new(RichText::new(&task.status).font(size.font(text, 17.0)).color(kit::pal::muted())).wrap());
                    }
                });
            });
        });
        match task.fraction {
            Some(f) if walking => pieces::walk(ui, size, f, None, None, files::walker(ui, cx.settings.get())),
            Some(f) => drop(pieces::bar(ui, size, f, kit::accent())),
            None => drop(ui.spinner()),
        }
    });
    let rect = shown.response.rect.shrink(f32::from(around));
    let radius = size.px(30.0);
    let glow = kit::look().glow;
    if glow > 0.0 {
        fit::soft(ui.painter(), rect, radius, kit::accent().gamma_multiply(0.35 * glow), size.px(14.0), false);
    }
    ui.painter().rect_stroke(rect, radius, egui::Stroke::new(size.px(2.0).max(1.5), kit::accent()), egui::StrokeKind::Inside);
    pressed
}

/// A sticker for a row, in the drawing's 50 by 46.
fn picture(what: Sticker) -> impl Fn(&Painter, Rect) {
    move |painter, rect| sticker::paint_in(painter, sticker::fitted(rect, what, 0.5), what, Default::default())
}

fn lately(ui: &mut egui::Ui, size: Size, cx: &Cx, idle: bool) {
    if cx.notes.is_empty() {
        if idle {
            pieces::nothing(ui, size, Sticker::IglooAsleep, "All quiet", "Installs, downloads and news from friends show up here.");
        }
        return;
    }
    list(ui, size, "Lately", cx.notes.newest_first());
}

fn list<'a>(ui: &mut egui::Ui, size: Size, label: &str, notes: impl Iterator<Item = &'a Notification>) {
    pieces::label(ui, size, label);
    let art = size.fit(egui::Pos2::ZERO).vec(50.0, 46.0);
    for note in notes {
        let (what, color) = match note.level {
            Level::Success => (Sticker::IconOpen, kit::pal::muted()),
            Level::Info => (Sticker::Bell, kit::pal::muted()),
            Level::Error => (Sticker::IceBlock2, Tone::Error.color()),
        };
        let paint = picture(what);
        let said = RowWords { title: &note.title, tag: if note.read { "" } else { "New" }, words: &note.body, color };
        ui.scope(|ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            pieces::row_with(ui, size, Some((art, &paint)), said, |ui| {
                ui.label(RichText::new(&note.time).font(size.font(mono_bold, 15.5)).color(kit::pal::muted()));
            });
        });
    }
}

/// One past session: who helped, how long, the note, and when.
fn past(ui: &mut egui::Ui, size: Size, cx: &Cx, past_help: &[HelpSession], owner: &str) {
    pieces::label(ui, size, &format!("Help from {owner}"));
    let art = size.fit(egui::Pos2::ZERO).vec(50.0, 46.0);
    let mine = buddy::has_buddy(cx.settings.get()).then(|| buddy::of(cx.settings.get()));
    for session in past_help {
        let helped = session.connected.is_some();
        let title = if helped {
            format!("{} helped for {}", session.helper, session.length_words())
        } else {
            format!("{} didn't connect", session.helper)
        };
        let when = mccp_core::time::local_words(session.asked);
        let words = if session.note.is_empty() { when } else { format!("{}\n{when}", session.note) };
        // The player's own buddy for a visit that happened, a lamp left on else.
        let paint = |painter: &Painter, rect: Rect| match &mine {
            Some(d) if helped => kit::buddy::paint_buddy(painter, d, rect.center_bottom(), rect.height(), Default::default()),
            _ => picture(if helped { Sticker::IconCheck } else { Sticker::Lantern })(painter, rect),
        };
        ui.scope(|ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            let said = RowWords { title: &title, tag: "", words: &words, color: kit::pal::muted() };
            pieces::row_with(ui, size, Some((vec2(art.x, art.y), &paint)), said, |_| {});
        });
    }
}

/// One notification: coloured dot, title, details, time.
pub fn notification_row(ui: &mut egui::Ui, note: &Notification) {
    let tone = match note.level {
        Level::Info => Tone::Neutral,
        Level::Success => Tone::Ok,
        Level::Error => Tone::Error,
    };
    kit::split_row(
        ui,
        |ui| {
            ui.horizontal(|ui| {
                ui.add_space(space::XS);
                ui.vertical(|ui| {
                    ui.add_space(5.0);
                    kit::dot(ui, tone.color(), 8.0);
                });
                ui.add_space(space::XS);
                ui.vertical(|ui| {
                    ui.horizontal_wrapped(|ui| {
                        ui.label(RichText::new(&note.title).font(text_strong(14.0)).color(kit::pal::text()));
                        if !note.read {
                            kit::badge(ui, "New", Tone::Accent);
                        }
                    });
                    if !note.body.is_empty() {
                        ui.label(RichText::new(&note.body).font(text(13.0)).color(kit::pal::text_body()));
                    }
                });
            });
        },
        |ui| {
            ui.label(RichText::new(&note.time).font(kit::mono(12.0)).color(kit::pal::muted()));
        },
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::services::{notify::Notifications, settings::SettingsStore, tasks::Tasks};

    #[test]
    fn activity_fits() {
        let mut tasks = Tasks::new(std::sync::Arc::new(|| {}));
        let mut notes = Notifications::default();
        let mut settings = SettingsStore::open(None).0;
        settings.update(|s| s.buddy.name = "Biscuit".into());
        notes.push(Level::Success, "Banada shader pack is saved", "In D:\\Banada downloads.");
        notes.push(Level::Error, "A pack with a very long name indeed didn't install", "The game is still open. Close it, then try again.");
        let (stop, wait) = std::sync::mpsc::channel::<()>();
        tasks.spawn("Updating Banada SMP".to_owned(), move |r| {
            r.progress(Some(0.4), "Getting 14 of 31 mods");
            let _ = wait.recv();
            crate::services::tasks::Ended::Finished(String::new())
        });
        let help = [HelpSession { id: "made-up".into(), helper: "Thomas".into(), asked: 1_790_000_000, connected: Some(1_790_000_060), ended: 1_790_001_500, note: "Fixed the Java version, updated the graphics driver.".into() }];
        // And with enough of them for two lists.
        for n in 0..6 {
            notes.push(Level::Info, format!("News number {n}"), "From a friend.");
        }
        for help in [&help[..], &[]] {
            crate::shell::sizes::fits("Activity", |ui| {
                let ctx = ui.ctx().clone();
                drop(tasks.poll());
                let mut cx = Cx { tasks: &mut tasks, notes: &mut notes, settings: &mut settings, egui: &ctx, friends: &[] };
                show(ui, &mut cx, help, "Thomas");
            });
        }
        notes.clear();
        drop(stop);
    }
}

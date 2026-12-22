//! Activity: work in progress (with Cancel), every notification, and the
//! times the owner helped with this PC.

use banada_core::remote_help::HelpSession;
use banada_ui::{self as kit, space, text, text_strong, Tone};
use eframe::egui::{self, RichText};

use super::page_frame;
use crate::{
    features::Cx,
    services::{
        notify::{Level, Notification},
        tasks::TaskInfo,
    },
};

pub fn show(ui: &mut egui::Ui, cx: &mut Cx, past_help: &[HelpSession], owner: &str) {
    egui::CentralPanel::default().frame(page_frame()).show(ui, |ui| {
        kit::page_scroll(ui, |ui| {
            let any = !cx.notes.is_empty();
            let clear = kit::page_header(ui, "Activity", Some("What Banada is doing, and what it has done."), |ui| {
                any && kit::secondary_button(ui, "Clear", true)
            });
            if clear {
                cx.notes.clear();
                cx.tasks.clear_ended();
            }

            let running: Vec<TaskInfo> = cx.tasks.running().cloned().collect();
            if !running.is_empty() {
                kit::section_label(ui, "In progress");
                ui.add_space(space::S);
                for task in &running {
                    if task_card(ui, task) {
                        cx.tasks.cancel(task.id);
                    }
                    ui.add_space(space::S);
                }
                ui.add_space(space::L);
            }

            kit::section_label(ui, "Notifications");
            ui.add_space(space::S);
            if cx.notes.is_empty() {
                ui.label(
                    RichText::new("Nothing yet. Installs and other work will show up here.").color(kit::pal::muted()),
                );
            } else {
                kit::card(ui, |ui| {
                    for (i, note) in cx.notes.newest_first().enumerate() {
                        if i > 0 {
                            ui.separator();
                        }
                        notification_row(ui, note);
                    }
                });
            }

            if !past_help.is_empty() {
                ui.add_space(space::L);
                kit::section_label(ui, &format!("Help from {owner}"));
                ui.add_space(space::S);
                kit::card(ui, |ui| {
                    for (i, session) in past_help.iter().enumerate() {
                        if i > 0 {
                            ui.separator();
                        }
                        help_row(ui, session);
                    }
                });
            }
        });
    });
}

/// One past session: who helped, how long, the note, and when.
fn help_row(ui: &mut egui::Ui, session: &HelpSession) {
    kit::split_row(
        ui,
        |ui| {
            let title = if session.connected.is_some() {
                format!("{} helped for {}", session.helper, session.length_words())
            } else {
                format!("{} didn't connect", session.helper)
            };
            ui.label(RichText::new(title).font(text_strong(14.0)).color(kit::pal::text()));
            if !session.note.is_empty() {
                ui.label(RichText::new(&session.note).font(text(13.0)).color(kit::pal::text_body()));
            }
        },
        |ui| {
            ui.label(RichText::new(mccp_core::time::local_words(session.asked)).font(kit::mono(12.0)).color(kit::pal::muted()));
        },
    );
}

/// A running task. Returns true if Cancel was pressed.
fn task_card(ui: &mut egui::Ui, task: &TaskInfo) -> bool {
    kit::card(ui, |ui| {
        let ((), cancel) = kit::split_row(
            ui,
            |ui| {
                ui.label(RichText::new(&task.name).font(text_strong(15.0)).color(kit::pal::text()));
                if !task.status.is_empty() {
                    ui.label(RichText::new(&task.status).color(kit::pal::text_body()));
                }
            },
            |ui| task.cancellable && kit::secondary_button(ui, "Cancel", true),
        );
        ui.add_space(space::S);
        match task.fraction {
            Some(f) => {
                kit::progress_bar_live(ui, f, ui.available_width());
            }
            None => {
                ui.spinner();
            }
        }
        cancel
    })
    .inner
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

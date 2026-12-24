//! The Send files feature: files from this PC to the owner, through the
//! site (see `banada_core::upload`). Only approved PCs can. One Send runs as
//! one task, a file at a time, so it shows in Activity with Cancel.

mod outbox;

use std::{
    path::PathBuf,
    sync::{
        atomic::{AtomicBool, AtomicU64, Ordering},
        mpsc::{self, Receiver, Sender},
        Arc,
    },
    thread,
    time::Duration,
};

use banada_core::{
    catalog::Catalog,
    upload::{self, SendError, Start, MAX_NOTE_CHARS},
};
use banada_ui::{self as kit, human_size, plural, space, text, text_strong, Tone};
use eframe::egui::{self, RichText};

use crate::{
    features::{Card, Cx, Feature},
    services::{
        deeds::{Deed, Tool},
        tasks::{Ended, Reporter, TaskId},
    },
};
use outbox::{Item, Outbox};

/// Keep trying this long while the site is out of reach.
const PATIENCE: Duration = Duration::from_secs(3 * 60);

/// How one file went, from the task's thread.
struct Outcome {
    upload: String,
    result: Result<(), Failure>,
}

struct Failure {
    /// `None` when the player stopped it.
    why: Option<String>,
    starts_over: bool,
}

enum Action {
    Pick,
    Remove(String),
    Send,
    Cancel(TaskId),
    ClearSent,
}

pub struct SendFiles {
    outbox: Outbox,
    note: String,
    /// The owner's first name, once the site said it.
    owner: Option<String>,
    running: Option<TaskId>,
    outcomes: (Sender<Outcome>, Receiver<Outcome>),
    /// Why a file wasn't added.
    message: Option<String>,
}

impl SendFiles {
    pub fn new() -> Self {
        SendFiles {
            outbox: Outbox::open(crate::services::dirs::data_dir().ok()),
            note: String::new(),
            owner: None,
            running: None,
            outcomes: mpsc::channel(),
            message: None,
        }
    }

    fn owner(&self) -> &str {
        self.owner.as_deref().unwrap_or("the owner")
    }

    fn send(&mut self, cx: &mut Cx) {
        if self.running.is_some() {
            return;
        }
        self.message = None;
        let items = self.outbox.take_stock();
        if items.is_empty() {
            return;
        }
        let batch = upload::new_id();
        let note: String = self.note.trim().chars().take(MAX_NOTE_CHARS).collect();
        let owner = self.owner().to_owned();
        let tell = self.outcomes.0.clone();
        let name = format!("Sending {} to {owner}", plural(items.len(), "file"));
        let task = cx
            .tasks
            .spawn(name, move |r| run(r, &items, &batch, &note, &owner, &tell));
        cx.tasks.counts_as(task, Deed::Tool(Tool::Send));
        cx.tasks.keep_private(task);
        self.running = Some(task);
        self.note.clear();
    }

    fn perform(&mut self, cx: &mut Cx, action: Action) {
        match action {
            Action::Pick => {
                if let Some(paths) = rfd::FileDialog::new()
                    .set_title("Choose files to send")
                    .pick_files()
                {
                    self.message = self.outbox.add(paths);
                }
            }
            Action::Remove(upload) => self.outbox.remove(&upload),
            Action::Send => self.send(cx),
            Action::Cancel(task) => cx.tasks.cancel(task),
            Action::ClearSent => self.outbox.clear_sent(),
        }
    }
}

/// The task: send every file, and say how each went.
fn run(
    r: &Reporter,
    items: &[Item],
    batch: &str,
    note: &str,
    owner: &str,
    tell: &Sender<Outcome>,
) -> Ended {
    let (server, turn) = match crate::services::account::social_server() {
        Ok(s) => s,
        Err(e) => return Ended::Failed(e.user_message()),
    };
    let total: u64 = items.iter().map(|i| i.size).sum();
    let mut before = 0u64;
    let mut arrived = 0;
    let mut last_problem = String::new();
    for (n, item) in items.iter().enumerate() {
        let start = Start {
            upload: item.upload.clone(),
            batch: batch.to_owned(),
            name: item.name.clone(),
            size: item.size,
            note: note.to_owned(),
        };
        let sender = upload::Sender {
            server: &server,
            cancel: Arc::new(AtomicBool::new(false)),
            sent: Arc::new(AtomicU64::new(0)),
            patience: PATIENCE,
        };
        let status = match items.len() {
            1 => format!("Sending {}", item.name),
            all => format!("Sending {} ({} of {all})", item.name, n + 1),
        };
        // The sending blocks, so it gets a thread, and this one reports.
        let result = thread::scope(|s| {
            let sending = s.spawn(|| sender.send(&item.path, &start));
            while !sending.is_finished() {
                if r.is_cancelled() {
                    sender.cancel.store(true, Ordering::Relaxed);
                }
                let sent = before + sender.sent.load(Ordering::Relaxed);
                r.progress(
                    Some(if total == 0 {
                        1.0
                    } else {
                        sent as f32 / total as f32
                    }),
                    status.as_str(),
                );
                thread::sleep(Duration::from_millis(100));
            }
            sending
                .join()
                .unwrap_or(Err(SendError::Offline("it crashed".into())))
        });
        before += item.size;
        if matches!(result, Err(SendError::SignInFirst)) {
            crate::services::account::heard(401, turn);
        }
        let stop = result.as_ref().is_err_and(SendError::stops_all);
        let result = result.map_err(|e| {
            crate::services::log::error_local(format!(
                "send files: {} ({} bytes): {e:?}",
                item.name, item.size
            ));
            // For the log that is sent: what went wrong, not which file.
            let kind = format!("{e:?}");
            let kind = kind.split(['(', ' ']).next().unwrap_or_default();
            crate::services::log::info(format!(
                "send files: a file of {} bytes didn't go: {kind}",
                item.size
            ));
            last_problem = e.message(owner);
            let stopped = matches!(e, SendError::Cancelled);
            Failure {
                why: (!stopped).then(|| last_problem.clone()),
                starts_over: e.starts_over(),
            }
        });
        arrived += usize::from(result.is_ok());
        let _ = tell.send(Outcome {
            upload: item.upload.clone(),
            result,
        });
        if stop {
            break;
        }
    }
    let so_far = format!("{arrived} of {} sent.", plural(items.len(), "file"));
    if arrived == items.len() {
        Ended::Finished(format!("Sent to {owner}."))
    } else if r.is_cancelled() {
        Ended::Cancelled(format!("Stopped. {so_far}"))
    } else if items.len() == 1 {
        Ended::Failed(last_problem)
    } else {
        Ended::Failed(format!("{so_far} {last_problem}"))
    }
}

impl Feature for SendFiles {
    fn id(&self) -> &'static str {
        "send"
    }

    fn title(&self) -> &str {
        "Send files"
    }

    fn icon(&self) -> kit::Icon {
        kit::Icon::Upload
    }

    fn news(&self) -> Option<String> {
        if self.running.is_some() {
            return Some(format!("Sending files to {}", self.owner()));
        }
        match self.outbox.waiting().count() {
            0 => None,
            n => Some(format!("{} not sent yet", plural(n, "file"))),
        }
    }

    fn card(&self) -> Card {
        Card {
            title: "Send files".into(),
            status: match self.outbox.waiting().count() {
                0 => format!("Screenshots, worlds or logs, to {}.", self.owner()),
                n => format!("{} not sent yet.", plural(n, "file")),
            },
            badge: self.running.map(|_| ("Sending".to_owned(), Tone::Accent)),
            action: None,
        }
    }

    fn catalog_changed(&mut self, catalog: &Catalog, _cx: &mut Cx) {
        self.owner.clone_from(&catalog.owner);
    }

    fn poll(&mut self, cx: &mut Cx) {
        while let Ok(Outcome { upload, result }) = self.outcomes.1.try_recv() {
            match result {
                Ok(()) => self
                    .outbox
                    .arrived(&upload, crate::services::local_timestamp()),
                Err(f) => self.outbox.failed(&upload, f.why, f.starts_over),
            }
        }
        if self
            .running
            .is_some_and(|t| cx.tasks.get(t).is_none_or(|t| !t.running()))
        {
            self.running = None;
        }
    }

    fn ui(&mut self, ui: &mut egui::Ui, cx: &mut Cx) {
        let dropped: Vec<PathBuf> = ui.ctx().input(|i| {
            i.raw
                .dropped_files
                .iter()
                .map(|f| f.path().to_path_buf())
                .collect()
        });
        if !dropped.is_empty() {
            self.message = self.outbox.add(dropped);
        }
        let mut action = None;
        kit::page_scroll(ui, |ui| self.draw(ui, cx, &mut action));
        if let Some(action) = action {
            self.perform(cx, action);
        }
    }
}

// ----------------------------------------------------------------- Drawing ---

impl SendFiles {
    fn draw(&mut self, ui: &mut egui::Ui, cx: &Cx, action: &mut Option<Action>) {
        let subtitle = format!(
            "Screenshots, worlds, logs or anything else, straight to {}. Up to 2 GB a file.",
            self.owner()
        );
        kit::page_header(ui, "Send files", Some(&subtitle), |_| ());
        // With nothing sent yet there is only the one column to fill.
        let sent = self.outbox.sent().next().is_some();
        let mut draw = |ui: &mut egui::Ui, side: kit::Side| {
            if side == kit::Side::Right {
                self.draw_sent(ui, action);
                return;
            }
            if drop_zone(ui) {
                *action = Some(Action::Pick);
            }
            if let Some(message) = &self.message {
                ui.add_space(space::S);
                ui.label(RichText::new(message).color(kit::pal::amber()));
            }
            self.draw_sending(ui, cx, action);
            self.draw_waiting(ui, action);
        };
        if sent {
            kit::split_wide(ui, 1100.0, 0.55, draw);
        } else {
            draw(ui, kit::Side::Left);
        }
    }

    fn draw_sending(&self, ui: &mut egui::Ui, cx: &Cx, action: &mut Option<Action>) {
        let Some(task) = self.running.and_then(|t| cx.tasks.get(t)) else {
            return;
        };
        ui.add_space(space::L);
        kit::card(ui, |ui| {
            let ((), cancel) = kit::split_row(
                ui,
                |ui| {
                    ui.label(RichText::new(&task.status).color(kit::pal::text()));
                },
                |ui| {
                    let cancel = task.cancellable && kit::small_button(ui, "Cancel", true);
                    if let Some(f) = task.fraction {
                        ui.label(
                            RichText::new(format!("{:.0}%", f * 100.0))
                                .font(kit::mono(12.0))
                                .color(kit::pal::muted()),
                        );
                    }
                    cancel
                },
            );
            if cancel {
                *action = Some(Action::Cancel(task.id));
            }
            kit::progress_bar_live(ui, task.fraction.unwrap_or(0.0), ui.available_width());
        });
    }

    fn draw_waiting(&mut self, ui: &mut egui::Ui, action: &mut Option<Action>) {
        let (count, bytes) = self
            .outbox
            .waiting()
            .fold((0, 0), |(n, b), i| (n + 1, b + i.size));
        if count == 0 {
            return;
        }
        let idle = self.running.is_none();
        let owner = self.owner().to_owned();
        ui.add_space(space::XL);
        kit::section_label(ui, "To send");
        ui.add_space(space::S);
        kit::card(ui, |ui| {
            for (n, item) in self.outbox.waiting().enumerate() {
                if n > 0 {
                    ui.separator();
                }
                let ((), remove) = kit::split_row(
                    ui,
                    |ui| {
                        ui.label(
                            RichText::new(&item.name)
                                .font(text_strong(14.0))
                                .color(kit::pal::text()),
                        );
                        if let Some(problem) = &item.problem {
                            ui.label(RichText::new(problem).color(kit::pal::error()));
                        }
                    },
                    |ui| {
                        let remove = kit::link(ui, "Remove", kit::accent(), idle);
                        ui.label(
                            RichText::new(human_size(item.size))
                                .font(kit::mono(12.0))
                                .color(kit::pal::muted()),
                        );
                        remove
                    },
                );
                if remove {
                    *action = Some(Action::Remove(item.upload.clone()));
                }
            }
            if idle {
                ui.add_space(space::M);
                kit::form::text_field_hint(
                    ui,
                    &mut self.note,
                    true,
                    &format!("A note for {owner}, if you like"),
                );
                ui.add_space(space::M);
                let label = format!("Send {} ({})", plural(count, "file"), human_size(bytes));
                if kit::primary_button(ui, &label, true) {
                    *action = Some(Action::Send);
                }
            }
        });
    }

    fn draw_sent(&self, ui: &mut egui::Ui, action: &mut Option<Action>) {
        if self.outbox.sent().next().is_none() {
            return;
        }
        let ((), clear) = kit::split_row(
            ui,
            |ui| kit::section_label(ui, "Sent"),
            |ui| kit::link(ui, "Clear list", kit::accent(), true),
        );
        if clear {
            *action = Some(Action::ClearSent);
        }
        ui.add_space(space::S);
        kit::card(ui, |ui| {
            for (n, item) in self.outbox.sent().enumerate() {
                if n > 0 {
                    ui.separator();
                }
                kit::split_row(
                    ui,
                    |ui| {
                        ui.label(RichText::new(&item.name).color(kit::pal::text()));
                    },
                    |ui| {
                        let when = item.sent.as_deref().unwrap_or("");
                        let line = format!("{} · {when}", human_size(item.size));
                        ui.label(
                            RichText::new(line)
                                .font(kit::mono(12.0))
                                .color(kit::pal::muted()),
                        );
                    },
                );
            }
        });
    }
}

/// The dashed box to drop files on; a click chooses them instead.
fn drop_zone(ui: &mut egui::Ui) -> bool {
    let hovering = ui.ctx().input(|i| !i.raw.hovered_files.is_empty());
    let (rect, response) = ui.allocate_exact_size(
        egui::vec2(ui.available_width(), 130.0),
        egui::Sense::click(),
    );
    response.widget_info(|| {
        egui::WidgetInfo::labeled(
            egui::Role::Button,
            true,
            "Drop files here or click to choose them",
        )
    });
    let lit = hovering || response.hovered();
    let color = if lit {
        kit::accent()
    } else {
        kit::pal::muted().gamma_multiply(0.6)
    };
    let points = [
        rect.left_top(),
        rect.right_top(),
        rect.right_bottom(),
        rect.left_bottom(),
        rect.left_top(),
    ];
    let painter = ui.painter();
    if hovering {
        painter.rect_filled(rect, 0.0, kit::accent().gamma_multiply(0.06));
    }
    painter.extend(egui::Shape::dashed_line(
        &points,
        egui::Stroke::new(1.0, color),
        4.0,
        4.0,
    ));
    let icon = egui::Rect::from_center_size(
        rect.center() - egui::vec2(0.0, 30.0),
        egui::Vec2::splat(26.0),
    );
    kit::paint::icon(painter, icon, kit::Icon::Upload, color);
    let line = |y: f32, words: &str, font, color| {
        painter.text(
            rect.center() + egui::vec2(0.0, y),
            egui::Align2::CENTER_CENTER,
            words,
            font,
            color,
        );
    };
    line(6.0, "Drop files here", text_strong(16.0), kit::pal::text());
    line(
        30.0,
        "or click to choose them",
        text(14.0),
        kit::pal::muted(),
    );
    response
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .clicked()
}

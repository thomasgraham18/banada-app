//! The install page: what the worker has told us about one install.

use banada_core::install::Progress;
use banada_ui::{self as kit, space, text};
use eframe::egui::{self, Align, Align2, Layout, Margin, RichText, Sense, Stroke, Vec2};

use super::{theme::*, view::*, worker::GameView, Action};

/// The five steps shown on the install page, in order.
pub(super) const STEPS: [&str; 5] = [
    "download pack",
    "verify files",
    "extract files",
    "copy into game folder",
    "done",
];
pub(super) const STEP_TITLES: [&str; 5] = [
    "downloading pack",
    "verifying files",
    "extracting files",
    "copying into game folder",
    "done",
];

pub(super) struct LogLine {
    pub(super) time: String,
    pub(super) text: String,
}

pub(super) enum Outcome {
    Done(String),
    Failed(String),
    Cancelled(String),
}

/// The install page: what the worker has told us about one install.
pub(super) struct InstallPage {
    /// Matches the page to worker events.
    pub(super) pack_id: String,
    /// What the player sees: names, not ids.
    pub(super) pack_name: String,
    pub(super) game_name: String,
    pub(super) file_count: usize,
    /// False for packs that only write to Documents/AppData.
    pub(super) needs_game: bool,
    /// Index into `STEPS` of the step that is running (or failed).
    pub(super) phase: usize,
    /// Progress through the current step, 0.0 to 1.0.
    pub(super) fraction: f32,
    /// The file being worked on right now.
    pub(super) file: String,
    /// The current file is being copied from the installed version and
    /// checked, not downloaded (an update that reuses unchanged files).
    pub(super) reusing: bool,
    pub(super) log: Vec<LogLine>,
    /// Log milestones already written (so each is written once).
    pub(super) logged: std::collections::HashSet<&'static str>,
    pub(super) outcome: Option<Outcome>,
    pub(super) cancelling: bool,
}

impl InstallPage {
    pub(super) fn new(view: &GameView) -> Self {
        let file_count = view.info.as_ref().map_or(0, |i| i.file_count);
        let needs_game = view.info.as_ref().is_none_or(|i| i.needs_game);
        let mut page = InstallPage {
            pack_id: view.entry.id.clone(),
            pack_name: view.entry.name.clone(),
            game_name: view.entry.game_name().to_owned(),
            file_count,
            needs_game,
            phase: 0,
            fraction: 0.0,
            file: String::new(),
            reusing: false,
            log: Vec::new(),
            logged: Default::default(),
            outcome: None,
            cancelling: false,
        };
        page.log(if needs_game {
            "looking for the game folder".to_owned()
        } else {
            let to = view.info.as_ref().map_or("", |i| i.installs_to.as_str());
            format!("installs to {to} (no game folder needed)")
        });
        page
    }

    /// Label of the copy step: packs without game files don't touch the game.
    pub(super) fn step_label(&self, i: usize, titles: bool) -> &'static str {
        match (i, self.needs_game, titles) {
            (0, _, false) if self.reusing => "check existing files",
            (0, _, true) if self.reusing => "checking existing files",
            (3, false, false) => "copy into place",
            (3, false, true) => "copying into place",
            (_, _, false) => STEPS[i],
            (_, _, true) => STEP_TITLES[i],
        }
    }

    pub(super) fn log(&mut self, text: impl Into<String>) {
        self.log.push(LogLine {
            time: local_hms(),
            text: text.into(),
        });
    }

    pub(super) fn log_once(&mut self, key: &'static str, text: impl Into<String>) {
        if self.logged.insert(key) {
            self.log(text);
        }
    }

    pub(super) fn running(&self) -> bool {
        self.outcome.is_none()
    }

    /// Cancelling is only possible until the first game file is replaced.
    pub(super) fn can_cancel(&self) -> bool {
        self.running() && !self.cancelling && self.phase <= 2
    }

    /// Progress through the whole install (all steps), 0.0 to 1.0, for the
    /// app's task list.
    pub(super) fn overall_fraction(&self) -> f32 {
        let steps = (STEPS.len() - 1) as f32; // "done" isn't a step of work
        ((self.phase as f32 + self.fraction) / steps).clamp(0.0, 1.0)
    }

    pub(super) fn on_progress(&mut self, p: Progress) {
        let ratio = |done: f64, total: f64| {
            if total <= 0.0 {
                1.0
            } else {
                (done / total).clamp(0.0, 1.0) as f32
            }
        };
        let show = |f: &str| f.replace('/', "\\");
        match p {
            Progress::Downloading {
                done,
                total,
                file,
                reusing,
            } => {
                self.phase = 0;
                self.reusing = reusing;
                self.fraction = ratio(done as f64, total as f64);
                self.file = show(&file);
                self.log_once(
                    "fetch",
                    format!(
                        "fetching {} ({})",
                        plural(self.file_count, "file"),
                        human_size(total)
                    ),
                );
                if done == total {
                    self.log_once("fetched", format!("downloaded {}", human_size(total)));
                }
            }
            Progress::Verifying { done, total, file } => {
                self.phase = 1;
                self.fraction = ratio(done as f64, total as f64);
                if !file.is_empty() {
                    self.file = show(&file);
                }
                self.log_once("verify", format!("verifying {}", plural(total, "file")));
                if done == total {
                    self.log_once("checksum", "checksum ok");
                }
            }
            Progress::Extracting { done, total, file } => {
                self.phase = 2;
                self.fraction = ratio(done as f64, total as f64);
                if !file.is_empty() {
                    self.file = show(&file);
                }
                self.log_once("extract", format!("extracting {}", plural(total, "mod")));
            }
            Progress::Copying { done, total, file } => {
                self.phase = 3;
                self.fraction = ratio(done as f64, total as f64);
                if !file.is_empty() {
                    self.file = show(&file);
                }
                let text = self.step_label(3, true);
                self.log_once("copy", text);
            }
            Progress::BackedUp { file } => {
                self.log(format!("backup  {} → .banada\\backup\\", show(&file)));
            }
        }
    }
}

// ----------------------------------------------------------- Install page ---

/// Local wall-clock time as HH:MM:SS, for the log.
fn local_hms() -> String {
    crate::services::local_time_hms()
}

/// "copy into game folder" -> "Copy into game folder".
fn capitalized(s: &str) -> String {
    let mut chars = s.chars();
    chars
        .next()
        .map(|c| c.to_uppercase().chain(chars).collect())
        .unwrap_or_default()
}

/// The marker in front of a step: a small hollow circle that glows (the
/// Line Igloo timeline node).
#[derive(Clone, Copy)]
enum StepMark {
    Done,
    Running,
    Failed,
    Waiting,
}

fn paint_step_mark(ui: &egui::Ui, center: egui::Pos2, mark: StepMark) {
    let p = ui.painter();
    match mark {
        StepMark::Done => {
            kit::paint::neon_circle(p, center, 6.0, 2.0, kit::pal::mint());
            p.circle_filled(center, 2.5, kit::pal::mint());
        }
        StepMark::Running => {
            kit::paint::neon_circle(p, center, 6.0, 2.0, accent());
        }
        StepMark::Failed => {
            kit::paint::neon_circle(p, center, 6.0, 2.0, kit::pal::error());
            p.circle_filled(center, 2.5, kit::pal::error());
        }
        StepMark::Waiting => {
            p.circle_stroke(center, 6.5, Stroke::new(1.0, line()));
        }
    }
}

pub(super) fn draw_install_page(ui: &mut egui::Ui, page: &InstallPage) -> Option<Action> {
    let mut action = None;
    let running = page.running();

    // ---- the page: a centred column, at most 760 px wide
    egui::CentralPanel::default()
        .frame(egui::Frame::new().inner_margin(Margin {
            left: space::XL as i8,
            right: space::XL as i8,
            top: space::XL as i8,
            bottom: space::M as i8,
        }))
        .show(ui, |ui| {
            let width = ui.available_width().min(760.0);
            let left = ((ui.available_width() - width) / 2.0).max(0.0);
            ui.horizontal_top(|ui| {
                ui.add_space(left);
                ui.vertical(|ui| {
                    ui.set_width(width);
                    ui.spacing_mut().item_spacing.y = 0.0;

                    // Header.
                    kit::eyebrow(ui, &format!("Mods  /  {}", page.game_name));
                    ui.add_space(2.0);
                    let title = match &page.outcome {
                        None => format!("Installing {}", page.pack_name),
                        Some(Outcome::Done(_)) => format!("Installed {}", page.pack_name),
                        Some(Outcome::Failed(_)) => format!("Couldn't install {}", page.pack_name),
                        Some(Outcome::Cancelled(_)) => {
                            format!("Install of {} cancelled", page.pack_name)
                        }
                    };
                    kit::heading(ui, &title);
                    ui.add_space(space::L);

                    // Progress card: step title, percentage, bar, current file.
                    let failed = matches!(page.outcome, Some(Outcome::Failed(_)));
                    kit::card(ui, |ui| {
                        ui.spacing_mut().item_spacing.y = 0.0;
                        let step = if page.cancelling && running {
                            "Stopping…".to_owned()
                        } else {
                            capitalized(page.step_label(page.phase, true))
                        };
                        ui.horizontal(|ui| {
                            kit::mono_label(ui, &step, 13.0, accent(), 0.1);
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                let percent = format!("{:.0}%", page.overall_fraction() * 100.0);
                                ui.label(
                                    RichText::new(percent).font(regular(13.0)).color(accent()),
                                );
                            });
                        });
                        ui.add_space(space::M);
                        if running {
                            kit::progress_bar_live(
                                ui,
                                page.overall_fraction(),
                                ui.available_width(),
                            );
                        } else {
                            kit::progress_bar(ui, page.overall_fraction(), ui.available_width());
                        }
                        ui.add_space(space::M);
                        let current = if page.file.is_empty() {
                            "Preparing…".to_string()
                        } else {
                            page.file.clone()
                        };
                        ui.label(
                            RichText::new(current)
                                .font(regular(12.0))
                                .color(kit::pal::muted()),
                        );
                        ui.add_space(space::L);

                        // The steps.
                        for i in 0..STEPS.len() {
                            let name = capitalized(page.step_label(i, false));
                            let (rect, _) = ui.allocate_exact_size(
                                Vec2::new(ui.available_width(), 30.0),
                                Sense::hover(),
                            );
                            let (mark, color, font) = if failed && i == page.phase {
                                (StepMark::Failed, kit::pal::text(), kit::text_medium(14.0))
                            } else if i < page.phase
                                || matches!(page.outcome, Some(Outcome::Done(_)))
                            {
                                (StepMark::Done, kit::pal::text_body(), text(14.0))
                            } else if i == page.phase && running {
                                (StepMark::Running, kit::pal::text(), kit::text_medium(14.0))
                            } else {
                                (StepMark::Waiting, kit::pal::muted(), text(14.0))
                            };
                            let y = rect.center().y;
                            paint_step_mark(ui, egui::pos2(rect.left() + 8.0, y), mark);
                            ui.painter().text(
                                egui::pos2(rect.left() + 28.0, y),
                                Align2::LEFT_CENTER,
                                name,
                                font,
                                color,
                            );
                        }
                    });
                    ui.add_space(space::M);

                    // The log.
                    kit::card_frame()
                        .inner_margin(Margin::same(space::M as i8))
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            kit::section_label(ui, "Log");
                            ui.add_space(space::S);
                            egui::ScrollArea::vertical()
                                .max_height(150.0)
                                .auto_shrink([false, true])
                                .stick_to_bottom(true)
                                .show(ui, |ui| {
                                    ui.spacing_mut().item_spacing.y = 4.0;
                                    for line in &page.log {
                                        ui.label(
                                            RichText::new(format!("{}  {}", line.time, line.text))
                                                .font(regular(12.0))
                                                .color(kit::pal::muted()),
                                        );
                                    }
                                });
                        });
                    ui.add_space(space::L);

                    // Footer row: a note (or the result) and the button.
                    ui.horizontal(|ui| {
                        let (note, color) = match &page.outcome {
                            None => (
                                "Your original files are backed up before anything is copied."
                                    .to_string(),
                                kit::pal::muted(),
                            ),
                            Some(Outcome::Done(m)) => (m.clone(), kit::pal::mint()),
                            Some(Outcome::Failed(m)) => (m.clone(), kit::pal::error()),
                            Some(Outcome::Cancelled(m)) => (m.clone(), kit::pal::muted()),
                        };
                        let button_width = 200.0;
                        ui.allocate_ui_with_layout(
                            Vec2::new((width - button_width - space::M).max(100.0), 40.0),
                            Layout::left_to_right(Align::Center),
                            |ui| {
                                ui.add(egui::Label::new(RichText::new(note).color(color)).wrap());
                            },
                        );
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if running {
                                if kit::secondary_button(ui, "Cancel  (Esc)", page.can_cancel()) {
                                    action = Some(Action::Cancel);
                                }
                            } else if kit::primary_button(ui, "Back to Mods", true) {
                                action = Some(Action::PageBack);
                            }
                        });
                    });
                });
            });
        });
    action
}

//! What the worker has told us about one install, shown beside its crate.

use banada_core::install::Progress;

use super::{view::*, worker::GameView};

/// The five steps of an install, in order.
pub(super) const STEPS: [&str; 5] = [
    "Download",
    "Check the files",
    "Unpack",
    "Put into the game",
    "Done",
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
    Failed,
    Cancelled,
}

/// One install, from the press to its end.
pub(super) struct Job {
    /// Matches it to worker events.
    pub(super) pack_id: String,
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

impl Job {
    pub(super) fn new(view: &GameView) -> Self {
        let file_count = view.info.as_ref().map_or(0, |i| i.file_count);
        let needs_game = view.info.as_ref().is_none_or(|i| i.needs_game);
        let mut job = Job {
            pack_id: view.entry.id.clone(),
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
        job.log(if needs_game {
            "looking for the game folder".to_owned()
        } else {
            let to = view.info.as_ref().map_or("", |i| i.installs_to.as_str());
            format!("installs to {to} (no game folder needed)")
        });
        job
    }

    /// Label of the copy step: packs without game files don't touch the game.
    pub(super) fn step_label(&self, i: usize, titles: bool) -> &'static str {
        match (i, self.needs_game, titles) {
            (0, _, false) if self.reusing => "Check existing files",
            (0, _, true) if self.reusing => "checking existing files",
            (3, false, false) => "Put into place",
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
            Progress::Downloading { done, total, file, reusing } => {
                self.phase = 0;
                self.reusing = reusing;
                self.fraction = ratio(done as f64, total as f64);
                self.file = show(&file);
                self.log_once(
                    "fetch",
                    format!("fetching {} ({})", plural(self.file_count, "file"), human_size(total)),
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

/// Local wall-clock time as HH:MM:SS, for the log.
fn local_hms() -> String {
    crate::services::local_time_hms()
}

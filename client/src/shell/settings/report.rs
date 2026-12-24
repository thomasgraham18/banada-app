//! "Send to Thomas": the note, its sending, and the diagnostics that go with it.

use eframe::egui;

use crate::services::{
    content::ContentChecks,
    updates::{self, Status, Updates},
};

/// The player's note, and the send in progress or its result.
#[derive(Default)]
pub struct ReportForm {
    pub(super) note: String,
    sending: Option<std::sync::mpsc::Receiver<Result<(), String>>>,
    /// How the last send went (text, is a problem).
    pub(super) result: Option<(String, bool)>,
}

impl ReportForm {
    /// Take in how a send in progress ended. To be called each frame.
    pub fn heard(&mut self, ctx: &egui::Context) {
        let Some(rx) = &self.sending else { return };
        let Ok(result) = rx.try_recv() else {
            ctx.request_repaint_after(std::time::Duration::from_millis(200));
            return;
        };
        self.sending = None;
        self.result = Some(match result {
            Ok(()) => ("Sent. Thanks!".to_owned(), false),
            Err(why) => (why, true),
        });
        if self.result.as_ref().is_some_and(|r| !r.1) {
            self.note.clear();
        }
    }

    /// The note, whether it is on its way, and how the last one went (text,
    /// is a problem).
    pub fn parts(&mut self) -> (&mut String, bool, Option<&(String, bool)>) {
        (&mut self.note, self.sending.is_some(), self.result.as_ref())
    }

    pub(super) fn sending(&self) -> bool {
        self.sending.is_some()
    }

    pub fn send(&mut self, updates: &Updates, content: &ContentChecks) {
        self.result = None;
        self.sending = Some(crate::services::report::send_report(diagnostics_text(updates, content), self.note.clone()));
    }
}

/// The send button's words.
pub(super) fn send_label(content: &ContentChecks) -> String {
    match content.owner() {
        Some(name) => format!("Send to {name}"),
        None => "Send report".to_owned(),
    }
}

/// What goes with a note.
pub const WITH_NOTE: &str = "Banada adds its diagnostics (versions, folders, recent errors; paths to your own files are left out) \
     and what Check my PC finds (Windows and its updates, hardware, temperatures, crashes, antivirus, Java).";

/// Which kind of copy of Banada this is.
pub(super) fn copy_kind() -> &'static str {
    use crate::services::dirs;
    if dirs::is_portable() {
        "Portable"
    } else if dirs::is_loose() {
        "Not installed"
    } else {
        "Installed"
    }
}

pub(super) fn diagnostics_text(updates: &Updates, content: &ContentChecks) -> String {
    use crate::services::{diagnostics, dirs};
    let status = match updates.status() {
        Status::NotChecked => "not checked".to_owned(),
        Status::Checking => "checking".to_owned(),
        Status::UpToDate { checked_at } => format!("up to date (checked {checked_at})"),
        Status::Available(r) => format!("{} available", r.version),
        Status::Failed(m) => format!("check failed: {m}"),
    };
    diagnostics::report(&diagnostics::Facts {
        version: updates::CURRENT,
        windows: diagnostics::windows_version(),
        copy: copy_kind(),
        data_dir: dirs::get().map(|d| d.data()),
        server: crate::services::SERVER_URL,
        content: content.line(),
        updates: status,
        errors: crate::services::log::recent_errors(),
    })
}

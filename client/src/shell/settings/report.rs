//! "Send to Thomas": the note, its sending, and the diagnostics that go with it.

use banada_ui::{self as kit, space, text_strong};
use eframe::egui::{self, RichText};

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
    pub(super) fn poll(&mut self, ctx: &egui::Context) {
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

    pub(super) fn sending(&self) -> bool {
        self.sending.is_some()
    }

    pub(super) fn send(&mut self, updates: &Updates, content: &ContentChecks) {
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
pub(super) const WITH_NOTE: &str = "Banada adds its diagnostics (versions, folders, recent errors; paths to your own files are left out) \
     and what Check my PC finds (Windows and its updates, hardware, temperatures, crashes, antivirus, Java).";

/// Send the diagnostics with a note to the owner, so friends don't have to
/// copy and paste (or photograph) anything. As Check my PC shows it.
pub fn report_card(ui: &mut egui::Ui, form: &mut ReportForm, updates: &Updates, content: &ContentChecks) {
    form.poll(ui.ctx());
    let owner = content.owner().unwrap_or("the person who runs the server");
    kit::card(ui, |ui| {
        ui.label(RichText::new("Something wrong?").font(text_strong(15.0)).color(kit::pal::text()));
        ui.add_space(space::S);
        ui.label(RichText::new(format!("Send {owner} a note, with details of this PC.")).color(kit::pal::text_body()))
            .on_hover_text(WITH_NOTE);
        ui.add_space(space::S);
        let sending = form.sending();
        ui.add_enabled(
            !sending,
            egui::TextEdit::multiline(&mut form.note)
                .desired_rows(2)
                .desired_width(f32::INFINITY)
                .char_limit(500)
                .hint_text(RichText::new("What happened? (optional)").color(kit::pal::muted())),
        );
        ui.add_space(space::S);
        ui.horizontal_wrapped(|ui| {
            if kit::secondary_button(ui, &send_label(content), !sending) {
                form.send(updates, content);
            }
            if sending {
                ui.spinner();
            } else if let Some((text, problem)) = &form.result {
                ui.label(RichText::new(text).color(if *problem { kit::pal::error() } else { kit::pal::mint() }));
            }
        });
    });
}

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

//! What Banada tells the owner, besides the requests themselves:
//!
//! * **Outcomes:** after an install, update, removal or download, one tiny
//!   line (`POST /event`): which pack, which version, done or failed and the
//!   plain-English reason. Only when the player left the usage id on
//!   (Settings), because the owner needs the id to know who it was.
//!   A failure also carries a short description of the PC (`services::pc`),
//!   since that is often the reason.
//! * **Reports:** "Send to Thomas" on Settings posts the diagnostics text
//!   (already redacted), the PC's description and the player's own note
//!   (`POST /report`).
//!
//! Both go to Banada's own site only, in the background, and a failure is
//! only logged: the server may simply be off.

use std::{sync::mpsc, thread};

use super::log;

/// Report how an install, update, removal or download went. `action` is
/// "install", "update", "repair", "remove" or "download"; `error` is what the
/// player was told, for a failure. Fire and forget.
pub fn outcome(action: &'static str, pack: &str, version: &str, error: Option<&str>) {
    // The player asked not to be logged: outcomes are usage, so none.
    if !super::client_id().is_some_and(|id| id.usage) {
        return;
    }
    let failed = error.is_some();
    let mut body = serde_json::json!({
        "action": action,
        "pack": pack,
        "version": version,
        "ok": error.is_none(),
        "error": error,
    });
    thread::spawn(move || {
        if failed {
            body["pc"] = serde_json::json!(super::pc::gather());
        }
        let result = super::server().and_then(|s| s.post_json("/event", &body));
        if let Err(e) = result {
            log::info(format!(
                "couldn't send an outcome (the server may be off): {e}"
            ));
        }
    });
}

/// Send the diagnostics and the player's note to the owner. The answer
/// arrives on the receiver: `Err` holds what to tell the player.
pub fn send_report(text: String, note: String) -> mpsc::Receiver<Result<(), String>> {
    let (tx, rx) = mpsc::channel();
    thread::spawn(move || {
        let body =
            serde_json::json!({ "text": text, "note": note.trim(), "pc": super::pc::gather() });
        let result = super::server().and_then(|s| s.post_json("/report", &body)).map_err(|e| {
            log::error(format!("couldn't send the report: {e}"));
            "Couldn't send it: the server may be off right now. Try again later, or use Copy diagnostics.".to_owned()
        });
        let _ = tx.send(result);
    });
    rx
}

//! What the library shows: which games and packs, and what each offers.

use banada_ui::{crate_art::Crate, pal};
use eframe::egui::Color32;

use super::{
    worker::{self, GameView},
    Action, Row, Tab,
};

// ---------------------------------------------------------------- Helpers ---

pub(super) use banada_ui::{human_size, plural};

pub(super) struct Group {
    pub(super) id: String,
    pub(super) name: String,
    pub(super) count: usize,
}

/// The games on the left, in server order, that match the filter.
pub(super) fn groups(rows: &[Row], filter: &str) -> Vec<Group> {
    let needle = filter.trim().to_lowercase();
    let mut out: Vec<Group> = Vec::new();
    for row in rows {
        let e = &row.view.entry;
        let matches = needle.is_empty()
            || e.game_name().to_lowercase().contains(&needle)
            || e.name.to_lowercase().contains(&needle)
            || e.id.to_lowercase().contains(&needle);
        if !matches {
            continue;
        }
        match out.iter_mut().find(|g| g.id == e.game_id()) {
            Some(g) => g.count += 1,
            None => out.push(Group {
                id: e.game_id().to_owned(),
                name: e.game_name().to_owned(),
                count: 1,
            }),
        }
    }
    out
}

pub(super) enum Status {
    Unavailable,
    NotInstalled,
    Unfinished,
    /// The install record is unreadable; offer Repair.
    Damaged,
    Installed(String),
    UpdateAvailable { installed: String, latest: String },
}

pub(super) fn status_of(view: &GameView) -> Status {
    match (&view.installed, &view.latest) {
        (Some(i), _) if i.damaged => Status::Damaged,
        (Some(i), _) if !i.complete => Status::Unfinished,
        (Some(i), Some(latest)) if crate::features::is_newer(latest, &i.version) => Status::UpdateAvailable {
            installed: i.version.clone(),
            latest: latest.clone(),
        },
        (Some(i), _) => Status::Installed(i.version.clone()),
        (None, Some(_)) => Status::NotInstalled,
        (None, None) => Status::Unavailable,
    }
}

/// How a status is written under a crate.
pub(super) fn status_words(status: &Status) -> (Color32, &'static str) {
    match status {
        Status::Installed(_) => (pal::mint(), "Installed"),
        Status::UpdateAvailable { .. } => (pal::amber(), "Update"),
        Status::Unfinished => (pal::amber(), "Unfinished"),
        Status::Damaged => (pal::error(), "Needs repair"),
        Status::NotInstalled => (pal::muted(), "Not installed"),
        Status::Unavailable => (pal::muted(), "Unavailable"),
    }
}

/// How a pack's crate stands: open only while its mod is in the game.
pub(super) fn crate_of(row: &Row) -> Crate {
    match status_of(&row.view) {
        Status::Installed(_) => Crate::In,
        Status::UpdateAvailable { .. } => Crate::Newer,
        _ => Crate::Shut,
    }
}

/// The main thing a pack offers right now: (label, what it does).
pub(super) fn primary_action(row: &Row) -> Option<(&'static str, Action)> {
    let view = row.view.clone();
    match status_of(&row.view) {
        Status::NotInstalled => Some(("Install", Action::Install(view))),
        Status::UpdateAvailable { .. } => Some(("Update", Action::Install(view))),
        Status::Unfinished => Some(("Finish", Action::Install(view))),
        Status::Damaged => Some(("Repair", Action::Repair(view))),
        Status::Installed(_) | Status::Unavailable => None,
    }
}

pub(super) fn is_installed(row: &Row) -> bool {
    row.view.installed.is_some()
}

pub(super) fn has_update(row: &Row) -> bool {
    matches!(status_of(&row.view), Status::UpdateAvailable { .. })
}

/// The packs on the shelves for the selected game (tab and filter applied).
pub(super) fn visible_packs<'a>(rows: &'a [Row], game: &str, tab: Tab, filter: &str) -> Vec<&'a Row> {
    let needle = filter.trim().to_lowercase();
    rows.iter()
        .filter(|r| r.view.entry.game_id() == game)
        .filter(|r| match tab {
            Tab::All => true,
            Tab::Installed => is_installed(r),
            Tab::Updates => has_update(r),
        })
        .filter(|r| {
            needle.is_empty()
                || r.view.entry.id.to_lowercase().contains(&needle)
                || r.view.entry.name.to_lowercase().contains(&needle)
                || r.view.entry.game_name().to_lowercase().contains(&needle)
        })
        .collect()
}

/// The game folder any pack of `game` knows about, if one does.
pub(super) fn known_game_dir<'a>(rows: &'a [Row], game: &str) -> Option<&'a worker::FoundFolder> {
    rows.iter()
        .filter(|r| r.view.entry.game_id() == game)
        .find_map(|r| r.view.game_dir())
}

#[cfg(test)]
mod tests {
    use crate::features::is_newer;

    #[test]
    fn only_a_newer_version_is_an_update() {
        assert!(is_newer("1.1.0", "1.0.0"));
        assert!(is_newer("1.10.0", "1.9.0")); // not compared as text
        assert!(!is_newer("1.0.0", "1.0.0"));
        assert!(!is_newer("1.0.0", "1.1.0")); // the server went back: not an update
        // Not semver: any difference counts.
        assert!(is_newer("v2", "v1"));
        assert!(!is_newer("v1", "v1"));
    }
}

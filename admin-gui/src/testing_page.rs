//! What Release > Testing keeps: where the code and the logs are. What runs the
//! checks is `testing_run`; the page draws them.

use std::path::{Path, PathBuf};

use eframe::egui;

use crate::{app::App, config, testing_run::Runner};

#[derive(Default)]
pub struct TestingUi {
    pub runner: Runner,
    /// The checkout being tested, once looked for.
    repo: Option<Option<PathBuf>>,
    pub all_sizes: bool,
}

/// The repository this tool is in; a debug build may name another.
fn find_repo() -> Option<PathBuf> {
    let named = std::env::var_os("BANADA_TEST_REPO").filter(|_| cfg!(debug_assertions)).map(PathBuf::from);
    named.or_else(|| std::env::current_exe().ok().and_then(|exe| banada_admin::health::repo_for_exe(&exe)))
}

fn logs_folder() -> Option<PathBuf> {
    config::dir().map(|d| d.join("testing"))
}

/// Open a file with whatever Windows opens it with.
pub fn open(path: &Path) {
    let with = if cfg!(windows) { "explorer.exe" } else { "xdg-open" };
    let _ = std::process::Command::new(with).arg(path).spawn();
}

/// The code and the folder for the logs, looked for once. `None`: the checks
/// can't run from here.
pub fn folders(app: &mut App, egui: &egui::Context) -> Option<(PathBuf, PathBuf)> {
    if app.testing.repo.is_none() {
        let repo = find_repo();
        if let Some(repo) = &repo {
            app.testing.runner.look(repo, egui);
        }
        app.testing.repo = Some(repo);
    }
    app.testing.repo.clone().flatten().zip(logs_folder())
}

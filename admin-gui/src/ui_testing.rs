//! What a UI-testing build (`--features ui-testing`) insists on before it
//! starts: a scratch config folder, with the workspace inside it, a site
//! address on this PC and a port of its own. So a test run can't touch the
//! real settings, the real workspace or the real site.

use std::path::Path;

use banada_core::loopback;

use crate::config::{self, Config};

const DIR_VAR: &str = "BANADA_ADMIN_CONFIG_DIR";

fn judge(folder: &Path, config: &Config, inspection: Option<&str>) -> Result<(), String> {
    if !loopback::is_loopback_url(&config.base_url) {
        return Err(format!(
            "The site address is {}, not this PC. Set \"base_url\": \"http://127.0.0.1:<port>\" in {}.",
            config.base_url,
            folder.join("config.json").display()
        ));
    }
    // The tunnel to the real site points here: serving on it would publish
    // the scratch workspace.
    if config.serve_port == banada_admin::server::DEFAULT_PORT {
        return Err(format!("\"serve_port\" must not be {}, the real site's port.", banada_admin::server::DEFAULT_PORT));
    }
    if let Some(workspace) = &config.workspace {
        inside(folder, workspace)?;
    }
    if !loopback::inspection_stays_here(inspection) {
        return Err("EGUI_INSPECTION must be a loopback address.".into());
    }
    Ok(())
}

fn inside(folder: &Path, workspace: &Path) -> Result<(), String> {
    if workspace.starts_with(folder) && !workspace.components().any(|c| c == std::path::Component::ParentDir) {
        Ok(())
    } else {
        Err(format!("A test run's workspace must be inside {}.", folder.display()))
    }
}

/// Also asked before a workspace picked while running is opened.
#[cfg(not(test))]
pub fn workspace_allowed(root: &Path) -> Result<(), String> {
    inside(&config::dir().ok_or("There is no scratch folder.")?, root)
}

/// Call first thing in `main`. The error says what is missing.
pub fn check() -> Result<(), String> {
    let real = dirs::config_dir().map(|d| d.join("banada-admin"));
    let folder = loopback::scratch_folder(DIR_VAR, std::env::var_os(DIR_VAR), real.as_deref())?;
    let inspection = std::env::var_os("EGUI_INSPECTION").map(|v| v.to_string_lossy().into_owned());
    judge(&folder, &config::load(), inspection.as_deref())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn needs_this_pc_its_own_port_and_its_own_workspace() {
        let folder = Path::new("/scratch");
        let good = Config { base_url: "http://127.0.0.1:8790".into(), serve_port: 8790, workspace: Some(folder.join("ws")), ..Config::default() };
        assert_eq!(judge(folder, &good, None), Ok(()));
        // What a missing config file gives: the live site.
        assert!(judge(folder, &Config::default(), None).is_err());
        assert!(judge(folder, &Config { serve_port: 8787, ..good.clone() }, None).is_err());
        assert!(judge(folder, &Config { workspace: Some("/home/owner/banada-workspace".into()), ..good.clone() }, None).is_err());
        assert!(judge(folder, &Config { workspace: Some(folder.join("../ws")), ..good.clone() }, None).is_err());
        assert!(judge(folder, &good, Some("0.0.0.0:5719")).is_err());
    }
}

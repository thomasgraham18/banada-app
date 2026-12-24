//! What a UI-testing build (`--features ui-testing`) insists on before it
//! starts: a scratch data folder, and a site and update feed on this PC, so a
//! test run can't touch anyone's real settings or the real site.

use std::{path::PathBuf, sync::OnceLock};

use banada_core::{appdirs, loopback};

/// The scratch folder, which is the whole data folder of this run.
pub const DIR_VAR: &str = "BANADA_UI_TEST_DIR";

static DIR: OnceLock<PathBuf> = OnceLock::new();

/// The scratch folder, once `check` accepted it.
pub fn dir() -> Option<&'static PathBuf> {
    DIR.get()
}

fn judge(
    folder: Result<PathBuf, String>,
    site: &str,
    updates: &str,
    inspection: Option<&str>,
) -> Result<PathBuf, String> {
    let folder = folder?;
    for (what, url, var) in [
        ("site", site, "BANADA_SERVER_URL"),
        ("update feed", updates, "BANADA_UPDATE_URL"),
    ] {
        if !loopback::is_loopback_url(url) {
            return Err(format!(
                "The {what} is {url}, not this PC. Build with {var}=http://127.0.0.1:<port>."
            ));
        }
    }
    if !loopback::inspection_stays_here(inspection) {
        return Err("EGUI_INSPECTION must be a loopback address.".into());
    }
    Ok(folder)
}

/// Call first thing in `main`. The error says what is missing.
pub fn check() -> Result<(), String> {
    let real = dirs::data_local_dir().map(|d| d.join(appdirs::APP_NAME));
    let folder = loopback::scratch_folder(DIR_VAR, std::env::var_os(DIR_VAR), real.as_deref());
    let inspection = std::env::var_os("EGUI_INSPECTION").map(|v| v.to_string_lossy().into_owned());
    let folder = judge(
        folder,
        crate::services::SERVER_URL,
        &crate::services::updates::feed_url(),
        inspection.as_deref(),
    )?;
    // Movies & shows: a test run never reaches the owner's Seerr, Plex or TMDB.
    use crate::features::requests::{PICTURES_URL, PLEX_URL, SEERR_URL};
    for (url, var) in [
        (SEERR_URL, "BANADA_SEERR_URL"),
        (PLEX_URL, "BANADA_PLEX_URL"),
        (PICTURES_URL, "BANADA_PICTURES_URL"),
    ] {
        if !loopback::is_loopback_url(url) {
            return Err(format!(
                "{url} is not this PC. Build with {var}=http://127.0.0.1:<port>."
            ));
        }
    }
    std::fs::create_dir_all(&folder)
        .map_err(|e| format!("Couldn't make {}: {e}", folder.display()))?;
    let _ = DIR.set(folder);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn needs_a_folder_and_this_pc_for_everything() {
        let folder = || Ok(PathBuf::from("/scratch"));
        let here = "http://127.0.0.1:8791";
        let real = "https://banadaapp.thomasg.ca";
        assert!(judge(folder(), here, "http://127.0.0.1:8791/app", Some("1")).is_ok());
        assert!(judge(Err("no folder".into()), here, here, None).is_err());
        assert!(judge(folder(), real, here, None).is_err());
        assert!(judge(folder(), here, real, None).is_err());
        assert!(judge(folder(), here, here, Some("0.0.0.0:5719")).is_err());
    }
}

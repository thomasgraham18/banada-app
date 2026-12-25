//! A "pretend friend": Banada Admin opens the installed Banada as somebody's
//! very first start, to see what they would see.
//!
//! This ships in everyone's app, so what it takes is narrow on purpose:
//! - the only thing on the command line is [`FLAG`]: no address, no folder;
//! - it works only on a PC where Banada Admin has saved its settings;
//! - the data folder is always `%LOCALAPPDATA%\BanadaPretend`, never the real
//!   one, and may not be a link to anywhere else;
//! - the site is always `127.0.0.1`, on a port read from that folder, never the
//!   real site server's;
//! - if anything is off, Banada quits: it never falls back to the real profile.
//!
//! Signatures, sign-in and approval are checked exactly as usual.

use std::{
    ffi::OsString,
    fs,
    path::{Path, PathBuf},
};

use serde::{Deserialize, Serialize};

use crate::{
    aura::Aura,
    buddy::{Glow, Species, Stage, Temper},
    ranks::{Branch, Envelope},
};

/// The start-up switch. An installed Banada that knows it has these bytes in
/// its exe, which is how Admin tells that it does.
pub const FLAG: &str = "--pretend-friend";
/// The pretend friend's whole data folder, below `%LOCALAPPDATA%`. A test copy
/// is built with a folder of its own, so it never touches Admin's pretend
/// friend; no release sets this.
pub const FOLDER: &str = match option_env!("BANADA_PRETEND_FOLDER") {
    Some(folder) => folder,
    None => "BanadaPretend",
};
/// Written there by Banada Admin before it starts Banada.
pub const FILE: &str = "pretend.json";
/// The port the owner's real site server listens on.
const REAL_PORT: u16 = 8787;

/// Who Admin says is at the keyboard. Nothing here can point Banada at another
/// computer or folder.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Pretend {
    /// Where Admin's pretend site listens, on this PC.
    pub port: u16,
    /// Shown on the window.
    #[serde(default)]
    pub name: String,
    /// Signed in already: Banada signs in by itself.
    #[serde(default)]
    pub signed_in: bool,
    /// Growth points the buddy gets once it has hatched.
    #[serde(default)]
    pub points: u32,
    /// A buddy and rank the owner picked for them, in place of hatching one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub chosen: Option<Chosen>,
    /// What that buddy is called. Empty: a name of Banada's own.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub buddy_name: String,
}

/// A hat by its word (`banada_ui::buddy::Hat`), short enough to stay `Copy`.
pub type HatWord = [u8; 16];

pub fn hat_word(word: &str) -> HatWord {
    let mut out = [0; 16];
    for (to, from) in out.iter_mut().zip(word.bytes()) {
        *to = from;
    }
    out
}

/// Any buddy there is, at any rank: for the owner to look at. It exists only
/// in a pretend friend's data.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Chosen {
    pub species: Species,
    /// Drawn as the alien, which is nobody's animal: `species` then only
    /// stands in for it in this run.
    #[serde(default)]
    pub alien: bool,
    pub stage: Stage,
    #[serde(default)]
    pub starborn: bool,
    /// One of the other three ways a `starborn` one can be painted (1 to 3);
    /// 0 for none.
    #[serde(default)]
    pub look: u8,
    /// The hat's word.
    #[serde(default)]
    pub hat: Option<HatWord>,
    /// Something from the Snow Market to wear, by its word (as `hat_word`).
    #[serde(default)]
    pub wear: Option<HatWord>,
    /// 1: the crown of the hands of the day. 2: Game Night's. 0: none.
    #[serde(default)]
    pub crown: u8,
    pub glow: Glow,
    /// Its second colour and its temper; `None`: its own.
    #[serde(default)]
    pub accent: Option<Glow>,
    #[serde(default)]
    pub temper: Option<Temper>,
    pub aura: Aura,
    /// A branch other than their animal's.
    #[serde(default)]
    pub branch: Option<Branch>,
    pub level: u32,
    pub prestige: u32,
    #[serde(default)]
    pub master: u32,
    /// An opened envelope: the rank is then classified.
    #[serde(default)]
    pub envelope: Option<Envelope>,
}

impl Pretend {
    pub fn site(&self) -> String {
        format!("http://127.0.0.1:{}", self.port)
    }
}

/// `%LOCALAPPDATA%\BanadaPretend`.
pub fn folder(local_app_data: &Path) -> PathBuf {
    local_app_data.join(FOLDER)
}

/// `None`: not asked for. `Err`: asked for and refused, so Banada must quit.
pub fn ask(args: &[OsString], app_data: Option<&Path>, local_app_data: Option<&Path>) -> Option<Result<(PathBuf, Pretend), &'static str>> {
    args.iter().any(|a| a == FLAG).then(|| allow(app_data, local_app_data))
}

fn allow(app_data: Option<&Path>, local_app_data: Option<&Path>) -> Result<(PathBuf, Pretend), &'static str> {
    let admin = app_data.ok_or("no AppData folder")?.join("banada-admin").join("config.json");
    let admin = fs::read(admin).map_err(|_| "Banada Admin isn't set up on this PC")?;
    let folder = folder(local_app_data.ok_or("no Local AppData folder")?);
    if !is_plain_dir(&folder) {
        return Err("the pretend friend's folder is missing or is a link");
    }
    let asked = fs::read(folder.join(FILE)).map_err(|_| "Banada Admin left no pretend friend")?;
    let pretend: Pretend = serde_json::from_slice(&asked).map_err(|_| "the pretend friend can't be read")?;
    let admin: serde_json::Value = serde_json::from_slice(&admin).map_err(|_| "Banada Admin's settings can't be read")?;
    let serving = admin["serve_port"].as_u64();
    if pretend.port == 0 || pretend.port == REAL_PORT || serving == Some(u64::from(pretend.port)) {
        return Err("that port belongs to the real site");
    }
    Ok((folder, pretend))
}

/// A folder that is really there, not a link or junction to another.
pub fn is_plain_dir(dir: &Path) -> bool {
    fs::symlink_metadata(dir).is_ok_and(|m| m.is_dir() && !m.file_type().is_symlink())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pc(name: &str) -> (PathBuf, PathBuf, PathBuf) {
        let root = std::env::temp_dir().join(format!("banada-pretend-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let (roaming, local) = (root.join("roaming"), root.join("local"));
        fs::create_dir_all(roaming.join("banada-admin")).unwrap();
        fs::create_dir_all(folder(&local)).unwrap();
        fs::write(roaming.join("banada-admin").join("config.json"), r#"{"serve_port":8800}"#).unwrap();
        (root, roaming, local)
    }

    fn left(local: &Path, port: u16) {
        fs::write(folder(local).join(FILE), format!(r#"{{"port":{port}}}"#)).unwrap();
    }

    fn flag() -> Vec<OsString> {
        vec!["banada.exe".into(), FLAG.into()]
    }

    #[test]
    fn only_with_admin_the_own_folder_and_a_port_that_is_not_the_real_one() {
        let (root, roaming, local) = pc("gate");
        let go = || ask(&flag(), Some(&roaming), Some(&local)).unwrap();
        assert!(go().is_err(), "no pretend.json");
        left(&local, 51234);
        let (dir, who) = go().unwrap();
        assert_eq!(dir, local.join(FOLDER));
        assert_eq!(who.site(), "http://127.0.0.1:51234");
        for port in [0, 8787, 8800] {
            left(&local, port);
            assert!(go().is_err(), "{port}");
        }
        // A port is a number: an address in its place is nonsense.
        fs::write(folder(&local).join(FILE), r#"{"port":"evil.example:80"}"#).unwrap();
        assert!(go().is_err());
        left(&local, 51234);
        fs::write(roaming.join("banada-admin").join("config.json"), "{").unwrap();
        assert!(go().is_err(), "Admin's settings are damaged");
        fs::remove_file(roaming.join("banada-admin").join("config.json")).unwrap();
        assert!(go().is_err(), "no Admin on this PC");
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn without_the_switch_nothing_happens() {
        let (root, roaming, local) = pc("plain");
        left(&local, 51234);
        for args in [vec![], vec!["banada.exe".into(), "--tray".into()], vec!["--pretend-friend=1".into()]] {
            assert!(ask(&args, Some(&roaming), Some(&local)).is_none());
        }
        fs::remove_dir_all(root).unwrap();
    }

    #[cfg(windows)]
    #[test]
    fn a_folder_that_is_a_link_is_refused() {
        let (root, roaming, local) = pc("link");
        let real = root.join("real");
        fs::create_dir_all(&real).unwrap();
        fs::write(real.join(FILE), r#"{"port":51234}"#).unwrap();
        fs::remove_dir(folder(&local)).unwrap();
        // A junction needs no special rights.
        let made = std::process::Command::new("cmd").args(["/C", "mklink", "/J"]).arg(folder(&local)).arg(&real).output().unwrap();
        assert!(made.status.success());
        assert!(ask(&flag(), Some(&roaming), Some(&local)).unwrap().is_err());
        fs::remove_dir(folder(&local)).unwrap();
        fs::remove_dir_all(root).unwrap();
    }
}

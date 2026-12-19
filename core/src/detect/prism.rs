//! Finding Prism Launcher on the player's PC, and where it keeps instances.
//!
//! Order for the program (`prismlauncher.exe`):
//! 1. the folder the player pointed us at with "Locate Prism" (if still there),
//! 2. the "Prism Launcher" uninstall entry in the registry (`InstallLocation`),
//! 3. `%LOCALAPPDATA%\Programs\PrismLauncher` (where its installer puts it),
//! 4. every folder on `PATH`.
//!
//! Its data folder follows Prism's own rules (`Application.cpp`): the
//! `PRISMLAUNCHER_DATA_DIR` variable, else a `UserData` folder next to the
//! exe, else the exe's folder when `portable.txt` is there, else
//! `%APPDATA%\PrismLauncher`. Instances live in `InstanceDir` from
//! `prismlauncher.cfg` (read only, never written), else `<data>\instances`.
//!
//! Like Steam detection, anything odd just means "not found".

use std::{
    ffi::OsString,
    path::{Path, PathBuf},
};

/// The launcher's program file.
pub const EXE: &str = "prismlauncher.exe";

/// Prism versions Banada was tested with (major numbers). Outside this
/// range Banada still tries, but says the version wasn't tested: Prism's
/// command line and instance files are not a promised, stable interface.
pub const TESTED_MAJORS: std::ops::RangeInclusive<u32> = 8..=12;

/// Prism, as found.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Prism {
    pub exe: PathBuf,
    /// Its data folder (settings, accounts, instances by default).
    pub data_dir: PathBuf,
    /// From the registry, when it was installed with its installer.
    pub version: Option<String>,
    /// A portable copy (data next to the exe).
    pub portable: bool,
}

impl Prism {
    /// The folder instances go in (`InstanceDir`, else `<data>\instances`).
    pub fn instances_dir(&self) -> PathBuf {
        instances_dir(&self.data_dir)
    }

    /// Was this version tested? `None` when the version isn't known.
    pub fn tested(&self) -> Option<bool> {
        let major = self.version.as_deref()?.trim().split('.').next()?.parse::<u32>().ok()?;
        Some(TESTED_MAJORS.contains(&major))
    }
}

/// One "Prism Launcher" entry in the registry's list of installed programs.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InstalledEntry {
    pub install_location: PathBuf,
    pub version: Option<String>,
}

/// Everything outside Banada that finding Prism depends on. `Lookup::real()`
/// for the app; tests fill one in by hand.
#[derive(Clone, Debug, Default)]
pub struct Lookup {
    pub installed: Vec<InstalledEntry>,
    pub local_app_data: Option<PathBuf>,
    pub app_data: Option<PathBuf>,
    pub path_var: Option<OsString>,
    /// `PRISMLAUNCHER_DATA_DIR`.
    pub data_dir_var: Option<PathBuf>,
}

impl Lookup {
    pub fn real() -> Self {
        Lookup {
            installed: installed_entries(),
            local_app_data: dirs::data_local_dir(),
            app_data: dirs::data_dir(),
            path_var: std::env::var_os("PATH"),
            data_dir_var: std::env::var_os("PRISMLAUNCHER_DATA_DIR").map(PathBuf::from).filter(|p| p.is_absolute()),
        }
    }
}

/// Find Prism. `located` is the exe the player picked earlier, if any.
pub fn find(lookup: &Lookup, located: Option<&Path>) -> Option<Prism> {
    let mut candidates: Vec<(PathBuf, Option<String>)> = Vec::new();
    if let Some(exe) = located {
        candidates.push((exe.to_path_buf(), None));
    }
    for entry in &lookup.installed {
        candidates.push((entry.install_location.join(EXE), entry.version.clone()));
    }
    if let Some(local) = &lookup.local_app_data {
        candidates.push((local.join("Programs").join("PrismLauncher").join(EXE), None));
    }
    if let Some(path) = &lookup.path_var {
        for dir in std::env::split_paths(path) {
            candidates.push((dir.join(EXE), None));
        }
    }
    let (exe, version) = candidates
        .into_iter()
        .find(|(exe, _)| exe.is_absolute() && is_prism_exe(exe) && exe.is_file())?;
    // The registry knows the version of the copy it installed, wherever we found it.
    let version = version.or_else(|| {
        let dir = exe.parent()?;
        lookup
            .installed
            .iter()
            .find(|e| crate::paths::same_path(&e.install_location, dir))
            .and_then(|e| e.version.clone())
    });
    let (data_dir, portable) = data_dir(exe.parent()?, lookup)?;
    Some(Prism { exe, data_dir, version, portable })
}

/// Is this file named like Prism's program (any capitals)?
pub fn is_prism_exe(path: &Path) -> bool {
    path.file_name().and_then(|n| n.to_str()).is_some_and(|n| n.eq_ignore_ascii_case(EXE))
}

/// Prism's data folder for a copy in `exe_dir`, and whether it is portable.
pub fn data_dir(exe_dir: &Path, lookup: &Lookup) -> Option<(PathBuf, bool)> {
    if let Some(dir) = &lookup.data_dir_var {
        return Some((dir.clone(), false));
    }
    let user_data = exe_dir.join("UserData");
    if user_data.is_dir() {
        return Some((user_data, true));
    }
    if exe_dir.join("portable.txt").is_file() {
        return Some((exe_dir.to_path_buf(), true));
    }
    let app_data = lookup.app_data.as_ref()?;
    Some((app_data.join("PrismLauncher"), false))
}

/// The instances folder for a data folder: `InstanceDir` from
/// `prismlauncher.cfg` (a relative path is inside the data folder), else
/// `<data>\instances`.
pub fn instances_dir(data_dir: &Path) -> PathBuf {
    let cfg = std::fs::read_to_string(data_dir.join("prismlauncher.cfg")).unwrap_or_default();
    match cfg_value(&cfg, "InstanceDir").filter(|v| !v.trim().is_empty()) {
        Some(dir) => {
            let dir = PathBuf::from(dir.trim());
            if dir.is_absolute() {
                dir
            } else {
                data_dir.join(dir)
            }
        }
        None => data_dir.join("instances"),
    }
}

/// A value from a Prism settings file (Qt's INI format: `key=value`, a
/// value with special characters in double quotes, `\\` and `\"` escaped).
pub fn cfg_value(text: &str, key: &str) -> Option<String> {
    for line in text.lines() {
        let Some((k, v)) = line.split_once('=') else { continue };
        if k.trim() != key {
            continue;
        }
        let v = v.trim();
        let v = v.strip_prefix('"').and_then(|v| v.strip_suffix('"')).unwrap_or(v);
        let mut out = String::new();
        let mut chars = v.chars();
        while let Some(c) = chars.next() {
            if c == '\\' {
                match chars.next() {
                    Some('n') => out.push('\n'),
                    Some('t') => out.push('\t'),
                    Some(other) => out.push(other),
                    None => {}
                }
            } else {
                out.push(c);
            }
        }
        return Some(out);
    }
    None
}

/// "Prism Launcher" entries in the registry's installed programs (per user
/// first, then for the whole PC).
#[cfg(windows)]
fn installed_entries() -> Vec<InstalledEntry> {
    use winreg::{enums::*, RegKey};
    const UNINSTALL: &str = r"Software\Microsoft\Windows\CurrentVersion\Uninstall";
    let mut out = Vec::new();
    for hive in [HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE] {
        let Ok(list) = RegKey::predef(hive).open_subkey(UNINSTALL) else { continue };
        for name in list.enum_keys().flatten() {
            let Ok(app) = list.open_subkey(&name) else { continue };
            let display: String = app.get_value("DisplayName").unwrap_or_default();
            if !display.starts_with("Prism Launcher") {
                continue;
            }
            let Ok(location) = app.get_value::<String, _>("InstallLocation") else { continue };
            let location = PathBuf::from(location.trim().trim_matches('"'));
            if !location.is_absolute() {
                continue;
            }
            out.push(InstalledEntry {
                install_location: location,
                version: app.get_value::<String, _>("DisplayVersion").ok().filter(|v| !v.trim().is_empty()),
            });
        }
    }
    out
}

#[cfg(not(windows))]
fn installed_entries() -> Vec<InstalledEntry> {
    Vec::new()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    struct Tmp(PathBuf);
    impl Tmp {
        fn new(name: &str) -> Self {
            let p = std::env::temp_dir().join(format!("banada-test-prism-{name}-{}", std::process::id()));
            let _ = fs::remove_dir_all(&p);
            fs::create_dir_all(&p).unwrap();
            Tmp(p)
        }
        fn exe(&self, dir: &str) -> PathBuf {
            let d = self.0.join(dir);
            fs::create_dir_all(&d).unwrap();
            let exe = d.join(EXE);
            fs::write(&exe, b"").unwrap();
            exe
        }
    }
    impl Drop for Tmp {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn lookup(t: &Tmp) -> Lookup {
        Lookup {
            installed: Vec::new(),
            local_app_data: Some(t.0.join("local")),
            app_data: Some(t.0.join("roaming")),
            path_var: None,
            data_dir_var: None,
        }
    }

    #[test]
    fn finds_prism_in_order() {
        let t = Tmp::new("order");
        let mut l = lookup(&t);
        assert_eq!(find(&l, None), None);

        // On PATH only.
        let on_path = t.exe("bin");
        l.path_var = Some(std::env::join_paths([t.0.join("nothing"), t.0.join("bin")]).unwrap());
        assert_eq!(find(&l, None).unwrap().exe, on_path);

        // The installer's default folder beats PATH.
        let default = t.exe("local/Programs/PrismLauncher");
        let found = find(&l, None).unwrap();
        assert_eq!(found.exe, default);
        assert_eq!(found.data_dir, t.0.join("roaming").join("PrismLauncher"));
        assert!(!found.portable);
        assert_eq!(found.version, None);

        // The registry entry beats both, and gives the version.
        let registered = t.exe("custom place");
        l.installed.push(InstalledEntry { install_location: t.0.join("custom place"), version: Some("12.0.0".into()) });
        let found = find(&l, None).unwrap();
        assert_eq!((found.tested(), found.version.as_deref(), found.exe), (Some(true), Some("12.0.0"), registered));

        // What the player located beats everything; a gone one is skipped.
        let located = t.exe("mine");
        assert_eq!(find(&l, Some(&located)).unwrap().exe, located);
        assert_eq!(find(&l, Some(&t.0.join("gone").join(EXE))).unwrap().version.as_deref(), Some("12.0.0"));
        // Something that isn't Prism's exe is never used.
        let other = t.0.join("mine").join("other.exe");
        fs::write(&other, b"").unwrap();
        assert_ne!(find(&l, Some(&other)).unwrap().exe, other);
    }

    #[test]
    fn portable_copies_keep_their_data_next_to_the_exe() {
        let t = Tmp::new("portable");
        let l = lookup(&t);
        let exe = t.exe("p");
        fs::write(t.0.join("p").join("portable.txt"), b"").unwrap();
        let found = find(&l, Some(&exe)).unwrap();
        assert_eq!((found.data_dir.as_path(), found.portable), (t.0.join("p").as_path(), true));
        assert_eq!(found.instances_dir(), t.0.join("p").join("instances"));

        // A UserData folder wins over portable.txt.
        fs::create_dir_all(t.0.join("p").join("UserData")).unwrap();
        assert_eq!(find(&l, Some(&exe)).unwrap().data_dir, t.0.join("p").join("UserData"));

        // And the data folder variable over both.
        let mut l = l;
        l.data_dir_var = Some(t.0.join("elsewhere"));
        assert_eq!(find(&l, Some(&exe)).unwrap().data_dir, t.0.join("elsewhere"));
    }

    #[test]
    fn instance_folder_comes_from_prisms_settings() {
        let t = Tmp::new("cfg");
        let data = t.0.join("data");
        fs::create_dir_all(&data).unwrap();
        assert_eq!(instances_dir(&data), data.join("instances"));
        fs::write(data.join("prismlauncher.cfg"), "[General]\r\nInstanceDir=my instances\r\nLanguage=en\r\n").unwrap();
        assert_eq!(instances_dir(&data), data.join("my instances"));
        fs::write(data.join("prismlauncher.cfg"), "[General]\nInstanceDir=\"D:\\\\Games\\\\MC, instances\"\n").unwrap();
        assert_eq!(instances_dir(&data), PathBuf::from(r"D:\Games\MC, instances"));
        fs::write(data.join("prismlauncher.cfg"), "[General]\nInstanceDir=\n").unwrap();
        assert_eq!(instances_dir(&data), data.join("instances"));
    }

    #[test]
    fn untested_versions_are_noticed() {
        let p = |v: Option<&str>| Prism { exe: PathBuf::new(), data_dir: PathBuf::new(), version: v.map(Into::into), portable: false };
        assert_eq!(p(Some("9.4")).tested(), Some(true));
        assert_eq!(p(Some("7.2")).tested(), Some(false));
        assert_eq!(p(Some("99.0.0")).tested(), Some(false));
        assert_eq!(p(None).tested(), None);
    }
}

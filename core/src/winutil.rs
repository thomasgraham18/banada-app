//! Chris Titus Tech's Windows Utility ("WinUtil", MIT): getting its newest
//! release and reading what it offers.
//!
//! WinUtil ships as one PowerShell script, `winutil.ps1`, on its GitHub
//! releases (what `irm christitus.com/win` runs). The lists its own window
//! shows (apps, tweaks, features, built-in Windows apps, presets, icons) are
//! JSON inside that script, so one checked file gives both the lists Banada
//! draws and the code that later does the work, always of the same version.
//!
//! The script is not signed. It is only accepted from the project's own
//! release page and with the SHA-256 GitHub lists for it, and the saved copy
//! is checked again on every read. Nothing here runs it: the lists are read
//! as text, never by PowerShell.

use std::{
    collections::{BTreeMap, HashMap},
    fs,
    path::{Path, PathBuf},
    sync::atomic::AtomicBool,
};

use serde::{de::DeserializeOwned, Deserialize, Serialize};
use sha2::Digest;

use crate::{
    error::{Error, Result},
    fetch,
    manifest::Sha256,
    prism_setup::{github_client, github_json, UrlSource},
};

pub const LATEST_URL: &str = "https://api.github.com/repos/ChrisTitusTech/winutil/releases/latest";
/// The project's page, for the credit and "Open the original".
pub const PROJECT_URL: &str = "https://github.com/ChrisTitusTech/winutil";
const DOWNLOAD_PREFIX: &str = "https://github.com/ChrisTitusTech/winutil/releases/download/";
const SCRIPT: &str = "winutil.ps1";
/// Which release is saved, beside the script.
const SAVED: &str = "winutil.json";
/// The script is about 1.3 MB; far more than that isn't it.
const MAX_SIZE: u64 = 32 * 1024 * 1024;

fn refuse(why: impl Into<String>) -> Error {
    Error::WinUtil(why.into())
}

/// One release's script.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Release {
    /// e.g. "26.12.13".
    pub version: String,
    pub url: String,
    pub size: u64,
    pub sha256: Sha256,
}

/// Read a release description (GitHub's API).
pub fn pick_release(json: &[u8]) -> Result<Release> {
    #[derive(Deserialize)]
    struct Asset {
        name: String,
        browser_download_url: String,
        size: u64,
        #[serde(default)]
        digest: Option<String>,
    }
    #[derive(Deserialize)]
    struct Description {
        tag_name: String,
        assets: Vec<Asset>,
        #[serde(default)]
        draft: bool,
        #[serde(default)]
        prerelease: bool,
    }
    let d: Description =
        serde_json::from_slice(json).map_err(|e| refuse(format!("the release description can't be read: {e}")))?;
    if d.draft || d.prerelease {
        return Err(refuse("the newest release is a test version"));
    }
    let version = d.tag_name;
    if version.is_empty() || !version.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'.' || b == b'-') {
        return Err(refuse(format!("odd release name `{version}`")));
    }
    let asset =
        d.assets.into_iter().find(|a| a.name == SCRIPT).ok_or_else(|| refuse(format!("the release has no {SCRIPT}")))?;
    if asset.browser_download_url != format!("{DOWNLOAD_PREFIX}{version}/{SCRIPT}") {
        return Err(refuse("the script isn't on WinUtil's own download page"));
    }
    if asset.size == 0 || asset.size > MAX_SIZE {
        return Err(refuse(format!("the script has an unlikely size ({} bytes)", asset.size)));
    }
    let digest = asset.digest.ok_or_else(|| refuse("GitHub lists no checksum for the script"))?;
    let hex = digest.strip_prefix("sha256:").ok_or_else(|| refuse("the script's checksum isn't a SHA-256"))?;
    let sha256 = Sha256::from_hex(hex).map_err(refuse)?;
    Ok(Release { version, url: asset.browser_download_url, size: asset.size, sha256 })
}

/// Ask GitHub for the newest release.
pub fn latest() -> Result<Release> {
    pick_release(&github_json(LATEST_URL)?)
}

/// The saved script: its version, its exact text and what it offers.
#[derive(Clone, Debug)]
pub struct Saved {
    pub version: String,
    pub path: PathBuf,
    pub sha256: Sha256,
    pub lists: Lists,
}

#[derive(Serialize, Deserialize)]
struct SavedInfo {
    version: String,
    sha256: String,
}

/// The copy saved by an earlier `download`, if it is still exactly that.
/// `None` when there is none, or it was changed or can't be read any more.
pub fn saved(dir: &Path) -> Option<Saved> {
    let info: SavedInfo = serde_json::from_slice(&fs::read(dir.join(SAVED)).ok()?).ok()?;
    let path = dir.join(SCRIPT);
    let bytes = fs::read(&path).ok()?;
    let sha256 = Sha256::from_hex(&info.sha256).ok()?;
    if hash(&bytes) != info.sha256.to_ascii_lowercase() {
        return None;
    }
    let lists = Lists::read(std::str::from_utf8(&bytes).ok()?).ok()?;
    Some(Saved { version: info.version, path, sha256, lists })
}

/// Download `release` into `dir`, check it, read its lists, and only then
/// let it replace the saved copy: a release Banada can't read leaves the
/// older one in use.
pub fn download(release: &Release, dir: &Path, cancel: &AtomicBool, on_bytes: &mut dyn FnMut(u64)) -> Result<Saved> {
    fs::create_dir_all(dir).map_err(|e| Error::io(dir, e))?;
    let path = dir.join(SCRIPT);
    let part = fetch::part_path(&path);
    // Never resume: a part from an earlier try might be from another version.
    let _ = fs::remove_file(&part);
    let source = UrlSource { client: github_client()?, url: release.url.clone() };
    let want = fetch::Want { sha256: &release.sha256, size: release.size, what: SCRIPT };
    fetch::download_blob(&source, want, &part, cancel, on_bytes)?;
    accept(release, &part, dir)
}

/// Take the checked file at `part` as the saved copy.
fn accept(release: &Release, part: &Path, dir: &Path) -> Result<Saved> {
    let path = dir.join(SCRIPT);
    let bytes = fs::read(part).map_err(|e| Error::io(part, e))?;
    let read = std::str::from_utf8(&bytes).map_err(|_| refuse("the script isn't text")).and_then(Lists::read);
    let lists = match read {
        Ok(lists) => lists,
        Err(e) => {
            let _ = fs::remove_file(part);
            return Err(e);
        }
    };
    // Between these two steps the saved copy doesn't match its info, which
    // `saved` answers with "none": the next look downloads it again.
    fs::rename(part, &path).map_err(|e| Error::io(&path, e))?;
    let info = SavedInfo { version: release.version.clone(), sha256: release.sha256.to_hex() };
    let info_path = dir.join(SAVED);
    let json = serde_json::to_vec_pretty(&info).map_err(|e| refuse(e.to_string()))?;
    fs::write(&info_path, json).map_err(|e| Error::io(&info_path, e))?;
    Ok(Saved { version: release.version.clone(), path, sha256: release.sha256, lists })
}

fn hash(bytes: &[u8]) -> String {
    sha2::Sha256::digest(bytes).iter().map(|b| format!("{b:02x}")).collect()
}

// ---------------------------------------------------------------------------
// What WinUtil offers

/// A program WinUtil can install.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct App {
    /// WinUtil's name for it, e.g. `WPFInstall7zip`.
    pub key: String,
    pub name: String,
    pub description: String,
    pub category: String,
    pub link: String,
    /// Free and open source.
    pub foss: bool,
    /// WinGet or Chocolatey can fetch it (some entries only have a link).
    pub installable: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Kind {
    /// Ticked, then applied with the rest.
    Tick,
    /// A preference that is on or off.
    Toggle,
    /// One of several choices.
    Choice(Vec<String>),
    /// Does one thing when pressed.
    Button,
}

/// How much of a tweak WinUtil can take back.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Undo {
    Yes,
    /// Settings go back, but what its script did (say, removed) stays.
    Partly,
    No,
}

/// A tweak, a preference, a Windows feature or a fix.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Item {
    pub key: String,
    pub name: String,
    pub description: String,
    pub category: String,
    /// WinUtil files it under "CAUTION".
    pub caution: bool,
    pub kind: Kind,
    pub undo: Undo,
    pub link: String,
    /// The registry values it sets (none for a choice).
    pub settings: Vec<RegSetting>,
}

/// One registry value of a tweak, as WinUtil writes it down.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "PascalCase", default)]
pub struct RegSetting {
    /// e.g. `HKCU:\Software\...`.
    pub path: String,
    pub name: String,
    /// What it holds with the tweak on.
    pub value: String,
    /// ... and with it off.
    pub original_value: String,
    /// What a missing value counts as: "true" (on), "false" (off).
    pub default_state: Option<String>,
}

/// An app that comes with Windows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BuiltIn {
    pub key: String,
    pub name: String,
    pub description: String,
    pub category: String,
    pub package: String,
}

/// Everything in one release, in WinUtil's own order.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Lists {
    pub apps: Vec<App>,
    pub tweaks: Vec<Item>,
    pub features: Vec<Item>,
    pub built_in: Vec<BuiltIn>,
    /// Preset name to the keys it ticks.
    pub presets: BTreeMap<String, Vec<String>>,
    /// App key to its icon (PNG, base64).
    pub icons: HashMap<String, String>,
}

/// WinUtil's JSON objects keep their order only if read as pairs.
struct Pairs<T>(Vec<(String, T)>);

impl<'de, T: Deserialize<'de>> Deserialize<'de> for Pairs<T> {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> std::result::Result<Self, D::Error> {
        struct V<T>(std::marker::PhantomData<T>);
        impl<'de, T: Deserialize<'de>> serde::de::Visitor<'de> for V<T> {
            type Value = Pairs<T>;
            fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
                f.write_str("an object")
            }
            fn visit_map<A: serde::de::MapAccess<'de>>(self, mut m: A) -> std::result::Result<Self::Value, A::Error> {
                let mut out = Vec::new();
                while let Some(pair) = m.next_entry()? {
                    out.push(pair);
                }
                Ok(Pairs(out))
            }
        }
        d.deserialize_map(V(std::marker::PhantomData))
    }
}

#[derive(Deserialize)]
struct RawApp {
    content: String,
    #[serde(default)]
    description: String,
    category: String,
    #[serde(default)]
    link: String,
    #[serde(default)]
    winget: String,
    #[serde(default)]
    choco: String,
    #[serde(default)]
    foss: bool,
}

#[derive(Deserialize)]
struct RawItem {
    #[serde(rename = "Content")]
    content: String,
    #[serde(rename = "Description", default)]
    description: String,
    category: String,
    #[serde(rename = "Type", default)]
    kind: Option<String>,
    #[serde(rename = "ComboItems", default)]
    combo: String,
    #[serde(default)]
    link: String,
    #[serde(default)]
    registry: Option<serde_json::Value>,
    #[serde(default)]
    service: Option<serde_json::Value>,
    #[serde(rename = "InvokeScript", default)]
    invoke: Option<serde_json::Value>,
    #[serde(rename = "UndoScript", default)]
    undo: Option<serde_json::Value>,
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct RawBuiltIn {
    content: String,
    #[serde(default)]
    description: String,
    category: String,
    package_id: String,
}

impl Lists {
    /// Read the lists out of the script's text.
    pub fn read(script: &str) -> Result<Lists> {
        let apps = config::<Pairs<RawApp>>(script, "applications")?
            .0
            .into_iter()
            .map(|(key, a)| App {
                installable: has_package(&a.winget) || has_package(&a.choco),
                key,
                name: a.content,
                description: a.description,
                category: a.category,
                link: a.link,
                foss: a.foss,
            })
            .collect();
        let built_in = config::<Pairs<RawBuiltIn>>(script, "appx")?
            .0
            .into_iter()
            .map(|(key, b)| BuiltIn {
                key,
                name: b.content,
                description: b.description,
                category: b.category,
                package: b.package_id,
            })
            .collect();
        let icons = config::<HashMap<String, String>>(script, "icons")
            // Only decoration: without them the names still do.
            .unwrap_or_default()
            .into_iter()
            .map(|(k, v)| (format!("WPFInstall{k}"), v))
            .collect();
        let lists = Lists {
            apps,
            tweaks: items(config(script, "tweaks")?),
            features: items(config(script, "feature")?),
            built_in,
            presets: config(script, "preset")?,
            icons,
        };
        if lists.apps.is_empty() || lists.tweaks.is_empty() {
            return Err(refuse("the script's lists are empty"));
        }
        Ok(lists)
    }
}

fn has_package(id: &str) -> bool {
    !id.trim().is_empty() && id.trim() != "na"
}

fn items(raw: Pairs<RawItem>) -> Vec<Item> {
    raw.0
        .into_iter()
        .filter_map(|(key, r)| {
            let kind = match r.kind.as_deref() {
                None => Kind::Tick,
                Some("Toggle") => Kind::Toggle,
                Some("Button") => Kind::Button,
                Some("Combobox") => Kind::Choice(choices(&r.combo)),
                // A kind of control this Banada doesn't know: leave it out.
                Some(_) => return None,
            };
            let settings = r.registry.is_some() || r.service.is_some();
            let undo = match (r.undo.is_some(), settings, r.invoke.is_some()) {
                (true, _, _) | (false, true, false) => Undo::Yes,
                (false, true, true) => Undo::Partly,
                (false, false, _) => Undo::No,
            };
            let caution = r.category.to_ascii_uppercase().contains("CAUTION");
            Some(Item {
                key,
                name: r.content,
                description: r.description,
                category: clean_category(&r.category),
                caution,
                kind,
                undo,
                link: r.link,
                // Only decides how a preference is shown; one that can't be
                // read shows as off.
                settings: r.registry.and_then(|v| serde_json::from_value(v).ok()).unwrap_or_default(),
            })
        })
        .collect()
}

/// Is a preference on right now? The same rule as WinUtil's own
/// `Get-WinUtilToggleStatus`: every value must be the "on" one. Only reads.
pub fn is_on(settings: &[RegSetting]) -> bool {
    !settings.is_empty() && is_on_with(settings, read_value)
}

fn is_on_with(settings: &[RegSetting], read: impl Fn(&str, &str) -> Option<String>) -> bool {
    settings.iter().all(|s| {
        let now = read(&s.path, &s.name).or_else(|| match s.default_state.as_deref() {
            Some("true") => Some(s.value.clone()),
            Some("false") => Some(s.original_value.clone()),
            _ => None,
        });
        now.is_some_and(|v| v.eq_ignore_ascii_case(&s.value))
    })
}

/// A registry value as text (numbers in decimal, as WinUtil lists them).
#[cfg(windows)]
fn read_value(path: &str, name: &str) -> Option<String> {
    use winreg::{enums::*, RegKey};
    let (hive, rest) = path.split_once(":\\")?;
    let root = match hive.to_ascii_uppercase().as_str() {
        "HKCU" => HKEY_CURRENT_USER,
        "HKLM" => HKEY_LOCAL_MACHINE,
        "HKU" => HKEY_USERS,
        "HKCR" => HKEY_CLASSES_ROOT,
        _ => return None,
    };
    let key = RegKey::predef(root).open_subkey_with_flags(rest, KEY_READ).ok()?;
    match key.get_raw_value(name).ok()?.vtype {
        REG_DWORD => key.get_value::<u32, _>(name).ok().map(|v| v.to_string()),
        REG_QWORD => key.get_value::<u64, _>(name).ok().map(|v| v.to_string()),
        REG_SZ | REG_EXPAND_SZ => key.get_value::<String, _>(name).ok(),
        _ => None,
    }
}

#[cfg(not(windows))]
fn read_value(_path: &str, _name: &str) -> Option<String> {
    None
}

/// WinUtil splits on `|` where there is one, else on spaces.
fn choices(combo: &str) -> Vec<String> {
    let sep = if combo.contains('|') { '|' } else { ' ' };
    combo.split(sep).map(str::trim).filter(|s| !s.is_empty()).map(str::to_owned).collect()
}

/// "z__Advanced Tweaks - CAUTION" sorts last in WinUtil; nobody should
/// have to read the "z__".
fn clean_category(c: &str) -> String {
    let c = c.rsplit_once("__").map_or(c, |(_, rest)| rest);
    c.trim_end_matches("- CAUTION").trim().to_owned()
}

/// One `$sync.configs.<name> = @' ... '@ | ConvertFrom-Json` block. In such
/// a string PowerShell takes everything literally up to a line starting
/// with `'@`, so plain text searching is exact.
fn config<T: DeserializeOwned>(script: &str, name: &str) -> Result<T> {
    let start = format!("$sync.configs.{name} = @'");
    let mut json: Option<String> = None;
    for line in script.lines() {
        match &mut json {
            None if line.trim_end() == start => json = Some(String::new()),
            None => {}
            Some(_) if line.starts_with("'@") => break,
            Some(text) => {
                text.push_str(line);
                text.push('\n');
            }
        }
    }
    let json = json.ok_or_else(|| refuse(format!("the script has no `{name}` list")))?;
    serde_json::from_str(&json).map_err(|e| refuse(format!("the `{name}` list can't be read: {e}")))
}

#[cfg(test)]
mod tests {
    use super::*;

    const HASH: &str = "3c79bce5c8ab8ee69594ca407173b8b402bba5f732ea354b11407a3fbde7e538";

    fn release(tag: &str, url: &str, digest: Option<&str>, pre: bool) -> Vec<u8> {
        let digest = digest.map(|d| format!(r#","digest":"{d}""#)).unwrap_or_default();
        format!(
            r#"{{"tag_name":"{tag}","prerelease":{pre},"assets":[
              {{"name":"winutil.ps1","size":1335256,"browser_download_url":"{url}"{digest}}}]}}"#
        )
        .into_bytes()
    }

    #[test]
    fn takes_only_a_release_it_can_check() {
        let url = format!("{DOWNLOAD_PREFIX}26.12.13/winutil.ps1");
        let digest = format!("sha256:{HASH}");
        let r = pick_release(&release("26.12.13", &url, Some(&digest), false)).unwrap();
        assert_eq!((r.version.as_str(), r.size, r.sha256.to_hex().as_str()), ("26.12.13", 1335256, HASH));

        assert!(pick_release(&release("26.12.13", &url, None, false)).is_err());
        assert!(pick_release(&release("26.12.13", &url, Some("md5:abc"), false)).is_err());
        assert!(pick_release(&release("26.12.13", &url, Some(&digest), true)).is_err());
        assert!(pick_release(&release("26.12.13", "https://example.com/winutil.ps1", Some(&digest), false)).is_err());
        assert!(pick_release(&release("../x", &url, Some(&digest), false)).is_err());
        assert!(pick_release(b"<html>").is_err());
    }

    /// A small script with the same shape as the real one.
    fn script() -> String {
        [
            "function Some-Code { '@' }",
            "$sync.configs.applications = @'",
            r#"{"WPFInstallzed":{"content":"Zed","category":"Dev","winget":"Zed.Zed","choco":"na","foss":true},"#,
            r#" "WPFInstalla":{"content":"A","category":"Dev","winget":"na","choco":"na","link":"https://a.example"}}"#,
            "'@ | ConvertFrom-Json",
            "$sync.configs.appx = @'",
            r#"{"WPFAppxHelp":{"Category":"Microsoft Apps","Content":"Get Help","PackageId":"Microsoft.GetHelp"}}"#,
            "'@ | ConvertFrom-Json",
            "$sync.configs.feature = @'",
            r#"{"WPFFixesUpdate":{"Content":"Windows Update - Reset","category":"Fixes","Type":"Button","function":"X"}}"#,
            "'@ | ConvertFrom-Json",
            "$sync.configs.preset = @'",
            r#"{"Minimal":["WPFTweaksOne"]}"#,
            "'@ | ConvertFrom-Json",
            "$sync.configs.tweaks = @'",
            r#"{"WPFTweaksOne":{"Content":"One","category":"Essential Tweaks","registry":[{}]},"#,
            r#" "WPFTweaksAI":{"Content":"AI","category":"z__Advanced Tweaks - CAUTION","registry":[{}],"InvokeScript":["x"]},"#,
            r#" "WPFTweaksTemp":{"Content":"Temp","category":"Essential Tweaks","InvokeScript":["x"]},"#,
            r#" "WPFToggleDark":{"Content":"Dark","category":"Customize Preferences","Type":"Toggle","registry":[{}]},"#,
            r#" "WPFOverlay":{"Content":"Overlay","category":"P","Type":"Combobox","ComboItems":"On|Off (Compatibility)"},"#,
            r#" "WPFchangedns":{"Content":"DNS","category":"P","Type":"Combobox","ComboItems":"Default Google"},"#,
            r#" "WPFNew":{"Content":"New","category":"P","Type":"Slider"}}"#,
            "'@ | ConvertFrom-Json",
            "$sync.configs.icons = @'",
            r#"{"zed":"iVBO"}"#,
            "'@ | ConvertFrom-Json",
        ]
        .join("\r\n")
    }

    #[test]
    fn reads_the_lists_in_winutils_order() {
        let l = Lists::read(&script()).unwrap();
        let apps: Vec<_> = l.apps.iter().map(|a| (a.name.as_str(), a.foss, a.installable)).collect();
        assert_eq!(apps, [("Zed", true, true), ("A", false, false)]);
        assert_eq!(l.icons["WPFInstallzed"], "iVBO");
        assert_eq!(l.built_in[0].package, "Microsoft.GetHelp");
        assert_eq!(l.presets["Minimal"], ["WPFTweaksOne"]);
        assert_eq!(l.features[0].kind, Kind::Button);

        let tweak = |key: &str| l.tweaks.iter().find(|t| t.key == key).unwrap();
        assert_eq!(tweak("WPFTweaksOne").undo, Undo::Yes);
        assert_eq!(tweak("WPFTweaksTemp").undo, Undo::No);
        let ai = tweak("WPFTweaksAI");
        assert_eq!((ai.undo, ai.caution, ai.category.as_str()), (Undo::Partly, true, "Advanced Tweaks"));
        assert_eq!(tweak("WPFToggleDark").kind, Kind::Toggle);
        assert_eq!(tweak("WPFOverlay").kind, Kind::Choice(vec!["On".into(), "Off (Compatibility)".into()]));
        assert_eq!(tweak("WPFchangedns").kind, Kind::Choice(vec!["Default".into(), "Google".into()]));
        // A control this version doesn't know is left out, not guessed at.
        assert!(l.tweaks.iter().all(|t| t.key != "WPFNew"));
    }

    #[test]
    fn a_preference_is_on_when_every_value_is() {
        let s = |name: &str, default: Option<&str>| RegSetting {
            path: r"HKCU:\X".into(),
            name: name.into(),
            value: "1".into(),
            original_value: "0".into(),
            default_state: default.map(str::to_owned),
        };
        let read = |_: &str, name: &str| match name {
            "on" => Some("1".to_owned()),
            "off" => Some("0".to_owned()),
            _ => None,
        };
        assert!(is_on_with(&[s("on", None)], read));
        assert!(!is_on_with(&[s("on", None), s("off", None)], read));
        // Not set: what WinUtil says it then counts as.
        assert!(is_on_with(&[s("missing", Some("true"))], read));
        assert!(!is_on_with(&[s("missing", Some("false"))], read));
        assert!(!is_on_with(&[s("missing", None)], read));
        assert!(!is_on(&[]));
    }

    #[test]
    fn a_script_without_its_lists_is_refused() {
        assert!(Lists::read("Write-Host hi").is_err());
        assert!(Lists::read(&script().replace("configs.tweaks", "configs.other")).is_err());
        // Icons are only decoration.
        assert!(Lists::read(&script().replace("configs.icons", "configs.other")).unwrap().icons.is_empty());
    }

    #[test]
    fn a_changed_or_unreadable_copy_is_never_used() {
        let dir = std::env::temp_dir().join(format!("banada-winutil-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let part = dir.join("new.part");
        let put = |text: &str, version: &str| {
            fs::write(&part, text).unwrap();
            let sha256 = Sha256::from_hex(&hash(text.as_bytes())).unwrap();
            accept(&Release { version: version.into(), url: String::new(), size: 1, sha256 }, &part, &dir)
        };
        assert!(saved(&dir).is_none());
        put(&script(), "1").unwrap();
        assert_eq!(saved(&dir).unwrap().version, "1");

        // A release Banada can't read leaves the older one in place.
        assert!(put("Write-Host hi", "2").is_err());
        assert_eq!(saved(&dir).unwrap().version, "1");

        // Someone changed the script.
        fs::write(dir.join(SCRIPT), script() + "\r\nWrite-Host extra").unwrap();
        assert!(saved(&dir).is_none());
        fs::remove_dir_all(&dir).unwrap();
    }

    /// The real thing: needs the internet, so only on request
    /// (`cargo test -p banada-core winutil -- --ignored`).
    #[test]
    #[ignore]
    fn the_newest_release_can_be_read() {
        let dir = std::env::temp_dir().join(format!("banada-winutil-live-{}", std::process::id()));
        let release = latest().unwrap();
        let s = download(&release, &dir, &AtomicBool::new(false), &mut |_| {}).unwrap();
        let l = &s.lists;
        println!(
            "{}: {} apps, {} tweaks, {} features, {} built-in, {} presets, {} icons",
            s.version,
            l.apps.len(),
            l.tweaks.len(),
            l.features.len(),
            l.built_in.len(),
            l.presets.len(),
            l.icons.len()
        );
        assert_eq!(saved(&dir).unwrap().version, release.version);
        fs::remove_dir_all(&dir).unwrap();
    }
}

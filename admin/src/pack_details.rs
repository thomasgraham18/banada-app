//! A Minecraft pack's version and author, kept the same in Banada and in
//! the Prism instance it is linked to. Prism keeps them in `instance.cfg`
//! (`ExportVersion`, `ExportAuthor`: the version and author fields of its
//! export windows).
//!
//! The link remembers what Prism said when both last agreed, so an edit on
//! either side is recognised: one made in Prism goes to friends with the
//! next sync, one made in Banada is written to Prism by [`fill_prism`].
//! Friends' updates count up by themselves; the new number goes back to
//! Prism too. A version only ever goes up, because friends' apps compare it
//! with the one they have.

use std::fs;

use banada_core::{
    detect::prism::{cfg_value, EXE},
    manifest::Manifest,
    minecraft::INSTANCE_CFG,
};

use crate::{
    error::{AdminError, Result},
    minecraft::{cfg_quote, pack_dir},
    prism_sync::{load_link, save_link, Link, BACKUPS_FOLDER},
    publish::{bumped, load_existing, parse_version, write_atomic, Bump},
    scan::{is_link, read_pack_config, PackConfig},
    workspace::Workspace,
};

const VERSION_KEY: &str = "ExportVersion";
const AUTHOR_KEY: &str = "ExportAuthor";

/// "2", "2.0" and "v2.0.0" all mean 2.0.0. `None` if it isn't a version.
pub fn tidy_version(text: &str) -> Option<String> {
    let text = text.trim();
    let text = text.strip_prefix(['v', 'V']).unwrap_or(text);
    let dots = text.matches('.').count();
    let full = match dots {
        0 => format!("{text}.0.0"),
        1 => format!("{text}.0"),
        _ => text.to_owned(),
    };
    let (a, b, c) = parse_version(&full).ok()?;
    Some(format!("{a}.{b}.{c}"))
}

/// Is version `a` higher than `b`? (No if either isn't a version.)
pub fn is_higher(a: &str, b: &str) -> bool {
    matches!((parse_version(a), parse_version(b)), (Ok(a), Ok(b)) if a > b)
}

/// The version typed for the next update, tidied, or what is wrong with it.
pub fn check_version(typed: &str, published: Option<&str>) -> std::result::Result<String, String> {
    let version = tidy_version(typed).ok_or("A version looks like 2.0 or 2.0.1.")?;
    match published {
        Some(p) if !is_higher(&version, p) => Err(format!("Friends have {p}, so the next version must be higher than that.")),
        _ => Ok(version),
    }
}

/// The version and author the next update gets.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Chosen {
    pub version: String,
    pub author: String,
}

impl Chosen {
    pub(crate) fn put_into(&self, config: &mut PackConfig) {
        config.version = None;
        config.next_version = Some(self.version.clone());
        config.author = Some(self.author.trim().to_owned()).filter(|a| !a.is_empty());
    }
}

/// How the version and author compare in Prism and in Banada.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Details {
    /// The version friends have now.
    pub published: Option<String>,
    /// The next update's version. Empty when the owner has to choose.
    pub version: String,
    pub author: String,
    /// Changed on both sides: Prism's, then Banada's.
    pub version_clash: Option<(String, String)>,
    pub author_clash: Option<(String, String)>,
    /// A version in Prism that can't be used, and why.
    pub note: Option<String>,
    /// Friends don't have this version or author yet.
    pub changed: bool,
    /// What Prism still has to be told.
    pub tell_version: Option<String>,
    pub tell_author: Option<String>,
    prism_version: String,
    prism_author: String,
    same_version: bool,
    same_author: bool,
}

impl Details {
    pub(crate) fn compare(link: &Link, config: &PackConfig, manifest: Option<&Manifest>, instance_cfg: &str) -> Details {
        let read = |key| cfg_value(instance_cfg, key).unwrap_or_default().trim().to_owned();
        let (prism_version, prism_author) = (read(VERSION_KEY), read(AUTHOR_KEY));
        let mut d = Details { prism_version, prism_author, ..Default::default() };
        d.published = manifest.map(|m| m.version.clone());
        d.compare_versions(link, config);
        d.compare_authors(link, config, manifest);
        d
    }

    fn compare_versions(&mut self, link: &Link, config: &PackConfig) {
        let prisms = tidy_version(&self.prism_version);
        let Some(published) = self.published.clone() else {
            let own = config.next_version.clone().or_else(|| config.version.clone());
            self.version = own.or(prisms).unwrap_or_else(|| "1.0.0".into());
            return;
        };
        // Set in Banada but not published yet.
        let ours = config.next_version.clone().filter(|v| is_higher(v, &published));
        let edited = link.version.as_ref().is_none_or(|last| *last != self.prism_version);
        let theirs = prisms.clone().filter(|v| edited && is_higher(v, &published));
        let current = ours.clone().unwrap_or_else(|| published.clone());
        self.changed = ours.is_some() || theirs.is_some();
        self.same_version = prisms.as_ref() == Some(&current);
        if theirs.is_none() && prisms.as_ref() != Some(&current) {
            if edited && link.version.is_some() && !self.prism_version.is_empty() {
                self.note = Some(match &prisms {
                    Some(v) => format!("Prism says version {v}, but friends already have {published}, so it isn't used."),
                    None => format!("Prism says version \"{}\", which isn't one like 2.0.1, so it isn't used.", self.prism_version),
                });
            } else {
                self.tell_version = Some(current);
            }
        }
        self.version = match (theirs, ours) {
            (Some(p), Some(b)) if p != b => {
                self.version_clash = Some((p, b));
                String::new()
            }
            (Some(v), _) | (None, Some(v)) => v,
            (None, None) => bumped(&published, Bump::Patch).unwrap_or_default(),
        };
    }

    fn compare_authors(&mut self, link: &Link, config: &PackConfig, manifest: Option<&Manifest>) {
        let ours = config.author.clone().unwrap_or_default();
        let theirs = self.prism_author.clone();
        let last = link.author.clone().unwrap_or_default();
        let live = manifest.and_then(|m| m.minecraft.as_ref()?.author.clone()).unwrap_or_default();
        self.same_author = theirs == ours;
        self.author = match (theirs != last, ours != last) {
            _ if theirs == ours => ours,
            (true, true) => {
                self.author_clash = Some((theirs, ours));
                String::new()
            }
            (true, false) => theirs,
            _ => {
                self.tell_author = Some(ours.clone());
                ours
            }
        };
        self.changed |= manifest.is_some() && (self.author_clash.is_some() || self.author != live);
    }

    /// Remember what both sides say the same: the next edit starts from there.
    pub(crate) fn note_same(&self, link: &mut Link) {
        if self.same_version {
            link.version = Some(self.prism_version.clone());
        }
        if self.same_author {
            link.author = Some(self.prism_author.clone());
        }
    }

    /// What Prism said is dealt with: from here on, only a new edit counts.
    pub(crate) fn agreed(&self, link: &mut Link) {
        link.version = Some(self.prism_version.clone());
        link.author = Some(self.prism_author.clone());
    }

    /// Prism has yet to hear about an edit or an update made in Banada.
    pub fn prism_behind(&self) -> bool {
        self.tell_version.is_some() || self.tell_author.is_some()
    }

    /// The next update's version and author as offered, or `None` when the
    /// owner has to choose first.
    pub fn offered(&self) -> Option<Chosen> {
        let clash = self.version_clash.is_some() || self.author_clash.is_some();
        (!clash).then(|| Chosen { version: self.version.clone(), author: self.author.clone() })
    }
}

/// `key` set to `value` in the `[General]` part of an INI text; every other
/// line stays exactly as it was.
fn cfg_set(text: &str, key: &str, value: &str) -> String {
    let newline = if text.contains("\r\n") { "\r\n" } else { "\n" };
    let new = format!("{key}={}", cfg_quote(value));
    let mut lines: Vec<&str> = text.lines().collect();
    match lines.iter().position(|l| l.split_once('=').is_some_and(|(k, _)| k.trim() == key)) {
        Some(at) => lines[at] = &new,
        None => {
            let at = lines.iter().position(|l| l.trim() == "[General]").map_or(0, |i| i + 1);
            lines.insert(at, &new);
        }
    }
    lines.join(newline) + newline
}

/// Is Prism Launcher open? If Windows won't say, assume it is.
pub fn prism_open() -> bool {
    mccp_core::mcstats::is_running(EXE).unwrap_or(true)
}

/// Tell Prism about the version and author Banada has. Only call this while
/// Prism is closed: an open Prism writes its own copy over the file. An edit
/// made in Prism that isn't synced yet is left alone. The file as it was is
/// kept as `<workspace>/prism-backups/<pack>-instance.cfg`. Returns whether
/// anything was written.
pub fn fill_prism(ws: &Workspace, pack_id: &str) -> Result<bool> {
    let Some(mut link) = load_link(ws, pack_id)? else { return Ok(false) };
    let folder = pack_dir(ws, pack_id);
    if !folder.is_dir() {
        return Ok(false);
    }
    let path = link.instance.join(INSTANCE_CFG);
    if fs::symlink_metadata(&path).is_ok_and(|m| is_link(&m)) {
        return Err(crate::scan::link_error(&path));
    }
    let text = fs::read_to_string(&path).map_err(|e| AdminError::io(&path, e))?;
    let manifest = load_existing(&ws.site(), pack_id)?;
    let details = Details::compare(&link, &read_pack_config(&folder)?, manifest.as_ref(), &text);
    if !details.prism_behind() {
        let before = link.clone();
        details.note_same(&mut link);
        if link != before {
            save_link(ws, pack_id, &link)?;
        }
        return Ok(false);
    }
    let mut new = text.clone();
    if let Some(v) = &details.tell_version {
        new = cfg_set(&new, VERSION_KEY, v);
        link.version = Some(v.clone());
    }
    if let Some(a) = &details.tell_author {
        new = cfg_set(&new, AUTHOR_KEY, a);
        link.author = Some(a.clone());
    }
    let backups = ws.root.join(BACKUPS_FOLDER);
    fs::create_dir_all(&backups).map_err(|e| AdminError::io(&backups, e))?;
    write_atomic(&backups.join(format!("{pack_id}-instance.cfg")), text.as_bytes())?;
    write_atomic(&path, new.as_bytes())?;
    save_link(ws, pack_id, &link)?;
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_versions_the_way_people_write_them() {
        for (typed, want) in [("2", "2.0.0"), (" 2.0 ", "2.0.0"), ("v2.1.3", "2.1.3")] {
            assert_eq!(tidy_version(typed).as_deref(), Some(want));
        }
        for bad in ["", "beta", "2.0.0.1", "2.0-rc1", "-1"] {
            assert_eq!(tidy_version(bad), None, "{bad}");
        }
        assert_eq!(check_version("2.0", Some("1.0.14")).unwrap(), "2.0.0");
        assert!(check_version("1.0.9", Some("1.0.14")).unwrap_err().contains("1.0.14"));
        assert!(check_version("1.0.14", Some("1.0.14")).is_err());
    }

    #[test]
    fn sets_a_value_and_nothing_else() {
        let text = "[General]\r\nname=x\r\nExportVersion=1.0.0\r\n\r\n[UI]\r\na=1\r\n";
        assert_eq!(cfg_set(text, VERSION_KEY, "2.0.0"), text.replace("=1.0.0", "=2.0.0"));
        assert_eq!(cfg_set(text, AUTHOR_KEY, "A, B"), text.replace("[General]\r\n", "[General]\r\nExportAuthor=\"A, B\"\r\n"));
    }
}

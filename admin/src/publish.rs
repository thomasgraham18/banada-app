//! Turning scanned packs into the static site, checking a site, and pruning it.
//!
//! Order of writes matters: blobs first, then manifests, then `catalog.json`
//! last, and every file is written under a temporary name and renamed. A
//! client that fetches at any moment therefore never sees a manifest whose
//! blobs aren't there yet.

use std::{
    collections::HashSet,
    fs,
    path::{Path, PathBuf},
};

use banada_core::{
    install::hash_file,
    catalog::{Catalog, CatalogEntry, CATALOG_SCHEMA_VERSION},
    manifest::{is_safe_id, Manifest, Sha256, SUPPORTED_SCHEMA_VERSION},
    update::to_hex,
};

use ed25519_dalek::{Signer, SigningKey};

use crate::{
    error::{AdminError, Result},
    scan::{scan_cached, scan_inner, Event, Experience, HashCache, Problem, ScannedFile, ScannedPack},
};

/// Which part of the version to increase when a pack's contents changed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Bump {
    #[default]
    Patch,
    Minor,
    Major,
}

#[derive(Debug, Clone)]
pub struct PublishOptions {
    /// The mock directory to read.
    pub mock: PathBuf,
    /// The site folder to write (served at `base_url`).
    pub site: PathBuf,
    /// Where the site is served from, e.g. `https://banadaapp.thomasg.ca`.
    pub base_url: String,
    pub bump: Bump,
    /// `None`: every non-draft pack may change. `Some(ids)`: only these packs
    /// are read and published (drafts included, when named here, so a draft can
    /// be built into a test site); every other pack already on the site is kept
    /// exactly as published, and other packs not yet on the site are left out.
    pub only: Option<Vec<String>>,
    /// "What's new" for every pack that gets a new version in this publish,
    /// shown to friends with the update. Packs that don't change keep the
    /// note they had.
    pub notes: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PackStatus {
    New { version: String },
    Updated { from: String, to: String },
    Unchanged { version: String },
}

#[derive(Debug, Clone)]
pub struct PackReport {
    pub id: String,
    pub status: PackStatus,
    pub files: usize,
    pub bytes: u64,
}

#[derive(Debug, Clone, Default)]
pub struct PublishReport {
    pub packs: Vec<PackReport>,
    pub blobs_added: usize,
    pub catalog_changed: bool,
    /// Packs left off the site: drafts and (with `only`) packs not yet published.
    pub skipped: Vec<String>,
    /// The manifests and catalog this publish wrote: the only files
    /// `sign_site` may sign afresh (see there).
    pub written: Vec<PathBuf>,
}

/// Where a pack stands compared with the site (see `plan`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PackState {
    /// Marked as a draft; publishing skips it.
    Draft,
    /// Published and identical to the mock directory.
    Live { version: String },
    /// Published, but the mock directory differs; publishing would make `next`.
    Modified { published: String, next: String },
    /// Not on the site yet; publishing would make `next`.
    Unpublished { next: String },
}

/// What publishing would do to one pack.
#[derive(Debug, Clone)]
pub struct PackPlan {
    pub id: String,
    pub game_id: String,
    pub state: PackState,
    pub files: usize,
    pub bytes: u64,
    /// The manifest as it would be published (drafts: version 1.0.0 or the pin).
    pub manifest: Manifest,
    /// Errors (which stop publishing) and warnings, errors first.
    pub problems: Vec<Problem>,
}

// ------------------------------------------------------------- Helpers ---

/// Write via a temp file and a rename, so readers never see half a file.
pub(crate) fn write_atomic(path: &Path, bytes: &[u8]) -> Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| AdminError::io(parent, e))?;
    }
    let tmp = path.with_extension("tmp");
    // fs::write would follow a link and write somewhere else.
    if fs::symlink_metadata(&tmp).is_ok_and(|md| crate::scan::is_link(&md)) {
        return Err(AdminError::Invalid(format!("`{}` is a link; links are not allowed", tmp.display())));
    }
    fs::write(&tmp, bytes).map_err(|e| AdminError::io(&tmp, e))?;
    fs::rename(&tmp, path).map_err(|e| AdminError::io(path, e))
}

pub(crate) fn blob_path(site: &Path, sha: &Sha256) -> PathBuf {
    site.join("blobs").join(sha.prefix()).join(sha.to_hex())
}

fn manifest_path(site: &Path, id: &str) -> PathBuf {
    site.join("manifests").join(format!("{id}.json"))
}

pub(crate) fn to_json<T: serde::Serialize>(value: &T) -> Vec<u8> {
    // Pretty so the owner can read and diff it; trailing newline for tidy files.
    let mut bytes = serde_json::to_vec_pretty(value).expect("manifest types always serialize");
    bytes.push(b'\n');
    bytes
}

/// Copy one file into `blobs/`. Returns false if it was already there.
fn add_blob(site: &Path, file: &ScannedFile) -> Result<bool> {
    let dest = blob_path(site, &file.entry.sha256);
    if fs::metadata(&dest).is_ok_and(|m| m.len() == file.entry.size) {
        return Ok(false);
    }
    if let Some(parent) = dest.parent() {
        fs::create_dir_all(parent).map_err(|e| AdminError::io(parent, e))?;
    }
    let part = dest.with_extension("part");
    fs::copy(&file.source, &part).map_err(|e| AdminError::io(&part, e))?;
    // The file could have been edited since we hashed it; never publish a mismatch.
    let copied = hash_file(&part).map_err(|e| AdminError::io(&part, e))?;
    if copied != file.entry.sha256 {
        let _ = fs::remove_file(&part);
        return Err(AdminError::Invalid(format!(
            "`{}` changed while it was being published; run publish again",
            file.source.display()
        )));
    }
    fs::rename(&part, &dest).map_err(|e| AdminError::io(&dest, e))?;
    Ok(true)
}

// ------------------------------------------------------------ Versions ---

pub(crate) fn parse_version(v: &str) -> Result<(u32, u32, u32)> {
    let bad = || AdminError::Invalid(format!("version `{v}` should look like 1.2.3"));
    let mut parts = v.split('.');
    let mut next = || -> Result<u32> { parts.next().ok_or_else(bad)?.parse().map_err(|_| bad()) };
    let version = (next()?, next()?, next()?);
    if parts.next().is_some() {
        return Err(bad());
    }
    Ok(version)
}

pub(crate) fn bumped(v: &str, bump: Bump) -> Result<String> {
    let (a, b, c) = parse_version(v)?;
    Ok(match bump {
        Bump::Patch => format!("{a}.{b}.{}", c + 1),
        Bump::Minor => format!("{a}.{}.0", b + 1),
        Bump::Major => format!("{}.0.0", a + 1),
    })
}

/// `games.json` was the list before `catalog.json`. Publishing still writes
/// a stub of it with this too-new schema so copies of the app from before
/// the catalog show "please download the latest version" instead of a
/// network error. No current client reads it.
pub const LEGACY_GAMES_STUB_SCHEMA: u32 = 999;

fn legacy_games_stub() -> Vec<u8> {
    format!(
        "{{\n  \"schema_version\": {LEGACY_GAMES_STUB_SCHEMA},\n  \"games\": [],\n  \"note\": \"Replaced by catalog.json. Update Banada.\"\n}}\n"
    )
    .into_bytes()
}

/// A pack's line in `catalog.json`.
fn catalog_entry(base: &str, pack: &ScannedPack, manifest: &Manifest) -> CatalogEntry {
    let mods = pack.experience == Experience::Mods;
    CatalogEntry {
        id: manifest.id.clone(),
        name: manifest.name.clone(),
        version: manifest.version.clone(),
        description: manifest.description.clone(),
        experience: pack.experience.clone(),
        manifest_url: format!("{base}/manifests/{}.json", manifest.id),
        // From the mock, so a renamed game shows its new name.
        game_id: mods.then(|| pack.game_id.clone()),
        game_name: mods.then(|| pack.game_name.clone()),
        notes: None,
    }
}

fn candidate(pack: &ScannedPack, version: String) -> Manifest {
    Manifest {
        schema_version: SUPPORTED_SCHEMA_VERSION,
        id: pack.id.clone(),
        game_id: pack.game_id.clone(),
        name: pack.name.clone(),
        version,
        description: pack.description.clone(),
        requires: pack.requires.clone(),
        locations: pack.locations.clone(),
        files: pack.files.iter().map(|f| f.entry.clone()).collect(),
        minecraft: pack.minecraft_info(),
        previews: Default::default(),
        added: Default::default(),
    }
}

/// A download pack's looks and dates (see `previews`). A file or folder that
/// is as it was keeps the date it had.
fn dress(pack: &ScannedPack, old: Option<&Manifest>, mut manifest: Manifest) -> Manifest {
    if pack.experience != Experience::Files {
        return manifest;
    }
    manifest.previews = crate::previews::of(&pack.files);
    manifest.added = crate::previews::added(old, &manifest.files);
    manifest
}

/// Without what is only for looks, for telling whether the content changed.
fn bare(manifest: &Manifest) -> Manifest {
    Manifest { previews: Default::default(), added: Default::default(), ..manifest.clone() }
}

/// The version of a pack that was never published.
fn first_version(pack: &ScannedPack) -> String {
    pack.pinned_version.clone().or_else(|| pack.next_version.clone()).unwrap_or_else(|| "1.0.0".into())
}

/// Work out the manifest to publish and what happened to the pack.
fn decide(pack: &ScannedPack, existing: Option<&Manifest>, bump: Bump) -> Result<(Manifest, PackStatus)> {
    if let Some(pin) = &pack.pinned_version {
        parse_version(pin)?;
    }
    if let Some(next) = &pack.next_version {
        parse_version(next)?;
    }
    let Some(old) = existing else {
        let version = first_version(pack);
        return Ok((dress(pack, None, candidate(pack, version.clone())), PackStatus::New { version }));
    };

    let mut same = candidate(pack, old.version.clone());
    if pack.experience == Experience::Files {
        // A download pack belongs to no game: the folder it sits in (which
        // moved when downloads got their own folder) isn't a change.
        same.game_id = old.game_id.clone();
    }
    let same_content = same == bare(old);
    let pin_moved = pack.pinned_version.as_ref().is_some_and(|p| *p != old.version);
    // Used once: it stays in pack.json, but once it is published (or passed)
    // the numbers count up by themselves again.
    let next = pack.next_version.clone().filter(|n| parse_version(n).ok() > parse_version(&old.version).ok());
    if same_content && !pin_moved && (next.is_none() || pack.pinned_version.is_some()) {
        return Ok((dress(pack, Some(old), old.clone()), PackStatus::Unchanged { version: old.version.clone() }));
    }

    let to = match &pack.pinned_version {
        Some(pin) if *pin == old.version => {
            return Err(AdminError::Invalid(format!(
                "pack `{}`: pack.json pins version {pin}, which is already published with different \
                 contents. Change the pin or remove it to number versions automatically",
                pack.id
            )));
        }
        Some(pin) => pin.clone(),
        None => match next {
            Some(next) => next,
            None => bumped(&old.version, bump)?,
        },
    };
    let status = PackStatus::Updated {
        from: old.version.clone(),
        to: to.clone(),
    };
    Ok((dress(pack, Some(old), candidate(pack, to)), status))
}

pub(crate) fn load_existing(site: &Path, id: &str) -> Result<Option<Manifest>> {
    let path = manifest_path(site, id);
    let bytes = match fs::read(&path) {
        Ok(b) => b,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(AdminError::io(&path, e)),
    };
    // A damaged manifest is not silently replaced: the owner should look at it.
    Manifest::parse(&bytes).map(Some).map_err(|e| {
        AdminError::Invalid(format!("the published manifest {} can't be read ({e}); fix or delete it", path.display()))
    })
}

// ------------------------------------------------------------- Publish ---

/// Build or update the site from the mock directory. Same as `publish_with`
/// with a fresh hash cache.
pub fn publish(opts: &PublishOptions, on_event: &dyn Fn(Event)) -> Result<PublishReport> {
    publish_with(opts, &HashCache::new(), on_event)
}

/// Build or update the site from the mock directory.
///
/// Drafts are not written unless named in `opts.only`. A pack that won't be
/// changed (a draft, or one left out by `opts.only`) but is already on the site stays there exactly as
/// published: its manifest and blobs aren't touched and `catalog.json` keeps
/// listing it. Such packs that aren't on the site yet are left out.
pub fn publish_with(opts: &PublishOptions, cache: &HashCache, on_event: &dyn Fn(Event)) -> Result<PublishReport> {
    // Which packs may change: with `only`, exactly those named (even drafts, so
    // an editor can build a draft into a test site); otherwise every non-draft.
    let may_change = |id: &str, draft: bool| match &opts.only {
        Some(ids) => ids.iter().any(|i| i.eq_ignore_ascii_case(id)),
        None => !draft,
    };
    // Only the packs that may change are read and hashed.
    let packs = scan_inner(&opts.mock, cache, on_event, &may_change)?;
    if let Some(ids) = &opts.only {
        if let Some(missing) = ids.iter().find(|i| !packs.iter().any(|p| p.id.eq_ignore_ascii_case(i))) {
            return Err(AdminError::Invalid(format!("there is no pack `{missing}` to publish")));
        }
    }
    // An empty pack installs nothing: it is left as it is (unpublished, or
    // its last version) unless it was named. It never stops the others.
    let (active, frozen): (Vec<&ScannedPack>, Vec<&ScannedPack>) = packs
        .iter()
        .partition(|p| may_change(&p.id, p.draft) && (opts.only.is_some() || !p.files.is_empty()));
    // Every pack we are about to write must be usable by a client, before
    // anything (even a blob) is written. (Warnings don't stop it.)
    for pack in &active {
        pack.check_ready()?;
    }

    let base = opts.base_url.trim_end_matches('/');
    let mut report = PublishReport::default();

    // 1. Blobs (nothing refers to them yet, so this can't break a client).
    let mut seen: HashSet<Sha256> = HashSet::new();
    for file in active.iter().flat_map(|p| &p.files) {
        if seen.insert(file.entry.sha256) && add_blob(&opts.site, file)? {
            report.blobs_added += 1;
            on_event(Event::BlobAdded {
                file: file.entry.path.as_str().to_owned(),
                bytes: file.entry.size,
            });
        }
    }

    // What's new: a pack that gets a new version now takes this publish's
    // note; one that doesn't change keeps the note it was published with.
    let old_catalog = fs::read(opts.site.join("catalog.json")).ok().and_then(|b| Catalog::parse(&b).ok());
    let old_notes = |id: &str, version: &str| {
        old_catalog
            .as_ref()
            .and_then(|c| c.entries.iter().find(|e| e.id == id && e.version == version))
            .and_then(|e| e.notes.clone())
    };
    let new_notes = crate::site_settings::clean_text(opts.notes.as_deref());
    let site_settings = crate::site_settings::SiteSettings::load(&opts.mock)?.cleaned();

    // 2. Manifests, only where something changed.
    let mut entries = Vec::new();
    for pack in &packs {
        let existing = load_existing(&opts.site, &pack.id)?;
        if frozen.iter().any(|p| p.id == pack.id) {
            // Not ours to change this time: keep what's published, if anything.
            match existing {
                Some(old) => {
                    report.packs.push(PackReport {
                        id: pack.id.clone(),
                        status: PackStatus::Unchanged { version: old.version.clone() },
                        files: old.files.len(),
                        bytes: old.total_size(),
                    });
                    let mut entry = catalog_entry(base, pack, &old);
                    entry.notes = old_notes(&old.id, &old.version);
                    entries.push(entry);
                }
                None => report.skipped.push(pack.id.clone()),
            }
            continue;
        }
        let (manifest, status) = decide(pack, existing.as_ref(), opts.bump)?;
        // Unchanged, but the file on the site isn't exactly what we would
        // write (edited there): write it again, so what gets signed is ours.
        let differs = || fs::read(manifest_path(&opts.site, &pack.id)).ok() != Some(to_json(&manifest));
        if !matches!(status, PackStatus::Unchanged { .. }) || differs() {
            let bytes = to_json(&manifest);
            // What we wrote must be what clients will read back (and accept).
            let parsed = Manifest::parse(&bytes)
                .map_err(|e| AdminError::Invalid(format!("pack `{}`: a client would reject it: {e}", pack.id)))?;
            if parsed != manifest {
                return Err(AdminError::Invalid(format!(
                    "pack `{}`: the manifest did not survive a write/read round trip (this is a bug)",
                    pack.id
                )));
            }
            let path = manifest_path(&opts.site, &pack.id);
            write_atomic(&path, &bytes)?;
            report.written.push(path);
        }
        let mut entry = catalog_entry(base, pack, &manifest);
        entry.notes = match status {
            PackStatus::Unchanged { .. } => old_notes(&manifest.id, &manifest.version),
            _ => new_notes.clone(),
        };
        report.packs.push(PackReport {
            id: pack.id.clone(),
            status,
            files: pack.files.len(),
            bytes: pack.files.iter().map(|f| f.entry.size).sum(),
        });
        entries.push(entry);
    }

    // An empty catalog would hide every pack from every friend; never write one.
    if entries.is_empty() {
        return Err(AdminError::Invalid(format!(
            "nothing to publish: `{}` has no packs that are ready (drafts are skipped)",
            opts.mock.display()
        )));
    }

    // 3. The catalog, last of all. Sorted by id, so moving a pack to another
    // folder doesn't reorder (and rewrite) it.
    entries.sort_by(|a, b| a.id.cmp(&b.id));
    let catalog = Catalog {
        schema_version: CATALOG_SCHEMA_VERSION,
        entries,
        message: site_settings.message,
        owner: site_settings.owner,
        buddies: site_settings.buddies,
        issued: 0,
    };
    let path = opts.site.join("catalog.json");
    if write_catalog(&path, catalog, unix_now())? {
        report.catalog_changed = true;
        report.written.push(path);
    }
    let stub = opts.site.join("games.json");
    if fs::read(&stub).ok().as_deref() != Some(legacy_games_stub().as_slice()) {
        write_atomic(&stub, &legacy_games_stub())?;
    }
    Ok(report)
}

fn unix_now() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

/// The only way `catalog.json` is written. A list that differs from the one
/// there is stamped later than it (`Catalog::issued`), also if the clock went
/// back; one that says the same is left as it is. Returns whether it was
/// written.
fn write_catalog(path: &Path, mut catalog: Catalog, now: u64) -> Result<bool> {
    let there = fs::read(path).ok();
    let old = there.as_deref().and_then(|b| Catalog::parse(b).ok()).map_or(0, |c| c.issued);
    catalog.issued = old;
    // Byte for byte, so a file that was edited by hand is still replaced.
    if old != 0 && there.as_deref() == Some(to_json(&catalog).as_slice()) {
        return Ok(false);
    }
    catalog.issued = now.max(old.saturating_add(1));
    write_atomic(path, &to_json(&catalog))?;
    Ok(true)
}

// ---------------------------------------------------------------- Sign ---

/// Where the owner's content key lives: `BANADA_CONTENT_KEY` if set (tests,
/// scratch servers), else `%USERPROFILE%\.banada\content-key`.
pub fn content_key_path() -> Option<PathBuf> {
    if let Some(p) = std::env::var_os("BANADA_CONTENT_KEY") {
        return Some(PathBuf::from(p));
    }
    std::env::var_os("USERPROFILE").map(|home| PathBuf::from(home).join(".banada").join("content-key"))
}

/// Sign `catalog.json` and every manifest it lists with the content key,
/// writing `<file>.sig` (128 hex characters over the file's exact bytes).
/// Apps from 0.3.0 refuse unsigned content; older ones never ask for `.sig`.
///
/// Only what the admin tool itself just wrote (`written`) is signed afresh.
/// Any other file must already carry a valid signature: one that was
/// changed on the server (by someone without the key) is refused, never
/// signed. The one exception is a site that has never been signed (no
/// `catalog.json.sig`): its files are signed as they are, once.
/// Call it with nothing `written` before changing the site, to check it.
/// Returns how many signatures were written.
pub fn sign_site(site: &Path, key: &SigningKey, written: &[PathBuf]) -> Result<usize> {
    let catalog_path = site.join("catalog.json");
    if !catalog_path.exists() {
        return Ok(0); // nothing published yet
    }
    let site_signed = sig_path_of(&catalog_path).exists();
    let ours = |p: &Path| written.iter().any(|w| banada_core::paths::same_path(w, p));
    let bytes = fs::read(&catalog_path).map_err(|e| AdminError::io(&catalog_path, e))?;
    let catalog = Catalog::parse(&bytes)?;
    let mut files = vec![catalog_path];
    files.extend(catalog.entries.iter().filter(|e| is_safe_id(&e.id)).map(|e| manifest_path(site, &e.id)));
    let public = key.verifying_key();
    let mut written = 0;
    // Manifests first, the catalog last, like publishing itself.
    for path in files.iter().rev() {
        let bytes = fs::read(path).map_err(|e| AdminError::io(path, e))?;
        let sig_path = sig_path_of(path);
        if !ours(path) {
            let name = path.strip_prefix(site).unwrap_or(path).display().to_string();
            match fs::read(&sig_path) {
                Ok(sig) if banada_core::signed::check("", &bytes, &sig, &public).is_ok() => continue,
                Ok(_) => return Err(changed_outside(&name)),
                Err(_) if site_signed => return Err(changed_outside(&name)),
                Err(_) => {} // first signing of this site
            }
        }
        let sig = to_hex(&key.sign(&bytes).to_bytes());
        write_atomic(&sig_path, format!("{sig}\n").as_bytes())?;
        written += 1;
    }
    Ok(written)
}

fn changed_outside(name: &str) -> AdminError {
    AdminError::Invalid(format!(
        "{name} on your site was changed outside the admin tool (its signature doesn't match), so it \
         wasn't signed. If you didn't change it, someone else can write to your site folder: check \
         that first. Publishing that pack again replaces it."
    ))
}

fn sig_path_of(path: &Path) -> PathBuf {
    let mut name = path.as_os_str().to_owned();
    name.push(".sig");
    PathBuf::from(name)
}

// ----------------------------------------------------------- Unpublish ---

/// Take packs off the site: drop them from `catalog.json` and delete their
/// manifests, so players no longer see them. Their blobs stay until `prune`.
/// Unlike `publish`, this may leave `catalog.json` with no packs at all: that
/// is what removing the last pack means. Returns how many were listed.
pub fn unpublish(site: &Path, ids: &[String]) -> Result<usize> {
    let matches = |id: &str| ids.iter().any(|i| i.eq_ignore_ascii_case(id));
    let path = site.join("catalog.json");
    let mut removed = 0;
    if path.is_file() {
        let bytes = fs::read(&path).map_err(|e| AdminError::io(&path, e))?;
        let mut catalog = Catalog::parse(&bytes)?;
        let before = catalog.entries.len();
        catalog.entries.retain(|g| !matches(&g.id));
        removed = before - catalog.entries.len();
        if removed > 0 {
            write_catalog(&path, catalog, unix_now())?;
        }
    }
    // Manifests last: a player who fetched the old list a moment ago may
    // still ask for one (and then gets a plain "not found").
    for id in ids.iter().filter(|id| is_safe_id(id)) {
        let manifest = manifest_path(site, id);
        for path in [sig_path_of(&manifest), manifest] {
            match fs::remove_file(&path) {
                Ok(()) => {}
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
                Err(e) => return Err(AdminError::io(&path, e)),
            }
        }
    }
    Ok(removed)
}

// ---------------------------------------------------------------- Plan ---

/// What `publish` would do to each pack (all of them, drafts included),
/// without writing anything. Never fails over unfinished install targets
/// (the owner may be mid-edit): the manifest is shown as it is, and
/// `publish` is what refuses a pack a client couldn't use.
pub fn plan(mock: &Path, site: &Path, bump: Bump, cache: &HashCache, on_event: &dyn Fn(Event)) -> Result<Vec<PackPlan>> {
    let packs = scan_cached(mock, cache, on_event)?;
    let mut plans = Vec::with_capacity(packs.len());
    for pack in &packs {
        let (manifest, state) = if pack.draft {
            let version = first_version(pack);
            (candidate(pack, version), PackState::Draft)
        } else {
            let existing = load_existing(site, &pack.id)?;
            let (manifest, status) = decide(pack, existing.as_ref(), bump)?;
            let state = match status {
                PackStatus::Unchanged { version } => PackState::Live { version },
                PackStatus::Updated { from, to } => PackState::Modified { published: from, next: to },
                PackStatus::New { version } => PackState::Unpublished { next: version },
            };
            (manifest, state)
        };
        plans.push(PackPlan {
            id: pack.id.clone(),
            game_id: pack.game_id.clone(),
            state,
            files: pack.files.len(),
            bytes: pack.files.iter().map(|f| f.entry.size).sum(),
            manifest,
            problems: pack.problems(),
        });
    }
    Ok(plans)
}

// --------------------------------------------------------------- Check ---

#[derive(Debug, Clone, Default)]
pub struct CheckReport {
    /// Things that would break a client.
    pub problems: Vec<String>,
    /// Things worth knowing that don't break anything.
    pub warnings: Vec<String>,
    pub packs: usize,
    pub blobs: usize,
}

/// Verify a site the way a client would read it: every manifest parses, and
/// every blob it names exists with the right size and hash.
pub fn check(site: &Path) -> Result<CheckReport> {
    let catalog_path = site.join("catalog.json");
    let bytes = fs::read(&catalog_path).map_err(|e| AdminError::io(&catalog_path, e))?;
    let catalog = Catalog::parse(&bytes)?;

    let mut report = CheckReport::default();
    let mut verified: HashSet<Sha256> = HashSet::new();
    let mut listed: HashSet<String> = HashSet::new();

    for entry in &catalog.entries {
        report.packs += 1;
        if !is_safe_id(&entry.id) {
            report.problems.push(format!("catalog.json lists a bad id `{}`", entry.id));
            continue;
        }
        listed.insert(entry.id.clone());
        let path = manifest_path(site, &entry.id);
        let manifest = match fs::read(&path) {
            Err(_) => {
                report.problems.push(format!("{}: missing", path.display()));
                continue;
            }
            Ok(bytes) => match Manifest::parse(&bytes) {
                Ok(m) => m,
                Err(e) => {
                    report.problems.push(format!("{}: {e}", path.display()));
                    continue;
                }
            },
        };
        if manifest.id != entry.id {
            report.problems.push(format!("{}: its id is `{}`, not `{}`", path.display(), manifest.id, entry.id));
        }
        if entry.version != manifest.version {
            report.warnings.push(format!(
                "`{}`: catalog.json says version {}, the manifest {}; publish again",
                entry.id, entry.version, manifest.version
            ));
        }
        if entry.experience == Experience::Mods && manifest.game_id != entry.game_id() {
            report.problems.push(format!(
                "{}: game_id `{}` doesn't match catalog.json (`{}`)",
                path.display(),
                manifest.game_id,
                entry.game_id()
            ));
        }
        if !entry.manifest_url.ends_with(&format!("/manifests/{}.json", entry.id)) {
            report.warnings.push(format!("`{}` has an unusual manifest_url: {}", entry.id, entry.manifest_url));
        }
        for file in &manifest.files {
            if !verified.insert(file.sha256) {
                continue;
            }
            let blob = blob_path(site, &file.sha256);
            match hash_file(&blob) {
                Err(_) => report.problems.push(format!("`{}`: blob for {} is missing", entry.id, file.path.as_str())),
                Ok(actual) if actual != file.sha256 => {
                    report.problems.push(format!("`{}`: blob for {} is damaged", entry.id, file.path.as_str()))
                }
                Ok(_) => {
                    let size = fs::metadata(&blob).map(|m| m.len()).unwrap_or(0);
                    if size != file.size {
                        report.problems.push(format!("`{}`: blob for {} has the wrong size", entry.id, file.path.as_str()));
                    }
                }
            }
        }
    }
    report.blobs = verified.len();

    // Manifests nobody lists, and blobs nobody uses.
    if let Ok(dir) = fs::read_dir(site.join("manifests")) {
        for entry in dir.flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            if let Some(id) = name.strip_suffix(".json") {
                if !listed.contains(id) {
                    report.warnings.push(format!("manifests/{name} isn't listed in catalog.json"));
                }
            }
        }
    }
    match unreferenced_blobs(site) {
        Ok(orphans) if !orphans.is_empty() => {
            report.warnings.push(format!("{} unused blob(s); `prune` lists them", orphans.len()))
        }
        _ => {}
    }
    Ok(report)
}

// --------------------------------------------------------------- Prune ---

/// Blobs (and leftover temp files) that no manifest in `manifests/` refers to.
/// Refuses to guess if any manifest can't be read.
fn unreferenced_blobs(site: &Path) -> Result<Vec<PathBuf>> {
    let mut referenced: HashSet<String> = HashSet::new();
    let dir = site.join("manifests");
    if dir.is_dir() {
        for entry in fs::read_dir(&dir).map_err(|e| AdminError::io(&dir, e))? {
            let path = entry.map_err(|e| AdminError::io(&dir, e))?.path();
            if path.extension().is_some_and(|e| e == "json") {
                let bytes = fs::read(&path).map_err(|e| AdminError::io(&path, e))?;
                let manifest = Manifest::parse(&bytes).map_err(|e| {
                    AdminError::Invalid(format!("{} can't be read ({e}); nothing can be pruned until it is fixed", path.display()))
                })?;
                referenced.extend(manifest.files.iter().map(|f| f.sha256.to_hex()));
            }
        }
    }

    let mut orphans = Vec::new();
    let blobs = site.join("blobs");
    if blobs.is_dir() {
        for prefix in fs::read_dir(&blobs).map_err(|e| AdminError::io(&blobs, e))? {
            let prefix = prefix.map_err(|e| AdminError::io(&blobs, e))?.path();
            if !prefix.is_dir() {
                continue;
            }
            for file in fs::read_dir(&prefix).map_err(|e| AdminError::io(&prefix, e))? {
                let path = file.map_err(|e| AdminError::io(&prefix, e))?.path();
                let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
                if !referenced.contains(name) {
                    orphans.push(path);
                }
            }
        }
    }
    orphans.sort();
    Ok(orphans)
}

/// List unused blobs, deleting them only when `delete` is true.
pub fn prune(site: &Path, delete: bool) -> Result<Vec<PathBuf>> {
    let orphans = unreferenced_blobs(site)?;
    if delete {
        for path in &orphans {
            fs::remove_file(path).map_err(|e| AdminError::io(path, e))?;
            if let Some(parent) = path.parent() {
                let _ = fs::remove_dir(parent); // only succeeds if now empty
            }
        }
    }
    Ok(orphans)
}

// --------------------------------------------------------------- Tests ---

#[cfg(test)]
mod tests {
    use super::*;
    use banada_core::{
        install::{install, DirBlobSource, InstallContext},
        manifest::LocationKind,
        paths::{KnownFolders, Places, System},
    };
    use std::{collections::BTreeMap, sync::atomic::AtomicBool};

    struct Dir(PathBuf);
    impl Dir {
        fn new(name: &str) -> Self {
            let p = std::env::temp_dir().join(format!("banada-admin-test-{name}-{}", std::process::id()));
            let _ = fs::remove_dir_all(&p);
            fs::create_dir_all(&p).unwrap();
            Dir(p)
        }
        fn path(&self) -> &Path {
            &self.0
        }
    }
    impl Drop for Dir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    const GAME_JSON: &str = r#"{
        "name": "Test Game",
        "detection": { "steam_appid": 480, "validation_exe": "Test.exe", "picker_hint": "Pick the Test folder." }
    }"#;

    fn write(path: &Path, text: &str) {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }

    /// A mock with one game and two packs (which share one identical file).
    fn mock(dir: &Dir) -> PathBuf {
        let m = dir.path().join("mock");
        write(&m.join("test-game/game.json"), GAME_JSON);
        write(&m.join("test-game/alpha/pack.json"), r#"{"description": "first"}"#);
        write(&m.join("test-game/alpha/GAME/mods/a.txt"), "shared content");
        write(&m.join("test-game/alpha/DOCUMENTS/My Games/Test/s.ini"), "[x]");
        write(&m.join("test-game/beta/GAME/mods/b.txt"), "shared content");
        m
    }

    fn opts(dir: &Dir, mock: &Path) -> PublishOptions {
        PublishOptions {
            notes: None,
            mock: mock.to_owned(),
            site: dir.path().join("site"),
            base_url: "http://localhost:8000/".into(),
            bump: Bump::Patch,
            only: None,
        }
    }

    fn listed_ids(site: &Path) -> Vec<String> {
        catalog_of(site).entries.into_iter().map(|g| g.id).collect()
    }

    fn quiet(_: Event) {}

    #[test]
    fn publish_builds_a_site_that_checks_out() {
        let dir = Dir::new("build");
        let o = opts(&dir, &mock(&dir));
        let report = publish(&o, &quiet).unwrap();

        assert_eq!(report.packs.len(), 2);
        // a.txt and b.txt are identical, so 3 files make only 2 blobs.
        assert_eq!(report.blobs_added, 2);
        assert!(report.packs.iter().all(|p| matches!(&p.status, PackStatus::New { version } if version == "1.0.0")));

        let games = catalog_of(&o.site);
        assert_eq!(games.entries[0].id, "alpha");
        assert_eq!(games.entries[0].game_id(), "test-game");
        assert_eq!(games.entries[0].game_name(), "Test Game");
        // The trailing slash on the base URL doesn't double up.
        assert_eq!(games.entries[0].manifest_url, "http://localhost:8000/manifests/alpha.json");

        let manifest = Manifest::parse(&fs::read(o.site.join("manifests/alpha.json")).unwrap()).unwrap();
        assert_eq!(manifest.description, "first");
        let paths: Vec<_> = manifest.files.iter().map(|f| f.path.as_str()).collect();
        assert_eq!(paths, ["My Games/Test/s.ini", "mods/a.txt"]); // by location: DOCUMENTS, GAME

        let checked = check(&o.site).unwrap();
        assert!(checked.problems.is_empty(), "{:?}", checked.problems);
        assert_eq!((checked.packs, checked.blobs), (2, 2));
    }

    #[test]
    fn publishing_twice_changes_nothing() {
        let dir = Dir::new("twice");
        let o = opts(&dir, &mock(&dir));
        publish(&o, &quiet).unwrap();
        let before = fs::read(o.site.join("manifests/alpha.json")).unwrap();

        let again = publish(&o, &quiet).unwrap();
        assert!(again.packs.iter().all(|p| matches!(p.status, PackStatus::Unchanged { .. })));
        assert_eq!(again.blobs_added, 0);
        assert!(!again.catalog_changed);
        assert_eq!(fs::read(o.site.join("manifests/alpha.json")).unwrap(), before);
    }

    #[test]
    fn changed_pack_gets_its_version_bumped() {
        let dir = Dir::new("bump");
        let m = mock(&dir);
        let mut o = opts(&dir, &m);
        publish(&o, &quiet).unwrap();

        write(&m.join("test-game/alpha/GAME/mods/a.txt"), "new content");
        let r = publish(&o, &quiet).unwrap();
        let alpha = r.packs.iter().find(|p| p.id == "alpha").unwrap();
        assert_eq!(alpha.status, PackStatus::Updated { from: "1.0.0".into(), to: "1.0.1".into() });
        let beta = r.packs.iter().find(|p| p.id == "beta").unwrap();
        assert!(matches!(beta.status, PackStatus::Unchanged { .. }));

        o.bump = Bump::Minor;
        write(&m.join("test-game/alpha/GAME/mods/a.txt"), "newer content");
        let r = publish(&o, &quiet).unwrap();
        let alpha = r.packs.iter().find(|p| p.id == "alpha").unwrap();
        assert_eq!(alpha.status, PackStatus::Updated { from: "1.0.1".into(), to: "1.1.0".into() });
        assert!(check(&o.site).unwrap().problems.is_empty());
    }

    #[test]
    fn pinned_version_is_used_and_cannot_repeat_old_contents() {
        let dir = Dir::new("pin");
        let m = mock(&dir);
        let o = opts(&dir, &m);
        write(&m.join("test-game/beta/pack.json"), r#"{"version": "3.0.0"}"#);
        let r = publish(&o, &quiet).unwrap();
        assert!(matches!(&r.packs[1].status, PackStatus::New { version } if version == "3.0.0"));

        // A next version is used once, even when nothing else changed; from
        // there the numbers count up by themselves.
        write(&m.join("test-game/beta/pack.json"), r#"{"next_version": "2.0.0"}"#);
        assert!(matches!(&publish(&o, &|_| {}).unwrap().packs[1].status, PackStatus::Unchanged { .. }));
        write(&m.join("test-game/beta/pack.json"), r#"{"next_version": "4.0.0"}"#);
        assert!(matches!(&publish(&o, &|_| {}).unwrap().packs[1].status, PackStatus::Updated { to, .. } if to == "4.0.0"));
        assert!(matches!(&publish(&o, &|_| {}).unwrap().packs[1].status, PackStatus::Unchanged { .. }));
        write(&m.join("test-game/beta/pack.json"), r#"{"next_version": "4.0.0", "description": "x"}"#);
        assert!(matches!(&publish(&o, &|_| {}).unwrap().packs[1].status, PackStatus::Updated { to, .. } if to != "4.0.0"));
        write(&m.join("test-game/beta/pack.json"), r#"{"version": "3.0.0"}"#);
        publish(&o, &|_| {}).unwrap();

        // Same pin, different contents: refuse rather than reuse a version number.
        write(&m.join("test-game/beta/GAME/mods/b.txt"), "different");
        let err = publish(&o, &quiet).unwrap_err().to_string();
        assert!(err.contains("already published"), "{err}");
    }

    #[test]
    fn bad_mock_directories_are_rejected_with_a_clear_reason() {
        let dir = Dir::new("bad");
        let m = mock(&dir);
        let o = opts(&dir, &m);

        write(&m.join("test-game/alpha/loose.txt"), "x");
        let err = publish(&o, &quiet).unwrap_err().to_string();
        assert!(err.contains("loose"), "{err}");
        fs::remove_file(m.join("test-game/alpha/loose.txt")).unwrap();

        write(&m.join("test-game/alpha/GAME/con.txt"), "x");
        let err = publish(&o, &quiet).unwrap_err().to_string();
        assert!(err.contains("reserved"), "{err}");
        fs::remove_file(m.join("test-game/alpha/GAME/con.txt")).unwrap();

        write(&m.join("test-game/bad id/GAME/x.txt"), "x");
        let err = publish(&o, &quiet).unwrap_err().to_string();
        assert!(err.contains("letters, digits"), "{err}");
        fs::remove_dir_all(m.join("test-game/bad id")).unwrap();

        // Nothing is published when any check fails.
        assert!(!o.site.join("catalog.json").exists());
    }

    #[test]
    fn pack_ids_must_be_unique_across_games() {
        let dir = Dir::new("dup");
        let m = mock(&dir);
        write(&m.join("other-game/game.json"), GAME_JSON);
        write(&m.join("other-game/ALPHA/GAME/x.txt"), "x");
        let err = publish(&opts(&dir, &m), &quiet).unwrap_err().to_string();
        assert!(err.contains("more than once"), "{err}");
    }

    #[test]
    fn check_finds_damage_and_prune_removes_only_unused_blobs() {
        let dir = Dir::new("prune");
        let m = mock(&dir);
        let o = opts(&dir, &m);
        publish(&o, &quiet).unwrap();

        // Change a file: its old blob is now unused.
        write(&m.join("test-game/alpha/DOCUMENTS/My Games/Test/s.ini"), "[y]");
        publish(&o, &quiet).unwrap();
        assert_eq!(prune(&o.site, false).unwrap().len(), 1); // dry run lists it...
        assert_eq!(prune(&o.site, false).unwrap().len(), 1); // ...and deletes nothing
        assert_eq!(prune(&o.site, true).unwrap().len(), 1);
        assert!(prune(&o.site, false).unwrap().is_empty());
        assert!(check(&o.site).unwrap().problems.is_empty());

        // Damage a blob: check must notice.
        let manifest = Manifest::parse(&fs::read(o.site.join("manifests/alpha.json")).unwrap()).unwrap();
        fs::write(blob_path(&o.site, &manifest.files[0].sha256), "tampered!!!!!!").unwrap();
        let problems = check(&o.site).unwrap().problems;
        assert!(problems.iter().any(|p| p.contains("damaged") || p.contains("wrong size")), "{problems:?}");

        // A manifest that can't be read stops pruning entirely.
        fs::write(o.site.join("manifests/alpha.json"), "{ nope").unwrap();
        assert!(prune(&o.site, true).is_err());
    }

    const STEAM_AND_DOCS: &str = r#"{"description": "first", "locations": {
        "DOCUMENTS": {"kind": "documents"},
        "GAME": {"kind": "game", "steam_app_id": "480", "folder": "Test Game", "verify_file": "Test.exe"}
    }}"#;

    /// A fake PC below `base`: known folders, no environment, and every
    /// Steam game in `library`.
    fn fake_system(base: &Path, library: PathBuf) -> System {
        System {
            known: KnownFolders::under(base),
            env_var: Box::new(|_| None),
            steam_library: Box::new(move |_| Some(library.clone())),
        }
    }

    fn manifest_of(site: &Path, id: &str) -> Manifest {
        Manifest::parse(&fs::read(manifest_path(site, id)).unwrap()).unwrap()
    }

    /// The real test of the whole chain: what we publish, the client can install.
    #[test]
    fn published_site_installs_with_the_real_client_code() {
        let dir = Dir::new("roundtrip");
        let m = mock(&dir);
        write(&m.join("test-game/alpha/pack.json"), STEAM_AND_DOCS);
        let o = opts(&dir, &m);
        publish(&o, &quiet).unwrap();

        let bytes = fs::read(o.site.join("manifests/alpha.json")).unwrap();
        let manifest = Manifest::parse(&bytes).unwrap();
        assert_eq!(manifest.locations.len(), 2);
        assert_eq!(manifest.location("GAME").unwrap().steam_app_id, Some(480));
        let base = dir.path().join("pc");
        let game = base.join("game");
        fs::create_dir_all(&game).unwrap();
        let places = Places::for_manifest(
            &manifest,
            &fake_system(&base, base.join("lib")),
            &BTreeMap::from([("GAME".to_owned(), game.clone())]),
        )
        .unwrap();
        let blobs = DirBlobSource(o.site.join("blobs"));
        let cancel = AtomicBool::new(false);
        let ctx = InstallContext {
            places: &places,
            data_dir: &base.join("data"),
            blobs: &blobs,
            cancel: &cancel,
            on_progress: &|_| {},
        };
        install(&ctx, &manifest, Sha256::of_bytes(&bytes), None).unwrap();
        assert_eq!(fs::read_to_string(game.join("mods/a.txt")).unwrap(), "shared content");
        assert_eq!(fs::read_to_string(base.join("documents/My Games/Test/s.ini")).unwrap(), "[x]");
    }

    #[test]
    fn a_pack_without_settings_uses_the_games_legacy_detection() {
        let dir = Dir::new("fallback");
        let o = opts(&dir, &mock(&dir));
        publish(&o, &quiet).unwrap();
        let m = manifest_of(&o.site, "alpha");
        assert_eq!(m.schema_version, SUPPORTED_SCHEMA_VERSION);
        let g = m.location("GAME").unwrap();
        assert_eq!((g.kind, g.steam_app_id), (LocationKind::Game, Some(480)));
        assert_eq!(g.verify_file.as_ref().map(|v| v.as_str()), Some("Test.exe"));
        assert_eq!(g.hint.as_deref(), Some("Pick the Test folder."));
        assert_eq!(m.location("DOCUMENTS").unwrap().kind, LocationKind::Documents);
    }

    fn catalog_of(site: &Path) -> Catalog {
        Catalog::parse(&fs::read(site.join("catalog.json")).unwrap()).unwrap()
    }

    #[test]
    fn notes_go_with_new_versions_and_the_message_with_the_catalog() {
        let dir = Dir::new("notes");
        let m = mock(&dir);
        let mut o = opts(&dir, &m);
        o.notes = Some("  First go  ".into());
        let friend = "0123456789abcdef0123456789abcdef";
        let picked = banada_core::buddy::Buddy { aura: Some(banada_core::aura::Aura::of("someone else")), ..banada_core::buddy::Buddy::of("someone else") };
        let key = banada_core::buddy::pick_key(friend);
        crate::site_settings::SiteSettings {
            message: Some("Friday 8pm".into()),
            owner: Some("Thomas".into()),
            buddies: [(key.clone(), picked)].into(),
        }
            .save(&m)
            .unwrap();
        publish(&o, &quiet).unwrap();
        let c = catalog_of(&o.site);
        assert!(c.entries.iter().all(|e| e.notes.as_deref() == Some("First go")));
        assert_eq!((c.message(), c.owner.as_deref()), (Some("Friday 8pm"), Some("Thomas")));
        // A buddy picked by hand goes along, without the friend's id.
        assert_eq!(c.buddies.get(&key), Some(&picked));
        assert!(!std::fs::read_to_string(o.site.join("catalog.json")).unwrap().contains(friend));

        // Only beta changes: it takes the new note, alpha keeps its own.
        write(&m.join("test-game/beta/GAME/mods/b.txt"), "changed");
        o.notes = Some("Fixed beta".into());
        publish(&o, &quiet).unwrap();
        let c = catalog_of(&o.site);
        let note = |id: &str| c.entries.iter().find(|e| e.id == id).unwrap().notes.clone();
        assert_eq!((note("alpha").as_deref(), note("beta").as_deref()), (Some("First go"), Some("Fixed beta")));

        // A new version without a note has none; the message can be cleared.
        write(&m.join("test-game/beta/GAME/mods/b.txt"), "changed again");
        o.notes = None;
        crate::site_settings::SiteSettings::default().save(&m).unwrap();
        let report = publish(&o, &quiet).unwrap();
        assert!(report.catalog_changed);
        let c = catalog_of(&o.site);
        assert_eq!(c.entries.iter().find(|e| e.id == "beta").unwrap().notes, None);
        assert_eq!(c.message(), None);
    }

    #[test]
    fn every_change_to_the_list_is_stamped_later() {
        let dir = Dir::new("issued");
        let path = dir.path().join("catalog.json");
        let list = |message: &str| {
            let mut c = Catalog::parse(br#"{"schema_version":1,"entries":[]}"#).unwrap();
            c.message = Some(message.into());
            c
        };
        let issued = || Catalog::parse(&fs::read(&path).unwrap()).unwrap().issued;
        assert!(write_catalog(&path, list("a"), 1_000).unwrap());
        assert_eq!(issued(), 1_000);
        // The same again, later: the file is left alone.
        let bytes = fs::read(&path).unwrap();
        assert!(!write_catalog(&path, list("a"), 2_000).unwrap());
        assert_eq!(fs::read(&path).unwrap(), bytes);
        assert!(write_catalog(&path, list("b"), 2_000).unwrap());
        assert_eq!(issued(), 2_000);
        // The clock went back.
        assert!(write_catalog(&path, list("c"), 500).unwrap());
        assert_eq!(issued(), 2_001);
        // A list from before the stamp, or one that can't be read.
        for old in [to_json(&list("c")), b"not json".to_vec()] {
            fs::write(&path, old).unwrap();
            assert!(write_catalog(&path, list("c"), 3_000).unwrap());
            assert_eq!(issued(), 3_000);
        }
    }

    #[test]
    fn old_apps_get_a_games_json_that_asks_for_an_update() {
        let dir = Dir::new("games-schema");
        let o = opts(&dir, &mock(&dir));
        publish(&o, &quiet).unwrap();
        let raw: serde_json::Value = serde_json::from_slice(&fs::read(o.site.join("games.json")).unwrap()).unwrap();
        assert_eq!(raw["schema_version"], LEGACY_GAMES_STUB_SCHEMA);
        let catalog = catalog_of(&o.site);
        assert_eq!(catalog.schema_version, CATALOG_SCHEMA_VERSION);
    }

    #[test]
    fn moving_a_download_pack_into_downloads_publishes_no_new_version() {
        let dir = Dir::new("files-move");
        let m = mock(&dir);
        write(&m.join("tools/handy/pack.json"), r#"{"experience": "files"}"#);
        write(&m.join("tools/handy/DOWNLOADS/guide.pdf"), "pdf");
        let o = opts(&dir, &m);
        publish(&o, &quiet).unwrap();
        let before = manifest_of(&o.site, "handy");

        let report = crate::workspace::move_download_packs(&m).unwrap();
        assert_eq!(report.moved, ["handy"]);
        let again = publish(&o, &quiet).unwrap();
        let handy = again.packs.iter().find(|p| p.id == "handy").unwrap();
        assert!(matches!(handy.status, PackStatus::Unchanged { .. }), "{:?}", handy.status);
        assert_eq!(manifest_of(&o.site, "handy"), before);
        assert_eq!(catalog_of(&o.site).entries.iter().find(|e| e.id == "handy").unwrap().version, before.version);

        // A real change still makes a new version (now filed under downloads).
        write(&m.join("downloads/handy/DOWNLOADS/guide.pdf"), "pdf v2");
        publish(&o, &quiet).unwrap();
        let after = manifest_of(&o.site, "handy");
        assert_ne!(after.version, before.version);
        assert_eq!(after.game_id, "downloads");
    }

    #[test]
    fn files_packs_are_cataloged_as_files() {
        let dir = Dir::new("files-pack");
        let m = mock(&dir);
        write(&m.join("tools/handy/pack.json"), r#"{"experience": "files", "description": "Useful things"}"#);
        write(&m.join("tools/handy/DOWNLOADS/guide.pdf"), "pdf");
        write(&m.join("tools/handy/DOWNLOADS/maps/one.map"), "map");
        let o = opts(&dir, &m);
        publish(&o, &quiet).unwrap();
        let catalog = catalog_of(&o.site);
        let e = catalog.entries.iter().find(|e| e.id == "handy").unwrap();
        assert_eq!(e.experience, Experience::Files);
        assert_eq!(e.description, "Useful things");
        assert_eq!(e.version, manifest_of(&o.site, "handy").version);
        assert_eq!(e.game_id, None);
        let alpha = catalog.entries.iter().find(|e| e.id == "alpha").unwrap();
        assert_eq!(alpha.experience, Experience::Mods);
        assert_eq!(alpha.game_id(), "test-game");
        assert!(check(&o.site).unwrap().problems.is_empty());

        // A files pack with files outside a Downloads location is refused.
        write(&m.join("tools/handy/GAME/x.txt"), "x");
        let err = publish(&o, &quiet).unwrap_err().to_string();
        assert!(err.contains("Downloads location"), "{err}");
    }

    #[test]
    fn an_appdata_only_pack_needs_no_game() {
        let dir = Dir::new("appdata-only");
        let m = dir.path().join("mock");
        // No game.json at all: the game is named after its folder.
        write(&m.join("plain/cfg/pack.json"), r#"{"locations": {"APPDATA": {"kind": "app_data", "folder": "Plain/cfg"}}}"#);
        write(&m.join("plain/cfg/APPDATA/settings.ini"), "[s]");
        let o = opts(&dir, &m);
        publish(&o, &quiet).unwrap();
        let manifest = manifest_of(&o.site, "cfg");
        assert_eq!(manifest.locations.len(), 1);
        let l = manifest.location("APPDATA").unwrap();
        assert_eq!((l.kind, l.folder.as_deref()), (LocationKind::AppData, Some("Plain/cfg")));
        assert!(check(&o.site).unwrap().problems.is_empty());
        assert_eq!(catalog_of(&o.site).entries[0].game_name(), "plain");

        // Files in GAME with no settings at all: still fine (players pick the folder).
        write(&m.join("plain/cfg/GAME/x.txt"), "x");
        publish(&o, &quiet).unwrap();
        let manifest = manifest_of(&o.site, "cfg");
        assert_eq!(manifest.location("GAME").unwrap(), &banada_core::manifest::Location::new(LocationKind::Game));
    }

    #[test]
    fn downloads_and_free_folders_publish_and_install() {
        let dir = Dir::new("downloads");
        let m = dir.path().join("mock");
        write(&m.join("plain/p/Downloads/readme.pdf"), "pdf");
        write(&m.join("plain/p/ModOrganizer/mods/x.esp"), "esp");
        let o = opts(&dir, &m);
        publish(&o, &quiet).unwrap();
        let bytes = fs::read(manifest_path(&o.site, "p")).unwrap();
        let manifest = Manifest::parse(&bytes).unwrap();
        assert_eq!(manifest.location("Downloads").unwrap().kind, LocationKind::Downloads);
        assert_eq!(manifest.location("ModOrganizer").unwrap().kind, LocationKind::Ask);

        let base = dir.path().join("pc");
        let mo = base.join("MO2");
        let places = Places::for_manifest(
            &manifest,
            &fake_system(&base, base.join("lib")),
            &BTreeMap::from([("ModOrganizer".to_owned(), mo.clone())]),
        )
        .unwrap();
        let blobs = DirBlobSource(o.site.join("blobs"));
        let cancel = AtomicBool::new(false);
        let ctx = InstallContext { places: &places, data_dir: &base.join("data"), blobs: &blobs, cancel: &cancel, on_progress: &|_| {} };
        install(&ctx, &manifest, Sha256::of_bytes(&bytes), None).unwrap();
        assert_eq!(fs::read_to_string(base.join("downloads/readme.pdf")).unwrap(), "pdf");
        assert_eq!(fs::read_to_string(mo.join("mods/x.esp")).unwrap(), "esp");
    }

    /// A STEAMWORKSHOP folder in the mock becomes STEAM_WORKSHOP files in the
    /// manifest, and the real install code puts them in the Workshop folder.
    #[test]
    fn a_steamworkshop_folder_publishes_and_installs() {
        let dir = Dir::new("workshop");
        let m = dir.path().join("mock");
        write(&m.join("plain/game.json"), r#"{"name": "Plain"}"#);
        // Lower case on disk: root folder names ignore case.
        write(&m.join("plain/ws/steamworkshop/mods/item.txt"), "workshop content");
        write(
            &m.join("plain/ws/pack.json"),
            r#"{"targets": [{"resolver": "steam_workshop", "app_id": " 480 ", "folder": "123456"}],
                "sources": {"STEAMWORKSHOP/mods/item.txt": "C:\\from\\item.txt"}}"#,
        );
        let o = opts(&dir, &m);
        publish(&o, &quiet).unwrap();
        let bytes = fs::read(manifest_path(&o.site, "ws")).unwrap();
        let manifest = Manifest::parse(&bytes).unwrap();
        assert!(String::from_utf8_lossy(&bytes).contains(r#""location": "steamworkshop""#));
        assert_eq!(manifest.files.len(), 1);
        assert_eq!(manifest.files[0].path.as_str(), "mods/item.txt");
        // The old `targets` in pack.json became this location (matched ignoring case).
        let l = manifest.location("steamworkshop").unwrap();
        assert_eq!((l.kind, l.steam_app_id, l.folder.as_deref()), (LocationKind::SteamWorkshop, Some(480), Some("123456")));
        assert!(check(&o.site).unwrap().problems.is_empty());
        // The editor's tree sees it, with where the file came from.
        let tree = crate::workspace::read_tree(&m.join("plain/ws")).unwrap();
        let node = &tree.locations[0];
        assert_eq!(node.name, "steamworkshop");
        assert_eq!(node.dirs[0].files[0].source.as_deref(), Some("C:\\from\\item.txt"));

        // Install with a fake Steam library (no game folder at all).
        let base = dir.path().join("pc");
        let library = base.join("lib");
        fs::create_dir_all(library.join("steamapps")).unwrap();
        let places = Places::for_manifest(&manifest, &fake_system(&base, library.clone()), &BTreeMap::new()).unwrap();
        let blobs = DirBlobSource(o.site.join("blobs"));
        let cancel = AtomicBool::new(false);
        let ctx = InstallContext { places: &places, data_dir: &base.join("data"), blobs: &blobs, cancel: &cancel, on_progress: &|_| {} };
        install(&ctx, &manifest, Sha256::of_bytes(&bytes), None).unwrap();
        let item = library.join("steamapps/workshop/content/480/123456/mods/item.txt");
        assert_eq!(fs::read_to_string(item).unwrap(), "workshop content");

        // Without an app id the pack is refused, in plain English.
        write(&m.join("plain/ws/pack.json"), r#"{}"#);
        let err = publish(&o, &quiet).unwrap_err().to_string();
        assert!(err.contains("pack `ws`") && err.contains("steam app id"), "{err}");
        write(&m.join("plain/ws/pack.json"), r#"{"locations": {"STEAMWORKSHOP": {"kind": "steam_workshop", "steam_app_id": "Plain"}}}"#);
        let err = publish(&o, &quiet).unwrap_err().to_string();
        assert!(err.contains("must be a number"), "{err}");
    }

    #[test]
    fn a_pack_can_have_a_game_and_an_appdata_target() {
        let dir = Dir::new("two-targets");
        let m = mock(&dir);
        write(
            &m.join("test-game/beta/pack.json"),
            r#"{"targets": [
                {"resolver": "app_data", "folder": "Test"},
                {"resolver": "epic", "app_id": "Fennec", "verify_file": "bin/Test.exe"}
            ]}"#,
        );
        write(&m.join("test-game/beta/APPDATA/prefs.json"), "{}");
        let o = opts(&dir, &m);
        publish(&o, &quiet).unwrap();
        let manifest = manifest_of(&o.site, "beta");
        // Old targets: an Epic game becomes a game location the player picks.
        let game = manifest.location("GAME").unwrap();
        assert_eq!((game.kind, game.steam_app_id), (LocationKind::Game, None));
        assert_eq!(game.verify_file.as_ref().unwrap().as_str(), "bin/Test.exe");
        let cfg = manifest.location("APPDATA").unwrap();
        assert_eq!((cfg.kind, cfg.folder.as_deref()), (LocationKind::AppData, Some("Test")));
    }

    #[test]
    fn bad_targets_are_refused_before_anything_is_written() {
        let dir = Dir::new("bad-targets");
        let m = mock(&dir);
        let o = opts(&dir, &m);
        let refused = |pack_json: &str, expect: &str| {
            write(&m.join("test-game/alpha/pack.json"), pack_json);
            let err = publish(&o, &quiet).unwrap_err().to_string();
            assert!(err.contains("pack `alpha`") && err.contains(expect), "{err}");
            assert!(!o.site.exists(), "nothing may be written");
        };
        refused(r#"{"locations": {"GAME": {"kind": "game", "steam_app_id": "x1"}}}"#, "must be a number");
        refused(r#"{"locations": {"GAME": {"kind": "game", "verify_file": "../a.exe"}}}"#, "verify file");
        refused(r#"{"locations": {"DOCUMENTS": {"kind": "custom", "path": "nope"}}}"#, "must start with");
        refused(r#"{"locations": {"DOCUMENTS": {"kind": "documents", "folder": "a/../b"}}}"#, "folder");
        // Old-style targets are still checked.
        refused(r#"{"targets": [{"resolver": "steam", "app_id": "x1", "verify_file": "a.exe"}]}"#, "must be a number");
        // Missing things are only warnings: this publishes.
        write(&m.join("test-game/alpha/pack.json"), r#"{"locations": {"GAME": {"kind": "game"}}}"#);
        publish(&o, &quiet).unwrap();
        let plans = plan(&m, &o.site, Bump::Patch, &HashCache::new(), &quiet).unwrap();
        assert!(plans[0].problems.iter().any(|p| !p.is_error() && p.text.contains("pick the game folder")));
    }

    #[test]
    fn plan_tolerates_a_draft_with_unfinished_targets() {
        let dir = Dir::new("draft-targets");
        let m = mock(&dir);
        let mut o = opts(&dir, &m);
        write(&m.join("test-game/beta/pack.json"), r#"{"draft": true, "locations": {"GAME": {"kind": "game", "verify_file": ".."}}}"#);
        let plans = plan(&m, &o.site, Bump::Patch, &HashCache::new(), &quiet).unwrap();
        let beta = plans.iter().find(|p| p.id == "beta").unwrap();
        assert_eq!(beta.state, PackState::Draft);
        assert_eq!(beta.manifest.location("GAME").unwrap().verify_file, None);
        assert!(beta.problems[0].is_error());
        // Listing it is fine too.
        assert_eq!(crate::workspace::load_games(&m).unwrap()[0].packs.len(), 2);
        // Publishing everything skips it; building it says what's wrong.
        publish(&o, &quiet).unwrap();
        o.only = Some(vec!["beta".into()]);
        let err = publish(&o, &quiet).unwrap_err().to_string();
        assert!(err.contains("pack `beta`") && err.contains("verify file"), "{err}");
    }

    #[test]
    fn changing_targets_counts_as_a_change() {
        let dir = Dir::new("target-change");
        let m = mock(&dir);
        let o = opts(&dir, &m);
        write(&m.join("test-game/alpha/pack.json"), STEAM_AND_DOCS);
        publish(&o, &quiet).unwrap();
        let plans = plan(&m, &o.site, Bump::Patch, &HashCache::new(), &quiet).unwrap();
        assert_eq!(plans[0].state, PackState::Live { version: "1.0.0".into() });

        write(&m.join("test-game/alpha/pack.json"), &STEAM_AND_DOCS.replace("Test.exe", "Other.exe"));
        let plans = plan(&m, &o.site, Bump::Patch, &HashCache::new(), &quiet).unwrap();
        assert!(matches!(plans[0].state, PackState::Modified { .. }), "{:?}", plans[0].state);
        let r = publish(&o, &quiet).unwrap();
        assert_eq!(r.packs[0].status, PackStatus::Updated { from: "1.0.0".into(), to: "1.0.1".into() });
    }

    #[test]
    fn drafts_are_not_published_but_a_published_one_stays() {
        let dir = Dir::new("draft");
        let m = mock(&dir);
        let o = opts(&dir, &m);
        write(&m.join("test-game/beta/pack.json"), r#"{"draft": true}"#);
        write(&m.join("test-game/beta/GAME/only-in-beta.txt"), "beta only");
        let r = publish(&o, &quiet).unwrap();
        assert_eq!(listed_ids(&o.site), ["alpha"]);
        assert_eq!(r.skipped, ["beta"]);
        assert!(!o.site.join("manifests/beta.json").exists());
        let beta_blob = blob_path(&o.site, &Sha256::of_bytes(b"beta only"));
        assert!(!beta_blob.exists());

        // Publish beta, then turn it back into a draft and change it: the
        // published version is kept as it was.
        write(&m.join("test-game/beta/pack.json"), r#"{}"#);
        publish(&o, &quiet).unwrap();
        let before = fs::read(o.site.join("manifests/beta.json")).unwrap();
        write(&m.join("test-game/beta/pack.json"), r#"{"draft": true}"#);
        write(&m.join("test-game/beta/GAME/new.txt"), "work in progress");
        let r = publish(&o, &quiet).unwrap();
        assert_eq!(listed_ids(&o.site), ["alpha", "beta"]);
        assert_eq!(fs::read(o.site.join("manifests/beta.json")).unwrap(), before);
        assert!(!blob_path(&o.site, &Sha256::of_bytes(b"work in progress")).exists());
        assert!(r.skipped.is_empty());
    }

    #[test]
    fn only_publishes_the_named_packs_and_freezes_the_rest() {
        let dir = Dir::new("only");
        let m = mock(&dir);
        let mut o = opts(&dir, &m);
        publish(&o, &quiet).unwrap();
        let beta_before = fs::read(o.site.join("manifests/beta.json")).unwrap();

        // Change both packs, add a new one and rename the game; publish only alpha.
        write(&m.join("test-game/alpha/GAME/mods/a.txt"), "alpha v2");
        write(&m.join("test-game/beta/GAME/mods/b.txt"), "beta v2");
        write(&m.join("test-game/gamma/GAME/g.txt"), "gamma");
        write(&m.join("test-game/game.json"), &GAME_JSON.replace("Test Game", "Renamed Game"));
        o.only = Some(vec!["ALPHA".into()]); // case doesn't matter
        let r = publish(&o, &quiet).unwrap();

        let alpha = r.packs.iter().find(|p| p.id == "alpha").unwrap();
        assert_eq!(alpha.status, PackStatus::Updated { from: "1.0.0".into(), to: "1.0.1".into() });
        // beta: manifest bytes untouched, its new content never became a blob.
        assert_eq!(fs::read(o.site.join("manifests/beta.json")).unwrap(), beta_before);
        assert!(!blob_path(&o.site, &Sha256::of_bytes(b"beta v2")).exists());
        assert!(blob_path(&o.site, &Sha256::of_bytes(b"shared content")).exists());
        // gamma isn't on the site yet, so it stays off.
        assert_eq!(r.skipped, ["gamma"]);
        assert!(!o.site.join("manifests/gamma.json").exists());

        let games = catalog_of(&o.site);
        let ids: Vec<_> = games.entries.iter().map(|g| g.id.as_str()).collect();
        assert_eq!(ids, ["alpha", "beta"]);
        assert!(games.entries.iter().all(|g| g.game_name() == "Renamed Game"));
        assert!(check(&o.site).unwrap().problems.is_empty());

        o.only = Some(vec!["nope".into()]);
        assert!(publish(&o, &quiet).unwrap_err().to_string().contains("no pack `nope`"));
    }

    #[test]
    fn a_draft_named_in_only_is_built() {
        let dir = Dir::new("onlydraft");
        let m = mock(&dir);
        let mut o = opts(&dir, &m);
        write(&m.join("test-game/beta/pack.json"), r#"{"draft": true}"#);
        o.only = Some(vec!["beta".into()]);
        let r = publish(&o, &quiet).unwrap();
        // alpha isn't on this site and isn't named, so only beta is there.
        assert_eq!(listed_ids(&o.site), ["beta"]);
        assert_eq!(r.skipped, ["alpha"]);
        assert!(blob_path(&o.site, &Sha256::of_bytes(b"shared content")).exists());

        // Even an empty draft can be built.
        fs::create_dir_all(m.join("test-game/fresh")).unwrap();
        write(&m.join("test-game/fresh/pack.json"), r#"{"draft": true}"#);
        o.only = Some(vec!["fresh".into()]);
        publish(&o, &quiet).unwrap();
        assert_eq!(listed_ids(&o.site), ["beta", "fresh"]);
    }

    #[test]
    fn empty_pack_publishes_with_a_warning() {
        let dir = Dir::new("empty");
        let m = mock(&dir);
        let o = opts(&dir, &m);
        fs::create_dir_all(m.join("test-game/fresh")).unwrap();
        // Publishing everything leaves an empty pack out, without failing.
        let report = publish(&o, &quiet).unwrap();
        assert_eq!(listed_ids(&o.site), ["alpha", "beta"]);
        assert_eq!(report.skipped, ["fresh"]);
        // Named on its own, it is published (with a warning in the plan).
        let mut only = o.clone();
        only.only = Some(vec!["fresh".into()]);
        publish(&only, &quiet).unwrap();
        assert_eq!(listed_ids(&o.site), ["alpha", "beta", "fresh"]);
        assert!(check(&o.site).unwrap().problems.is_empty());

        write(&m.join("test-game/fresh/pack.json"), r#"{"draft": true}"#);
        let plans = plan(&m, &o.site, Bump::Patch, &HashCache::new(), &quiet).unwrap();
        let fresh = plans.iter().find(|p| p.id == "fresh").unwrap();
        assert_eq!((fresh.files, &fresh.state), (0, &PackState::Draft));
        assert!(fresh.problems.iter().any(|p| p.text.contains("no files")));
    }

    #[test]
    fn signing_covers_the_catalog_and_every_listed_manifest() {
        use banada_core::signed::check as verify;
        let dir = Dir::new("sign");
        let m = mock(&dir);
        let o = opts(&dir, &m);
        let key = SigningKey::from_bytes(&[9; 32]);
        // Nothing published yet: nothing to check or sign.
        assert_eq!(sign_site(&o.site, &key, &[]).unwrap(), 0);
        let report = publish(&o, &quiet).unwrap();
        let public = key.verifying_key();
        let ok = |name: &str| {
            let bytes = fs::read(o.site.join(name)).unwrap();
            let sig = fs::read(o.site.join(format!("{name}.sig"))).unwrap_or_default();
            verify(name, &bytes, &sig, &public).is_ok()
        };
        assert_eq!(sign_site(&o.site, &key, &report.written).unwrap(), 3);
        assert!(ok("catalog.json") && ok("manifests/alpha.json") && ok("manifests/beta.json"));
        // Nothing changed: nothing rewritten.
        assert_eq!(sign_site(&o.site, &key, &[]).unwrap(), 0);

        // A changed pack: its manifest and the catalog are signed again.
        write(&m.join("test-game/alpha/GAME/new.txt"), "new");
        let report = publish(&o, &quiet).unwrap();
        assert!(!ok("manifests/alpha.json"));
        assert_eq!(sign_site(&o.site, &key, &report.written).unwrap(), 2);
        assert!(ok("catalog.json") && ok("manifests/alpha.json"));

        // Edited on the server by someone without the key: never signed.
        let path = o.site.join("manifests/beta.json");
        let mut bytes = fs::read(&path).unwrap();
        bytes.push(b'\n');
        fs::write(&path, &bytes).unwrap();
        let err = sign_site(&o.site, &key, &[]).unwrap_err();
        assert!(err.to_string().contains("changed outside"), "{err}");
        assert!(!ok("manifests/beta.json"));
        // Nor when its signature is simply deleted.
        fs::remove_file(o.site.join("manifests/beta.json.sig")).unwrap();
        assert!(sign_site(&o.site, &key, &[]).is_err());
        // Publishing the pack again replaces it with what the owner has.
        let report = publish(&o, &quiet).unwrap();
        assert!(report.written.iter().any(|p| p.ends_with("beta.json")), "{:?}", report.written);
        sign_site(&o.site, &key, &report.written).unwrap();
        assert!(ok("manifests/beta.json"));

        // Unpublishing removes the signature with the manifest.
        unpublish(&o.site, &["beta".into()]).unwrap();
        assert!(!o.site.join("manifests/beta.json.sig").exists());
        assert_eq!(sign_site(&o.site, &key, &[o.site.join("catalog.json")]).unwrap(), 1);
        assert!(ok("catalog.json"));
        // Signature files are not mistaken for manifests.
        assert!(check(&o.site).unwrap().warnings.iter().all(|w| !w.contains(".sig")));
    }

    #[test]
    fn unpublish_takes_packs_off_the_site() {
        let dir = Dir::new("unpublish");
        let m = mock(&dir);
        let o = opts(&dir, &m);
        publish(&o, &quiet).unwrap();
        assert_eq!(unpublish(&o.site, &["BETA".into()]).unwrap(), 1);
        assert_eq!(listed_ids(&o.site), ["alpha"]);
        assert!(!o.site.join("manifests/beta.json").exists());
        assert!(check(&o.site).unwrap().problems.is_empty());
        // Removing the last one leaves an empty list, not an error.
        assert_eq!(unpublish(&o.site, &["alpha".into(), "nope".into()]).unwrap(), 1);
        assert!(listed_ids(&o.site).is_empty());
        // Its blobs are now unused, so prune removes them.
        assert_eq!(prune(&o.site, true).unwrap().len(), 2);
        // Nothing published at all: nothing to do.
        assert_eq!(unpublish(&dir.path().join("empty"), &["alpha".into()]).unwrap(), 0);
    }

    #[test]
    fn plan_reports_every_state_and_writes_nothing() {
        let dir = Dir::new("plan");
        let m = mock(&dir);
        let o = opts(&dir, &m);
        write(&m.join("test-game/alpha/pack.json"), r#"{"requires": "beta"}"#);
        publish(&o, &quiet).unwrap();

        write(&m.join("test-game/beta/GAME/mods/b.txt"), "changed");
        write(&m.join("test-game/gamma/GAME/g.txt"), "g");
        write(&m.join("test-game/delta/pack.json"), r#"{"draft": true, "version": "2.0.0"}"#);
        write(&m.join("test-game/delta/GAME/d.txt"), "d");
        let games_before = fs::read(o.site.join("catalog.json")).unwrap();

        let plans = plan(&m, &o.site, Bump::Minor, &HashCache::new(), &quiet).unwrap();
        let state = |id: &str| plans.iter().find(|p| p.id == id).unwrap().state.clone();
        assert_eq!(state("alpha"), PackState::Live { version: "1.0.0".into() });
        assert_eq!(state("beta"), PackState::Modified { published: "1.0.0".into(), next: "1.1.0".into() });
        assert_eq!(state("gamma"), PackState::Unpublished { next: "1.0.0".into() });
        assert_eq!(state("delta"), PackState::Draft);

        let alpha = plans.iter().find(|p| p.id == "alpha").unwrap();
        assert_eq!(alpha.manifest.requires, ["beta"]);
        assert_eq!((alpha.files, alpha.game_id.as_str()), (2, "test-game"));
        assert_eq!(plans.iter().find(|p| p.id == "delta").unwrap().manifest.version, "2.0.0");

        // Nothing was written.
        assert_eq!(fs::read(o.site.join("catalog.json")).unwrap(), games_before);
        assert!(!o.site.join("manifests/gamma.json").exists());

        // `requires` counts as a change.
        write(&m.join("test-game/alpha/pack.json"), r#"{"requires": "beta, gamma"}"#);
        let plans = plan(&m, &o.site, Bump::Patch, &HashCache::new(), &quiet).unwrap();
        assert!(matches!(plans[0].state, PackState::Modified { .. }));
    }
}

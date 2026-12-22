//! Publishing Banada's own releases (the app, not content) into a site's
//! `app/` folder, and the signing key they need.
//!
//! - [`keygen`] makes the owner's ed25519 signing key: a file holding the
//!   32-byte secret seed as 64 hex characters. Keep it outside the repo
//!   and back it up: losing it means installed copies can never be updated
//!   again (they only trust the matching public key built into them).
//! - [`release`] copies the installer and portable zip into `app/` under
//!   their versioned names, writes `latest.json` and signs its exact bytes
//!   into `latest.json.sig`. The same files can be uploaded unchanged to a
//!   GitHub release later; see `banada_core::update`.

use std::{
    fs::{self, File, OpenOptions},
    io::Write,
    path::{Path, PathBuf},
};

use banada_core::{
    manifest::Sha256,
    update::{
        hex_bytes, installer_name_for, parse_version, portable_name_for, to_hex, Release, ReleaseFile, FEED_SCHEMA_VERSION,
        MAX_FEED_BYTES,
    },
};
use ed25519_dalek::{Signer, SigningKey, VerifyingKey};

use crate::error::{AdminError, Result};

/// Make a new signing key at `out` (refusing to replace any file there)
/// and return its public key as 64 hex characters.
pub fn keygen(out: &Path) -> Result<String> {
    let mut seed = [0u8; 32];
    getrandom::fill(&mut seed).map_err(|e| AdminError::Invalid(format!("no secure random numbers: {e}")))?;
    let key = SigningKey::from_bytes(&seed);
    if let Some(dir) = out.parent().filter(|d| !d.as_os_str().is_empty()) {
        fs::create_dir_all(dir).map_err(|e| AdminError::io(dir, e))?;
    }
    // create_new: never overwrite an existing key, even by accident.
    let mut file = OpenOptions::new().write(true).create_new(true).open(out).map_err(|e| {
        if e.kind() == std::io::ErrorKind::AlreadyExists {
            AdminError::Invalid(format!("{} already exists; refusing to overwrite a key", out.display()))
        } else {
            AdminError::io(out, e)
        }
    })?;
    file.write_all(format!("{}\n", to_hex(&seed)).as_bytes())
        .and_then(|()| file.sync_all())
        .map_err(|e| AdminError::io(out, e))?;
    Ok(to_hex(key.verifying_key().as_bytes()))
}

/// Read a key file written by [`keygen`].
pub fn read_key(path: &Path) -> Result<SigningKey> {
    let text = fs::read_to_string(path).map_err(|e| AdminError::io(path, e))?;
    let seed: [u8; 32] = hex_bytes(text.trim())
        .ok_or_else(|| AdminError::Invalid(format!("{} is not a Banada signing key", path.display())))?;
    Ok(SigningKey::from_bytes(&seed))
}

pub struct ReleaseOptions {
    /// Whose release: the start of the file names (`banada`, or `banada-panel` for
    /// the standalone server app; see `banada_core::update::BANADA`).
    pub app: String,
    /// The site folder; files go into `<site>/app/`.
    pub site: PathBuf,
    pub version: String,
    /// Plain-text release notes shown to players.
    pub notes: String,
    pub installer: PathBuf,
    pub portable: PathBuf,
    pub key: SigningKey,
    /// Publish even if `version` isn't newer than the release already in
    /// `app/` (clients would just say "up to date").
    pub force: bool,
}

pub struct ReleaseReport {
    pub release: Release,
    /// The public key that verifies it (compare with the app's built-in one).
    pub public_key: String,
}

/// Publish a release into `<site>/app/`.
pub fn release(opts: &ReleaseOptions) -> Result<ReleaseReport> {
    let new_version = parse_version(&opts.version)?;
    let app = opts.site.join("app");
    fs::create_dir_all(&app).map_err(|e| AdminError::io(&app, e))?;
    if !opts.force {
        if let Some(current) = current_version(&app) {
            if parse_version(&current).is_ok_and(|c| new_version <= c) {
                return Err(AdminError::Invalid(format!(
                    "{} is not newer than the version already released ({current}); installed copies \
                     would ignore it. Use --force if you really mean it.",
                    opts.version
                )));
            }
        }
    }

    let installer = place(&opts.installer, &app, &installer_name_for(&opts.app, &opts.version))?;
    let portable = place(&opts.portable, &app, &portable_name_for(&opts.app, &opts.version))?;
    let release = Release {
        schema_version: FEED_SCHEMA_VERSION,
        version: opts.version.clone(),
        notes: opts.notes.trim().to_owned(),
        installer,
        portable,
    };
    let json = serde_json::to_vec_pretty(&release).map_err(|source| AdminError::Json {
        what: "latest.json".into(),
        source,
    })?;
    if json.len() as u64 > MAX_FEED_BYTES {
        return Err(AdminError::Invalid(format!(
            "latest.json would be {} bytes; clients refuse more than {MAX_FEED_BYTES}. Shorten the notes.",
            json.len()
        )));
    }
    let sig = format!("{}\n", to_hex(&opts.key.sign(&json).to_bytes()));
    // Check our own work the way a client will, before anything goes live.
    let public = opts.key.verifying_key();
    Release::verify_for(&opts.app, &json, sig.as_bytes(), &public)?;

    // Both files are written to temp names, then renamed: json, then sig.
    // A client that reads between the two renames sees a mismatch and
    // rejects the update for that one check; it tries again later.
    let json_tmp = app.join("latest.json.tmp");
    let sig_tmp = app.join("latest.json.sig.tmp");
    write_synced(&json_tmp, &json)?;
    write_synced(&sig_tmp, sig.as_bytes())?;
    rename(&json_tmp, &app.join("latest.json"))?;
    rename(&sig_tmp, &app.join("latest.json.sig"))?;
    Ok(ReleaseReport {
        release,
        public_key: to_hex(public.as_bytes()),
    })
}

/// Give everyone the private release (`private`): copy its installer, zip
/// and signed feed, byte for byte, into the site's `app/`. The private copy
/// goes once the public one is in place.
pub fn promote(site: &Path, key: &VerifyingKey) -> Result<Release> {
    let private = crate::private::dir_for_site(site);
    let from = private.join("app");
    let read = |name: &str| fs::read(from.join(name)).map_err(|e| AdminError::io(&from.join(name), e));
    let (json, sig) = (read("latest.json")?, read("latest.json.sig")?);
    let release = Release::verify(&json, &sig, key)?;
    let app = site.join("app");
    fs::create_dir_all(&app).map_err(|e| AdminError::io(&app, e))?;
    let new = parse_version(&release.version)?;
    if current_version(&app).is_some_and(|c| parse_version(&c).is_ok_and(|c| new <= c)) {
        return Err(AdminError::Invalid(format!("{} isn't newer than what everyone already has", release.version)));
    }
    for file in [&release.installer, &release.portable] {
        let placed = place(&from.join(&file.file), &app, &file.file)?;
        if placed != *file {
            return Err(AdminError::Invalid(format!("{} isn't the file that was signed", file.file)));
        }
    }
    let (json_tmp, sig_tmp) = (app.join("latest.json.tmp"), app.join("latest.json.sig.tmp"));
    write_synced(&json_tmp, &json)?;
    write_synced(&sig_tmp, &sig)?;
    rename(&json_tmp, &app.join("latest.json"))?;
    rename(&sig_tmp, &app.join("latest.json.sig"))?;
    // Left behind it does no harm: it is no longer newer than the public one.
    let _ = fs::remove_dir_all(&private);
    Ok(release)
}

/// The version in an existing `app/latest.json`, if any.
fn current_version(app: &Path) -> Option<String> {
    let bytes = fs::read(app.join("latest.json")).ok()?;
    let value: serde_json::Value = serde_json::from_slice(&bytes).ok()?;
    value.get("version")?.as_str().map(str::to_owned)
}

/// Copy `src` to `<app>/<name>` and describe it. A file that is already
/// there must be identical: a released version's files never change.
fn place(src: &Path, app: &Path, name: &str) -> Result<ReleaseFile> {
    let bytes = fs::read(src).map_err(|e| AdminError::io(src, e))?;
    if bytes.is_empty() {
        return Err(AdminError::Invalid(format!("{} is empty", src.display())));
    }
    let dest = app.join(name);
    match fs::read(&dest) {
        Ok(existing) if existing == bytes => {}
        Ok(_) => {
            return Err(AdminError::Invalid(format!(
                "{} already exists with different contents; released files never change, so \
                 release a new version instead",
                dest.display()
            )))
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            let tmp = app.join(format!("{name}.tmp"));
            write_synced(&tmp, &bytes)?;
            rename(&tmp, &dest)?;
        }
        Err(e) => return Err(AdminError::io(&dest, e)),
    }
    Ok(ReleaseFile {
        file: name.to_owned(),
        sha256: Sha256::of_bytes(&bytes),
        size: bytes.len() as u64,
    })
}

fn write_synced(path: &Path, bytes: &[u8]) -> Result<()> {
    let mut f = File::create(path).map_err(|e| AdminError::io(path, e))?;
    f.write_all(bytes).and_then(|()| f.sync_all()).map_err(|e| AdminError::io(path, e))
}

fn rename(from: &Path, to: &Path) -> Result<()> {
    fs::rename(from, to).map_err(|e| AdminError::io(to, e))
}

#[cfg(test)]
mod tests {
    use super::*;
    use banada_core::update::parse_public_key;

    struct Dir(PathBuf);
    impl Drop for Dir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }
    fn dir(name: &str) -> Dir {
        let p = std::env::temp_dir().join(format!("banada-release-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&p);
        fs::create_dir_all(&p).unwrap();
        Dir(p)
    }

    #[test]
    fn keygen_refuses_to_overwrite() {
        let d = dir("keygen");
        let path = d.0.join("keys").join("release-key");
        let public = keygen(&path).unwrap();
        let key = read_key(&path).unwrap();
        assert_eq!(parse_public_key(&public).unwrap(), key.verifying_key());
        let before = fs::read(&path).unwrap();
        assert!(keygen(&path).is_err());
        assert_eq!(fs::read(&path).unwrap(), before);
    }

    #[test]
    fn release_writes_a_feed_a_client_accepts() {
        let d = dir("release");
        let key_path = d.0.join("key");
        let public = keygen(&key_path).unwrap();
        fs::write(d.0.join("setup.exe"), b"MZ setup").unwrap();
        fs::write(d.0.join("portable.zip"), b"PK zip").unwrap();
        let opts = ReleaseOptions {
            app: banada_core::update::BANADA.into(),
            site: d.0.join("site"),
            version: "0.2.0".into(),
            notes: "New things\n".into(),
            installer: d.0.join("setup.exe"),
            portable: d.0.join("portable.zip"),
            key: read_key(&key_path).unwrap(),
            force: false,
        };
        let report = release(&opts).unwrap();
        assert_eq!(report.public_key, public);
        let app = d.0.join("site").join("app");
        let json = fs::read(app.join("latest.json")).unwrap();
        let sig = fs::read(app.join("latest.json.sig")).unwrap();
        let r = Release::verify(&json, &sig, &parse_public_key(&public).unwrap()).unwrap();
        assert_eq!(r.notes, "New things");
        assert_eq!(fs::read(app.join("banada-0.2.0-setup.exe")).unwrap(), b"MZ setup");
        assert_eq!(r.portable.sha256, Sha256::of_bytes(b"PK zip"));
        let mut names: Vec<_> = fs::read_dir(&app)
            .unwrap()
            .map(|e| e.unwrap().file_name().into_string().unwrap())
            .collect();
        names.sort();
        assert_eq!(
            names,
            ["banada-0.2.0-portable.zip", "banada-0.2.0-setup.exe", "latest.json", "latest.json.sig"]
        );

        // The same version again is refused (not newer), unless forced; even
        // forced, a released file can't change.
        assert!(release(&opts).is_err());
        let mut opts = ReleaseOptions { force: true, ..opts };
        release(&opts).unwrap();
        fs::write(d.0.join("setup.exe"), b"MZ other").unwrap();
        assert!(release(&opts).is_err());
        // Notes too long for clients are refused.
        opts.version = "0.3.0".into();
        opts.notes = "x".repeat(70_000);
        assert!(release(&opts).is_err());
        // Nor is a bad version.
        let bad = ReleaseOptions {
            version: "v0.3".into(),
            ..opts
        };
        assert!(release(&bad).is_err());
    }

    #[test]
    fn a_private_release_reaches_everyone_byte_for_byte() {
        let d = dir("promote");
        let key_path = d.0.join("key");
        let public = parse_public_key(&keygen(&key_path).unwrap()).unwrap();
        fs::write(d.0.join("setup.exe"), b"MZ setup").unwrap();
        fs::write(d.0.join("portable.zip"), b"PK zip").unwrap();
        let site = d.0.join("site");
        let private = crate::private::dir_for_site(&site);
        release(&ReleaseOptions {
            app: banada_core::update::BANADA.into(),
            site: private.clone(),
            version: "0.33.0".into(),
            notes: "Only me".into(),
            installer: d.0.join("setup.exe"),
            portable: d.0.join("portable.zip"),
            key: read_key(&key_path).unwrap(),
            force: false,
        })
        .unwrap();
        assert!(!site.join("app").exists(), "nothing public yet");
        let signed = fs::read(private.join("app").join("latest.json")).unwrap();
        assert_eq!(promote(&site, &public).unwrap().version, "0.33.0");
        assert_eq!(fs::read(site.join("app").join("latest.json")).unwrap(), signed);
        assert!(site.join("app").join("banada-0.33.0-setup.exe").is_file());
        assert!(!private.exists());
        assert!(promote(&site, &public).is_err(), "nothing left to give");
    }

    #[test]
    fn another_apps_release_uses_its_own_names() {
        let d = dir("release-panel");
        let key_path = d.0.join("key");
        let public = parse_public_key(&keygen(&key_path).unwrap()).unwrap();
        fs::write(d.0.join("setup.exe"), b"MZ setup").unwrap();
        fs::write(d.0.join("portable.zip"), b"PK zip").unwrap();
        let opts = ReleaseOptions {
            app: "banada-panel".into(),
            site: d.0.join("site"),
            version: "0.1.0".into(),
            notes: "First".into(),
            installer: d.0.join("setup.exe"),
            portable: d.0.join("portable.zip"),
            key: read_key(&key_path).unwrap(),
            force: false,
        };
        let report = release(&opts).unwrap();
        assert_eq!(report.release.installer.file, "banada-panel-0.1.0-setup.exe");
        let app = d.0.join("site").join("app");
        assert!(app.join("banada-panel-0.1.0-portable.zip").is_file());
        let json = fs::read(app.join("latest.json")).unwrap();
        let sig = fs::read(app.join("latest.json.sig")).unwrap();
        Release::verify_for("banada-panel", &json, &sig, &public).unwrap();
        // Banada itself would refuse another app's release.
        assert!(Release::verify(&json, &sig, &public).is_err());
    }
}

//! Banada's own updates (not content: packs and files have their own
//! system in the features). Owned by the app core.
//!
//! The update feed is a folder of static files at one base URL (today
//! `<site>/app/`, later perhaps a GitHub release's download URL):
//!
//! - `latest.json`: what the newest version is (`Release`).
//! - `latest.json.sig`: an ed25519 signature over the *exact bytes* of
//!   `latest.json`, as 128 hex characters. Made by `banada-admin release`
//!   with the owner's private key; the matching public key is built into
//!   the app (`client/release_pubkey.txt`).
//! - The files it names: `banada-<version>-setup.exe` and
//!   `banada-<version>-portable.zip`, with their size and SHA-256.
//!
//! Trust comes from the signature, not from the host: the signature is
//! checked before the JSON is even parsed, and a downloaded file is only
//! used if its size and SHA-256 match the signed `latest.json`. So moving
//! the feed to another host changes nothing here.

use std::{
    fs::{self, File},
    io::{Read, Write},
    path::{Path, PathBuf},
    sync::atomic::{AtomicBool, Ordering},
    time::Duration,
};

use ed25519_dalek::{Signature, VerifyingKey};
use serde::{Deserialize, Serialize};

use crate::{
    error::{Error, Result},
    identity::ClientId,
    manifest::Sha256,
};

/// The `latest.json` format this build understands. Never bump it in
/// place: older copies would be stuck forever, unable to read the feed that
/// would update them. A new format goes under a new file name
/// (`latest-v2.json`) published next to the old one.
pub const FEED_SCHEMA_VERSION: u32 = 1;

/// `latest.json` and its signature are tiny; anything bigger is refused.
pub const MAX_FEED_BYTES: u64 = 64 * 1024;
/// No Banada download should ever be this big.
const MAX_FILE_BYTES: u64 = 512 * 1024 * 1024;

/// One downloadable file of a release.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ReleaseFile {
    /// File name only, e.g. `banada-0.2.0-setup.exe`.
    pub file: String,
    pub sha256: Sha256,
    pub size: u64,
}

/// `latest.json`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Release {
    pub schema_version: u32,
    /// Semantic version, e.g. `0.2.0`.
    pub version: String,
    /// Release notes, plain text, shown to the player as they are.
    pub notes: String,
    /// The Inno Setup installer (installed copies).
    pub installer: ReleaseFile,
    /// The zip with `banada.exe` + `portable.txt` (portable copies).
    pub portable: ReleaseFile,
}

/// The app whose releases a feed holds, as its file names start: Banada's
/// own. The standalone server app uses the same feed format under `banada-panel`.
pub const BANADA: &str = "banada";

/// The file name every Banada release uses for its installer.
pub fn installer_name(version: &str) -> String {
    installer_name_for(BANADA, version)
}

/// The file name every Banada release uses for its portable zip.
pub fn portable_name(version: &str) -> String {
    portable_name_for(BANADA, version)
}

/// `<app>-<version>-setup.exe`.
pub fn installer_name_for(app: &str, version: &str) -> String {
    format!("{app}-{version}-setup.exe")
}

/// `<app>-<version>-portable.zip`.
pub fn portable_name_for(app: &str, version: &str) -> String {
    format!("{app}-{version}-portable.zip")
}

/// A semantic version as we accept it: no build metadata (`+...`), and only
/// characters that are safe in a file name and a URL.
pub fn parse_version(text: &str) -> Result<semver::Version> {
    let bad = || Error::UpdateRejected(format!("`{text}` is not a version like 1.2.3"));
    let v = semver::Version::parse(text).map_err(|_| bad())?;
    if !v.build.is_empty() || v.to_string() != text {
        return Err(bad());
    }
    Ok(v)
}

/// Is `latest` newer than `current`? (Semantic-version order, so
/// `0.2.0-test.1` < `0.2.0` < `0.10.0`.)
pub fn is_newer(latest: &str, current: &str) -> Result<bool> {
    Ok(parse_version(latest)? > parse_version(current)?)
}

/// 32 bytes as 64 hex characters: the public key file's format.
pub fn parse_public_key(text: &str) -> Result<VerifyingKey> {
    let bytes: [u8; 32] = hex_bytes(text.trim())
        .ok_or_else(|| Error::UpdateRejected("the public key isn't 64 hex characters".into()))?;
    VerifyingKey::from_bytes(&bytes)
        .map_err(|_| Error::UpdateRejected("the public key isn't a valid ed25519 key".into()))
}

/// Lowercase or uppercase hex into exactly `N` bytes.
pub fn hex_bytes<const N: usize>(text: &str) -> Option<[u8; N]> {
    if text.len() != N * 2 || !text.is_ascii() {
        return None;
    }
    let mut out = [0u8; N];
    for (i, byte) in out.iter_mut().enumerate() {
        *byte = u8::from_str_radix(&text[i * 2..i * 2 + 2], 16).ok()?;
    }
    Some(out)
}

pub fn to_hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

impl Release {
    /// Check `sig` (the contents of `latest.json.sig`) against `key` over the
    /// exact `json` bytes, and only then parse and validate them.
    pub fn verify(json: &[u8], sig: &[u8], key: &VerifyingKey) -> Result<Release> {
        Self::verify_for(BANADA, json, sig, key)
    }

    /// [`Release::verify`] for another app's feed: its files must be named
    /// after `app` (see [`installer_name_for`]).
    pub fn verify_for(app: &str, json: &[u8], sig: &[u8], key: &VerifyingKey) -> Result<Release> {
        let sig_text = std::str::from_utf8(sig)
            .map_err(|_| Error::UpdateRejected("the signature file isn't text".into()))?;
        let sig_bytes: [u8; 64] = hex_bytes(sig_text.trim())
            .ok_or_else(|| Error::UpdateRejected("the signature isn't 128 hex characters".into()))?;
        key.verify_strict(json, &Signature::from_bytes(&sig_bytes))
            .map_err(|_| Error::UpdateRejected("the signature doesn't match".into()))?;

        // Signed by the owner from here on, but still checked: a mistake in
        // a release must not make the app do something odd.
        let release: Release = serde_json::from_slice(json).map_err(|source| Error::Parse {
            what: "the update information",
            source,
        })?;
        if release.schema_version > FEED_SCHEMA_VERSION {
            return Err(Error::UnsupportedVersion {
                what: "the update information",
                found: release.schema_version,
                supported: FEED_SCHEMA_VERSION,
            });
        }
        parse_version(&release.version)?;
        let check = |f: &ReleaseFile, expected: String| {
            if f.file != expected {
                return Err(Error::UpdateRejected(format!(
                    "file `{}` should be named `{expected}`",
                    f.file
                )));
            }
            if f.size == 0 || f.size > MAX_FILE_BYTES {
                return Err(Error::UpdateRejected(format!("file `{}` has an odd size", f.file)));
            }
            Ok(())
        };
        check(&release.installer, installer_name_for(app, &release.version))?;
        check(&release.portable, portable_name_for(app, &release.version))?;
        Ok(release)
    }
}

/// Where updates come from: a base URL holding `latest.json`, its signature
/// and the release files, plus the key they must be signed with.
pub struct UpdateFeed {
    base_url: String,
    key: VerifyingKey,
    client: reqwest::blocking::Client,
    /// Whose releases (file names); [`BANADA`] unless [`UpdateFeed::for_app`].
    app: String,
}

impl UpdateFeed {
    pub fn new(base_url: &str, key: VerifyingKey) -> Result<Self> {
        Self::build(base_url, key, None)
    }

    /// Like `new`, and sends `id`'s headers (see `identity`). Only use this
    /// for the owner's own site, never for a third party such as GitHub.
    pub fn identified(base_url: &str, key: VerifyingKey, id: &ClientId) -> Result<Self> {
        Self::build(base_url, key, Some(id))
    }

    /// The feed of another app built on this crate: its files are named
    /// `<app>-<version>-…` and it introduces itself as `app`. No install id is sent.
    pub fn for_app(app: &str, base_url: &str, key: VerifyingKey) -> Result<Self> {
        Self::build_named(app, base_url, key, None)
    }

    fn build(base_url: &str, key: VerifyingKey, id: Option<&ClientId>) -> Result<Self> {
        Self::build_named(BANADA, base_url, key, id)
    }

    fn build_named(app: &str, base_url: &str, key: VerifyingKey, id: Option<&ClientId>) -> Result<Self> {
        // reqwest follows up to 10 redirects by default; GitHub's release
        // download URLs need that. The signature makes the final host moot.
        let mut builder = reqwest::blocking::Client::builder()
            .connect_timeout(Duration::from_secs(10))
            .user_agent(format!("{app}/{}", env!("CARGO_PKG_VERSION")));
        if let Some(id) = id {
            builder = builder.default_headers(id.headers());
        }
        let client = builder
            .build()
            .map_err(|e| Error::Network {
                url: base_url.to_owned(),
                message: e.to_string(),
            })?;
        Ok(UpdateFeed {
            base_url: base_url.trim_end_matches('/').to_owned(),
            key,
            client,
            app: app.to_owned(),
        })
    }

    fn url(&self, name: &str) -> String {
        format!("{}/{name}", self.base_url)
    }

    fn get(&self, url: &str, timeout: Duration) -> Result<reqwest::blocking::Response> {
        let net = |e: reqwest::Error| Error::Network {
            url: url.to_owned(),
            message: e.to_string(),
        };
        self.client
            .get(url)
            .timeout(timeout)
            .send()
            .map_err(net)?
            .error_for_status()
            .map_err(net)
    }

    fn get_small(&self, name: &str) -> Result<Vec<u8>> {
        let url = self.url(name);
        let mut bytes = Vec::new();
        self.get(&url, Duration::from_secs(30))?
            .take(MAX_FEED_BYTES + 1)
            .read_to_end(&mut bytes)
            .map_err(|e| Error::Network {
                url: url.clone(),
                message: e.to_string(),
            })?;
        if bytes.len() as u64 > MAX_FEED_BYTES {
            return Err(Error::UpdateRejected(format!("{name} is too big")));
        }
        Ok(bytes)
    }

    /// Fetch and verify `latest.json`.
    pub fn latest(&self) -> Result<Release> {
        let json = self.get_small("latest.json")?;
        let sig = self.get_small("latest.json.sig")?;
        Release::verify_for(&self.app, &json, &sig, &self.key)
    }

    /// Download `file` into `dir`, checking size and SHA-256 as it arrives.
    /// The file only appears under its real name once it checked out; on
    /// any failure nothing is left behind. `progress` gets bytes so far.
    pub fn download(
        &self,
        file: &ReleaseFile,
        dir: &Path,
        cancel: &AtomicBool,
        progress: &mut dyn FnMut(u64),
    ) -> Result<PathBuf> {
        fs::create_dir_all(dir).map_err(|e| Error::io(dir, e))?;
        let dest = dir.join(&file.file);
        let part = dir.join(format!("{}.part", file.file));
        let result = self.download_to(file, &part, cancel, progress).and_then(|()| {
            // Replace an older copy of the same file (e.g. a failed attempt).
            let _ = fs::remove_file(&dest);
            fs::rename(&part, &dest).map_err(|e| Error::io(&dest, e))
        });
        if result.is_err() {
            let _ = fs::remove_file(&part);
        }
        result.map(|()| dest)
    }

    fn download_to(
        &self,
        file: &ReleaseFile,
        part: &Path,
        cancel: &AtomicBool,
        progress: &mut dyn FnMut(u64),
    ) -> Result<()> {
        use sha2::Digest;
        let url = self.url(&file.file);
        let response = self.get(&url, Duration::from_secs(30 * 60))?;
        // Never read more than one byte past the promised size.
        let mut body = response.take(file.size + 1);
        let mut out = File::create(part).map_err(|e| Error::io(part, e))?;
        let mut hasher = sha2::Sha256::new();
        let mut total = 0u64;
        let mut buf = vec![0u8; 64 * 1024];
        loop {
            if cancel.load(Ordering::Relaxed) {
                return Err(Error::Cancelled);
            }
            let n = body.read(&mut buf).map_err(|e| Error::Network {
                url: url.clone(),
                message: e.to_string(),
            })?;
            if n == 0 {
                break;
            }
            hasher.update(&buf[..n]);
            out.write_all(&buf[..n]).map_err(|e| Error::io(part, e))?;
            total += n as u64;
            progress(total);
        }
        out.sync_all().map_err(|e| Error::io(part, e))?;
        drop(out);
        check_size_and_hash(&file.file, file, total, Sha256::from_bytes(hasher.finalize().into()))
    }
}

/// Re-check a file on disk against the signed release, e.g. right before
/// running a downloaded installer.
pub fn check_file(path: &Path, file: &ReleaseFile) -> Result<()> {
    let mut f = File::open(path).map_err(|e| Error::io(path, e))?;
    check_open_file(&mut f, path, file)
}

/// Like [`check_file`] for a file already open (so the caller can keep it
/// open, without write sharing, until it has used it).
pub fn check_open_file(f: &mut File, path: &Path, file: &ReleaseFile) -> Result<()> {
    use sha2::Digest;
    use std::io::{Seek, SeekFrom};
    f.seek(SeekFrom::Start(0)).map_err(|e| Error::io(path, e))?;
    let mut hasher = sha2::Sha256::new();
    let total = std::io::copy(&mut f.take(MAX_FILE_BYTES + 1), &mut hasher).map_err(|e| Error::io(path, e))?;
    check_size_and_hash(&file.file, file, total, Sha256::from_bytes(hasher.finalize().into()))
}

/// Is this version a pre-release (`1.2.0-test.1`)? Stable copies never
/// update to one, so a test release can't reach friends by mistake.
pub fn is_prerelease(version: &str) -> bool {
    parse_version(version).is_ok_and(|v| !v.pre.is_empty())
}

fn check_size_and_hash(what: &str, file: &ReleaseFile, size: u64, hash: Sha256) -> Result<()> {
    if size != file.size {
        return Err(Error::SizeMismatch {
            what: what.to_owned(),
            expected: file.size,
            actual: size,
        });
    }
    if hash != file.sha256 {
        return Err(Error::HashMismatch {
            what: what.to_owned(),
            expected: file.sha256.to_hex(),
            actual: hash.to_hex(),
        });
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use ed25519_dalek::{Signer, SigningKey};

    fn key(seed: u8) -> SigningKey {
        SigningKey::from_bytes(&[seed; 32])
    }

    fn release_json(version: &str) -> Vec<u8> {
        let file = |name: String| ReleaseFile {
            file: name,
            sha256: Sha256::of_bytes(b"x"),
            size: 1,
        };
        serde_json::to_vec_pretty(&Release {
            schema_version: 1,
            version: version.into(),
            notes: "Fixes".into(),
            installer: file(installer_name(version)),
            portable: file(portable_name(version)),
        })
        .unwrap()
    }

    fn sign(key: &SigningKey, bytes: &[u8]) -> Vec<u8> {
        format!("{}\n", to_hex(&key.sign(bytes).to_bytes())).into_bytes()
    }

    #[test]
    fn version_order() {
        assert!(is_newer("0.2.0", "0.1.0").unwrap());
        assert!(is_newer("0.10.0", "0.9.9").unwrap());
        assert!(is_newer("0.2.0", "0.2.0-test.1").unwrap());
        assert!(is_newer("0.2.0-test.2", "0.2.0-test.1").unwrap());
        assert!(!is_newer("0.2.0", "0.2.0").unwrap());
        assert!(!is_newer("0.1.9", "0.2.0").unwrap());
        assert!(is_newer("v0.2.0", "0.1.0").is_err());
        assert!(is_newer("0.2.0+build", "0.1.0").is_err());
        assert!(is_newer("0.2", "0.1.0").is_err());
    }

    #[test]
    fn good_signature_verifies() {
        let k = key(7);
        let json = release_json("0.2.0");
        let r = Release::verify(&json, &sign(&k, &json), &k.verifying_key()).unwrap();
        assert_eq!(r.version, "0.2.0");
        assert_eq!(r.installer.file, "banada-0.2.0-setup.exe");
    }

    #[test]
    fn tampered_bytes_are_rejected() {
        let k = key(7);
        let json = release_json("0.2.0");
        let sig = sign(&k, &json);
        let mut tampered = json.clone();
        // Even a whitespace change breaks it: the bytes are what's signed.
        tampered.push(b' ');
        let err = Release::verify(&tampered, &sig, &k.verifying_key()).unwrap_err();
        assert!(matches!(err, Error::UpdateRejected(_)), "{err:?}");
        let other = String::from_utf8(json).unwrap().replace("0.2.0", "0.3.0");
        let err = Release::verify(other.as_bytes(), &sig, &k.verifying_key()).unwrap_err();
        assert!(matches!(err, Error::UpdateRejected(_)), "{err:?}");
    }

    #[test]
    fn wrong_key_is_rejected() {
        let json = release_json("0.2.0");
        let sig = sign(&key(7), &json);
        let err = Release::verify(&json, &sig, &key(8).verifying_key()).unwrap_err();
        assert!(matches!(err, Error::UpdateRejected(_)), "{err:?}");
        let err = Release::verify(&json, b"not hex", &key(7).verifying_key()).unwrap_err();
        assert!(matches!(err, Error::UpdateRejected(_)), "{err:?}");
    }

    #[test]
    fn signed_but_odd_file_names_are_rejected() {
        let k = key(7);
        let text = String::from_utf8(release_json("0.2.0"))
            .unwrap()
            .replace("banada-0.2.0-setup.exe", "..\\\\evil.exe");
        let err = Release::verify(text.as_bytes(), &sign(&k, text.as_bytes()), &k.verifying_key())
            .unwrap_err();
        assert!(matches!(err, Error::UpdateRejected(_)), "{err:?}");
    }

    #[test]
    fn public_key_round_trip() {
        let k = key(3);
        let text = format!("{}\r\n", to_hex(k.verifying_key().as_bytes()));
        assert_eq!(parse_public_key(&text).unwrap(), k.verifying_key());
        assert!(parse_public_key("abcd").is_err());
    }

    #[test]
    fn file_check_catches_size_and_hash() {
        let dir = std::env::temp_dir().join(format!("banada-update-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("f.bin");
        fs::write(&path, b"hello").unwrap();
        let good = ReleaseFile {
            file: "f.bin".into(),
            sha256: Sha256::of_bytes(b"hello"),
            size: 5,
        };
        check_file(&path, &good).unwrap();
        let wrong_size = ReleaseFile { size: 6, ..good.clone() };
        assert!(matches!(check_file(&path, &wrong_size), Err(Error::SizeMismatch { .. })));
        let wrong_hash = ReleaseFile {
            sha256: Sha256::of_bytes(b"hellp"),
            ..good
        };
        assert!(matches!(check_file(&path, &wrong_hash), Err(Error::HashMismatch { .. })));
        fs::remove_dir_all(&dir).unwrap();
    }

    /// Answer each connection with the next body (200 OK), then stop.
    fn serve(bodies: Vec<Vec<u8>>) -> String {
        use std::net::TcpListener;
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        std::thread::spawn(move || {
            for body in bodies {
                let (mut stream, _) = listener.accept().unwrap();
                let mut buf = Vec::new();
                let mut byte = [0u8; 1];
                while !buf.ends_with(b"\r\n\r\n") && stream.read(&mut byte).unwrap() == 1 {
                    buf.push(byte[0]);
                }
                let head = format!(
                    "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    body.len()
                );
                stream.write_all(head.as_bytes()).unwrap();
                stream.write_all(&body).unwrap();
            }
        });
        url
    }

    #[test]
    fn fetch_and_download_end_to_end() {
        let k = key(9);
        let payload = b"installer bytes".to_vec();
        let file = ReleaseFile {
            file: installer_name("1.0.0"),
            sha256: Sha256::of_bytes(&payload),
            size: payload.len() as u64,
        };
        let json = serde_json::to_vec(&Release {
            schema_version: 1,
            version: "1.0.0".into(),
            notes: String::new(),
            installer: file.clone(),
            portable: ReleaseFile {
                file: portable_name("1.0.0"),
                ..file.clone()
            },
        })
        .unwrap();
        let sig = sign(&k, &json);
        let mut damaged = payload.clone();
        damaged[0] ^= 1;
        let url = serve(vec![json, sig, payload.clone(), damaged]);
        let feed = UpdateFeed::new(&format!("{url}/"), k.verifying_key()).unwrap();
        let release = feed.latest().unwrap();
        assert_eq!(release.installer, file);

        let dir = std::env::temp_dir().join(format!("banada-update-dl-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let cancel = AtomicBool::new(false);
        let path = feed.download(&file, &dir, &cancel, &mut |_| {}).unwrap();
        assert_eq!(fs::read(&path).unwrap(), payload);
        fs::remove_file(&path).unwrap();

        // A damaged download leaves nothing behind.
        let err = feed.download(&file, &dir, &cancel, &mut |_| {}).unwrap_err();
        assert!(matches!(err, Error::HashMismatch { .. }), "{err:?}");
        assert_eq!(fs::read_dir(&dir).unwrap().count(), 0);
        fs::remove_dir_all(&dir).unwrap();
    }
}

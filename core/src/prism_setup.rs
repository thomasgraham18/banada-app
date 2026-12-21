//! Getting Prism Launcher's official installer, for friends who don't have
//! Prism yet.
//!
//! The newest release comes from GitHub's API for `PrismLauncher/PrismLauncher`.
//! Of its files we take the 64-bit Windows (MSVC) setup program, and only
//! with the SHA-256 GitHub lists for it (`digest`): the download is checked
//! against that before anything runs it. A release without a digest, a file
//! name or address that doesn't look like Prism's, or a size that's way off
//! is refused. The caller runs the checked installer normally: the friend
//! clicks through it, nothing is installed silently.

use std::{
    io::Read,
    path::{Path, PathBuf},
    sync::atomic::AtomicBool,
    time::Duration,
};

use serde::Deserialize;

use crate::{
    error::{Error, Result},
    fetch::{self, BlobSource},
    manifest::Sha256,
};

/// Where the newest release is described.
pub const LATEST_URL: &str = "https://api.github.com/repos/PrismLauncher/PrismLauncher/releases/latest";
/// Every download of a release file starts with this.
const DOWNLOAD_PREFIX: &str = "https://github.com/PrismLauncher/PrismLauncher/releases/download/";
/// Bigger than any Prism installer so far by a wide margin.
const MAX_SIZE: u64 = 512 * 1024 * 1024;

/// The installer to download.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SetupAsset {
    /// e.g. `PrismLauncher-Windows-MSVC-Setup-12.0.0.exe`.
    pub name: String,
    /// e.g. "12.0.0".
    pub version: String,
    pub url: String,
    pub size: u64,
    pub sha256: Sha256,
}

fn refuse(why: impl Into<String>) -> Error {
    Error::PrismSetup(why.into())
}

/// Pick the Windows x64 setup program out of a release description (the
/// JSON GitHub's API returns), with its checksum.
pub fn pick_asset(release_json: &[u8]) -> Result<SetupAsset> {
    #[derive(Deserialize)]
    struct Asset {
        name: String,
        browser_download_url: String,
        size: u64,
        #[serde(default)]
        digest: Option<String>,
    }
    #[derive(Deserialize)]
    struct Release {
        tag_name: String,
        assets: Vec<Asset>,
        #[serde(default)]
        draft: bool,
        #[serde(default)]
        prerelease: bool,
    }
    let release: Release =
        serde_json::from_slice(release_json).map_err(|e| refuse(format!("the release description can't be read: {e}")))?;
    if release.draft || release.prerelease {
        return Err(refuse("the newest release is a test version"));
    }
    let version = release.tag_name.trim_start_matches('v').to_owned();
    if version.is_empty() || !version.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'.' || b == b'-') {
        return Err(refuse(format!("odd release name `{}`", release.tag_name)));
    }
    let wanted = format!("PrismLauncher-Windows-MSVC-Setup-{version}.exe");
    let asset = release
        .assets
        .into_iter()
        .find(|a| a.name == wanted)
        .ok_or_else(|| refuse(format!("the release has no {wanted}")))?;
    let expected_url = format!("{DOWNLOAD_PREFIX}{}/{wanted}", release.tag_name);
    if asset.browser_download_url != expected_url {
        return Err(refuse(format!("{wanted} isn't on Prism's own download page")));
    }
    if asset.size == 0 || asset.size > MAX_SIZE {
        return Err(refuse(format!("{wanted} has an unlikely size ({} bytes)", asset.size)));
    }
    let digest = asset.digest.ok_or_else(|| refuse(format!("GitHub lists no checksum for {wanted}")))?;
    let hex = digest
        .strip_prefix("sha256:")
        .ok_or_else(|| refuse(format!("the checksum of {wanted} isn't a SHA-256")))?;
    let sha256 = Sha256::from_hex(hex).map_err(refuse)?;
    Ok(SetupAsset { name: wanted, version, url: asset.browser_download_url, size: asset.size, sha256 })
}

/// Also used for WinUtil's releases (`winutil`).
pub(crate) fn github_client() -> Result<reqwest::blocking::Client> {
    reqwest::blocking::Client::builder()
        .connect_timeout(Duration::from_secs(10))
        // GitHub's API wants a User-Agent; nothing about the player is in it.
        .user_agent(concat!("Banada/", env!("CARGO_PKG_VERSION")))
        .build()
        .map_err(|e| Error::Network { url: LATEST_URL.into(), message: e.to_string() })
}

/// One answer from GitHub's API.
pub(crate) fn github_json(url: &str) -> Result<Vec<u8>> {
    let net = |e: reqwest::Error| Error::Network { url: url.into(), message: e.to_string() };
    let mut bytes = Vec::new();
    github_client()?
        .get(url)
        .header("Accept", "application/vnd.github+json")
        .timeout(Duration::from_secs(30))
        .send()
        .map_err(net)?
        .error_for_status()
        .map_err(net)?
        .take(4 * 1024 * 1024)
        .read_to_end(&mut bytes)
        .map_err(|e| Error::Network { url: url.into(), message: e.to_string() })?;
    Ok(bytes)
}

/// Ask GitHub for the newest Prism release's installer.
pub fn latest() -> Result<SetupAsset> {
    pick_asset(&github_json(LATEST_URL)?)
}

/// Downloads one URL (a release file) for `fetch::download_blob`.
pub(crate) struct UrlSource {
    pub client: reqwest::blocking::Client,
    pub url: String,
}

impl BlobSource for UrlSource {
    fn open(&self, _sha256: &Sha256) -> Result<Box<dyn Read + '_>> {
        let net = |e: reqwest::Error| Error::Network { url: self.url.clone(), message: e.to_string() };
        let response = self
            .client
            .get(&self.url)
            .timeout(Duration::from_secs(30 * 60))
            .send()
            .map_err(net)?
            .error_for_status()
            .map_err(net)?;
        Ok(Box::new(response))
    }
}

/// Download the installer into `dir` and check its size and SHA-256.
/// Returns the checked file. A file that fails the check is deleted.
pub fn download(asset: &SetupAsset, dir: &Path, cancel: &AtomicBool, on_bytes: &mut dyn FnMut(u64)) -> Result<PathBuf> {
    std::fs::create_dir_all(dir).map_err(|e| Error::io(dir, e))?;
    let dest = dir.join(&asset.name);
    let part = fetch::part_path(&dest);
    // Never resume: a part from an earlier try might be from another version.
    let _ = std::fs::remove_file(&part);
    let source = UrlSource { client: github_client()?, url: asset.url.clone() };
    let want = fetch::Want { sha256: &asset.sha256, size: asset.size, what: &asset.name };
    fetch::download_blob(&source, want, &part, cancel, on_bytes)?;
    std::fs::rename(&part, &dest).map_err(|e| Error::io(&dest, e))?;
    Ok(dest)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn release(tag: &str, name: &str, url: &str, digest: Option<&str>) -> Vec<u8> {
        let digest = digest.map(|d| format!(r#","digest":"{d}""#)).unwrap_or_default();
        format!(
            r#"{{"tag_name":"{tag}","draft":false,"prerelease":false,"assets":[
              {{"name":"PrismLauncher-Windows-MSVC-arm64-Setup-12.0.0.exe","size":5,
               "browser_download_url":"{DOWNLOAD_PREFIX}12.0.0/PrismLauncher-Windows-MSVC-arm64-Setup-12.0.0.exe",
               "digest":"sha256:{}"}},
              {{"name":"{name}","size":24189520,"browser_download_url":"{url}"{digest}}}]}}"#,
            "0".repeat(64)
        )
        .into_bytes()
    }

    const NAME: &str = "PrismLauncher-Windows-MSVC-Setup-12.0.0.exe";
    const HASH: &str = "13ec8066b9ac3f05d6a9ed75dbc7614df9153d925a9e2dee2e2a7f9789eb32a1";

    #[test]
    fn picks_the_x64_setup_with_its_checksum() {
        let url = format!("{DOWNLOAD_PREFIX}12.0.0/{NAME}");
        let a = pick_asset(&release("12.0.0", NAME, &url, Some(&format!("sha256:{HASH}")))).unwrap();
        assert_eq!((a.name.as_str(), a.version.as_str(), a.size), (NAME, "12.0.0", 24189520));
        assert_eq!(a.sha256.to_hex(), HASH);
    }

    #[test]
    fn refuses_anything_it_cant_check() {
        let url = format!("{DOWNLOAD_PREFIX}12.0.0/{NAME}");
        let digest = format!("sha256:{HASH}");
        // No checksum, or not a SHA-256.
        assert!(pick_asset(&release("12.0.0", NAME, &url, None)).is_err());
        assert!(pick_asset(&release("12.0.0", NAME, &url, Some("md5:abc"))).is_err());
        // Somewhere else.
        let elsewhere = format!("https://example.com/{NAME}");
        assert!(pick_asset(&release("12.0.0", NAME, &elsewhere, Some(&digest))).is_err());
        // No x64 setup in the release.
        let other = "PrismLauncher-Windows-MinGW-w64-Setup-12.0.0.exe";
        assert!(pick_asset(&release("12.0.0", other, &url, Some(&digest))).is_err());
        // A tag that could make an odd file name.
        assert!(pick_asset(&release("../x", NAME, &url, Some(&digest))).is_err());
        assert!(pick_asset(b"<html>").is_err());
        let pre = String::from_utf8(release("12.0.0", NAME, &url, Some(&digest))).unwrap().replace(r#""prerelease":false"#, r#""prerelease":true"#);
        assert!(pick_asset(pre.as_bytes()).is_err());
    }
}

//! Putting Polar Pulse's music pack on the site, and taking it off. It lives in
//! `site\music.json` (signed) and `site\music\<sha256>`, apart from the packs,
//! and the server hands it out only to approved PCs while access control is on.

use std::{
    fs,
    path::{Path, PathBuf},
};

use banada_core::{
    manifest::Sha256,
    music::{Pack, Track, KIND, MAX_TRACK, NIGHTS, SCHEMA},
};
use ed25519_dalek::{Signer, SigningKey};

use crate::{publish::write_atomic, AdminError, Result};

/// The pack on the site, if any.
pub fn published_music(site: &Path) -> Option<Pack> {
    Pack::parse(&fs::read(site.join("music.json")).ok()?).ok()
}

/// The site's folder for the pack's files. A link there is refused: files are
/// deleted in it.
fn music_dir(site: &Path) -> Result<PathBuf> {
    let dir = site.join("music");
    if fs::symlink_metadata(&dir).is_ok_and(|m| !m.is_dir()) || fs::read_link(&dir).is_ok() {
        return Err(AdminError::Invalid(format!("{} is a link or a file, not a folder.", dir.display())));
    }
    Ok(dir)
}

/// The files in it that publishing wrote (named by their SHA-256). Anything
/// else is left alone.
fn ours(dir: &Path) -> Vec<(String, PathBuf)> {
    let entries = fs::read_dir(dir).into_iter().flatten().flatten();
    let named = |e: fs::DirEntry| e.file_name().into_string().ok().map(|n| (n, e.path()));
    entries.filter_map(named).filter(|(n, _)| n.len() == 64 && n.bytes().all(|b| b.is_ascii_hexdigit())).collect()
}

/// Publish `night-1.ogg` to `night-6.ogg` from `from` (those that are there)
/// as the pack, in place of any before. Returns it.
pub fn publish_music(site: &Path, from: &Path, key: &SigningKey) -> Result<Pack> {
    let mut found = vec![];
    for night in 1..=NIGHTS {
        let path = from.join(format!("night-{night}.ogg"));
        let Ok(info) = fs::symlink_metadata(&path) else { continue };
        if !info.is_file() || info.len() > MAX_TRACK {
            return Err(AdminError::Invalid(format!("{} isn't a recording Banada can use.", path.display())));
        }
        let bytes = fs::read(&path).map_err(|e| AdminError::io(&path, e))?;
        if !bytes.starts_with(b"OggS") {
            return Err(AdminError::Invalid(format!("{} isn't an Ogg file.", path.display())));
        }
        found.push((night, bytes));
    }
    if found.is_empty() {
        return Err(AdminError::Invalid(format!("There is no night-1.ogg to night-6.ogg in {}.", from.display())));
    }
    let dir = music_dir(site)?;
    fs::create_dir_all(&dir).map_err(|e| AdminError::io(&dir, e))?;
    let mut tracks = vec![];
    for (night, bytes) in &found {
        let sha256 = Sha256::of_bytes(bytes);
        write_atomic(&dir.join(sha256.to_string()), bytes)?;
        tracks.push(Track { night: *night, size: bytes.len() as u64, sha256 });
    }
    let issued = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
    let pack = Pack { kind: KIND.into(), schema: SCHEMA, issued, tracks };
    let bytes = serde_json::to_vec_pretty(&pack).map_err(|e| AdminError::Invalid(e.to_string()))?;
    let sig = banada_core::update::to_hex(&key.sign(&bytes).to_bytes());
    write_atomic(&site.join("music.json.sig"), format!("{sig}\n").as_bytes())?;
    write_atomic(&site.join("music.json"), &bytes)?;
    // Files of an earlier pack.
    for (name, path) in ours(&dir) {
        if !pack.tracks.iter().any(|t| name == t.sha256.to_string()) {
            let _ = fs::remove_file(path);
        }
    }
    Ok(pack)
}

/// Take the pack off the site. Friends who have it keep it.
pub fn remove_music(site: &Path) -> Result<()> {
    let gone = |path: &Path, r: std::io::Result<()>| match r {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(AdminError::io(path, e)),
        _ => Ok(()),
    };
    for name in ["music.json", "music.json.sig"] {
        let path = site.join(name);
        gone(&path, fs::remove_file(&path))?;
    }
    for (_, path) in ours(&music_dir(site)?) {
        gone(&path, fs::remove_file(&path))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_pack_is_published_signed_replaced_and_removed() {
        let root = std::env::temp_dir().join(format!("banada-music-publish-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let (site, from) = (root.join("site"), root.join("from"));
        fs::create_dir_all(&from).unwrap();
        fs::create_dir_all(&site).unwrap();
        let key = SigningKey::from_bytes(&[9; 32]);
        assert!(publish_music(&site, &from, &key).is_err(), "nothing to publish");
        fs::write(from.join("night-2.ogg"), b"OggS one").unwrap();
        fs::write(from.join("night-5.ogg"), b"RIFF not ogg").unwrap();
        assert!(publish_music(&site, &from, &key).is_err(), "not an Ogg");
        assert!(published_music(&site).is_none());
        fs::write(from.join("night-5.ogg"), b"OggS five").unwrap();
        let pack = publish_music(&site, &from, &key).unwrap();
        assert_eq!(pack.tracks.iter().map(|t| t.night).collect::<Vec<_>>(), [2, 5]);
        let bytes = fs::read(site.join("music.json")).unwrap();
        let sig = fs::read(site.join("music.json.sig")).unwrap();
        banada_core::signed::check("pack", &bytes, &sig, &key.verifying_key()).unwrap();
        let old = site.join("music").join(pack.tracks[0].sha256.to_string());
        assert!(old.is_file());
        fs::write(from.join("night-2.ogg"), b"OggS two").unwrap();
        let kept = site.join("music").join("notes.txt");
        fs::write(&kept, b"mine").unwrap();
        publish_music(&site, &from, &key).unwrap();
        assert!(!old.exists(), "the replaced file goes");
        remove_music(&site).unwrap();
        assert!(published_music(&site).is_none() && ours(&site.join("music")).is_empty());
        assert!(kept.is_file(), "only its own files");
        remove_music(&site).unwrap();
        fs::remove_dir_all(root).unwrap();
    }
}

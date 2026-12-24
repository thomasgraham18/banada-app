//! Keeping Polar Pulse's music pack (`core/src/music.rs`) up to date in the
//! data folder. The site gives it only to approved PCs; anyone else, an older
//! site or no connection at all just means no change, and the synth plays.
//! Nothing is shown about it.

use std::{fs, path::Path, sync::atomic::AtomicBool};

use banada_core::{
    error::{Error, Result},
    fetch::{self, Want},
    music::Pack,
    net::Server,
};

/// The pack as this PC last got it: what is ours to replace or take away.
const HAD: &str = "pack.json";

/// Make `folder` match the site's pack. True if any recording changed.
pub fn sync(server: &Server, folder: &Path) -> Result<bool> {
    let pack = server.fetch_music()?;
    let had = fs::read(folder.join(HAD))
        .ok()
        .and_then(|b| Pack::parse(&b).ok());
    if had.as_ref().is_some_and(|h| pack.issued < h.issued) {
        return Err(Error::ContentRejected(
            "the music pack is older than the one this PC has".into(),
        ));
    }
    fs::create_dir_all(folder).map_err(|e| Error::io(folder, e))?;
    let cancel = AtomicBool::new(false);
    let mut changed = false;
    for track in &pack.tracks {
        let name = track.file_name();
        let dest = folder.join(&name);
        let want = Want {
            sha256: &track.sha256,
            size: track.size,
            what: &name,
        };
        if dest.is_file() && fetch::check(&dest, want, &cancel).is_ok() {
            continue;
        }
        // Checked against the signed size and SHA-256 before it takes its place.
        let part = fetch::part_path(&dest);
        fetch::download_blob(&server.music_files(), want, &part, &cancel, &mut |_| {})?;
        fs::rename(&part, &dest).map_err(|e| Error::io(&dest, e))?;
        changed = true;
    }
    for old in had.iter().flat_map(|h| &h.tracks) {
        if !pack.tracks.iter().any(|t| t.night == old.night) {
            changed |= fs::remove_file(folder.join(old.file_name())).is_ok();
        }
    }
    let bytes = serde_json::to_vec(&pack).map_err(|e| Error::ContentRejected(e.to_string()))?;
    fs::write(folder.join(HAD), bytes).map_err(|e| Error::io(&folder.join(HAD), e))?;
    Ok(changed)
}

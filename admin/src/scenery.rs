//! What everybody's Home lies in, as the owner picked it on the page on their
//! PC (`local_page`). Apps hear it with the village's news. Kept in
//! `usage\scenery.json` (never served): one word.

use std::{fs, io, path::Path};

use banada_core::village::Scenery;

const FILE: &str = "scenery.json";

/// None: never picked, or the file can't be read. Apps keep what they have.
pub fn load(usage: &Path) -> Option<Scenery> {
    serde_json::from_slice(&fs::read(usage.join(FILE)).ok()?).ok()
}

pub fn set(usage: &Path, scenery: Scenery) -> io::Result<()> {
    fs::create_dir_all(usage)?;
    let file = usage.join(FILE);
    let temp = file.with_extension("json.tmp");
    fs::write(&temp, serde_json::to_vec(&scenery).map_err(io::Error::other)?)?;
    fs::rename(&temp, &file)
}

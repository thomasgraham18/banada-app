//! PCs the owner keeps out of Admin's lists (test copies, mostly), in
//! `usage\hidden.json`. Only the lists leave them out: the log keeps every
//! line, and a PC that is named, let in or signed in shows again by itself.

use std::{collections::BTreeSet, fs, io, path::Path};

const FILE: &str = "hidden.json";

/// Missing or unreadable: nothing is hidden.
pub fn load(dir: &Path) -> BTreeSet<String> {
    fs::read(dir.join(FILE)).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
}

/// Written to a temp file and renamed, so a crash can't leave half a file.
pub fn save(dir: &Path, ids: &BTreeSet<String>) -> io::Result<()> {
    fs::create_dir_all(dir)?;
    let tmp = dir.join(format!("{FILE}.tmp"));
    fs::write(&tmp, serde_json::to_vec_pretty(ids).map_err(io::Error::other)?)?;
    fs::rename(&tmp, dir.join(FILE))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_hidden_is_kept() {
        let dir = std::env::temp_dir().join(format!("banada-hidden-{}", std::process::id()));
        assert!(load(&dir).is_empty());
        let ids = BTreeSet::from(["a".to_owned()]);
        save(&dir, &ids).unwrap();
        assert_eq!(load(&dir), ids);
        let _ = fs::remove_dir_all(dir);
    }
}

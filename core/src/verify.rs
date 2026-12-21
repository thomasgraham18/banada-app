//! Is an installed pack still as Banada left it? Compares every file in the
//! install record with what is on disk. Read-only: `install` does the fixing.

use std::{
    io::ErrorKind,
    sync::atomic::{AtomicBool, Ordering},
};

use crate::{
    error::{Error, Result},
    install::hash_file,
    receipt::{Receipt, ReceiptFile},
};

/// The files that aren't as they were installed.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Drift {
    pub missing: Vec<ReceiptFile>,
    pub changed: Vec<ReceiptFile>,
}

impl Drift {
    pub fn is_empty(&self) -> bool {
        self.missing.is_empty() && self.changed.is_empty()
    }
}

/// Check every file of `receipt`, telling `on_file` how many are done. A
/// file that is there but can't be read (in use, no permission) is an
/// error, not a changed file: replacing it wouldn't work either.
pub fn check(receipt: &Receipt, cancel: &AtomicBool, on_file: &dyn Fn(usize, usize)) -> Result<Drift> {
    let places = receipt.places();
    let total = receipt.files.len();
    let mut drift = Drift::default();
    for (i, file) in receipt.files.iter().enumerate() {
        if cancel.load(Ordering::Relaxed) {
            return Err(Error::Cancelled);
        }
        on_file(i, total);
        // From the record's own folders, checked for links, never `resolved_path`.
        let path = places.resolve(&file.location, &file.path)?;
        match std::fs::metadata(&path) {
            Ok(m) if m.is_file() && m.len() == file.size => match hash_file(&path) {
                Ok(hash) if hash == file.installed_sha256 => {}
                Ok(_) => drift.changed.push(file.clone()),
                Err(e) if e.kind() == ErrorKind::NotFound => drift.missing.push(file.clone()),
                Err(e) => return Err(Error::io(&path, e)),
            },
            Ok(_) => drift.changed.push(file.clone()),
            Err(e) if matches!(e.kind(), ErrorKind::NotFound | ErrorKind::NotADirectory) => drift.missing.push(file.clone()),
            Err(e) => return Err(Error::io(&path, e)),
        }
    }
    on_file(total, total);
    Ok(drift)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::manifest::{RelPath, Sha256};
    use std::fs;

    #[test]
    fn finds_missing_and_changed_files_only() {
        let dir = std::env::temp_dir().join(format!("banada-test-verify-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join("mods")).unwrap();
        let mut receipt = Receipt::new("p", "g", "1.0.0", Sha256::of_bytes(b""), 0);
        receipt.locations.insert("instance".into(), dir.clone());
        for name in ["same.jar", "edited.jar", "resized.jar", "gone.jar"] {
            fs::write(dir.join("mods").join(name), b"abc").unwrap();
            receipt.files.push(ReceiptFile {
                location: "INSTANCE".into(),
                path: RelPath::new(format!("mods/{name}")).unwrap(),
                resolved_path: dir.join("mods").join(name),
                installed_sha256: Sha256::of_bytes(b"abc"),
                size: 3,
                previous: None,
            });
        }
        let go = AtomicBool::new(false);
        assert!(check(&receipt, &go, &|_, _| ()).unwrap().is_empty());

        fs::write(dir.join("mods/edited.jar"), b"abd").unwrap();
        fs::write(dir.join("mods/resized.jar"), b"").unwrap();
        fs::remove_file(dir.join("mods/gone.jar")).unwrap();
        // The player's own file is none of our business.
        fs::write(dir.join("mods/theirs.jar"), b"x").unwrap();
        let drift = check(&receipt, &go, &|_, _| ()).unwrap();
        let names = |files: &[ReceiptFile]| files.iter().map(|f| f.path.as_str().to_owned()).collect::<Vec<_>>();
        assert_eq!(names(&drift.missing), ["mods/gone.jar"]);
        assert_eq!(names(&drift.changed), ["mods/edited.jar", "mods/resized.jar"]);

        assert!(matches!(check(&receipt, &AtomicBool::new(true), &|_, _| ()), Err(Error::Cancelled)));
        let _ = fs::remove_dir_all(&dir);
    }
}

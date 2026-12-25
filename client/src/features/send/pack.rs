//! A folder that is sent goes as one ZIP, made as it is sent and removed
//! after. The same files make the same bytes (a fixed order and no times),
//! so a send that was cut off carries on.

use std::{
    fs::{self, File},
    io::{self, Read, Write},
    path::{Path, PathBuf},
};

use banada_core::upload::{SendError, MAX_FILE_BYTES};
use zip::{write::SimpleFileOptions, ZipWriter};

pub struct Packed {
    pub path: PathBuf,
    pub size: u64,
}

impl Drop for Packed {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.path);
    }
}

/// Pack `folder` into a file of its own in the PC's temporary folder.
pub fn zip(folder: &Path, upload: &str, stopped: &dyn Fn() -> bool) -> Result<Packed, SendError> {
    let dir = std::env::temp_dir().join("banada-sending");
    fs::create_dir_all(&dir).map_err(SendError::File)?;
    // Removed again however this goes.
    let mut packed = Packed { path: dir.join(format!("{upload}.zip")), size: 0 };
    let files = super::outbox::inside(folder).ok_or_else(|| SendError::File(io::Error::other("the folder couldn't be read")))?;
    let out = File::create(&packed.path).map_err(SendError::File)?;
    let mut zip = ZipWriter::new(out);
    let mut buffer = vec![0; 1 << 16];
    for file in files {
        let fail = |e: zip::result::ZipError| SendError::File(io::Error::other(e));
        zip.start_file(file.name.as_str(), SimpleFileOptions::default()).map_err(fail)?;
        let mut from = File::open(&file.path).map_err(SendError::File)?;
        loop {
            if stopped() {
                return Err(SendError::Cancelled);
            }
            let read = from.read(&mut buffer).map_err(SendError::File)?;
            if read == 0 {
                break;
            }
            zip.write_all(&buffer[..read]).map_err(SendError::File)?;
        }
    }
    let out = zip.finish().map_err(|e| SendError::File(io::Error::other(e)))?;
    packed.size = out.metadata().map_err(SendError::File)?.len();
    if packed.size > MAX_FILE_BYTES {
        return Err(SendError::Refused(banada_core::upload::Refusal::TooBig));
    }
    Ok(packed)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_folder_packs_the_same_twice_and_leaves_nothing_behind() {
        let dir = std::env::temp_dir().join(format!("banada-pack-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join("old")).unwrap();
        fs::write(dir.join("a.txt"), b"one").unwrap();
        fs::write(dir.join("old").join("b.txt"), b"two").unwrap();
        let read = |name: &str| {
            let packed = zip(&dir, name, &|| false).unwrap();
            let bytes = fs::read(&packed.path).unwrap();
            assert_eq!(bytes.len() as u64, packed.size);
            (packed.path.clone(), bytes)
        };
        let (first, once) = read("test-one");
        assert!(!first.exists(), "removed after");
        assert_eq!(once, read("test-two").1);
        let mut back = zip::ZipArchive::new(io::Cursor::new(once)).unwrap();
        assert_eq!(back.len(), 2);
        let mut said = String::new();
        back.by_name("old/b.txt").unwrap().read_to_string(&mut said).unwrap();
        assert_eq!(said, "two");
        assert!(matches!(zip(&dir, "test-three", &|| true), Err(SendError::Cancelled)));
        let _ = fs::remove_dir_all(dir);
    }
}

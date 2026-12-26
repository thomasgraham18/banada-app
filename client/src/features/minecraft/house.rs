//! What was built on the page's island, kept on this PC in one small file.
//! Read once, written shortly after the last change and when Banada closes. A
//! file that can't be read is an empty island.

use std::{
    collections::BTreeMap,
    fs,
    io::Write as _,
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

use banada_ui::island::Isle;

use crate::services::log;

pub const FILE: &str = "island.json";
/// Far more than a full island needs.
const MOST: u64 = 1 << 20;
/// Written once nothing has changed for this long.
const SETTLE: Duration = Duration::from_millis(500);

#[derive(Default)]
pub struct Keep {
    /// `None`: nothing is read or written.
    path: Option<PathBuf>,
    /// The island's changes as last looked at and as on disk.
    seen: u64,
    written: u64,
    due: Option<Instant>,
}

fn read(path: &Path) -> BTreeMap<String, String> {
    if !path.exists() {
        return BTreeMap::new();
    }
    let read = fs::metadata(path).ok().filter(|m| m.len() <= MOST).and_then(|_| fs::read(path).ok());
    match read.and_then(|bytes| serde_json::from_slice::<BTreeMap<String, serde_json::Value>>(&bytes).ok()) {
        Some(cells) => cells.into_iter().filter_map(|(cell, block)| Some((cell, block.as_str()?.to_owned()))).collect(),
        None => {
            log::error_local(format!("minecraft: {} can't be read; the island is empty", path.display()));
            BTreeMap::new()
        }
    }
}

fn write(path: &Path, cells: &BTreeMap<String, String>) -> std::io::Result<()> {
    if let Some(folder) = path.parent() {
        fs::create_dir_all(folder)?;
    }
    let json = serde_json::to_vec(cells).map_err(std::io::Error::other)?;
    let tmp = path.with_extension("json.tmp");
    let mut file = fs::File::create(&tmp)?;
    file.write_all(&json)?;
    // On disk before the rename, so a power cut can't leave an empty file.
    file.sync_all()?;
    drop(file);
    fs::rename(&tmp, path)
}

impl Keep {
    /// Keep `isle` at `path`, and put what is there on it.
    pub fn open(path: PathBuf, isle: &mut Isle) -> Keep {
        let cells = read(&path);
        isle.restore(cells.iter().map(|(cell, block)| (cell.as_str(), block.as_str())));
        Keep { path: Some(path), seen: isle.changes(), written: isle.changes(), due: None }
    }

    /// Every frame: write once the last change has settled. Returns how long
    /// until then, while something waits.
    pub fn tick(&mut self, isle: &Isle, now: Instant) -> Option<Duration> {
        if isle.changes() != self.seen {
            self.seen = isle.changes();
            self.due = Some(now + SETTLE);
        }
        let due = self.due?;
        if now < due {
            return Some(due - now);
        }
        self.flush(isle);
        None
    }

    /// Write what isn't on disk yet. The made-up house never is.
    pub fn flush(&mut self, isle: &Isle) {
        self.due = None;
        let Some(path) = &self.path else { return };
        if isle.changes() == self.written || isle.is_example() {
            return;
        }
        match write(path, &isle.saved()) {
            Ok(()) => self.written = isle.changes(),
            Err(e) => log::error_local(format!("minecraft: saving the island to {}: {e}", path.display())),
        }
    }
}

#[cfg(test)]
mod tests {
    use banada_ui::island::Thing;
    use eframe::egui::{pos2, PointerButton};

    use super::*;

    /// Put one block down somewhere.
    fn build(isle: &mut Isle) {
        let before = isle.changes();
        let nobody: [Thing; 0] = [];
        for y in (200..450).step_by(10) {
            if isle.changes() == before {
                isle.press(PointerButton::Secondary, pos2(450.0, y as f32), &nobody, 0.0, false);
                isle.hold(None, |_| false, &nobody, 0.0, false);
            }
        }
        assert!(isle.changes() > before);
    }

    fn folder(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("banada-house-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        dir
    }

    #[test]
    fn written_once_it_settles_and_read_back() {
        let dir = folder("save");
        let path = dir.join(FILE);
        let mut isle = Isle::default();
        let mut keep = Keep::open(path.clone(), &mut isle);
        isle.build(1.0, 0.0, false);
        let start = Instant::now();
        assert_eq!(keep.tick(&isle, start), None);
        build(&mut isle);
        assert_eq!(keep.tick(&isle, start), Some(SETTLE));
        assert!(!path.exists(), "not at once");
        assert_eq!(keep.tick(&isle, start + SETTLE), None);
        let mut back = Isle::default();
        Keep::open(path.clone(), &mut back);
        assert_eq!(back.saved(), isle.saved());
        // Leaving or closing doesn't wait.
        isle.clear();
        keep.flush(&isle);
        assert_eq!(fs::read_to_string(&path).unwrap(), "{}");
        // The made-up house is never written.
        isle.show_example();
        build(&mut isle);
        keep.flush(&isle);
        assert_eq!(fs::read_to_string(&path).unwrap(), "{}");
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn a_damaged_file_is_an_empty_island() {
        let dir = folder("damaged");
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join(FILE);
        for bad in ["", "{\"1,1,2\":", "[1,2]", "null", "\u{0}\u{0}\u{0}"] {
            fs::write(&path, bad).unwrap();
            let mut isle = Isle::default();
            Keep::open(path.clone(), &mut isle);
            assert!(!isle.has_built(), "{bad:?}");
        }
        // What isn't known is left out, the rest stays.
        fs::write(&path, r#"{"1,1,2":7,"2,2,2":"cheese","40,0,0":"snow","3,3,2":"planks"}"#).unwrap();
        let mut isle = Isle::default();
        Keep::open(path.clone(), &mut isle);
        assert_eq!(isle.saved().into_iter().collect::<Vec<_>>(), [("3,3,2".to_owned(), "planks".to_owned())]);
        let _ = fs::remove_dir_all(dir);
    }
}

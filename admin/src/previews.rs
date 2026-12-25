//! What friends see of a file in Downloads before they fetch it: the first
//! lines of a text, a small picture of a picture. Made at publish, carried in
//! the pack's signed file list.
//!
//! The files are often someone else's, so they are only ever read, within
//! limits: nothing in them is opened or run, and one that can't be read just
//! has no preview.

use std::{
    collections::{BTreeMap, HashMap},
    fs::File,
    io::{BufReader, Cursor, Read},
    path::Path,
    sync::Mutex,
    time::{SystemTime, UNIX_EPOCH},
};

use banada_core::manifest::{FileEntry, Manifest, Preview, Sha256};
use base64::Engine as _;

use crate::scan::ScannedFile;

/// Words of a note that are kept, and its lines.
const NOTE_CHARS: usize = 600;
const NOTE_LINES: usize = 12;
/// A picture file bigger than this, or wider or taller, gets no preview.
const PICTURE_BYTES: u64 = 40 * 1024 * 1024;
const PICTURE_SIDE: u32 = 12_000;
/// The small picture's size at most.
const SMALL: (u32, u32) = (360, 260);
/// How many of each a pack carries, so its file list stays small.
const MOST: usize = 48;

fn extension(path: &str) -> String {
    let name = path.rsplit('/').next().unwrap_or(path);
    name.rsplit_once('.').map(|(_, e)| e.to_ascii_lowercase()).unwrap_or_default()
}

/// The looks of a pack's files, by path.
pub fn of(files: &[ScannedFile]) -> BTreeMap<String, Preview> {
    // Publishing and the Admin's own list both ask: each file is read once.
    static SEEN: Mutex<Option<HashMap<Sha256, Preview>>> = Mutex::new(None);
    let mut out = BTreeMap::new();
    let (mut notes, mut pictures) = (0, 0);
    let mut sorted: Vec<&ScannedFile> = files.iter().collect();
    sorted.sort_by(|a, b| a.entry.path.as_str().cmp(b.entry.path.as_str()));
    for file in sorted {
        let ext = extension(file.entry.path.as_str());
        let text = matches!(ext.as_str(), "txt" | "md" | "log" | "json" | "ini" | "cfg" | "toml" | "yml" | "yaml" | "csv" | "nfo");
        let picture = matches!(ext.as_str(), "png" | "jpg" | "jpeg" | "webp");
        if !(text && notes < MOST || picture && pictures < MOST) {
            continue;
        }
        let known = SEEN.lock().ok().and_then(|s| s.as_ref().and_then(|s| s.get(&file.entry.sha256).cloned()));
        let preview = known.unwrap_or_else(|| {
            let made = Preview {
                note: if text { note(&file.source) } else { None },
                picture: if picture { small(&file.source) } else { None },
            };
            if let Ok(mut seen) = SEEN.lock() {
                seen.get_or_insert_default().insert(file.entry.sha256, made.clone());
            }
            made
        });
        notes += usize::from(preview.note.is_some());
        pictures += usize::from(preview.picture.is_some());
        if preview != Preview::default() {
            out.insert(file.entry.path.as_str().to_owned(), preview);
        }
    }
    out
}

/// The first lines of a plain text file (UTF-8).
fn note(path: &Path) -> Option<String> {
    let mut bytes = Vec::new();
    File::open(path).ok()?.take(4096).read_to_end(&mut bytes).ok()?;
    if bytes.contains(&0) {
        return None;
    }
    let text = match std::str::from_utf8(&bytes) {
        Ok(text) => text,
        // Cut in the middle of a letter by the limit, or not text at all.
        Err(e) if e.error_len().is_none() => std::str::from_utf8(&bytes[..e.valid_up_to()]).ok()?,
        Err(_) => return None,
    };
    let clean: String = text
        .trim_start_matches('\u{feff}')
        .lines()
        .take(NOTE_LINES)
        .collect::<Vec<_>>()
        .join("\n")
        .chars()
        .filter(|c| *c == '\n' || !c.is_control())
        .take(NOTE_CHARS)
        .collect();
    Some(clean.trim_end().to_owned()).filter(|c| !c.is_empty())
}

/// A small JPEG of a picture, as base64.
fn small(path: &Path) -> Option<String> {
    let file = File::open(path).ok()?;
    if file.metadata().ok()?.len() > PICTURE_BYTES {
        return None;
    }
    let mut reader = image::ImageReader::new(BufReader::new(file)).with_guessed_format().ok()?;
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(PICTURE_SIDE);
    limits.max_image_height = Some(PICTURE_SIDE);
    limits.max_alloc = Some(384 * 1024 * 1024);
    reader.limits(limits);
    let full = reader.decode().ok()?;
    let fit = if full.width() > SMALL.0 || full.height() > SMALL.1 { full.thumbnail(SMALL.0, SMALL.1) } else { full };
    // A JPEG has no see-through: it goes on the app's night blue.
    let rgba = fit.to_rgba8();
    let ground = [7u32, 11, 31];
    let flat = image::RgbImage::from_fn(rgba.width(), rgba.height(), |x, y| {
        let p = rgba.get_pixel(x, y).0;
        let a = u32::from(p[3]);
        image::Rgb(std::array::from_fn(|i| ((u32::from(p[i]) * a + ground[i] * (255 - a)) / 255) as u8))
    });
    let mut jpeg = Vec::new();
    image::codecs::jpeg::JpegEncoder::new_with_quality(Cursor::new(&mut jpeg), 78).encode_image(&flat).ok()?;
    Some(base64::engine::general_purpose::STANDARD.encode(jpeg))
}

/// The top file or folder a path is in.
fn top(path: &str) -> &str {
    path.split('/').next().unwrap_or(path)
}

/// When each top file or folder was put up: as before when nothing in it
/// changed, else now. A pack published before dates were kept leaves what
/// hasn't changed without one.
pub fn added(old: Option<&Manifest>, files: &[FileEntry]) -> BTreeMap<String, u64> {
    let now = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs());
    let content = |files: &[FileEntry], name: &str| {
        let mut all: Vec<(String, Sha256)> = files.iter().filter(|f| top(f.path.as_str()) == name).map(|f| (f.path.as_str().to_owned(), f.sha256)).collect();
        all.sort_by(|a, b| a.0.cmp(&b.0));
        all
    };
    let mut out = BTreeMap::new();
    for file in files {
        let name = top(file.path.as_str());
        if out.contains_key(name) {
            continue;
        }
        match old {
            Some(old) if content(&old.files, name) == content(files, name) => {
                if let Some(at) = old.added.get(name) {
                    out.insert(name.to_owned(), *at);
                }
            }
            _ => {
                out.insert(name.to_owned(), now);
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use banada_core::manifest::RelPath;

    fn file(dir: &Path, name: &str, bytes: &[u8]) -> ScannedFile {
        let source = dir.join(name.replace('/', "_"));
        std::fs::write(&source, bytes).unwrap();
        let entry = FileEntry { location: "D".into(), path: RelPath::new(name).unwrap(), sha256: Sha256::of_bytes(bytes), size: bytes.len() as u64, action: Default::default() };
        ScannedFile { entry, source }
    }

    #[test]
    fn notes_and_small_pictures_and_nothing_for_the_rest() {
        let dir = std::env::temp_dir().join(format!("banada-previews-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let mut png = Vec::new();
        image::RgbaImage::from_pixel(900, 500, image::Rgba([200, 40, 40, 255])).write_to(&mut Cursor::new(&mut png), image::ImageFormat::Png).unwrap();
        let long = format!("\u{feff}first\u{7}\n{}", "x\n".repeat(40));
        let files = [
            file(&dir, "Kit/read me.txt", long.as_bytes()),
            file(&dir, "shot.PNG", &png),
            file(&dir, "broken.png", b"not a picture"),
            file(&dir, "binary.txt", b"a\0b"),
            file(&dir, "setup.exe", b"MZ"),
        ];
        let made = of(&files);
        assert_eq!(made.keys().collect::<Vec<_>>(), ["Kit/read me.txt", "shot.PNG"]);
        let note = made["Kit/read me.txt"].note.as_deref().unwrap();
        assert!(note.starts_with("first\nx") && note.lines().count() == NOTE_LINES);
        let jpeg = base64::engine::general_purpose::STANDARD.decode(made["shot.PNG"].picture.as_deref().unwrap()).unwrap();
        let small = image::load_from_memory(&jpeg).unwrap();
        assert_eq!((small.width(), small.height()), (360, 200));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_date_stays_until_the_thing_changes() {
        let entry = |path: &str, bytes: &[u8]| FileEntry { location: "D".into(), path: RelPath::new(path).unwrap(), sha256: Sha256::of_bytes(bytes), size: bytes.len() as u64, action: Default::default() };
        let mut old = Manifest::parse(br#"{"schema_version":3,"id":"t","game_id":"g","name":"T","version":"1.0.0","locations":{"D":{"kind":"downloads"}},"files":[]}"#).unwrap();
        old.files = vec![entry("same", b"1"), entry("Kit/a", b"1"), entry("never dated", b"1")];
        old.added = [("same".to_owned(), 5), ("Kit".to_owned(), 6)].into();
        let new = added(Some(&old), &[entry("same", b"1"), entry("Kit/a", b"2"), entry("never dated", b"1"), entry("new", b"1")]);
        assert_eq!(new["same"], 5);
        assert!(new["Kit"] > 6 && new["new"] > 6);
        assert!(!new.contains_key("never dated"));
    }
}

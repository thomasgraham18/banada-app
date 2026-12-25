//! What stands on the shelves: each file or folder a pack has at its top,
//! with what can be seen of it before fetching it.
//!
//! A preview is made by Banada Admin from a file the owner was given by
//! someone else, so it is not trusted here either: a note is cut to a few
//! hundred characters without control characters, and a picture is only
//! decoded when it is a small JPEG or PNG. Nothing of a file is ever opened
//! or run.

use base64::Engine as _;
use banada_core::manifest::{Manifest, Preview};
use eframe::egui;

use super::tree::{Node, Tree};

/// Most characters and lines of a note that are shown.
const NOTE_CHARS: usize = 800;
const NOTE_LINES: usize = 14;
/// Longest base64 text of a picture that is looked at.
const PICTURE_CHARS: usize = 120_000;
/// Widest and tallest picture decoded.
const PICTURE_SIDE: u32 = 640;

/// A file inside a folder.
pub struct Inside {
    /// Its path below the folder.
    pub name: String,
    /// Its path in the pack.
    pub path: String,
    pub size: u64,
    pub stamp: String,
}

pub struct Thing {
    /// "pack id/path": how history and downloads name it.
    pub key: String,
    pub name: String,
    pub is_folder: bool,
    pub size: u64,
    /// Changes when its contents do.
    pub stamp: String,
    pub inside: Vec<Inside>,
    pub note: Option<String>,
    pub picture: Option<egui::ColorImage>,
    /// When the owner put it up (seconds since 1970), if the list says.
    pub added: Option<u64>,
}

/// The key of a file or folder at `path` in pack `pack`.
pub fn key_of(pack: &str, path: &str) -> String {
    format!("{pack}/{path}")
}

/// FNV-1a: the same on every computer and every version, as history keeps it.
fn stamp<'a>(parts: impl Iterator<Item = &'a str>) -> String {
    let mut hash = 0xcbf2_9ce4_8422_2325u64;
    for part in parts {
        for byte in part.bytes().chain([0]) {
            hash = (hash ^ u64::from(byte)).wrapping_mul(0x100_0000_01b3);
        }
    }
    format!("{hash:016x}")
}

/// The pack's top files and folders.
pub fn things(pack: &str, tree: &Tree, manifest: &Manifest) -> Vec<Thing> {
    tree.root.children.values().map(|node| thing(pack, tree, manifest, node)).collect()
}

fn thing(pack: &str, tree: &Tree, manifest: &Manifest, node: &Node) -> Thing {
    let prefix = format!("{}/", node.path);
    let files: Vec<_> = node
        .file_paths()
        .into_iter()
        .filter_map(|path| tree.files.iter().find(|f| f.path.as_str() == path))
        .collect();
    let said: Vec<(&str, String)> = files.iter().map(|f| (f.path.as_str(), f.sha256.to_hex())).collect();
    let own = stamp(said.iter().flat_map(|(path, sha)| [*path, sha.as_str()]));
    let inside = if node.is_folder() {
        files
            .iter()
            .map(|f| {
                let path = f.path.as_str();
                Inside {
                    name: path.strip_prefix(&prefix).unwrap_or(path).to_owned(),
                    path: path.to_owned(),
                    size: f.size,
                    stamp: stamp([path, f.sha256.to_hex().as_str()].into_iter()),
                }
            })
            .collect()
    } else {
        Vec::new()
    };
    let preview = manifest.previews.get(&node.path).filter(|_| !node.is_folder());
    Thing {
        key: key_of(pack, &node.path),
        name: node.name.clone(),
        is_folder: node.is_folder(),
        size: node.size,
        stamp: own,
        inside,
        note: preview.and_then(note_of),
        picture: preview.and_then(picture_of),
        added: manifest.added.get(&node.name).copied(),
    }
}

fn note_of(preview: &Preview) -> Option<String> {
    let note = preview.note.as_deref()?;
    let clean: String = note
        .chars()
        .take(NOTE_CHARS)
        // Control characters, and the ones that turn text back to front.
        .filter(|c| *c == '\n' || !c.is_control() && !matches!(c, '\u{200b}'..='\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}'))
        .collect();
    let lines: Vec<&str> = clean.lines().take(NOTE_LINES).collect();
    let shown = lines.join("\n").trim_end().to_owned();
    (!shown.is_empty()).then_some(shown)
}

fn picture_of(preview: &Preview) -> Option<egui::ColorImage> {
    let text = preview.picture.as_deref().filter(|t| t.len() <= PICTURE_CHARS)?;
    let bytes = base64::engine::general_purpose::STANDARD.decode(text).ok()?;
    let mut reader = image::ImageReader::new(std::io::Cursor::new(bytes)).with_guessed_format().ok()?;
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(PICTURE_SIDE);
    limits.max_image_height = Some(PICTURE_SIDE);
    limits.max_alloc = Some(8 * 1024 * 1024);
    reader.limits(limits);
    let image = reader.decode().ok()?.to_rgba8();
    let size = [image.width() as usize, image.height() as usize];
    Some(egui::ColorImage::from_rgba_unmultiplied(size, image.as_raw()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_note_is_cut_and_cleaned() {
        let long = format!("a\u{7}b\u{202e}c\n{}", "x\n".repeat(40));
        let shown = note_of(&Preview { note: Some(long), picture: None }).unwrap();
        assert!(shown.starts_with("abc\n"));
        assert_eq!(shown.lines().count(), NOTE_LINES);
    }

    #[test]
    fn a_picture_that_is_no_small_picture_is_not_shown() {
        for bad in ["not base64 !", "aGVsbG8=", &"A".repeat(PICTURE_CHARS + 4)] {
            assert!(picture_of(&Preview { note: None, picture: Some(bad.to_owned()) }).is_none());
        }
        let mut png = Vec::new();
        image::RgbaImage::new(PICTURE_SIDE + 1, 2).write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png).unwrap();
        let wide = base64::engine::general_purpose::STANDARD.encode(png);
        assert!(picture_of(&Preview { note: None, picture: Some(wide) }).is_none());
    }

    #[test]
    fn a_things_stamp_follows_its_contents() {
        assert_eq!(stamp(["a", "b"].into_iter()), stamp(["a", "b"].into_iter()));
        assert_ne!(stamp(["a", "b"].into_iter()), stamp(["a", "c"].into_iter()));
        assert_ne!(stamp(["ab", ""].into_iter()), stamp(["a", "b"].into_iter()));
    }
}

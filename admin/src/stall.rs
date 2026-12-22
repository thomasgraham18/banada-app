//! The owner's own Snow Market things (`banada_core::stall`): adding, changing
//! and taking them off the stall. They live in `site\stall.json` (signed) and
//! `site\stall\<sha256>`, apart from the packs, and the server hands them out
//! only to approved PCs while access control is on.
//!
//! A thing somebody may own is never deleted, and neither is its picture: it
//! is switched off.

use std::{
    fs,
    io::Read,
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

use banada_core::{
    identity::new_install_id,
    manifest::Sha256,
    shells::Shells,
    signed,
    stall::{self, Motion, Pack, Picture, Place, Thing, MAX_PICTURE, MAX_THINGS},
};
use ed25519_dalek::{Signer, SigningKey};

use crate::{publish::write_atomic, AdminError, Result};

/// What the owner types about a thing.
#[derive(Clone, Debug)]
pub struct Words {
    pub name: String,
    pub about: String,
    pub price: Shells,
    /// "YYYY-MM-DD", or nothing: for sale at once.
    pub from: Option<String>,
    /// How it moves and how fast (1 to 3), or nothing: still.
    pub movement: Option<(Motion, u8)>,
}

impl Words {
    /// Write how it moves on `thing`; nothing is left on a still one.
    fn set_movement(&self, thing: &mut Thing) {
        thing.motion = self.movement.map(|(motion, _)| motion.word().to_owned());
        thing.pace = self.movement.map(|(_, pace)| pace);
    }
}

fn invalid(why: impl Into<String>) -> AdminError {
    AdminError::Invalid(why.into())
}

/// The pack on the site as it reads, for showing. `None`: none, or unreadable.
pub fn published(site: &Path) -> Option<Pack> {
    Pack::parse(&fs::read(site.join("stall.json")).ok()?).ok()
}

/// The pack to build on: empty if there is none. One that isn't ours to the
/// last byte is never written over, so nothing on it is lost or signed unseen.
fn current(site: &Path, key: &SigningKey) -> Result<Pack> {
    let path = site.join("stall.json");
    let bytes = match fs::read(&path) {
        Ok(bytes) => bytes,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Pack { issued: 0, things: Vec::new(), left_out: 0 }),
        Err(e) => return Err(AdminError::io(&path, e)),
    };
    let sig_path = site.join("stall.json.sig");
    let sig = fs::read(&sig_path).map_err(|e| AdminError::io(&sig_path, e))?;
    signed::check("the stall", &bytes, &sig, &key.verifying_key())?;
    let pack = Pack::parse(&bytes)?;
    if pack.left_out > 0 {
        return Err(invalid("stall.json has things this Banada Admin can't read, so it isn't changed. Is there a newer Banada Admin?"));
    }
    Ok(pack)
}

/// The site's folder for the pictures. A link there is refused.
fn pictures_dir(site: &Path) -> Result<PathBuf> {
    let dir = site.join("stall");
    if fs::symlink_metadata(&dir).is_ok_and(|m| !m.is_dir()) || fs::read_link(&dir).is_ok() {
        return Err(invalid(format!("{} is a link or a file, not a folder.", dir.display())));
    }
    Ok(dir)
}

/// A picture file the owner picked: read (never more than the limit) and
/// decoded within the limits.
pub fn read_picture(path: &Path) -> Result<(Vec<u8>, Picture)> {
    let info = fs::metadata(path).map_err(|e| AdminError::io(path, e))?;
    if !info.is_file() {
        return Err(invalid("That isn't a picture file."));
    }
    let mut bytes = Vec::new();
    let file = fs::File::open(path).map_err(|e| AdminError::io(path, e))?;
    file.take(MAX_PICTURE + 1).read_to_end(&mut bytes).map_err(|e| AdminError::io(path, e))?;
    let picture = stall::decode(&bytes).map_err(invalid)?;
    Ok((bytes, picture))
}

/// The published picture of `thing`, checked like the app checks it.
pub fn picture(site: &Path, thing: &Thing) -> Option<Picture> {
    let path = site.join("stall").join(thing.sha256.to_hex());
    let mut bytes = Vec::new();
    fs::File::open(path).ok()?.take(MAX_PICTURE + 1).read_to_end(&mut bytes).ok()?;
    stall::picture_of(thing, &bytes).ok()
}

/// An id from the name and a random tail.
fn new_id(name: &str) -> String {
    let mut slug = String::new();
    for c in name.chars().map(|c| c.to_ascii_lowercase()) {
        if c.is_ascii_lowercase() || c.is_ascii_digit() {
            slug.push(c);
        } else if !slug.is_empty() && !slug.ends_with('-') {
            slug.push('-');
        }
    }
    slug.truncate(30);
    let slug = slug.trim_end_matches('-');
    let slug = if slug.is_empty() { "thing" } else { slug };
    format!("{slug}-{}", &new_install_id()[..8])
}

/// Sign `pack` and put it on the site: the signature first, then the list, as
/// the music pack does. Its pictures are there already.
fn write(site: &Path, mut pack: Pack, key: &SigningKey) -> Result<Pack> {
    let now = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs());
    // Always newer than the one before, or apps would refuse it.
    pack.issued = now.max(pack.issued + 1);
    let bytes = pack.to_bytes();
    let sig = banada_core::update::to_hex(&key.sign(&bytes).to_bytes());
    write_atomic(&site.join("stall.json.sig"), format!("{sig}\n").as_bytes())?;
    write_atomic(&site.join("stall.json"), &bytes)?;
    Ok(pack)
}

/// Put a new thing on the stall. `picture` is the PNG's bytes.
pub fn add(site: &Path, words: &Words, place: Place, picture: &[u8], key: &SigningKey) -> Result<Thing> {
    let mut pack = current(site, key)?;
    if pack.things.len() >= MAX_THINGS {
        return Err(invalid(format!("The stall is full: {MAX_THINGS} things.")));
    }
    let decoded = stall::decode(picture).map_err(invalid)?;
    let id = std::iter::repeat_with(|| new_id(&words.name)).find(|id| pack.thing(id).is_none()).unwrap_or_default();
    let mut thing = Thing {
        id,
        name: words.name.trim().to_owned(),
        about: words.about.trim().to_owned(),
        price: words.price,
        from: words.from.clone(),
        off: false,
        kind: place.word().to_owned(),
        motion: None,
        pace: None,
        // At most 512 each.
        w: decoded.width as u16,
        h: decoded.height as u16,
        size: picture.len() as u64,
        sha256: Sha256::of_bytes(picture),
    };
    words.set_movement(&mut thing);
    thing.check().map_err(|why| invalid(sentence(why)))?;
    let dir = pictures_dir(site)?;
    fs::create_dir_all(&dir).map_err(|e| AdminError::io(&dir, e))?;
    write_atomic(&dir.join(thing.sha256.to_hex()), picture)?;
    pack.things.push(thing.clone());
    write(site, pack, key)?;
    Ok(thing)
}

/// "the name has to be…" as a sentence.
fn sentence(why: &str) -> String {
    let mut chars = why.chars();
    let first = chars.next().map(|c| c.to_uppercase().to_string()).unwrap_or_default();
    format!("{first}{}.", chars.as_str())
}

fn change(site: &Path, id: &str, key: &SigningKey, what: impl FnOnce(&mut Thing)) -> Result<Thing> {
    let mut pack = current(site, key)?;
    let thing = pack.things.iter_mut().find(|t| t.id == id).ok_or_else(|| invalid("That thing isn't on the stall."))?;
    what(thing);
    thing.check().map_err(|why| invalid(sentence(why)))?;
    let thing = thing.clone();
    write(site, pack, key)?;
    Ok(thing)
}

/// Change a thing's words, price and movement. Its id and picture stay.
pub fn edit(site: &Path, id: &str, words: &Words, key: &SigningKey) -> Result<Thing> {
    change(site, id, key, |t| {
        t.name = words.name.trim().to_owned();
        t.about = words.about.trim().to_owned();
        t.price = words.price;
        t.from.clone_from(&words.from);
        words.set_movement(t);
    })
}

/// Take a thing off the stall (owners keep it), or put it back.
pub fn set_off(site: &Path, id: &str, off: bool, key: &SigningKey) -> Result<Thing> {
    change(site, id, key, |t| t.off = off)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn png(side: u32, shade: u8) -> Vec<u8> {
        let mut out = Vec::new();
        let mut encoder = png::Encoder::new(&mut out, side, side);
        encoder.set_color(png::ColorType::Rgba);
        let mut writer = encoder.write_header().unwrap();
        writer.write_image_data(&vec![shade; (side * side * 4) as usize]).unwrap();
        writer.finish().unwrap();
        out
    }

    fn words(name: &str) -> Words {
        Words { name: name.into(), about: "A line.".into(), price: 900u32.into(), from: None, movement: None }
    }

    #[test]
    fn things_are_published_signed_changed_switched_off_and_never_deleted() {
        let root = std::env::temp_dir().join(format!("banada-stall-publish-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let site = root.join("site");
        fs::create_dir_all(&site).unwrap();
        let key = SigningKey::from_bytes(&[9; 32]);
        let signed_by_us = |site: &Path| {
            let bytes = fs::read(site.join("stall.json")).unwrap();
            let sig = fs::read(site.join("stall.json.sig")).unwrap();
            signed::check("stall", &bytes, &sig, &key.verifying_key()).unwrap();
        };
        assert!(add(&site, &words("Moon"), Place::Sky, b"not a picture", &key).is_err());
        assert!(add(&site, &words("a\u{202e}b"), Place::Sky, &png(8, 1), &key).is_err());
        assert!(published(&site).is_none(), "nothing was written");

        let moon = add(&site, &words("  Paper Moon!  "), Place::Sky, &png(8, 1), &key).unwrap();
        assert!(moon.id.starts_with("paper-moon-") && stall::is_id(&moon.id) && moon.name == "Paper Moon!", "{}", moon.id);
        let moving = Words { movement: Some((Motion::Sway, 3)), ..words("\u{1F427}") };
        let other = add(&site, &moving, Place::Ground, &png(9, 2), &key).unwrap();
        assert!(other.id.starts_with("thing-"));
        assert_eq!((moon.movement(), other.movement()), (None, Some((Motion::Sway, 3))));
        signed_by_us(&site);
        let first = published(&site).unwrap();
        assert_eq!((first.things.len(), picture(&site, &moon).unwrap().width), (2, 8));

        let mut changed = words("Moon");
        (changed.price, changed.from) = (Shells::pow10(12), Some("2027-02-01".into()));
        let edited = edit(&site, &moon.id, &changed, &key).unwrap();
        assert_eq!((edited.id, edited.sha256, edited.price), (moon.id.clone(), moon.sha256, Shells::pow10(12)));
        let second = published(&site).unwrap();
        assert!(second.issued > first.issued, "each one newer, however quick");
        assert_eq!(second.thing(&other.id), Some(&other), "a change to one leaves the others moving");
        let mut moving = words("Moon");
        for movement in [Some((Motion::Drift, 1)), Some((Motion::Glow, 2)), None] {
            moving.movement = movement;
            assert_eq!(edit(&site, &moon.id, &moving, &key).unwrap().movement(), movement);
            assert_eq!(published(&site).unwrap().thing(&moon.id).unwrap().movement(), movement);
        }
        changed.from = Some("tomorrow".into());
        assert!(edit(&site, &moon.id, &changed, &key).is_err());
        assert!(edit(&site, "no-such-thing", &words("x"), &key).is_err());

        assert_eq!(set_off(&site, &other.id, true, &key).unwrap().movement(), Some((Motion::Sway, 3)));
        assert!(set_off(&site, &moon.id, true, &key).unwrap().off);
        let third = published(&site).unwrap();
        assert!(third.thing(&moon.id).unwrap().off && third.things.len() == 2);
        assert!(site.join("stall").join(moon.sha256.to_hex()).is_file(), "owners keep it");
        signed_by_us(&site);
        assert!(!set_off(&site, &moon.id, false, &key).unwrap().off);

        // A list changed by someone else is neither signed nor written over.
        let text = fs::read_to_string(site.join("stall.json")).unwrap().replace("Moon", "Mine");
        fs::write(site.join("stall.json"), &text).unwrap();
        assert!(set_off(&site, &moon.id, true, &key).is_err());
        assert_eq!(fs::read_to_string(site.join("stall.json")).unwrap(), text);
        fs::remove_dir_all(root).unwrap();
    }
}

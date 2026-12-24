//! The owner's own Snow Market things (`banada_core::stall`), kept in the
//! data folder and fetched at start and then hourly, on a thread of its own.
//! The site gives them only to approved PCs; anyone else, an older site or no
//! connection just means no change. Nothing is shown about it.
//!
//! The folder is the player's and could be changed, so the signature is
//! checked on every read, and every picture's size and hash. The only file
//! names are ours and hashes.

use std::{
    fs,
    io::Read,
    path::{Path, PathBuf},
    sync::{
        atomic::AtomicBool,
        mpsc::{self, Receiver, TryRecvError},
        Arc,
    },
    time::{Duration, Instant},
};

use super::log;
use banada_core::{
    error::{Error, Result},
    fetch::{self, Want},
    net::Server,
    signed::{self, VerifyingKey},
    stall::{self, Pack, Picture, Thing, MAX_PICTURE},
};

/// The list as last got: its signature on the first line, then its bytes, in
/// one file so the two never part.
const LIST: &str = "stall.signed";
/// Far more than 200 things take.
const MAX_LIST: u64 = 1024 * 1024;
const AGAIN: Duration = Duration::from_secs(60 * 60);
/// Pictures are kept no larger than this.
const SIDE: u32 = 256;

#[derive(Clone)]
pub struct Entry {
    pub thing: Thing,
    /// Checked, without its empty space. `None`: not here, so not drawn.
    pub picture: Option<Arc<Picture>>,
}

/// What this PC knows of the stall.
#[derive(Clone, Default)]
pub struct Shelf {
    pub entries: Vec<Entry>,
}

impl Shelf {
    pub fn entry(&self, id: &str) -> Option<&Entry> {
        self.entries.iter().find(|e| e.thing.id == id)
    }
}

/// At most `most` bytes of the file, and no more read than that.
fn read(path: &Path, most: u64) -> Option<Vec<u8>> {
    let mut bytes = Vec::new();
    fs::File::open(path)
        .ok()?
        .take(most + 1)
        .read_to_end(&mut bytes)
        .ok()?;
    (bytes.len() as u64 <= most).then_some(bytes)
}

fn picture_path(folder: &Path, thing: &Thing) -> PathBuf {
    folder.join(format!("{}.png", thing.sha256.to_hex()))
}

/// The list kept in `folder`, if its signature holds.
fn held(folder: &Path, key: &VerifyingKey) -> Option<Pack> {
    let bytes = read(&folder.join(LIST), MAX_LIST)?;
    let cut = bytes.iter().position(|b| *b == b'\n')?;
    let (sig, list) = (&bytes[..cut], &bytes[cut + 1..]);
    signed::check("the stall", list, sig, key).ok()?;
    Pack::parse(list).ok()
}

/// The list and its pictures as kept on this PC, all checked again.
pub fn load(folder: &Path, key: &VerifyingKey) -> Shelf {
    let things = held(folder, key).map(|p| p.things).unwrap_or_default();
    let entries = things
        .into_iter()
        .map(|thing| {
            let picture = read(&picture_path(folder, &thing), MAX_PICTURE)
                .and_then(|bytes| stall::picture_of(&thing, &bytes).ok())
                .map(|p| Arc::new(p.trimmed().shrunk(SIDE)));
            Entry { thing, picture }
        })
        .collect();
    Shelf { entries }
}

/// Is this a picture file of ours (a hash, with `.png`, maybe half fetched)?
fn is_picture_name(name: &str) -> bool {
    let hash = name
        .strip_suffix(".part")
        .unwrap_or(name)
        .strip_suffix(".png");
    hash.is_some_and(|h| h.len() == 64 && h.bytes().all(|b| b.is_ascii_hexdigit()))
}

/// Make `folder` match the site's stall. True if anything changed.
pub fn sync(server: &Server, folder: &Path, key: &VerifyingKey) -> Result<bool> {
    let (pack, bytes, sig) = server.fetch_stall()?;
    let had = held(folder, key);
    if had.as_ref().is_some_and(|h| pack.issued < h.issued) {
        return Err(Error::ContentRejected(
            "the stall is older than the one this PC has".into(),
        ));
    }
    fs::create_dir_all(folder).map_err(|e| Error::io(folder, e))?;
    let cancel = AtomicBool::new(false);
    let (mut changed, mut failed) = (had.as_ref() != Some(&pack), None);
    for thing in &pack.things {
        let dest = picture_path(folder, thing);
        let want = Want {
            sha256: &thing.sha256,
            size: thing.size,
            what: "a stall picture",
        };
        if dest.is_file() && fetch::check(&dest, want, &cancel).is_ok() {
            continue;
        }
        // Checked against the signed size and SHA-256 before it takes its
        // place; more bytes than that stop the download.
        let part = fetch::part_path(&dest);
        let got = fetch::download_blob(&server.stall_files(), want, &part, &cancel, &mut |_| {})
            .and_then(|()| fs::rename(&part, &dest).map_err(|e| Error::io(&dest, e)));
        match got {
            Ok(()) => changed = true,
            // Offline or shut out: the rest would fail too.
            Err(e @ (Error::Network { .. } | Error::NotApproved)) => {
                failed = Some(e);
                break;
            }
            Err(e) => failed = Some(e),
        }
    }
    let text = [
        String::from_utf8_lossy(&sig).trim().as_bytes(),
        b"\n",
        &bytes,
    ]
    .concat();
    let tmp = folder.join(format!("{LIST}.tmp"));
    fs::write(&tmp, text)
        .and_then(|()| fs::rename(&tmp, folder.join(LIST)))
        .map_err(|e| Error::io(&tmp, e))?;
    // Pictures no list names any more (the owner never removes a thing, so
    // this is for a list that was started over).
    for entry in fs::read_dir(folder).into_iter().flatten().flatten() {
        let Ok(name) = entry.file_name().into_string() else {
            continue;
        };
        let named = pack
            .things
            .iter()
            .any(|t| name.starts_with(&t.sha256.to_hex()));
        if is_picture_name(&name) && !named {
            let _ = fs::remove_file(entry.path());
        }
    }
    match failed {
        Some(e) => Err(e),
        None => Ok(changed),
    }
}

/// Keeps the shelf up to date for the shell.
#[derive(Default)]
pub struct Stall {
    /// `None`: nothing is kept, so nothing is fetched.
    folder: Option<PathBuf>,
    shelf: Arc<Shelf>,
    news: Option<Receiver<Arc<Shelf>>>,
    asked: Option<Instant>,
}

impl Stall {
    pub fn with_data(data_dir: Option<&Path>) -> Self {
        Stall {
            folder: data_dir.map(|d| d.join("stall")),
            ..Stall::default()
        }
    }

    pub fn shelf(&self) -> Arc<Shelf> {
        self.shelf.clone()
    }

    /// Every frame, on any page and in the tray. Returns when to be asked again.
    pub fn poll(&mut self, repaint: impl Fn() + Send + 'static) -> Option<Duration> {
        if let Some(news) = &self.news {
            loop {
                match news.try_recv() {
                    Ok(shelf) => self.shelf = shelf,
                    Err(TryRecvError::Empty) => break,
                    Err(TryRecvError::Disconnected) => {
                        self.news = None;
                        break;
                    }
                }
            }
        }
        let folder = self.folder.clone().filter(|_| !cfg!(test))?;
        let waited = self.asked.map(|at| at.elapsed());
        if let Some(wait) = waited
            .and_then(|w| AGAIN.checked_sub(w))
            .filter(|w| !w.is_zero())
        {
            return Some(wait);
        }
        if self.news.is_none() {
            let first = self.asked.is_none();
            self.asked = Some(Instant::now());
            let (tx, rx) = mpsc::channel();
            self.news = Some(rx);
            let _ = std::thread::Builder::new()
                .name("snow-stall".into())
                .spawn(move || {
                    run(&folder, first, |shelf| {
                        let _ = tx.send(Arc::new(shelf));
                        repaint();
                    })
                });
        }
        Some(AGAIN)
    }
}

/// One look: what is kept (at start), then what the site has.
fn run(folder: &Path, first: bool, tell: impl Fn(Shelf)) {
    let Ok(key) = super::content_key() else {
        return;
    };
    if first {
        tell(load(folder, &key));
    }
    match super::server().and_then(|server| sync(&server, folder, &key)) {
        Ok(false) => {}
        Ok(true) => {
            log::info("the Snow Market: new things on the stall");
            tell(load(folder, &key));
        }
        Err(e) => {
            // No stall, not let in or offline is the usual thing, every hour:
            // only what is wrong with what arrived is worth a line.
            if !matches!(e, Error::Network { .. } | Error::NotApproved) {
                log::info(format!("the Snow Market's stall: {e}"));
            }
            // Some of it may have arrived.
            tell(load(folder, &key));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use banada_admin::{access::Access, server, stall as site_stall, usage};
    use banada_core::{identity::ClientId, stall::Place};
    use ed25519_dalek::SigningKey;

    fn png(shade: u8) -> Vec<u8> {
        let mut out = Vec::new();
        let mut encoder = png::Encoder::new(&mut out, 8, 8);
        encoder.set_color(png::ColorType::Rgba);
        let mut writer = encoder.write_header().unwrap();
        writer.write_image_data(&[shade; 256]).unwrap();
        writer.finish().unwrap();
        out
    }

    #[test]
    fn it_is_fetched_kept_checked_again_and_never_goes_back() {
        let root = std::env::temp_dir().join(format!("banada-stall-app-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let (site, folder) = (root.join("site"), root.join("data"));
        fs::create_dir_all(&site).unwrap();
        let key = SigningKey::from_bytes(&[3; 32]);
        let public = key.verifying_key();
        let words = site_stall::Words {
            name: "Moon".into(),
            about: String::new(),
            price: 5u32.into(),
            from: None,
            movement: None,
        };
        let thing = site_stall::add(&site, &words, Place::Sky, &png(200), &key).unwrap();
        let mut access = Access {
            on: true,
            ..Access::default()
        };
        access.set_approved(&"a".repeat(32), true).unwrap();
        access.save(&usage::dir_for_site(&site)).unwrap();
        let mut opts = server::ServerOptions::with_inbox(site.clone());
        opts.addr = "127.0.0.1:0".parse().unwrap();
        let running = server::start(opts, std::sync::Arc::new(|_| {})).unwrap();
        let id = ClientId {
            install_id: "a".repeat(32),
            version: "1.0.0".into(),
            usage: false,
        };
        let app = Server::new(&format!("http://{}", running.local_addr()))
            .unwrap()
            .identified(&id)
            .unwrap()
            .verified(public);

        assert!(load(&folder, &public).entries.is_empty());
        assert!(sync(&app, &folder, &public).unwrap());
        assert!(!sync(&app, &folder, &public).unwrap(), "nothing new");
        let shelf = load(&folder, &public);
        assert!(shelf.entry(&thing.id).unwrap().picture.is_some());

        let old = [
            fs::read(site.join("stall.json")).unwrap(),
            fs::read(site.join("stall.json.sig")).unwrap(),
        ];
        site_stall::set_off(&site, &thing.id, true, &key).unwrap();
        assert!(sync(&app, &folder, &public).unwrap());
        // The one from before, validly signed, put back: refused.
        fs::write(site.join("stall.json"), &old[0]).unwrap();
        fs::write(site.join("stall.json.sig"), &old[1]).unwrap();
        assert!(sync(&app, &folder, &public).is_err());
        assert!(load(&folder, &public).entry(&thing.id).unwrap().thing.off);

        // A changed picture isn't drawn, and is fetched again.
        let kept = picture_path(&folder, &thing);
        fs::write(&kept, png(9)).unwrap();
        assert!(load(&folder, &public)
            .entry(&thing.id)
            .unwrap()
            .picture
            .is_none());
        fs::remove_file(site.join("stall.json")).unwrap();
        fs::remove_file(site.join("stall.json.sig")).unwrap();
        assert!(
            sync(&app, &folder, &public).is_err(),
            "no stall on the site"
        );
        assert!(
            load(&folder, &public).entry(&thing.id).is_some(),
            "what was kept stays"
        );

        // A changed list, or another key: nothing.
        let other = SigningKey::from_bytes(&[4; 32]).verifying_key();
        assert!(load(&folder, &other).entries.is_empty());
        let text = fs::read_to_string(folder.join(LIST))
            .unwrap()
            .replace("Moon", "Mine");
        fs::write(folder.join(LIST), text).unwrap();
        assert!(load(&folder, &public).entries.is_empty());
        running.stop();
        fs::remove_dir_all(root).unwrap();
    }
}

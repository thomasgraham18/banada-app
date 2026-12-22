//! Downloading one blob to a file, resumably, and checking it.
//!
//! The bytes go to `<name>.part`. If that file is already there (an earlier
//! try was cut off) the download asks the source for the rest only; a
//! source that can't do that sends everything again and the part file
//! starts over. Whatever happened on the way, the finished file's size and
//! SHA-256 are always checked against what the manifest promised before
//! anyone uses it.

use std::{
    fs::{self, File, OpenOptions},
    io::{Read, Write},
    path::{Path, PathBuf},
    sync::atomic::{AtomicBool, Ordering},
    time::{Duration, Instant},
};

use crate::{
    error::{Error, Result},
    manifest::Sha256,
};

/// Where blob bytes come from. The real one is `net::Server`; tests use a
/// folder.
pub trait BlobSource {
    /// The whole blob.
    fn open(&self, sha256: &Sha256) -> Result<Box<dyn Read + '_>>;

    /// The blob from byte `offset` on, if the source can do that. Returns
    /// the reader and the offset it really starts at: `offset`, or 0 when
    /// the source sent the whole blob instead.
    fn open_from(&self, sha256: &Sha256, offset: u64) -> Result<(Box<dyn Read + '_>, u64)> {
        let _ = offset;
        Ok((self.open(sha256)?, 0))
    }
}

/// Reads blobs from a local folder laid out like the server's `/blobs`.
pub struct DirBlobSource(pub PathBuf);

impl BlobSource for DirBlobSource {
    fn open(&self, sha256: &Sha256) -> Result<Box<dyn Read + '_>> {
        Ok(self.open_from(sha256, 0)?.0)
    }

    fn open_from(&self, sha256: &Sha256, offset: u64) -> Result<(Box<dyn Read + '_>, u64)> {
        use std::io::{Seek, SeekFrom};
        let path = self.0.join(sha256.prefix()).join(sha256.to_hex());
        let mut file = File::open(&path).map_err(|e| Error::io(&path, e))?;
        file.seek(SeekFrom::Start(offset)).map_err(|e| Error::io(&path, e))?;
        Ok((Box::new(file), offset))
    }
}

/// One blob to fetch.
#[derive(Clone, Copy, Debug)]
pub struct Want<'a> {
    pub sha256: &'a Sha256,
    pub size: u64,
    /// What to call it in errors (the pack-relative path).
    pub what: &'a str,
}

/// How many times in a row a download that broke off is tried again
/// (resuming each time) before the error is passed on. A try that got
/// further than the one before resets the count, so a big file on a slow
/// line keeps going as long as it makes progress.
pub const RETRIES: u32 = 2;

/// Pause before each retry (times the retry number), so a short drop in
/// the connection doesn't use up every retry at once.
const RETRY_WAIT: Duration = if cfg!(test) { Duration::ZERO } else { Duration::from_secs(2) };

/// Nothing arriving for this long, or a file taking this long, is worth a
/// line in the log.
const STALL: Duration = Duration::from_secs(10);
const LONG: Duration = Duration::from_secs(60);

/// The part file for `dest`: `<dest>.part`.
pub fn part_path(dest: &Path) -> PathBuf {
    let mut name = dest.as_os_str().to_owned();
    name.push(".part");
    PathBuf::from(name)
}

/// Download `want` into `part`, resuming whatever is already in it, then
/// check its size and SHA-256. On success `part` holds exactly the blob
/// (the caller renames it into place). On a network error or cancel the
/// part file is left for a later resume; the caller deletes it if it
/// won't come back. A file that fails the check is deleted.
///
/// `on_bytes` is told how many bytes of this blob are on disk so far
/// (including any resumed ones), after every chunk.
pub fn download_blob(
    source: &dyn BlobSource,
    want: Want,
    part: &Path,
    cancel: &AtomicBool,
    on_bytes: &mut dyn FnMut(u64),
) -> Result<()> {
    let mut tries = 0;
    // A part that fails the check after a resume may hold stale bytes from
    // some older try; it gets one fresh start before the failure counts.
    let mut fresh_start_left = true;
    loop {
        let before = part_len(part);
        match fetch_once(source, want, part, cancel, on_bytes) {
            Ok(resumed) => match check(part, want, cancel) {
                Ok(()) => return Ok(()),
                // Stopped while checking: keep the part, like any cancel.
                Err(Error::Cancelled) => return Err(Error::Cancelled),
                Err(e) => {
                    remove(part);
                    if resumed && fresh_start_left {
                        fresh_start_left = false;
                        continue;
                    }
                    return Err(e);
                }
            },
            Err(e @ Error::Network { .. }) if !cancel.load(Ordering::Relaxed) => {
                if part_len(part) > before {
                    tries = 0;
                }
                if tries >= RETRIES {
                    return Err(e);
                }
                tries += 1;
                crate::trace::note(format!(
                    "download {} broke off at {} of {} bytes, try {tries} of {RETRIES}: {e}",
                    want.what,
                    part_len(part).unwrap_or(0),
                    want.size
                ));
                wait(RETRY_WAIT * tries, cancel)?;
            }
            Err(e) => return Err(e),
        }
    }
}

fn part_len(part: &Path) -> Option<u64> {
    fs::metadata(part).ok().map(|m| m.len())
}

/// Sleep for `time`, waking early (as `Cancelled`) if `cancel` is set.
fn wait(time: Duration, cancel: &AtomicBool) -> Result<()> {
    let step = Duration::from_millis(100);
    let mut left = time;
    while !left.is_zero() {
        if cancel.load(Ordering::Relaxed) {
            return Err(Error::Cancelled);
        }
        let nap = left.min(step);
        std::thread::sleep(nap);
        left -= nap;
    }
    Ok(())
}

fn remove(part: &Path) {
    let _ = fs::remove_file(part);
}

/// One request: append to the part file or start it over. Returns whether
/// it resumed (kept bytes from before).
fn fetch_once(
    source: &dyn BlobSource,
    want: Want,
    part: &Path,
    cancel: &AtomicBool,
    on_bytes: &mut dyn FnMut(u64),
) -> Result<bool> {
    if cancel.load(Ordering::Relaxed) {
        return Err(Error::Cancelled);
    }
    let existing = part_len(part);
    if existing == Some(want.size) {
        // Everything is here already (the check decides if it's right).
        on_bytes(want.size);
        return Ok(want.size > 0);
    }
    // No part file yet is the same as an empty one, except that an empty
    // blob still needs its (empty) file created below.
    let have = existing.unwrap_or(0);
    let (mut reader, start) = if have > 0 && have < want.size {
        source.open_from(want.sha256, have)?
    } else {
        // Nothing yet, or more than the blob's size: begin again.
        (source.open(want.sha256)?, 0)
    };
    if have > 0 && start == 0 {
        crate::trace::note(format!("download {} starts again from zero (had {have} of {} bytes)", want.what, want.size));
    }
    let mut out = if start > 0 {
        OpenOptions::new().append(true).open(part)
    } else {
        File::create(part)
    }
    .map_err(|e| Error::io(part, e))?;
    let mut got = start;
    on_bytes(got);
    let mut buf = vec![0u8; 64 * 1024];
    let began = Instant::now();
    let mut last = began;
    loop {
        if cancel.load(Ordering::Relaxed) {
            return Err(Error::Cancelled);
        }
        let n = reader.read(&mut buf).map_err(|e| Error::Network {
            url: want.what.to_owned(),
            message: e.to_string(),
        })?;
        if last.elapsed() >= STALL {
            crate::trace::note(format!("download {} stalled for {} at {got} of {} bytes", want.what, crate::trace::secs(last.elapsed()), want.size));
        }
        last = Instant::now();
        if n == 0 {
            break;
        }
        got += n as u64;
        // Stop early if the source sends more than the manifest promised.
        if got > want.size {
            drop(out);
            remove(part);
            return Err(Error::SizeMismatch {
                what: want.what.to_owned(),
                expected: want.size,
                actual: got,
            });
        }
        out.write_all(&buf[..n]).map_err(|e| Error::io(part, e))?;
        on_bytes(got);
    }
    out.flush().map_err(|e| Error::io(part, e))?;
    if got < want.size {
        // The connection ended early: keep what we have and try again.
        return Err(Error::Network {
            url: want.what.to_owned(),
            message: format!("the download stopped after {got} of {} bytes", want.size),
        });
    }
    if began.elapsed() >= LONG {
        crate::trace::note(format!("download {}: {} bytes took {}", want.what, got - start, crate::trace::secs(began.elapsed())));
    }
    Ok(start > 0)
}

/// The file's size and SHA-256 match what was promised. Reading a big
/// file takes a while, so `cancel` is checked as it goes.
pub fn check(path: &Path, want: Want, cancel: &AtomicBool) -> Result<()> {
    let len = fs::metadata(path).map_err(|e| Error::io(path, e))?.len();
    if len != want.size {
        return Err(Error::SizeMismatch {
            what: want.what.to_owned(),
            expected: want.size,
            actual: len,
        });
    }
    let actual = hash_cancellable(path, cancel)?;
    if actual != *want.sha256 {
        return Err(Error::HashMismatch {
            what: want.what.to_owned(),
            expected: want.sha256.to_hex(),
            actual: actual.to_hex(),
        });
    }
    Ok(())
}

fn hash_cancellable(path: &Path, cancel: &AtomicBool) -> Result<Sha256> {
    use sha2::Digest;
    let mut file = File::open(path).map_err(|e| Error::io(path, e))?;
    let mut hasher = sha2::Sha256::new();
    let mut buf = vec![0u8; 256 * 1024];
    loop {
        if cancel.load(Ordering::Relaxed) {
            return Err(Error::Cancelled);
        }
        let n = file.read(&mut buf).map_err(|e| Error::io(path, e))?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    Ok(Sha256::from_bytes(hasher.finalize().into()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        cell::RefCell,
        io::{self, Cursor},
        sync::atomic::AtomicBool,
    };

    fn body() -> Vec<u8> {
        (0..200_000u32).map(|i| (i % 253) as u8).collect()
    }

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("banada-fetch-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    /// A reader that hands out `limit` bytes and then fails like a dropped
    /// connection.
    struct Breaks {
        inner: Cursor<Vec<u8>>,
        limit: usize,
    }

    impl Read for Breaks {
        fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
            if self.limit == 0 {
                return Err(io::Error::new(io::ErrorKind::ConnectionReset, "connection reset"));
            }
            let n = buf.len().min(self.limit);
            let n = self.inner.read(&mut buf[..n])?;
            self.limit -= n;
            Ok(n)
        }
    }

    /// A pretend server. `cuts` are how many bytes each request delivers
    /// before the connection breaks (`None` = the whole rest). Records the
    /// offset each request asked for.
    struct Fake {
        bytes: Vec<u8>,
        ranges: bool,
        cuts: RefCell<Vec<Option<usize>>>,
        asked: RefCell<Vec<u64>>,
    }

    impl Fake {
        fn new(bytes: Vec<u8>, ranges: bool, cuts: Vec<Option<usize>>) -> Self {
            Fake { bytes, ranges, cuts: RefCell::new(cuts), asked: RefCell::new(Vec::new()) }
        }
    }

    impl BlobSource for Fake {
        fn open(&self, sha256: &Sha256) -> Result<Box<dyn Read + '_>> {
            Ok(self.open_from(sha256, 0)?.0)
        }

        fn open_from(&self, _: &Sha256, offset: u64) -> Result<(Box<dyn Read + '_>, u64)> {
            self.asked.borrow_mut().push(offset);
            let start = if self.ranges { offset } else { 0 };
            let rest = self.bytes[start as usize..].to_vec();
            let cut = {
                let mut cuts = self.cuts.borrow_mut();
                if cuts.is_empty() { None } else { cuts.remove(0) }
            };
            let limit = cut.unwrap_or(usize::MAX);
            Ok((Box::new(Breaks { inner: Cursor::new(rest), limit }), start))
        }
    }

    fn run(source: &dyn BlobSource, bytes: &[u8], part: &Path) -> (Result<()>, Vec<u64>) {
        let hash = Sha256::of_bytes(bytes);
        let want = Want { sha256: &hash, size: bytes.len() as u64, what: "pack/file.bin" };
        let mut seen = Vec::new();
        let result = download_blob(source, want, part, &AtomicBool::new(false), &mut |n| seen.push(n));
        (result, seen)
    }

    #[test]
    fn downloads_and_checks_a_blob() {
        let dir = scratch("plain");
        let bytes = body();
        let part = part_path(&dir.join("file.bin"));
        assert!(part.ends_with("file.bin.part"));
        let fake = Fake::new(bytes.clone(), true, vec![]);
        let (result, seen) = run(&fake, &bytes, &part);
        result.unwrap();
        assert_eq!(fs::read(&part).unwrap(), bytes);
        assert_eq!(*seen.last().unwrap(), bytes.len() as u64);
        assert_eq!(*fake.asked.borrow(), [0]);
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn an_interrupted_transfer_resumes_where_it_stopped() {
        let dir = scratch("resume");
        let bytes = body();
        let part = dir.join("file.bin.part");
        // The first connection drops after 70 000 bytes, the second after
        // another 50 000; the third finishes.
        let fake = Fake::new(bytes.clone(), true, vec![Some(70_000), Some(50_000), None]);
        let (result, seen) = run(&fake, &bytes, &part);
        result.unwrap();
        assert_eq!(*fake.asked.borrow(), [0, 70_000, 120_000]);
        assert_eq!(fs::read(&part).unwrap(), bytes);
        // Progress never goes backwards across the resumes.
        assert!(seen.windows(2).all(|w| w[0] <= w[1]), "{seen:?}");
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_part_from_an_earlier_run_is_continued() {
        let dir = scratch("earlier");
        let bytes = body();
        let part = dir.join("file.bin.part");
        fs::write(&part, &bytes[..12_345]).unwrap();
        let fake = Fake::new(bytes.clone(), true, vec![]);
        let (result, seen) = run(&fake, &bytes, &part);
        result.unwrap();
        assert_eq!(*fake.asked.borrow(), [12_345]);
        assert_eq!(seen[0], 12_345);
        assert_eq!(fs::read(&part).unwrap(), bytes);
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_source_without_ranges_starts_the_part_over() {
        let dir = scratch("noranges");
        let bytes = body();
        let part = dir.join("file.bin.part");
        fs::write(&part, &bytes[..5_000]).unwrap();
        let fake = Fake::new(bytes.clone(), false, vec![]);
        let (result, _) = run(&fake, &bytes, &part);
        result.unwrap();
        assert_eq!(fs::read(&part).unwrap(), bytes);
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_stale_part_gets_one_fresh_start() {
        let dir = scratch("stale");
        let bytes = body();
        let part = dir.join("file.bin.part");
        // Bytes from some other file: resuming would build a wrong blob.
        fs::write(&part, vec![7u8; 1_000]).unwrap();
        let fake = Fake::new(bytes.clone(), true, vec![]);
        let (result, _) = run(&fake, &bytes, &part);
        result.unwrap();
        assert_eq!(*fake.asked.borrow(), [1_000, 0]);
        assert_eq!(fs::read(&part).unwrap(), bytes);
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn wrong_content_is_refused_and_removed() {
        let dir = scratch("wrong");
        let bytes = body();
        let part = dir.join("file.bin.part");
        let mut other = bytes.clone();
        other[100] ^= 1;
        let fake = Fake::new(other, true, vec![]);
        let (result, _) = run(&fake, &bytes, &part);
        assert!(matches!(result, Err(Error::HashMismatch { .. })), "{result:?}");
        assert!(!part.exists());
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn too_many_bytes_stop_the_download() {
        let dir = scratch("toobig");
        let bytes = body();
        let part = dir.join("file.bin.part");
        let mut bigger = bytes.clone();
        bigger.push(0);
        let (result, _) = run(&Fake::new(bigger, true, vec![]), &bytes, &part);
        assert!(matches!(result, Err(Error::SizeMismatch { .. })), "{result:?}");
        assert!(!part.exists());
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_connection_that_keeps_failing_gives_up_and_keeps_the_part() {
        let dir = scratch("gives-up");
        let bytes = body();
        let part = dir.join("file.bin.part");
        // The first try gets some bytes, then every try breaks at once.
        let mut cuts = vec![Some(1_000)];
        cuts.extend(vec![Some(0); RETRIES as usize + 5]);
        let fake = Fake::new(bytes.clone(), true, cuts);
        let (result, _) = run(&fake, &bytes, &part);
        assert!(matches!(result, Err(Error::Network { .. })), "{result:?}");
        // The first try made progress, so RETRIES more follow it.
        assert_eq!(fake.asked.borrow().len(), RETRIES as usize + 1);
        // Kept for the next try.
        assert_eq!(fs::read(&part).unwrap(), &bytes[..1_000]);
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn tries_that_make_progress_keep_going() {
        let dir = scratch("progress");
        let bytes = body();
        let part = dir.join("file.bin.part");
        // Far more breaks than RETRIES, but each one gets further.
        let fake = Fake::new(bytes.clone(), true, vec![Some(20_000); 9]);
        let (result, _) = run(&fake, &bytes, &part);
        result.unwrap();
        assert_eq!(fake.asked.borrow().len(), 10);
        assert_eq!(fs::read(&part).unwrap(), bytes);
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn an_empty_blob_makes_an_empty_file() {
        let dir = scratch("empty");
        let part = dir.join("empty.txt.part");
        let fake = Fake::new(Vec::new(), true, vec![]);
        let (result, _) = run(&fake, &[], &part);
        result.unwrap();
        assert_eq!(fs::read(&part).unwrap(), Vec::<u8>::new());
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn cancel_stops_and_keeps_the_part() {
        let dir = scratch("cancel");
        let bytes = body();
        let part = dir.join("file.bin.part");
        let hash = Sha256::of_bytes(&bytes);
        let want = Want { sha256: &hash, size: bytes.len() as u64, what: "x" };
        let cancel = AtomicBool::new(false);
        let fake = Fake::new(bytes.clone(), true, vec![]);
        let result = download_blob(&fake, want, &part, &cancel, &mut |n| {
            if n > 0 {
                cancel.store(true, Ordering::Relaxed);
            }
        });
        assert!(matches!(result, Err(Error::Cancelled)), "{result:?}");
        assert!(part.exists());
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn cancel_while_checking_keeps_the_whole_part() {
        let dir = scratch("cancel-check");
        let bytes = body();
        let part = dir.join("file.bin.part");
        let hash = Sha256::of_bytes(&bytes);
        let size = bytes.len() as u64;
        let want = Want { sha256: &hash, size, what: "x" };
        let cancel = AtomicBool::new(false);
        let fake = Fake::new(bytes.clone(), true, vec![]);
        let result = download_blob(&fake, want, &part, &cancel, &mut |n| {
            if n == size {
                cancel.store(true, Ordering::Relaxed);
            }
        });
        assert!(matches!(result, Err(Error::Cancelled)), "{result:?}");
        assert_eq!(fs::read(&part).unwrap(), bytes);
        assert_eq!(fake.asked.borrow().len(), 1, "no fresh start after a cancel");
        fs::remove_dir_all(&dir).unwrap();
    }
}

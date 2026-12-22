//! The activity log sent to the owner by itself, so he can see what is slow
//! or broken without the friend having to report it. Every line that goes to
//! `banada.log` is also queued here (paths taken out) and sent every couple of
//! minutes (`POST /diag`, Banada's own site only). The queue is a file, so
//! lines from a crash, a closed app or a dead connection go out later.
//!
//! Nothing goes while the player has the usage switch off. The owner can turn
//! it off for everyone: the site then answers `{"collect": false}`, the queue
//! is dropped and the site is only asked again every few hours.
//!
//! Never log here (use `log::error_local`, or don't log): the player's own
//! file names, messages, tokens, passwords, window titles or songs.

use std::{
    fs::{self, OpenOptions},
    io::Write,
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicBool, Ordering},
        Mutex,
    },
    thread,
    time::{Duration, Instant},
};

use super::{diagnostics, log};

/// The queue stops growing here (a site off for days): newer lines are dropped.
const MAX_QUEUE: u64 = 256 * 1024;
/// At most this much in one post, so a slow line manages it.
const BATCH_BYTES: usize = 48 * 1024;
const MAX_LINE: usize = 400;
/// The same line again within this is counted, not repeated.
const REPEAT: Duration = Duration::from_secs(10 * 60);
const REMEMBERED: usize = 32;

const FIRST: Duration = Duration::from_secs(20);
const EVERY: Duration = Duration::from_secs(2 * 60);
/// After the owner said no, or with a site that doesn't know `/diag`.
const ASK_AGAIN: Duration = Duration::from_secs(3 * 60 * 60);

static QUEUE: Mutex<Option<Queue>> = Mutex::new(None);
static COLLECT: AtomicBool = AtomicBool::new(true);

struct Queue {
    dir: PathBuf,
    /// Lines of late, when, and how often they came again.
    seen: Vec<(String, Instant, u32)>,
}

impl Queue {
    fn waiting(&self) -> PathBuf {
        self.dir.join("outbox.log")
    }

    fn sending(&self) -> PathBuf {
        self.dir.join("sending.log")
    }

    fn add(&mut self, level: &str, message: &str, time: &str, now: Instant) {
        let message: String = diagnostics::redact(message, None).replace(['\r', '\n'], " ").chars().take(MAX_LINE).collect();
        self.seen.retain(|(_, at, _)| now.duration_since(*at) < REPEAT);
        if let Some((_, _, again)) = self.seen.iter_mut().find(|(m, _, _)| *m == message) {
            *again += 1;
            return;
        }
        if self.seen.len() == REMEMBERED {
            self.seen.remove(0);
        }
        self.seen.push((message.clone(), now, 0));
        if fs::metadata(self.waiting()).is_ok_and(|m| m.len() > MAX_QUEUE) {
            return;
        }
        if let Ok(mut file) = OpenOptions::new().create(true).append(true).open(self.waiting()) {
            let _ = file.write_all(format!("{time} {level} {message}\n").as_bytes());
        }
    }

    /// The next lines to send, oldest first. They stay until `sent`.
    fn batch(&self) -> Vec<String> {
        if !self.sending().exists() {
            let _ = fs::rename(self.waiting(), self.sending());
        }
        let text = read(&self.sending());
        let mut size = 0;
        text.lines()
            .take_while(|line| {
                size += line.len() + 1;
                size <= BATCH_BYTES
            })
            .map(str::to_owned)
            .collect()
    }

    fn sent(&self, lines: usize) {
        let text = read(&self.sending());
        let rest: String = text.lines().skip(lines).map(|l| format!("{l}\n")).collect();
        if rest.is_empty() {
            let _ = fs::remove_file(self.sending());
        } else {
            let _ = fs::write(self.sending(), rest);
        }
    }

    fn clear(&self) {
        let _ = fs::remove_file(self.waiting());
        let _ = fs::remove_file(self.sending());
    }
}

fn read(path: &Path) -> String {
    fs::read(path).map(|b| String::from_utf8_lossy(&b).into_owned()).unwrap_or_default()
}

/// Keep the queue in `dir`. Called once, with the log.
pub fn init(dir: &Path) {
    let _ = fs::create_dir_all(dir);
    if let Ok(mut slot) = QUEUE.lock() {
        *slot = Some(Queue { dir: dir.to_path_buf(), seen: Vec::new() });
    }
}

/// From `log`: must never log anything itself.
pub(super) fn record(level: &str, message: &str) {
    if !COLLECT.load(Ordering::Relaxed) || super::client_id().is_some_and(|id| !id.usage) {
        return;
    }
    // Not waited for: a crash hook may come through here.
    if let Ok(mut slot) = QUEUE.try_lock() {
        if let Some(queue) = slot.as_mut() {
            queue.add(level, message, &super::local_timestamp(), Instant::now());
        }
    }
}

/// Start sending, for as long as Banada runs.
pub fn start() {
    // A UI-testing run tells nobody anything.
    if cfg!(feature = "ui-testing") {
        return;
    }
    let spawned = thread::Builder::new().name("activity-log".into()).spawn(|| {
        thread::sleep(FIRST);
        loop {
            thread::sleep(send_once());
        }
    });
    if let Err(e) = spawned {
        log::error(format!("activity log: couldn't start: {e}"));
    }
}

fn with_queue<T>(act: impl FnOnce(&Queue) -> T) -> Option<T> {
    QUEUE.lock().ok()?.as_ref().map(act)
}

/// Send one batch; how long to wait before the next.
fn send_once() -> Duration {
    let Some(id) = super::client_id() else { return EVERY };
    if !id.usage {
        with_queue(Queue::clear);
        return EVERY;
    }
    let off = !COLLECT.load(Ordering::Relaxed);
    let lines = with_queue(Queue::batch).unwrap_or_default();
    // With nothing to say, only ask whether collecting is wanted again.
    if lines.is_empty() && !off {
        return EVERY;
    }
    let body = serde_json::json!({ "lines": lines });
    let Ok((status, answer)) = super::server().and_then(|s| s.post_answer("/diag", &body)) else { return EVERY };
    match status {
        200 => {
            let collect = serde_json::from_slice::<serde_json::Value>(&answer).ok().and_then(|v| v["collect"].as_bool()).unwrap_or(true);
            COLLECT.store(collect, Ordering::Relaxed);
            if !collect {
                with_queue(Queue::clear);
                return ASK_AGAIN;
            }
            with_queue(|q| q.sent(lines.len()));
            // A backlog goes a batch at a time, without rushing the site.
            if lines.len() > 100 { FIRST * 4 } else { EVERY }
        }
        // It will never take this one.
        400 | 413 => {
            with_queue(|q| q.sent(lines.len()));
            EVERY
        }
        404 | 405 => ASK_AGAIN,
        _ => EVERY,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(name: &str) -> Queue {
        let dir = std::env::temp_dir().join(format!("banada-telemetry-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        Queue { dir, seen: Vec::new() }
    }

    #[test]
    fn lines_queue_without_paths_and_repeats_and_leave_in_batches() {
        let mut q = scratch("queue");
        let now = Instant::now();
        q.add("ERROR", r"couldn't open C:\Users\Sam\secret.txt", "10:00", now);
        q.add("INFO", "again", "10:01", now);
        q.add("INFO", "again", "10:02", now);
        assert_eq!(q.batch(), ["10:00 ERROR couldn't open <path>", "10:01 INFO again"]);
        // What comes meanwhile waits its turn.
        q.add("INFO", "later", "10:03", now);
        q.sent(1);
        assert_eq!(q.batch(), ["10:01 INFO again"]);
        q.sent(1);
        assert_eq!(q.batch(), ["10:03 INFO later"]);
        // After a while the same line counts again.
        q.sent(1);
        q.add("INFO", "again", "10:30", now + REPEAT);
        assert_eq!(q.batch(), ["10:30 INFO again"]);
        fs::remove_dir_all(&q.dir).unwrap();
    }

    #[test]
    fn a_batch_and_the_queue_are_capped() {
        let mut q = scratch("cap");
        let now = Instant::now();
        for i in 0..2000 {
            q.add("INFO", &format!("{i} {}", "x".repeat(1000)), "10:00", now);
        }
        assert!(fs::metadata(q.waiting()).unwrap().len() < MAX_QUEUE + 1000);
        let size: usize = q.batch().iter().map(|l| l.len() + 1).sum();
        assert!(size <= BATCH_BYTES && size > BATCH_BYTES / 2);
        fs::remove_dir_all(&q.dir).unwrap();
    }
}

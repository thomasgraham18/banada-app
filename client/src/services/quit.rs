//! Closing really ends Banada. Returning from `main` lets Windows stop every
//! other thread and then run what's left of the clean-up, and there a sound
//! output or a graphics driver can wait forever for a thread that is gone. The
//! process then stays, without a window or a tray icon, and every later start
//! thinks Banada is open. So once the saves are on disk the process is ended
//! outright.

use std::{sync::atomic::{AtomicBool, Ordering}, thread, time::Duration};

use crate::services::log;

/// How long the rest of closing gets once the saves are on disk.
const LIMIT: Duration = Duration::from_secs(5);

/// The real app is running (not a test's), so closing may end the process.
static REAL: AtomicBool = AtomicBool::new(false);

/// `main` says so before it opens the window.
pub fn enable() {
    REAL.store(true, Ordering::SeqCst);
}

/// Every save is on disk: whatever still hangs is ended after `LIMIT`. Never
/// call this with a save still to be written.
pub fn saved() {
    if REAL.load(Ordering::SeqCst) {
        limit(LIMIT);
    }
}

fn limit(after: Duration) {
    let _ = thread::Builder::new().name("quit".into()).spawn(move || {
        thread::sleep(after);
        log::info("closing took too long; ended");
        end(0);
    });
}

/// End the process now, running no destructors and no clean-up of Windows'
/// libraries.
pub fn end(code: u32) -> ! {
    #[cfg(windows)]
    // SAFETY: the handle for this process is always valid.
    unsafe {
        use windows_sys::Win32::System::Threading::{GetCurrentProcess, TerminateProcess};
        TerminateProcess(GetCurrentProcess(), code);
    }
    std::process::exit(code as i32);
}

#[cfg(test)]
mod tests {
    use std::{process::Command, time::Instant};

    use super::*;

    /// A copy of this test hangs on purpose, and must be gone anyway.
    #[test]
    fn a_close_that_hangs_is_ended() {
        const HANG: &str = "BANADA_TEST_HANG";
        if std::env::var_os(HANG).is_some() {
            limit(Duration::from_millis(500));
            thread::sleep(Duration::from_secs(600));
            panic!("still here");
        }
        let started = Instant::now();
        let mut child = Command::new(std::env::current_exe().expect("this test"))
            .args(["--exact", "services::quit::tests::a_close_that_hangs_is_ended"])
            .env(HANG, "1")
            .spawn()
            .expect("a copy of this test");
        loop {
            if let Some(status) = child.try_wait().expect("its status") {
                assert!(status.success(), "{status}");
                break;
            }
            if started.elapsed() > Duration::from_secs(60) {
                let _ = child.kill();
                panic!("it never ended");
            }
            thread::sleep(Duration::from_millis(50));
        }
    }
}

//! `banada-server`: the site server on its own, with no editor open.
//!
//! This is what runs all day on the owner's PC behind the Cloudflare Tunnel.
//! It is the same server the admin GUI has built in (`banada_admin::server`),
//! so it serves exactly the same allowlisted files, but it:
//!
//! * has no window (on Windows it is a background program), so every message
//!   goes to a log file next to the program instead of a console;
//! * is started at log-on by a scheduled task (`scripts/install-server.ps1`)
//!   and updated by `scripts/release.ps1`;
//! * never edits anything: it only reads the site folder.
//!
//! Only one copy can run per port: a second one fails to bind and exits.

// No console window on Windows; everything goes to the log file.
#![cfg_attr(windows, windows_subsystem = "windows")]

use std::{
    fs::{self, File, OpenOptions},
    io::Write,
    net::{IpAddr, Ipv4Addr, SocketAddr},
    path::PathBuf,
    process::ExitCode,
    sync::{Arc, Mutex},
    thread,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use banada_admin::{start_server, usage::{self, UsageLog}, RequestLog, ServerOptions};
use clap::Parser;

/// The log is moved to `server.log.1` once it passes this size, so it never
/// grows without limit (one old file is kept).
const LOG_LIMIT_BYTES: u64 = 2 * 1024 * 1024;

#[derive(Parser)]
#[command(name = "banada-server", version, about = "Serves the Banada site folder in the background")]
struct Args {
    /// The site folder to serve (the `site` folder inside the workspace).
    #[arg(long)]
    site: PathBuf,
    #[arg(long, default_value_t = banada_admin::server::DEFAULT_PORT)]
    port: u16,
    /// Address to listen on. Keep 127.0.0.1 so only this PC (and the tunnel) can connect.
    #[arg(long, default_value = "127.0.0.1")]
    bind: IpAddr,
    /// Folder for `server.log`. Default: next to this program.
    #[arg(long)]
    log_dir: Option<PathBuf>,
    /// The port of the owner's own page (`local_page`). It only ever listens
    /// on 127.0.0.1. 0 turns it off.
    #[arg(long, default_value_t = banada_admin::local_page::DEFAULT_PORT)]
    page_port: u16,
}

/// An append-only log file with one-step rotation. Shared by the request
/// threads, so every write takes a short lock.
struct Log {
    path: PathBuf,
    file: Mutex<Option<File>>,
}

impl Log {
    fn open(dir: PathBuf) -> Log {
        let _ = fs::create_dir_all(&dir);
        let path = dir.join("server.log");
        let file = OpenOptions::new().create(true).append(true).open(&path).ok();
        Log { path, file: Mutex::new(file) }
    }

    fn line(&self, text: &str) {
        let Ok(mut guard) = self.file.lock() else { return };
        let Some(file) = guard.as_mut() else { return };
        let _ = writeln!(file, "{} {text}", timestamp());
        // Rotate: rename the full log aside (replacing the previous one) and start fresh.
        if file.metadata().map(|m| m.len() > LOG_LIMIT_BYTES).unwrap_or(false) {
            let old = self.path.with_extension("log.1");
            let _ = fs::remove_file(&old);
            *guard = None; // close before renaming (Windows won't rename an open file)
            let _ = fs::rename(&self.path, &old);
            *guard = OpenOptions::new().create(true).append(true).open(&self.path).ok();
        }
    }
}

/// `2026-12-20 05:56:53Z` (UTC) without pulling in a date crate.
fn timestamp() -> String {
    let secs = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0) as i64;
    let (days, rem) = (secs.div_euclid(86_400), secs.rem_euclid(86_400));
    // Days since 1970-01-01 to a calendar date (Howard Hinnant's civil_from_days).
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    format!("{year:04}-{month:02}-{day:02} {:02}:{:02}:{:02}Z", rem / 3600, rem % 3600 / 60, rem % 60)
}

fn main() -> ExitCode {
    let args = Args::parse();
    let log_dir = args.log_dir.clone().unwrap_or_else(|| {
        std::env::current_exe()
            .ok()
            .and_then(|p| p.parent().map(|d| d.to_path_buf()))
            .unwrap_or_else(|| PathBuf::from("."))
    });
    let log = Arc::new(Log::open(log_dir));

    // Refuse to start on a folder that isn't a published site, so a typo in the
    // scheduled task shows up in the log instead of as 404s for friends.
    if !args.site.join("catalog.json").is_file() {
        log.line(&format!("not starting: no catalog.json in {}", args.site.display()));
        return ExitCode::from(2);
    }

    let mut opts = ServerOptions::with_inbox(args.site.clone());
    opts.addr = SocketAddr::new(args.bind, args.port);
    let sink = log.clone();
    // One log line per request, then the usage log (`<workspace>\usage\`, beside
    // `site\`) records which friend fetched what.
    let usage = Arc::new(UsageLog::new(usage::dir_for_site(&args.site)));
    let on_request = usage.wrap(Arc::new(move |r: RequestLog| {
        sink.line(&format!("{} {} {} {}B", r.method, r.path, r.status, r.bytes));
    }));
    let server = match start_server(opts, on_request) {
        Ok(s) => s,
        Err(e) => {
            log.line(&format!("couldn't start on {}:{}: {e}", args.bind, args.port));
            return ExitCode::from(1);
        }
    };
    log.line(&format!(
        "banada-server {} serving {} at http://{}",
        env!("CARGO_PKG_VERSION"),
        args.site.display(),
        server.local_addr()
    ));
    if !args.bind.is_loopback() && args.bind != IpAddr::V4(Ipv4Addr::UNSPECIFIED) {
        log.line("warning: not listening on loopback only");
    }
    // The owner's page. The tunnel forwards the site's port, never this one.
    // Without it the site server runs on as before.
    let _page = (args.page_port != 0 && args.page_port != args.port).then(|| {
        let workspace = args.site.parent().unwrap_or(&args.site);
        match banada_admin::local_page::start(workspace, args.page_port) {
            Ok(page) => {
                log.line(&format!("the owner's page is at http://{}", page.addr()));
                Some(page)
            }
            Err(e) => {
                log.line(&format!("the owner's page couldn't start on port {}: {e}", args.page_port));
                None
            }
        }
    });
    loop {
        thread::sleep(Duration::from_millis(500));
        if let Some(why) = server.failure() {
            log.line(&format!("stopped: {why}"));
            return ExitCode::from(1);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn timestamp_has_the_expected_shape() {
        let t = timestamp();
        // e.g. 2026-12-20 05:56:53Z
        assert_eq!(t.len(), 20, "{t}");
        assert!(t.starts_with("20") && t.ends_with('Z'));
    }

    #[test]
    fn log_rotates_when_full() {
        let dir = std::env::temp_dir().join(format!("banada-server-log-test-{}", std::process::id()));
        let log = Log::open(dir.clone());
        let line = "x".repeat(1024);
        for _ in 0..2100 {
            log.line(&line);
        }
        assert!(dir.join("server.log.1").exists());
        assert!(fs::metadata(dir.join("server.log")).unwrap().len() < LOG_LIMIT_BYTES);
        let _ = fs::remove_dir_all(dir);
    }
}

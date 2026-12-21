//! `scripts\announce-app.ps1`, the release's Discord post, against a stand-in bot.
#![cfg(windows)]

use std::{
    fs,
    io::{Read, Write},
    net::TcpListener,
    path::Path,
    process::{Command, Output},
    time::Duration,
};

fn announce(site: &Path, notes: &Path, extra: &[&str]) -> Output {
    let script = Path::new(env!("CARGO_MANIFEST_DIR")).join("../scripts/announce-app.ps1");
    Command::new("powershell")
        .args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-File"])
        .arg(script)
        .arg("-Site")
        .arg(site)
        .arg("-NotesFile")
        .arg(notes)
        .args(["-Version", "9.9.9"])
        .args(extra)
        .output()
        .expect("powershell runs")
}

fn scratch(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("banada-announce-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

/// A workspace whose `discord.json` points at a listener of ours.
fn workspace(name: &str, announce_on: bool) -> (std::path::PathBuf, TcpListener) {
    let dir = scratch(name);
    let bot = TcpListener::bind("127.0.0.1:0").unwrap();
    bot.set_nonblocking(true).unwrap();
    let url = format!("http://{}/", bot.local_addr().unwrap());
    let link = format!(r#"{{"url":"{url}","token":"test-token","announce":{announce_on}}}"#);
    fs::write(dir.join("discord.json"), link).unwrap();
    fs::write(dir.join("notes.txt"), "- A shorter sidebar.\r\n- Café and \"quotes\".").unwrap();
    (dir, bot)
}

#[test]
fn it_posts_the_release_to_the_bot() {
    let (dir, bot) = workspace("posts", true);
    let answering = std::thread::spawn(move || {
        let start = std::time::Instant::now();
        let mut stream = loop {
            match bot.accept() {
                Ok((stream, _)) => break stream,
                Err(_) if start.elapsed() < Duration::from_secs(60) => std::thread::sleep(Duration::from_millis(20)),
                Err(e) => panic!("nothing was posted: {e}"),
            }
        };
        stream.set_nonblocking(false).unwrap();
        stream.set_read_timeout(Some(Duration::from_secs(10))).unwrap();
        let mut got = Vec::new();
        let mut piece = [0u8; 4096];
        let mut continued = false;
        loop {
            let n = stream.read(&mut piece).unwrap();
            assert!(n > 0, "cut off");
            got.extend_from_slice(&piece[..n]);
            let Some(end) = got.windows(4).position(|w| w == b"\r\n\r\n") else { continue };
            let head = String::from_utf8_lossy(&got[..end]).to_lowercase();
            if head.contains("expect: 100-continue") && !continued {
                stream.write_all(b"HTTP/1.1 100 Continue\r\n\r\n").unwrap();
                continued = true;
            }
            let length: usize = head.lines().find_map(|l| l.strip_prefix("content-length:")).unwrap().trim().parse().unwrap();
            if got.len() >= end + 4 + length {
                let body: serde_json::Value = serde_json::from_slice(&got[end + 4..]).unwrap();
                let answer = r#"{"ok":true,"channel":"updates"}"#;
                write!(stream, "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{answer}", answer.len()).unwrap();
                return (head, body);
            }
        }
    });
    let out = announce(&dir.join("site"), &dir.join("notes.txt"), &[]);
    let (head, body) = answering.join().unwrap();
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stdout));
    assert!(head.starts_with("post /api/banada/announce "), "{head}");
    assert!(head.contains("authorization: bearer test-token"));
    assert_eq!(body["pack"], "Banada");
    assert_eq!(body["version"], "9.9.9");
    assert_eq!(body["kind"], "app");
    assert_eq!(body["notes"], "- A shorter sidebar.\n- Café and \"quotes\".");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_preview_or_the_switch_off_posts_nothing_and_a_dead_bot_only_says_so() {
    let (dir, bot) = workspace("quiet", true);
    let (site, notes) = (dir.join("site"), dir.join("notes.txt"));
    let out = announce(&site, &notes, &["-Preview"]);
    assert!(out.status.success());
    assert!(String::from_utf8_lossy(&out.stdout).contains("Banada 9.9.9 is out"));
    assert!(bot.accept().is_err(), "a preview posted");

    let (off, quiet) = workspace("off", false);
    assert!(announce(&off.join("site"), &off.join("notes.txt"), &[]).status.success());
    assert!(quiet.accept().is_err(), "posted with the switch off");

    // Nobody listening: exit 1, which the release script only warns about.
    drop(bot);
    let out = announce(&site, &notes, &[]);
    assert_eq!(out.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&out.stdout).contains("wasn't announced"));
    let _ = fs::remove_dir_all(&dir);
    let _ = fs::remove_dir_all(&off);
}

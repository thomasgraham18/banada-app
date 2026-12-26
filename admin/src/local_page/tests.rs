use std::{
    fs,
    io::{Read, Write},
    net::TcpStream,
    path::{Path, PathBuf},
    sync::atomic::{AtomicUsize, Ordering},
};

use banada_core::buddy::Species;

use super::*;
use crate::community::Member;

/// A scratch workspace, taken away again at the end.
struct Scratch(PathBuf);

impl Scratch {
    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn scratch() -> Scratch {
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    let n = NEXT.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!("banada-local-page-{}-{n}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    Scratch(dir)
}

struct Site {
    dir: Scratch,
    page: LocalPage,
}

fn site() -> Site {
    let dir = scratch();
    let members = vec![Member { id: "1000001".into(), username: "sunny".into(), name: "Sunny".into(), joined: 0 }];
    Community { members, ..Community::default() }.save(&dir.path().join("usage")).unwrap();
    let page = start(dir.path(), 0).unwrap();
    Site { dir, page }
}

impl Site {
    fn host(&self) -> String {
        format!("127.0.0.1:{}", self.page.addr().port())
    }

    /// One request, written by hand so every header is the test's own.
    fn send(&self, line: &str, headers: &[(&str, &str)], body: &str) -> (u16, String) {
        let mut stream = TcpStream::connect(self.page.addr()).unwrap();
        let mut text = format!("{line} HTTP/1.1\r\nConnection: close\r\nContent-Length: {}\r\n", body.len());
        for (name, value) in headers {
            text.push_str(&format!("{name}: {value}\r\n"));
        }
        text.push_str("\r\n");
        text.push_str(body);
        stream.write_all(text.as_bytes()).unwrap();
        let mut answer = String::new();
        let _ = stream.read_to_string(&mut answer);
        let status = answer.split(' ').nth(1).and_then(|s| s.parse().ok()).unwrap_or(0);
        (status, answer)
    }

    fn key(&self) -> String {
        let (_, page) = self.send("GET /", &[("Host", &self.host())], "");
        let after = page.split("name=\"banada-key\" content=\"").nth(1).unwrap();
        after.split('"').next().unwrap().to_owned()
    }

    fn change(&self, body: &str) -> u16 {
        let (host, key) = (self.host(), self.key());
        let origin = format!("http://{host}");
        let headers = [("Host", host.as_str()), ("Origin", &origin), ("X-Banada-Key", &key), ("Content-Type", "application/json")];
        self.send("POST /change", &headers, body).0
    }
}

#[test]
fn the_page_carries_the_key_and_runs_only_its_own_script() {
    let site = site();
    let (status, page) = site.send("GET /", &[("Host", &site.host())], "");
    assert_eq!(status, 200);
    assert_eq!(site.key().len(), 64);
    assert!(!page.contains("__BANADA_KEY__"));
    assert!(!page.contains("<script>"), "every script has the nonce");
    let lower = page.to_ascii_lowercase();
    for header in ["frame-ancestors 'none'", "script-src 'nonce-", "x-frame-options: deny"] {
        assert!(lower.contains(header), "{header}");
    }
    assert!(!lower.contains("access-control-allow"));
}

#[test]
fn every_part_of_the_lock_refuses() {
    let site = site();
    let (host, key) = (site.host(), site.key());
    let origin = format!("http://{host}");
    let port = site.page.addr().port();
    let get = |headers: &[(&str, &str)]| site.send("GET /data", headers, "").0;
    let good = [("Host", host.as_str()), ("X-Banada-Key", key.as_str())];
    assert_eq!(get(&good), 200);
    assert_eq!(get(&[("Host", &format!("localhost:{port}")), ("X-Banada-Key", &key)]), 200);
    // Host: a web address pointed at this PC, or none.
    for wrong in ["evil.example", "127.0.0.1", "thomasg.ca"] {
        assert_eq!(get(&[("Host", wrong), ("X-Banada-Key", &key)]), 403, "{wrong}");
        assert_eq!(site.send("GET /", &[("Host", wrong)], "").0, 403, "{wrong}");
    }
    // Came through a proxy.
    for proxy in ["CF-Connecting-IP", "Cf-Ray", "X-Forwarded-For", "Forwarded", "Cdn-Loop"] {
        assert_eq!(get(&[good[0], good[1], (proxy, "203.0.113.7")]), 403, "{proxy}");
        assert_eq!(site.send("GET /", &[good[0], (proxy, "x")], "").0, 403, "{proxy}");
    }
    // No key, a wrong one, or two.
    assert_eq!(get(&[good[0]]), 403);
    assert_eq!(get(&[good[0], ("X-Banada-Key", &"0".repeat(64))]), 403);
    assert_eq!(get(&[good[0], good[1], good[1]]), 403);
    assert_eq!(site.send("GET /picture?id=1", &[good[0]], "").0, 403);
    // A change from somewhere else.
    let body = r#"{"what":"picks","id":"1000001","picks":[]}"#;
    let json = ("Content-Type", "application/json");
    let post = |headers: &[(&str, &str)]| site.send("POST /change", headers, body).0;
    assert_eq!(post(&[good[0], good[1], json]), 403);
    assert_eq!(post(&[good[0], good[1], json, ("Origin", "https://evil.example")]), 403);
    assert_eq!(post(&[good[0], ("Origin", &origin), json]), 403);
    assert_eq!(post(&[good[0], good[1], ("Origin", &origin), ("Content-Type", "text/plain")]), 415);
    assert_eq!(post(&[good[0], good[1], ("Origin", &origin), json]), 200);
    // Nothing else is here.
    for line in ["GET /catalog.json", "POST /data", "PUT /change", "OPTIONS /change"] {
        assert_eq!(site.send(line, &good, "").0, 404, "{line}");
    }
}

#[test]
fn only_what_the_page_does_is_accepted() {
    let site = site();
    for bad in [
        r#"{"what":"erase"}"#,
        r#"{"what":"open","name":"x"}"#,
        r#"{"what":"open","picks":[]}"#,
        r#"{"what":"picks","id":"1000001","picks":[],"more":1}"#,
        r#"{"what":"picks","id":"1000001","picks":["yeti"]}"#,
        r#"{"what":"picks","id":"1000001","picks":["yeti","yeti","kraken"]}"#,
        r#"{"what":"picks","id":"1000001","picks":["yeti","fox","kraken"]}"#,
        r#"{"what":"picks","id":"42","picks":["yeti","dragon","kraken"]}"#,
        "not json",
    ] {
        assert_eq!(site.change(bad), 400, "{bad}");
    }
    assert_eq!(site.change(r#"{"what":"open"}"#), 409);
    assert_eq!(site.change(&format!(r#"{{"what":"rename","name":"{}"}}"#, "a".repeat(5000))), 413);
}

#[test]
fn a_pick_is_saved_shown_and_hatched() {
    let site = site();
    assert_eq!(site.change(r#"{"what":"picks","id":"1000001","picks":["yeti","dragon","kraken"]}"#), 200);
    let usage = site.dir.path().join("usage");
    assert_eq!(picks::of(&usage, "1000001"), [Species::Yeti, Species::Dragon, Species::Kraken]);
    let (_, data) = site.send("GET /data", &[("Host", &site.host()), ("X-Banada-Key", &site.key())], "");
    assert!(data.contains(r#""name":"Sunny","picks":["yeti","dragon","kraken"]"#), "{data}");
    assert!(data.contains(r#""playtest":null"#));

    let lineup = crate::buddies::Lineup::open(&usage);
    let people = crate::accounts::People::default();
    let all = Species::ALL;
    let picked = [Species::Yeti, Species::Dragon, Species::Kraken];
    assert_eq!(lineup.offer("1000001", all, true, &people, 1000), picked);
    // Held for Sunny, so another friend is offered others; and no picks for
    // somebody outside the series.
    assert!(lineup.offer("2000002", all, true, &people, 1000).iter().all(|s| !picked.contains(s)), "held for Sunny");
    assert!(lineup.offer("1000001", all, false, &people, 1000).iter().all(|s| Species::BASIC.contains(s)));
    // An app that draws only one of them gets it, and two others.
    let few = [Species::Fox, Species::Phoenix, Species::Kraken, Species::Mothman];
    assert_eq!(lineup.offer("1000001", &few, true, &people, 1000)[0], Species::Kraken);
    assert_eq!(lineup.offer("1000001", &few, true, &people, 1000).len(), 3);
    // Cleared: chance again.
    assert_eq!(site.change(r#"{"what":"picks","id":"1000001","picks":[]}"#), 200);
    assert!(picks::of(&usage, "1000001").is_empty());
}

#[test]
fn the_owners_own_file_is_served_in_place_of_ours() {
    let site = site();
    let own = site.dir.path().join("admin-page");
    fs::create_dir_all(&own).unwrap();
    fs::write(own.join("index.html"), "<p>mine __BANADA_KEY__</p>").unwrap();
    assert!(site.send("GET /", &[("Host", &site.host())], "").1.contains("<p>mine "));
}

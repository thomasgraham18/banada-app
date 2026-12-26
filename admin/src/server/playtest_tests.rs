//! The playtest's routes over real sockets, and that a guest reaches nothing
//! else. A child of `server`, so that a new kind of file can't be left out.

use std::{
    io::{Read, Write},
    net::{TcpListener, TcpStream},
    sync::atomic::AtomicUsize,
};

use base64::{engine::general_purpose::STANDARD, Engine};

use super::*;
use crate::playtest::Store;

const PC: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
const OWNER: &str = "cccccccccccccccccccccccccccccccc";
const HASH: &str = "ab0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcd";
const INSTALLER: &[u8] = b"the public installer";

struct Site {
    dir: PathBuf,
    server: ServerHandle,
    log: Arc<Mutex<Vec<RequestLog>>>,
}

impl Drop for Site {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.dir);
    }
}

fn put(path: &Path, bytes: &[u8]) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, bytes).unwrap();
}

/// A site with a file of every kind, access control on, nobody approved but
/// some other PC.
fn site() -> Site {
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    let dir = std::env::temp_dir().join(format!("banada-playtest-http-{}-{}", std::process::id(), NEXT.fetch_add(1, Ordering::Relaxed)));
    let _ = fs::remove_dir_all(&dir);
    let site = dir.join("site");
    for file in ["catalog.json", "catalog.json.sig", "games.json", "manifests/alpha.json", "manifests/alpha.json.sig", "music.json", "music.json.sig", "stall.json", "stall.json.sig", "app/latest.json.sig"] {
        put(&site.join(file), b"{}");
    }
    for folder in ["blobs/ab", "music", "stall"] {
        put(&site.join(folder).join(HASH), b"x");
    }
    put(&site.join("app/latest.json"), br#"{"version":"0.1.0"}"#);
    put(&site.join("app/banada-0.1.0-setup.exe"), INSTALLER);
    let usage = dir.join("usage");
    let ids = std::iter::once(OWNER.to_owned()).collect();
    access::Access { on: true, ids }.save(&usage).unwrap();
    let log: Arc<Mutex<Vec<RequestLog>>> = Arc::default();
    let sink = log.clone();
    let mut opts = ServerOptions::with_inbox(&site);
    opts.addr = "127.0.0.1:0".parse().unwrap();
    let server = start(opts, Arc::new(move |r| lock(&sink).push(r))).unwrap();
    Site { dir, server, log }
}

impl Site {
    fn usage(&self) -> PathBuf {
        self.dir.join("usage")
    }

    fn store(&self) -> Store {
        Store::new(self.usage())
    }

    fn open(&self) -> String {
        self.store().open().unwrap();
        self.store().view(now_secs()).unwrap().code.unwrap().as_str().to_owned()
    }

    /// (status, headers, body)
    fn send(&self, line: &str, headers: &[(&str, &str)], body: &str) -> (u16, String, String) {
        let mut stream = TcpStream::connect(self.server.local_addr()).unwrap();
        stream.set_read_timeout(Some(Duration::from_secs(20))).unwrap();
        let mut text = format!("{line} HTTP/1.1\r\nHost: x\r\nConnection: close\r\n");
        if line.starts_with("POST") {
            text.push_str(&format!("Content-Length: {}\r\n", body.len()));
        }
        for (name, value) in headers {
            text.push_str(&format!("{name}: {value}\r\n"));
        }
        text.push_str("\r\n");
        text.push_str(body);
        let _ = stream.write_all(text.as_bytes());
        let mut answer = Vec::new();
        let _ = stream.read_to_end(&mut answer);
        let answer = String::from_utf8_lossy(&answer).into_owned();
        let status = answer.split(' ').nth(1).and_then(|s| s.parse().ok()).unwrap_or(0);
        let (head, body) = answer.split_once("\r\n\r\n").unwrap_or_default();
        (status, head.to_owned(), body.to_owned())
    }

    fn join(&self, code: &str, name: &str, pc: &str, ip: &str) -> (u16, String) {
        let body = serde_json::json!({ "code": code, "name": name }).to_string();
        let (status, _, body) = self.send("POST /playtest/join", &[("X-Banada-Id", pc), ("CF-Connecting-IP", ip)], &body);
        (status, body)
    }

    /// Join an open playtest and give back the token.
    fn guest(&self, code: &str) -> String {
        let (status, body) = self.join(code, "Dex", PC, "203.0.113.1");
        assert_eq!(status, 200, "{body}");
        serde_json::from_str::<banada_core::playtest::JoinAnswer>(&body).unwrap().token
    }

    fn as_guest(&self, line: &str, token: &str, body: &str) -> (u16, String) {
        let auth = format!("Bearer {token}");
        let (status, _, body) = self.send(line, &[("X-Banada-Id", PC), ("Authorization", &auth)], body);
        (status, body)
    }
}

/// Every POST the server takes, and whether anybody at all may send it.
const POSTS: [(&str, bool); 27] = [
    ("/event", false),
    ("/report", true),
    ("/help", false),
    ("/help/history", false),
    ("/buddies", false),
    ("/visit", false),
    ("/hands", false),
    ("/diag", true),
    ("/table", false),
    ("/holdem", false),
    ("/room", false),
    ("/talk", false),
    ("/village", false),
    ("/hatch", false),
    ("/account/minecraft", false),
    ("/voice", false),
    ("/upload/start", false),
    ("/upload/0123456789abcdef0123456789abcdef/0", false),
    ("/upload/0123456789abcdef0123456789abcdef/done", false),
    ("/upload/0123456789abcdef0123456789abcdef/cancel", false),
    ("/auth/discord", true),
    ("/auth/signout", true),
    ("/playtest/join", true),
    ("/playtest/check", true),
    ("/playtest/note", true),
    ("/playtest/stats", true),
    ("/playtest/help", true),
];

/// Every GET that isn't a file.
const GETS: [(&str, bool); 7] = [
    ("/status", true),
    ("/auth/discord", true),
    ("/wait", false),
    ("/table", false),
    ("/holdem", false),
    ("/room", false),
    ("/playtest/setup", true),
];

/// A path of each kind of file, and whether anybody may fetch it. A new kind
/// doesn't compile until it is here.
fn files() -> Vec<(String, bool)> {
    let all = [
        Target::List("catalog.json"),
        Target::List("games.json"),
        Target::CatalogSig,
        Target::Manifest("alpha".into()),
        Target::ManifestSig("alpha".into()),
        Target::Blob(HASH.into()),
        Target::AppFeed("latest.json"),
        Target::AppFeed("latest.json.sig"),
        Target::AppFile("banada-0.1.0-setup.exe".into()),
        Target::Music("music.json"),
        Target::Music("music.json.sig"),
        Target::MusicFile(HASH.into()),
        Target::Stall("stall.json"),
        Target::Stall("stall.json.sig"),
        Target::StallFile(HASH.into()),
    ];
    all.into_iter()
        .map(|t| {
            let open = !t.needs_approval();
            let path = match &t {
                Target::List(name) | Target::Music(name) | Target::Stall(name) => format!("/{name}"),
                Target::CatalogSig => "/catalog.json.sig".into(),
                Target::Manifest(id) => format!("/manifests/{id}.json"),
                Target::ManifestSig(id) => format!("/manifests/{id}.json.sig"),
                Target::Blob(hash) => format!("/blobs/{}/{hash}", &hash[..2]),
                Target::AppFeed(name) => format!("/app/{name}"),
                Target::AppFile(name) => format!("/app/{name}"),
                Target::MusicFile(hash) => format!("/music/{hash}"),
                Target::StallFile(hash) => format!("/stall/{hash}"),
            };
            assert_eq!(route(&path), Some(t), "{path}");
            (path, open)
        })
        .collect()
}

#[test]
fn the_walk_a_guest_reaches_only_the_guest_routes_and_what_is_open_to_everybody() {
    // Every path the server's own source names is walked below.
    let source = [include_str!("../server.rs"), include_str!("hatch_route.rs"), include_str!("village_route.rs"), include_str!("playtest_route.rs")];
    let walked: Vec<&str> = POSTS.iter().chain(&GETS).map(|(p, _)| *p).collect();
    let mut named = 0;
    for text in source {
        let code = text.split("#[cfg(test)]\nmod tests").next().unwrap().split("#[cfg(test)]\r\nmod tests").next().unwrap();
        for (at, _) in code.match_indices("\"/") {
            let literal = code[at + 1..].split('"').next().unwrap().trim_end_matches('?');
            // What the request log shows in place of an unknown one.
            if literal == "/playtest/…" {
                continue;
            }
            let known = walked.contains(&literal) || (literal.ends_with('/') && walked.iter().any(|w| w.starts_with(literal)));
            assert!(known, "a route the walk doesn't know: {literal}");
            named += 1;
        }
    }
    assert!(named > 30, "the source was read");

    let site = site();
    let code = site.open();
    let token = site.guest(&code);
    for (path, open) in POSTS {
        let (status, _) = site.as_guest(&format!("POST {path}"), &token, "{}");
        if !open {
            assert!(matches!(status, 401 | 403 | 404), "POST {path}: {status}");
        }
    }
    let gets = GETS.iter().map(|(p, open)| ((*p).to_owned(), *open)).chain(files());
    for (path, open) in gets {
        let (status, _) = site.as_guest(&format!("GET {path}"), &token, "");
        if open {
            assert!(!matches!(status, 401 | 403), "GET {path}: {status}");
        } else {
            assert!(matches!(status, 401 | 403 | 404), "GET {path}: {status}");
        }
    }
    // The owner's page has a door of its own.
    for line in ["GET /", "GET /data", "GET /picture?id=1", "POST /change"] {
        assert_eq!(site.as_guest(line, &token, "{}").0, 404, "{line}");
    }
    // Signing out with a guest's token touched nothing of theirs.
    assert_eq!(site.as_guest("POST /playtest/check", &token, "{}").0, 200);
    let access = access::Access::read(&site.usage()).unwrap();
    for required in [false, true] {
        for held in [Some(token.as_str()), None] {
            assert!(accounts::authorize(&site.usage(), Some(PC), held, &access, required, now_secs()).is_err());
        }
    }
    for file in ["accounts.json", "buddies.json"] {
        assert!(!fs::read_to_string(site.usage().join(file)).unwrap_or_default().contains(PC), "{file}");
    }
}

#[test]
fn a_wrong_code_somebody_removed_and_somebody_blocked_hear_the_same() {
    let site = site();
    let code = site.open();
    let token = site.guest(&code);
    let refused = site.join("ZZZZZZZZZZ", "Dex", PC, "203.0.113.2");
    assert_eq!(refused.0, 404);
    let other = "dddddddddddddddddddddddddddddddd";
    put(&site.usage().join("blocked.json"), format!(r#"{{"ids":["{other}"],"ips":["192.0.2.9"]}}"#).as_bytes());
    assert_eq!(site.join(&code, "Dex", other, "203.0.113.3"), refused);
    assert_eq!(site.join(&code, "Dex", PC, "192.0.2.9"), refused);
    let auth = format!("Bearer {token}");
    let headers = [("X-Banada-Id", PC), ("Authorization", auth.as_str()), ("CF-Connecting-IP", "192.0.2.9")];
    for route in ["check", "note", "stats"] {
        let (status, _, body) = site.send(&format!("POST /playtest/{route}"), &headers, "{}");
        assert_eq!((status, body), refused, "{route}");
    }
    let id = site.store().view(now_secs()).unwrap().people[0].id.clone();
    site.store().remove(&id, now_secs()).unwrap();
    assert_eq!(site.join(&code, "Dex", PC, "203.0.113.4"), refused);
    for route in ["check", "note", "stats"] {
        assert_eq!(site.as_guest(&format!("POST /playtest/{route}"), &token, "{}"), refused, "{route}");
    }
    // Closed: only a right code learns it.
    site.store().close().unwrap();
    assert_eq!(site.join(&code, "Dex", "eeeeeeeeeeeeeeeeeeeeeeeeeeeeeeee", "203.0.113.5"), (403, "closed\n".into()));
    assert_eq!(site.join("ZZZZZZZZZZ", "Dex", PC, "203.0.113.5"), refused);
}

#[test]
fn a_guest_checks_writes_and_sends_numbers_until_it_closes() {
    let site = site();
    let code = site.open();
    assert_eq!(site.join(&code, "Idiot", PC, "203.0.113.1"), (422, "Please pick another name.".into()));
    let token = site.guest(&code);
    assert_eq!(site.as_guest("POST /playtest/check", &token, "{}"), (200, r#"{"open":true,"name":"Dex"}"#.into()));
    assert_eq!(site.as_guest("POST /playtest/check", &"0".repeat(64), "{}").0, 404);
    assert_eq!(site.send("POST /playtest/check", &[("X-Banada-Id", PC)], "{}").0, 404);
    let mut png = Vec::new();
    image::RgbImage::new(64, 64).write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png).unwrap();
    let note = serde_json::json!({ "text": "hello there", "place": "holdem", "picture": STANDARD.encode(png) }).to_string();
    assert_eq!(site.as_guest("POST /playtest/note", &token, &note).0, 200);
    assert_eq!(site.as_guest("POST /playtest/note", &token, r#"{"text":"x","place":"chess"}"#).0, 400);
    assert_eq!(site.as_guest("POST /playtest/note", &token, r#"{"text":"x","place":"room","picture":"***"}"#).0, 400);
    assert_eq!(site.as_guest("POST /playtest/stats", &token, r#"{"opened":2,"pc":"x"}"#).0, 400);
    assert_eq!(site.as_guest("POST /playtest/stats", &token, r#"{"opened":2,"games":{"plinko":{"seconds":5,"rounds":1}}}"#).0, 200);
    assert_eq!(site.as_guest("POST /playtest/stats", &token, "{}").0, 429);
    let big = format!("{{{}}}", " ".repeat(banada_core::playtest::STATS_BYTES));
    assert_eq!(site.as_guest("POST /playtest/stats", &token, &big).0, 413);
    // The picture is nowhere on this port.
    let name = fs::read_dir(site.usage().join("playtest")).unwrap().next().unwrap().unwrap().file_name();
    let name = name.to_string_lossy();
    for path in [format!("/playtest/{name}"), format!("/usage/playtest/{name}"), "/playtest.json".into(), "/usage/playtest.json".into()] {
        assert_eq!(site.send(&format!("GET {path}"), &[("X-Banada-Id", OWNER)], "").0, 404, "{path}");
    }
    site.store().close().unwrap();
    assert_eq!(site.as_guest("POST /playtest/check", &token, "{}"), (200, r#"{"open":false,"name":"Dex"}"#.into()));
    assert_eq!(site.as_guest("POST /playtest/stats", &token, "{}"), (403, "closed\n".into()));
    assert_eq!(site.as_guest("POST /playtest/note", &token, &note), (403, "closed\n".into()));
    put(&site.usage().join("playtest.json"), b"{ no");
    for route in ["check", "note", "stats"] {
        assert_eq!(site.as_guest(&format!("POST /playtest/{route}"), &token, "{}").0, 503, "{route}");
    }
    assert_eq!(site.join(&code, "Dex", PC, "203.0.113.8").0, 503);
}

#[test]
fn joining_has_an_hours_limit_for_each_address_and_for_all() {
    let site = site();
    site.open();
    for n in 0..6 {
        let ip = format!("198.51.100.{n}");
        for _ in 0..10 {
            assert_eq!(site.join("ZZZZZZZZZZ", "Dex", PC, &ip).0, 404);
        }
        assert_eq!(site.join("ZZZZZZZZZZ", "Dex", PC, &ip).0, 429);
    }
    assert_eq!(site.join("ZZZZZZZZZZ", "Dex", PC, "198.51.100.200").0, 429, "60 in all");
}

#[test]
fn the_download_is_the_public_installer_named_with_the_code() {
    let site = site();
    // A release only the owner has, and a PC of his asking.
    put(&site.dir.join("private/app/latest.json"), br#"{"version":"0.2.0"}"#);
    put(&site.dir.join("private/app/banada-0.2.0-setup.exe"), b"the private installer");
    put(&site.usage().join("owner.json"), format!(r#"{{"pcs":["{OWNER}"]}}"#).as_bytes());
    let get = |code: &str, ip: &str| site.send(&format!("GET /playtest/setup?code={code}"), &[("CF-Connecting-IP", ip), ("X-Banada-Id", OWNER)], "");
    assert!(get("ZZZZZZZZZZ", "203.0.113.1").2.contains("This link doesn't work."), "never opened");
    let code = site.open();
    let (status, head, body) = get(&code.to_lowercase(), "203.0.113.2");
    assert_eq!((status, body.as_bytes()), (200, INSTALLER));
    assert!(head.contains(&format!("Content-Disposition: attachment; filename=\"Banada-setup-{code}.exe\"")), "{head}");
    assert!(head.contains("Cache-Control: private, no-store"), "{head}");
    site.store().close().unwrap();
    let (status, _, body) = get(&code, "203.0.113.2");
    assert_eq!(status, 403);
    assert!(body.contains("The playtest is closed right now."));
    for bad in ["ZZZZZZZZZZ", "", "..%2f..", "ZZZZZZZZZZ&code=1"] {
        let (status, _, body) = get(bad, "203.0.113.3");
        assert!(status == 404 && body.contains("This link doesn't work."), "{bad}: {status}");
    }
    for _ in 0..6 {
        get("ZZZZZZZZZZ", "203.0.113.3");
    }
    assert_eq!(get("ZZZZZZZZZZ", "203.0.113.3").0, 429);
    assert_eq!(get(&code, "203.0.113.3").0, 429, "a right code is no different past the limit");
    assert_eq!(get(&code, "203.0.113.4").0, 403);
}

#[test]
fn the_log_never_gets_a_code_a_token_a_name_or_a_note() {
    let site = site();
    let code = site.open();
    let token = site.guest(&code);
    site.as_guest("POST /playtest/note", &token, r#"{"text":"a private thought","place":"room"}"#);
    for url in ["/playtest/setup?code=", "/playtest/setup/", "/play%74est/setup?code=", "/PLAYTEST/", "/catalog.json?code="] {
        site.send(&format!("GET {url}{code}"), &[], "");
        site.send(&format!("POST {url}{code}"), &[], "");
    }
    // The log line is written after the answer.
    thread::sleep(Duration::from_millis(300));
    let log = format!("{:?}", lock(&site.log));
    assert!(log.contains("/playtest/setup"));
    for secret in [code.as_str(), token.as_str(), "Dex", "a private thought"] {
        assert!(!log.contains(secret), "{secret}");
    }
}

#[test]
fn a_new_note_is_sent_to_the_owner_without_its_picture() {
    let site = site();
    let bot = TcpListener::bind("127.0.0.1:0").unwrap();
    let link = crate::discord::BotLink { url: format!("http://{}", bot.local_addr().unwrap()), token: "t".into(), alerts: true, ..Default::default() };
    crate::discord::save(&site.dir, &link).unwrap();
    let (heard, said) = std::sync::mpsc::channel();
    thread::spawn(move || {
        for stream in bot.incoming().flatten() {
            let mut stream = stream;
            stream.set_read_timeout(Some(Duration::from_secs(2))).unwrap();
            let mut got = Vec::new();
            let mut buf = [0u8; 4096];
            while !got.ends_with(b"}") {
                match stream.read(&mut buf) {
                    Ok(0) | Err(_) => break,
                    Ok(n) => got.extend_from_slice(&buf[..n]),
                }
            }
            let _ = stream.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\nConnection: close\r\n\r\n{}");
            let _ = heard.send(String::from_utf8_lossy(&got).into_owned());
        }
    });
    let code = site.open();
    let token = site.guest(&code);
    let mut png = Vec::new();
    image::RgbImage::new(8, 8).write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png).unwrap();
    let picture = STANDARD.encode(png);
    let note = serde_json::json!({ "text": "@everyone come look", "place": "plinko", "picture": picture }).to_string();
    assert_eq!(site.as_guest("POST /playtest/note", &token, &note).0, 200);
    // The site asks the bot other things too.
    let alert = std::iter::from_fn(|| said.recv_timeout(Duration::from_secs(10)).ok()).find(|c| c.starts_with("POST /api/banada/alert")).unwrap();
    assert!(alert.contains("Playtest: Dex (Plinko)") && alert.contains("come look"), "{alert}");
    let body = alert.split_once("\r\n\r\n").unwrap().1;
    assert!(!body.contains('@') && !body.contains(&picture), "{alert}");
}

#[test]
fn asking_to_join_a_closed_playtest_every_minute_is_not_counted() {
    let site = site();
    let code = site.open();
    site.store().close().unwrap();
    for _ in 0..80 {
        assert_eq!(site.join(&code, "Dex", PC, "203.0.113.1").0, 403);
    }
    site.store().open().unwrap();
    assert_eq!(site.join(&code, "Dex", PC, "203.0.113.1").0, 200, "seen as soon as it opens");
}

#[test]
fn a_guest_asks_for_help_by_their_own_route_and_closing_ends_it() {
    let site = site();
    let code = site.open();
    let token = site.guest(&code);
    let session = "0123456789abcdef0123456789abcdef";
    let ask = format!(r#"{{"do":"ask","session":"{session}","remote_id":"424242424","password":"zzzzzzzzzzzzzzzzzzzz","mouse":false,"place":"room"}}"#);
    let alive = format!(r#"{{"do":"alive","session":"{session}"}}"#);
    let post = |body: &str| site.as_guest("POST /playtest/help", &token, body).0;
    assert_eq!(post(&alive), 409);
    assert_eq!(post(&ask), 200);
    assert_eq!(post(&alive), 200);
    assert_eq!(post(&format!(r#"{{"do":"alive","session":"{session}","pc":{{}}}}"#)), 400);
    assert_eq!(post(&format!("{}{}", alive, " ".repeat(300))), 413);
    // The friends' door stays shut to a guest's token.
    let friends = format!(r#"{{"do":"ask","session":"{session}","remote_id":"424242424","password":"zzzzzzzzzzzzzzzzzzzz"}}"#);
    assert_ne!(site.as_guest("POST /help", &token, &friends).0, 200);
    assert_eq!(site.as_guest("POST /playtest/help", "wrong", &ask).0, 404);
    site.store().close().unwrap();
    assert_eq!(post(&alive), 403);
    assert!(site.store().help_rows(now_secs()).is_empty());
    let log = format!("{:?}", lock(&site.log));
    assert!(log.contains("/playtest/help") && !log.contains("zzzzzzzzzzzzzzzzzzzz") && !log.contains("424242424"));
}

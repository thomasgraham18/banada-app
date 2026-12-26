//! The built-in site server, tested over real sockets: what friends'
//! installers fetch must arrive intact, and nothing else may come out.

use std::{
    fs,
    io::{Read, Write},
    net::{SocketAddr, TcpListener, TcpStream},
    path::{Path, PathBuf},
    process::Command,
    sync::{atomic::AtomicBool, Arc, Mutex},
    time::{Duration, Instant},
};

use banada_admin::{
    publish, start_server, Bump, Event, OnRequest, PublishOptions, RequestLog, ServerHandle, ServerOptions,
};
use banada_core::{
    install::{install, InstallContext},
    manifest::{Manifest, Sha256},
    net::Server,
    paths::Places,
};

// ------------------------------------------------------------- Helpers ---

struct Dir(PathBuf);
impl Dir {
    fn new(name: &str) -> Self {
        let p = std::env::temp_dir().join(format!("banada-serve-test-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&p);
        fs::create_dir_all(&p).unwrap();
        Dir(p)
    }
    fn path(&self) -> &Path {
        &self.0
    }
    fn site(&self) -> PathBuf {
        self.0.join("site")
    }
}
impl Drop for Dir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn write(path: &Path, bytes: &[u8]) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, bytes).unwrap();
}

/// A blob big enough to need many 64 KiB chunks (and more than tiny_http's
/// chunked-encoding threshold).
fn big_file() -> Vec<u8> {
    (0..300_000u32).map(|i| (i * 7 % 251) as u8).collect()
}

fn mock(dir: &Dir) -> PathBuf {
    let m = dir.path().join("mock");
    write(&m.join("test-game/game.json"), br#"{"name": "Test Game"}"#);
    write(
        &m.join("test-game/alpha/pack.json"),
        br#"{"targets": [
            {"resolver": "documents"},
            {"resolver": "steam", "app_id": "480", "folder": "Test Game", "verify_file": "Test.exe"}
        ]}"#,
    );
    write(&m.join("test-game/alpha/GAME/mods/a.txt"), b"shared content");
    write(&m.join("test-game/alpha/GAME/big.bin"), &big_file());
    write(&m.join("test-game/alpha/DOCUMENTS/My Games/Test/s.ini"), b"[x]");
    m
}

/// Publish the mock into `dir/site` with `base` as the server address.
fn publish_site(dir: &Dir, base: &str) {
    let opts = PublishOptions {
        notes: None,
        mock: mock(dir),
        site: dir.site(),
        base_url: base.to_owned(),
        bump: Bump::Patch,
        only: None,
    };
    publish(&opts, &|_: Event| {}).unwrap();
}

type Log = Arc<Mutex<Vec<RequestLog>>>;

fn serve(site: &Path) -> (ServerHandle, Log) {
    let log: Log = Arc::default();
    let sink = log.clone();
    let on_request: OnRequest = Arc::new(move |entry| sink.lock().unwrap().push(entry));
    let mut opts = ServerOptions::new(site);
    opts.addr = "127.0.0.1:0".parse().unwrap();
    (start_server(opts, on_request).unwrap(), log)
}

fn quiet() -> OnRequest {
    Arc::new(|_| {})
}

struct Reply {
    status: u16,
    headers: Vec<(String, String)>,
    body: Vec<u8>,
}

impl Reply {
    fn header(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|(n, _)| n.eq_ignore_ascii_case(name))
            .map(|(_, v)| v.as_str())
    }
}

/// Send raw bytes and read one answer: the headers, then exactly
/// Content-Length body bytes (like a real client honouring `Connection: close`).
fn raw(addr: SocketAddr, request: &[u8]) -> Reply {
    let mut stream = TcpStream::connect(addr).unwrap();
    stream.set_read_timeout(Some(Duration::from_secs(10))).unwrap();
    stream.write_all(request).unwrap();
    let mut bytes = Vec::new();
    let mut byte = [0u8; 1];
    while !bytes.ends_with(b"\r\n\r\n") {
        match stream.read(&mut byte) {
            Ok(1) => bytes.push(byte[0]),
            _ => panic!("no header end in {:?}", String::from_utf8_lossy(&bytes)),
        }
    }
    let head = String::from_utf8_lossy(&bytes).into_owned();
    let mut lines = head.split("\r\n");
    let status = lines.next().unwrap().split(' ').nth(1).unwrap().parse().unwrap();
    let headers: Vec<(String, String)> = lines
        .filter_map(|l| l.split_once(':'))
        .map(|(n, v)| (n.trim().to_owned(), v.trim().to_owned()))
        .collect();
    let len = headers
        .iter()
        .find(|(n, _)| n.eq_ignore_ascii_case("Content-Length"))
        .map(|(_, v)| v.parse::<usize>().unwrap());
    let mut body = Vec::new();
    match len {
        // A HEAD answer says how long the body would be, but has none.
        _ if request.starts_with(b"HEAD ") => {
            // Make sure nothing else follows.
            stream.set_read_timeout(Some(Duration::from_millis(300))).unwrap();
            let _ = stream.read_to_end(&mut body);
        }
        Some(len) => {
            body.resize(len, 0);
            stream.read_exact(&mut body).unwrap();
        }
        None => {
            let _ = stream.read_to_end(&mut body);
        }
    }
    Reply { status, headers, body }
}

fn request(addr: SocketAddr, method: &str, path: &str, extra: &str) -> Reply {
    raw(addr, format!("{method} {path} HTTP/1.1\r\nHost: localhost\r\n{extra}\r\n").as_bytes())
}

fn get(addr: SocketAddr, path: &str) -> Reply {
    request(addr, "GET", path, "")
}

fn blob_url_path(bytes: &[u8]) -> String {
    let sha = Sha256::of_bytes(bytes);
    format!("/blobs/{}/{}", sha.prefix(), sha)
}

// --------------------------------------------------------------- Tests ---

/// What we publish, the real client code downloads over HTTP and installs.
#[test]
fn published_site_installs_over_http() {
    let dir = Dir::new("e2e");
    fs::create_dir_all(dir.site()).unwrap();
    let (server, log) = serve(&dir.site());
    let base = format!("http://{}", server.local_addr());
    // Publishing while the server runs is the normal case.
    publish_site(&dir, &base);

    let client = Server::new(&base).unwrap();
    let catalog = client.fetch_catalog().unwrap();
    assert_eq!(catalog.entries.len(), 1);
    let (manifest, manifest_sha) = client.fetch_manifest(&catalog.entries[0].manifest_url).unwrap();
    assert_eq!(manifest.id, "alpha");
    assert_eq!(manifest.files.len(), 3);
    // The hash of the bytes received is the hash of the file on disk.
    let on_disk = fs::read(dir.site().join("manifests").join("alpha.json")).unwrap();
    assert_eq!(manifest_sha, Sha256::of_bytes(&on_disk));

    let base_dir = dir.path().join("pc");
    let (game, docs) = (base_dir.join("game"), base_dir.join("docs"));
    let places = Places::default().with("GAME", &game).with("DOCUMENTS", &docs);
    fs::create_dir_all(&game).unwrap();
    let cancel = AtomicBool::new(false);
    let ctx = InstallContext {
        places: &places,
        data_dir: &base_dir.join("data"),
        blobs: &client,
        cancel: &cancel,
        on_progress: &|_| {},
    };
    install(&ctx, &manifest, manifest_sha, None).unwrap();
    assert_eq!(fs::read(game.join("mods").join("a.txt")).unwrap(), b"shared content");
    assert_eq!(fs::read(game.join("big.bin")).unwrap(), big_file());
    let ini = docs.join("My Games").join("Test").join("s.ini");
    assert_eq!(fs::read(ini).unwrap(), b"[x]");

    // Every request was logged, all 200, with the bytes sent.
    let deadline = Instant::now() + Duration::from_secs(2);
    while log.lock().unwrap().len() < 5 && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(10));
    }
    let log = log.lock().unwrap().clone();
    assert_eq!(log.len(), 5, "{log:?}"); // games, manifest, 3 blobs
    assert!(log.iter().all(|l| l.method == "GET" && l.status == 200), "{log:?}");
    let big = log.iter().find(|l| l.path == blob_url_path(&big_file())).unwrap();
    assert_eq!(big.bytes, big_file().len() as u64);
    server.stop();
}

#[test]
fn headers_say_what_each_file_is_and_how_long_to_cache_it() {
    let dir = Dir::new("headers");
    publish_site(&dir, "http://localhost");
    let (server, _) = serve(&dir.site());
    let addr = server.local_addr();

    let catalog = get(addr, "/catalog.json");
    assert_eq!(catalog.status, 200);
    assert_eq!(catalog.header("Content-Type"), Some("application/json; charset=utf-8"));
    assert_eq!(catalog.header("Cache-Control"), Some("no-cache"));
    assert_eq!(catalog.header("X-Content-Type-Options"), Some("nosniff"));
    assert_eq!(catalog.body, fs::read(dir.site().join("catalog.json")).unwrap());
    // The stub for apps from before the catalog is still served.
    let stub = get(addr, "/games.json");
    assert_eq!(stub.status, 200);
    assert_eq!(stub.body, fs::read(dir.site().join("games.json")).unwrap());

    let manifest = get(addr, "/manifests/alpha.json?cache-buster=1");
    assert_eq!(manifest.status, 200);
    assert_eq!(manifest.header("Content-Type"), Some("application/json; charset=utf-8"));
    assert_eq!(manifest.header("Cache-Control"), Some("no-cache"));

    let blob = get(addr, &blob_url_path(&big_file()));
    assert_eq!(blob.status, 200);
    assert_eq!(blob.header("Content-Type"), Some("application/octet-stream"));
    assert_eq!(blob.header("Cache-Control"), Some("private, max-age=31536000, immutable"));
    assert_eq!(blob.header("Content-Length"), Some("300000"));
    assert_eq!(blob.header("Transfer-Encoding"), None);
    assert_eq!(blob.body, big_file());

    let missing = get(addr, "/manifests/nope.json");
    assert_eq!(missing.status, 404);
    assert_eq!(missing.header("Cache-Control"), Some("no-store"));
    assert_eq!(missing.body, b"not found\n");
}

#[test]
fn head_sends_headers_only() {
    let dir = Dir::new("head");
    publish_site(&dir, "http://localhost");
    let (server, _) = serve(&dir.site());
    let reply = request(server.local_addr(), "HEAD", &blob_url_path(&big_file()), "");
    assert_eq!(reply.status, 200);
    assert_eq!(reply.header("Content-Length"), Some("300000"));
    assert!(reply.body.is_empty());
}

#[test]
fn only_get_and_head_are_allowed() {
    let dir = Dir::new("methods");
    publish_site(&dir, "http://localhost");
    let (server, _) = serve(&dir.site());
    let addr = server.local_addr();
    for method in ["POST", "PUT", "DELETE", "OPTIONS", "PATCH", "BREW"] {
        let reply = raw(
            addr,
            format!("{method} /games.json HTTP/1.1\r\nHost: x\r\nContent-Length: 5\r\n\r\nhello").as_bytes(),
        );
        assert_eq!(reply.status, 405, "{method}");
        assert_eq!(reply.header("Allow"), Some("GET, HEAD"));
    }
    // The site was not touched.
    assert!(dir.site().join("games.json").is_file());
}

#[test]
fn the_inbox_takes_only_small_checked_posts() {
    let dir = Dir::new("inbox");
    publish_site(&dir, "http://localhost");
    let mut opts = ServerOptions::with_inbox(dir.site());
    opts.addr = "127.0.0.1:0".parse().unwrap();
    let server = start_server(opts, quiet()).unwrap();
    let addr = server.local_addr();
    let post = |path: &str, headers: &str, body: &str| {
        raw(
            addr,
            format!("POST {path} HTTP/1.1\r\nHost: x\r\n{headers}Content-Length: {}\r\n\r\n{body}", body.len()).as_bytes(),
        )
        .status
    };
    let id = "X-Banada-Id: aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa\r\nX-Banada-Version: 0.7.0\r\n";
    let event = r#"{"action":"install","pack":"alpha","version":"1.0.0","ok":true}"#;
    assert_eq!(post("/event", id, event), 200);
    assert_eq!(post("/event", "", event), 403);
    assert_eq!(post("/event", id, "nope"), 400);
    // The activity log: from any real PC, kept apart until it is approved.
    let lines = r#"{"lines":["10:00 INFO banada starting"]}"#;
    assert_eq!(post("/diag", id, lines), 200);
    assert_eq!(post("/diag", "", lines), 403);
    assert_eq!(post("/diag", id, "nope"), 400);
    let usage = banada_admin::usage::dir_for_site(&dir.site());
    let logs = banada_admin::diag::list(&usage);
    assert_eq!(logs.len(), 1);
    assert!(logs[0].unknown);
    assert!(banada_admin::diag::tail(&usage, &logs[0], 1000).contains("banada starting"));
    assert_eq!(post("/report", "", r#"{"text":"Banada 0.7.0","note":"help"}"#), 403);
    assert_eq!(post("/report", id, r#"{"text":"Banada 0.7.0","note":"help"}"#), 200);
    assert_eq!(post("/catalog.json", id, event), 404);
    let huge = "x".repeat(40 * 1024);
    assert_eq!(post("/report", id, &huge), 413);
    // Other methods are still refused.
    let reply = raw(addr, b"PUT /event HTTP/1.1\r\nHost: x\r\nContent-Length: 0\r\n\r\n");
    assert_eq!(reply.status, 405);

    let usage = banada_admin::usage::dir_for_site(&dir.site());
    let friends = banada_admin::usage::summarize(&usage);
    assert_eq!(friends[0].outcomes.len(), 1);
    assert_eq!(banada_admin::inbox::reports(&usage)[0].note.as_deref(), Some("help"));
    // Nothing was written into the site.
    assert!(!dir.site().join("event").exists() && !dir.site().join("reports").exists());
}

#[test]
fn one_address_cannot_use_up_the_hour_of_posts() {
    let dir = Dir::new("post-limit");
    publish_site(&dir, "http://localhost");
    let mut opts = ServerOptions::with_inbox(dir.site());
    opts.addr = "127.0.0.1:0".parse().unwrap();
    let server = start_server(opts, quiet()).unwrap();
    let addr = server.local_addr();
    let body = r#"{"text":"spam"}"#;
    let post = |ip: &str| {
        let head = format!(
            "POST /report HTTP/1.1\r\nHost: x\r\nCF-Connecting-IP: {ip}\r\nX-Banada-Id: aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa\r\nContent-Length: {}\r\n\r\n{body}",
            body.len()
        );
        raw(addr, head.as_bytes()).status
    };
    for _ in 0..60 {
        assert_eq!(post("203.0.113.9"), 200);
    }
    assert_eq!(post("203.0.113.9"), 429);
    // Someone else still gets through.
    assert_eq!(post("198.51.100.4"), 200);
}

#[test]
fn with_access_control_on_only_approved_apps_get_packs() {
    use banada_admin::access::Access;
    let dir = Dir::new("access");
    publish_site(&dir, "http://localhost");
    let usage = banada_admin::usage::dir_for_site(&dir.site());
    let mut opts = ServerOptions::with_inbox(dir.site());
    opts.addr = "127.0.0.1:0".parse().unwrap();
    let server = start_server(opts, quiet()).unwrap();
    let addr = server.local_addr();
    let friend = "X-Banada-Id: aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa\r\n";
    let stranger = "X-Banada-Id: bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb\r\n";
    let blob = {
        let manifest: Manifest = serde_json::from_slice(&fs::read(dir.site().join("manifests/alpha.json")).unwrap()).unwrap();
        let h = manifest.files[0].sha256.to_string();
        format!("/blobs/{}/{h}", &h[..2])
    };
    // (The test site isn't signed, so the signatures are only checked as refused.)
    let packs = ["/catalog.json", "/manifests/alpha.json", blob.as_str()];

    // No approved.json: open to everyone, as before.
    for path in packs {
        assert_eq!(request(addr, "GET", path, "").status, 200, "{path}");
    }

    let mut access = Access { on: true, ..Access::default() };
    access.set_approved("aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa", true).unwrap();
    access.save(&usage).unwrap();
    for path in packs {
        assert_eq!(request(addr, "GET", path, friend).status, 200, "{path}");
        assert_eq!(request(addr, "GET", path, stranger).status, 403, "{path}");
        assert_eq!(request(addr, "GET", path, "").status, 403, "{path}");
    }
    for path in ["/catalog.json.sig", "/manifests/alpha.json.sig"] {
        assert_eq!(request(addr, "GET", path, stranger).status, 403, "{path}");
    }
    // A new friend can still install Banada and old apps still hear "update".
    assert_eq!(request(addr, "GET", "/games.json", "").status, 200);
    assert_eq!(request(addr, "GET", "/app/latest.json", "").status, 404, "open, just not released here");
    // Outcomes only from approved apps; a stranger's app may still ask to be let in.
    let post = |headers: &str, path: &str, body: &str| {
        raw(addr, format!("POST {path} HTTP/1.1\r\nHost: x\r\n{headers}Content-Length: {}\r\n\r\n{body}", body.len()).as_bytes()).status
    };
    let event = r#"{"action":"install","pack":"alpha","version":"1.0.0","ok":true}"#;
    assert_eq!(post(stranger, "/event", event), 403);
    assert_eq!(post(friend, "/event", event), 200);
    assert_eq!(post(stranger, "/report", r#"{"text":"please let me in"}"#), 200);
    // The client side sees a plain "not approved".
    let err = Server::new(&format!("http://{addr}")).unwrap().fetch_catalog().unwrap_err();
    assert!(matches!(err, banada_core::error::Error::NotApproved), "{err:?}");
}

#[test]
fn a_blocked_pc_or_address_gets_nothing_even_with_access_control_off() {
    use banada_admin::{
        access::Access,
        block::{Blocked, Who},
        usage,
    };
    let dir = Dir::new("block");
    publish_site(&dir, "http://localhost");
    write(&dir.site().join("app/latest.json"), b"{}");
    let folder = usage::dir_for_site(&dir.site());
    let mut opts = ServerOptions::with_inbox(dir.site());
    opts.addr = "127.0.0.1:0".parse().unwrap();
    let log = Arc::new(usage::UsageLog::new(&folder));
    let server = start_server(opts, log.wrap(quiet())).unwrap();
    let addr = server.local_addr();
    let a = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
    let from = |id: &str, ip: &str| format!("X-Banada-Id: {}\r\nCF-Connecting-IP: {ip}\r\n", id.repeat(32));
    let get = |path: &str, who: &str| request(addr, "GET", path, who).status;
    let report = |who: &str| {
        let body = r#"{"text":"hello"}"#;
        raw(addr, format!("POST /report HTTP/1.1\r\nHost: x\r\n{who}Content-Length: {}\r\n\r\n{body}", body.len()).as_bytes()).status
    };
    let everything = ["/catalog.json", "/manifests/alpha.json", "/games.json", "/app/latest.json"];
    for path in everything {
        assert_eq!(get(path, &from("a", "203.0.113.7")), 200, "{path}");
    }

    // An install id: refused from any address, even when it is approved.
    let mut access = Access::default();
    access.set_approved(a, true).unwrap();
    access.save(&folder).unwrap();
    let mut blocked = Blocked::default();
    blocked.set(&Who::Id(a.into()), true).unwrap();
    blocked.save(&folder).unwrap();
    for path in everything {
        assert_eq!(get(path, &from("a", "198.51.100.2")), 403, "{path}");
        assert_eq!(get(path, &from("b", "203.0.113.7")), 200, "{path}");
    }
    assert_eq!(request(addr, "HEAD", "/catalog.json", &from("a", "198.51.100.2")).status, 403);
    assert_eq!(report(&from("a", "198.51.100.2")), 403);
    assert_eq!(report(&from("b", "198.51.100.2")), 200);
    // The owner still sees it trying.
    let tried = || usage::summarize(&folder).into_iter().find(|f| f.id.as_deref() == Some(a)).unwrap().refused;
    let deadline = Instant::now() + Duration::from_secs(5);
    while tried().is_none() && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(20));
    }
    assert!(tried().is_some());

    // An address: everyone behind it, with or without an id.
    // (The pauses give each save its own modified time on a coarse clock.)
    std::thread::sleep(Duration::from_millis(30));
    let mut blocked = Blocked::default();
    blocked.set(&Who::Ip("203.0.113.7".into()), true).unwrap();
    blocked.save(&folder).unwrap();
    assert_eq!(get("/catalog.json", &from("b", "203.0.113.7")), 403);
    assert_eq!(get("/catalog.json", "CF-Connecting-IP: 203.0.113.7\r\n"), 403);
    assert_eq!(get("/catalog.json", &from("a", "198.51.100.2")), 200);
    // This PC itself (no Cloudflare header) is not an address to block.
    assert_eq!(get("/catalog.json", ""), 200);

    // Unblocked: back in at once.
    std::thread::sleep(Duration::from_millis(30));
    Blocked::default().save(&folder).unwrap();
    assert_eq!(get("/catalog.json", &from("b", "203.0.113.7")), 200);
}

#[test]
fn help_requests_come_only_from_approved_apps() {
    use banada_admin::{access::Access, help};
    use banada_core::remote_help::{new_password, new_session, HelpPost};
    let dir = Dir::new("help");
    publish_site(&dir, "http://localhost");
    let usage = banada_admin::usage::dir_for_site(&dir.site());
    // Even with access control off: packs are for everyone then, help isn't.
    let mut access = Access { on: false, ..Access::default() };
    access.set_approved("aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa", true).unwrap();
    access.save(&usage).unwrap();
    let mut opts = ServerOptions::with_inbox(dir.site());
    opts.addr = "127.0.0.1:0".parse().unwrap();
    let log = Arc::new(Mutex::new(String::new()));
    let sink = log.clone();
    let server = start_server(opts, Arc::new(move |r| sink.lock().unwrap().push_str(&format!("{r:?}")))).unwrap();
    let addr = server.local_addr();
    let (session, password) = (new_session(), new_password().unwrap());
    let post = |id: &str, body: &HelpPost| {
        let body = serde_json::to_string(body).unwrap();
        let id = if id.is_empty() { String::new() } else { format!("X-Banada-Id: {}\r\n", id.repeat(32)) };
        raw(addr, format!("POST /help HTTP/1.1\r\nHost: x\r\n{id}Content-Length: {}\r\n\r\n{body}", body.len()).as_bytes()).status
    };
    let ask = HelpPost::Ask { session: session.clone(), remote_id: "123456789".into(), password: password.clone(), pc: None };
    assert_eq!(post("b", &ask), 403);
    assert_eq!(post("", &ask), 403);
    assert!(help::waiting(&usage).is_empty());
    assert_eq!(post("a", &ask), 200);
    let waiting = help::waiting(&usage);
    assert_eq!(waiting[0].password.as_deref(), Some(password.as_str()));
    // Many more "still here"s than the other posts may use in an hour.
    let alive = HelpPost::Alive { session: session.clone() };
    for _ in 0..70 {
        assert_eq!(post("a", &alive), 200);
    }
    // It is never served, and the password is in no log line.
    for path in ["/help", "/usage/help/aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa.json", "/../usage/help"] {
        assert_eq!(request(addr, "GET", path, "X-Banada-Id: aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa\r\n").status, 404, "{path}");
    }
    assert_eq!(post("a", &HelpPost::End { session }), 200);
    assert_eq!(post("a", &alive), 409);
    assert!(help::waiting(&usage).is_empty());
    assert!(!log.lock().unwrap().contains(&password));
}

#[test]
fn help_history_is_each_friends_own() {
    use banada_admin::{
        access::Access,
        accounts::{self, Profile},
        help_history,
    };
    use banada_core::remote_help::{new_password, new_session, parse_history, HelpPost};
    let dir = Dir::new("history");
    publish_site(&dir, "http://localhost");
    let usage = banada_admin::usage::dir_for_site(&dir.site());
    let (desk, laptop, other, stranger) = ("a".repeat(32), "b".repeat(32), "c".repeat(32), "d".repeat(32));
    let mut access = Access { on: false, ..Access::default() };
    for id in [&desk, &laptop, &other] {
        access.set_approved(id, true).unwrap();
    }
    access.save(&usage).unwrap();
    // One friend with two PCs, signed in on both.
    let sam = Profile { id: "1000001".into(), username: "sam".into(), ..Profile::default() };
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs();
    let token = accounts::sign_in(&usage, &desk, &sam, Some(&holder()), None, now).unwrap();
    let on_laptop = accounts::sign_in(&usage, &laptop, &sam, Some(&holder()), None, now).unwrap();
    let mut opts = ServerOptions::with_inbox(dir.site());
    opts.addr = "127.0.0.1:0".parse().unwrap();
    let server = start_server(opts, quiet()).unwrap();
    let addr = server.local_addr();
    let post = |path: &str, id: &str, token: Option<&str>, body: &str| {
        let auth = token.map_or_else(String::new, |t| format!("Authorization: Bearer {t}\r\n"));
        let head = format!("POST {path} HTTP/1.1\r\nHost: x\r\nX-Banada-Id: {id}\r\n{auth}Content-Length: {}\r\n\r\n", body.len());
        raw(addr, format!("{head}{body}").as_bytes())
    };
    let password = new_password().unwrap();
    let mut sessions = Vec::new();
    for (id, token) in [(&desk, Some(token.as_str())), (&laptop, Some(on_laptop.as_str())), (&other, None)] {
        let session = new_session();
        let ask = HelpPost::Ask { session: session.clone(), remote_id: "123456789".into(), password: password.clone(), pc: None };
        for body in [ask, HelpPost::End { session: session.clone() }] {
            assert_eq!(post("/help", id, token, &serde_json::to_string(&body).unwrap()).status, 200);
        }
        sessions.push(session);
    }
    let history = |id: &str, token: Option<&str>| {
        let reply = post("/help/history", id, token, "{}");
        let text = String::from_utf8_lossy(&reply.body).into_owned();
        assert!(!text.contains(&password) && !text.contains("123456789") && !text.contains("1000001"), "{text}");
        let mut ids: Vec<String> = parse_history(&reply.body).unwrap_or_default().into_iter().map(|s| s.id).collect();
        ids.sort();
        (reply.status, ids)
    };
    let want = |of: &[usize]| {
        let mut ids: Vec<String> = of.iter().map(|&n| sessions[n].clone()).collect();
        ids.sort();
        ids
    };
    assert_eq!(history(&desk, Some(&token)), (200, want(&[0, 1])), "both of their PCs, nobody else's");
    assert_eq!(history(&other, None), (200, want(&[2])));
    assert_eq!(history(&desk, None), (403, vec![]), "somebody's PC shows nothing without their session");
    assert_eq!(history(&stranger, None).0, 403);
    assert_eq!(history(&other, Some(&token)).0, 401, "a session is one PC's");
    assert_eq!(history(&desk, Some("made-up")).0, 401);
    // The owner's note arrives; nothing about it is served as a file.
    help_history::set_note(&usage, &other, &sessions[2], "Updated the driver").unwrap();
    let reply = post("/help/history", &other, None, "{}");
    assert_eq!(parse_history(&reply.body).unwrap()[0].note, "Updated the driver");
    for path in ["/help/history", "/help-history.json", "/usage/help-history.json"] {
        assert_eq!(request(addr, "GET", path, &format!("X-Banada-Id: {desk}\r\n")).status, 404, "{path}");
    }
    assert!(!fs::read_to_string(usage.join("help-history.json")).unwrap().contains(&password));
}

#[test]
fn the_buddy_lineup_is_for_approved_apps() {
    use banada_admin::{access::Access, usage};
    use banada_core::{
        buddy::{parse_lineup, Buddy, Card, CardPost},
        identity::ClientId,
    };
    let dir = Dir::new("buddies");
    publish_site(&dir, "http://localhost");
    let folder = usage::dir_for_site(&dir.site());
    let sam = "a".repeat(32);
    let mut access = Access { on: false, ..Access::default() };
    access.set_approved(&sam, true).unwrap();
    access.save(&folder).unwrap();
    usage::set_label(&folder, &sam, "Sam").unwrap();
    let mut opts = ServerOptions::with_inbox(dir.site());
    opts.addr = "127.0.0.1:0".parse().unwrap();
    let server = start_server(opts, quiet()).unwrap();
    let base = format!("http://{}", server.local_addr());
    let card = Card { name: "Pixel".into(), buddy: Buddy::of(&sam), days: 1, hat: Some("toque".into()), best: 1980, extra: 0, feats: vec![], grown: None, night: None, worn: None, pulse: vec![], deck: None, camo: None };
    let post = serde_json::to_value(CardPost { card: Some(card.clone()), keep: None, ..CardPost::default() }).unwrap();
    let as_friend = |id: &str, usage: bool| {
        let id = ClientId { install_id: id.into(), usage, version: "0.14.0".into() };
        Server::new(&base).unwrap().identified(&id).unwrap().post_for_answer("/buddies", &post)
    };
    // Even with access control off, names are for approved friends.
    assert!(as_friend(&"b".repeat(32), true).is_err());
    let friends = parse_lineup(&as_friend(&sam, true).unwrap()).unwrap();
    assert_eq!((friends[0].owner.as_str(), &friends[0].card, friends[0].here), ("Sam", &card, true));
    // A blocked friend is gone from everyone's lineup.
    let jo = "c".repeat(32);
    access.set_approved(&jo, true).unwrap();
    access.save(&folder).unwrap();
    let seen = |id: &str| as_friend(id, true).map(|a| parse_lineup(&a).unwrap().len());
    assert_eq!(seen(&jo).unwrap(), 2);
    let mut blocked = banada_admin::block::Blocked::default();
    blocked.set(&banada_admin::block::Who::Id(jo.clone()), true).unwrap();
    blocked.save(&folder).unwrap();
    assert_eq!(seen(&sam).unwrap(), 1);
    assert!(seen(&jo).is_err());
    // Usage turned off: not kept, whatever the app sent.
    assert_eq!(parse_lineup(&as_friend(&sam, false).unwrap()), Some(vec![]));
    assert_eq!(request(server.local_addr(), "GET", "/buddies", "").status, 404);
}

#[test]
fn the_doorbell_rings_for_a_gift_and_a_publish() {
    use banada_admin::{access::Access, buddies, usage};
    use banada_core::{
        buddy::Gift,
        doorbell::{Answer, Ring},
        identity::ClientId,
    };
    let dir = Dir::new("doorbell");
    publish_site(&dir, "http://localhost");
    let folder = usage::dir_for_site(&dir.site());
    let sam = "a".repeat(32);
    let mut access = Access { on: false, ..Access::default() };
    access.set_approved(&sam, true).unwrap();
    access.save(&folder).unwrap();
    let mut opts = ServerOptions::with_inbox(dir.site());
    opts.addr = "127.0.0.1:0".parse().unwrap();
    let server = start_server(opts, quiet()).unwrap();
    let base = format!("http://{}", server.local_addr());
    let ask = |id: &str, had: Option<&str>| {
        let id = ClientId { install_id: id.into(), usage: true, version: "0.21.0".into() };
        let (status, bytes) = Server::new(&base).unwrap().identified(&id).unwrap().wait_for_ring(had).unwrap();
        (status, serde_json::from_slice::<Answer>(&bytes).unwrap_or_default())
    };
    // Only for friends; the first question is answered at once.
    assert_eq!(ask(&"b".repeat(32), None).0, 403);
    let (status, first) = ask(&sam, None);
    assert_eq!((status, first.ring.is_empty()), (200, true));
    // A gift while it waits: it rings within a second or so, for Sam only.
    let started = Instant::now();
    let had = first.stamp.clone();
    let folder2 = folder.clone();
    let sam2 = sam.clone();
    let sender = std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(700));
        buddies::send_gift(&folder2, &sam2, Gift { shells: 5.into(), ..Gift::default() }, 1).unwrap();
    });
    let (_, rang) = ask(&sam, Some(&had));
    sender.join().unwrap();
    assert_eq!(rang.ring, [Ring::Gifts]);
    assert!(started.elapsed() < Duration::from_secs(5), "{:?}", started.elapsed());
    // A publish rings too.
    let had = rang.stamp.clone();
    let site = dir.site();
    let toucher = std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(700));
        let catalog = site.join("catalog.json");
        let mut bytes = fs::read(&catalog).unwrap();
        bytes.push(b'\n');
        fs::write(&catalog, bytes).unwrap();
    });
    let (_, rang) = ask(&sam, Some(&had));
    toucher.join().unwrap();
    assert!(rang.ring.contains(&Ring::Catalog), "{rang:?}");
    // Stopping doesn't wait for a held doorbell.
    let had = rang.stamp.clone();
    let base2 = base.clone();
    let id = ClientId { install_id: sam.clone(), usage: true, version: "0.21.0".into() };
    let held = std::thread::spawn(move || Server::new(&base2).unwrap().identified(&id).unwrap().wait_for_ring(Some(&had)));
    std::thread::sleep(Duration::from_millis(500));
    let stopping = Instant::now();
    server.stop();
    assert!(stopping.elapsed() < Duration::from_secs(5));
    let _ = held.join();
}

#[test]
fn ranges_resume_downloads() {
    let dir = Dir::new("range");
    publish_site(&dir, "http://localhost");
    let (server, _) = serve(&dir.site());
    let addr = server.local_addr();
    let path = blob_url_path(&big_file());
    let big = big_file();

    let part = request(addr, "GET", &path, "Range: bytes=100-199\r\n");
    assert_eq!(part.status, 206);
    assert_eq!(part.header("Content-Range"), Some("bytes 100-199/300000"));
    assert_eq!(part.header("Content-Length"), Some("100"));
    assert_eq!(part.body, &big[100..200]);

    let tail = request(addr, "GET", &path, "Range: bytes=299990-\r\n");
    assert_eq!(tail.status, 206);
    assert_eq!(tail.body, &big[299_990..]);

    let suffix = request(addr, "GET", &path, "Range: bytes=-5\r\n");
    assert_eq!(suffix.status, 206);
    assert_eq!(suffix.body, &big[299_995..]);

    let past_end = request(addr, "GET", &path, "Range: bytes=300000-\r\n");
    assert_eq!(past_end.status, 416);
    assert_eq!(past_end.header("Content-Range"), Some("bytes */300000"));

    // Several ranges at once aren't supported: the whole file instead.
    let multi = request(addr, "GET", &path, "Range: bytes=0-1,5-6\r\n");
    assert_eq!(multi.status, 200);
    assert_eq!(multi.body.len(), 300_000);
}

#[test]
fn nothing_outside_the_allowlist_is_served() {
    let dir = Dir::new("traversal");
    publish_site(&dir, "http://localhost");
    // Files that must never come out.
    write(&dir.path().join("secret.txt"), b"TOP SECRET");
    write(&dir.site().join("secret.txt"), b"TOP SECRET");
    write(&dir.site().join("games.tmp"), b"TOP SECRET");
    write(&dir.site().join("manifests").join("alpha.tmp"), b"TOP SECRET");
    let sha = Sha256::of_bytes(b"shared content");
    let prefix_dir = dir.site().join("blobs").join(sha.prefix());
    write(&prefix_dir.join(format!("{sha}.part")), b"TOP SECRET");
    write(&prefix_dir.join(format!("{sha}.tmp")), b"TOP SECRET");

    let (server, log) = serve(&dir.site());
    let addr = server.local_addr();
    let blob = format!("/blobs/{}/{sha}", sha.prefix());
    let long = format!("/{}", "a".repeat(10_000));
    let attempts = [
        "/".to_owned(),
        "/blobs".to_owned(),
        "/blobs/".to_owned(),
        format!("/blobs/{}/", sha.prefix()),
        "/manifests/".to_owned(),
        "/secret.txt".to_owned(),
        "/games.tmp".to_owned(),
        "/manifests/alpha.tmp".to_owned(),
        format!("{blob}.part"),
        format!("{blob}.tmp"),
        "/blobs/../x".to_owned(),
        "/blobs/../secret.txt".to_owned(),
        "/../secret.txt".to_owned(),
        "/blobs/%2e%2e/%2e%2e/secret".to_owned(),
        "/blobs/%2e%2e/%2e%2e/secret.txt".to_owned(),
        "/manifests/..%2fgames.json".to_owned(),
        "/manifests/..%2f..%2fsecret.txt".to_owned(),
        "/manifests/%2e%2e%5csecret.txt".to_owned(),
        "//games.json".to_owned(),
        "//secret.txt".to_owned(),
        "/manifests\\..\\..\\secret.txt".to_owned(),
        "/..\\secret.txt".to_owned(),
        format!("/blobs/{}%2f{sha}", sha.prefix()),
        format!("/blobs%2f{}/{sha}", sha.prefix()),
        "/games.json%00".to_owned(),
        "/games.json%00.txt".to_owned(),
        "/manifests/alpha.json%00".to_owned(),
        "/games.json.".to_owned(),
        "/games.json::$DATA".to_owned(),
        "/C:/Windows/win.ini".to_owned(),
        "/C:%5cWindows%5cwin.ini".to_owned(),
        "/manifests/con.json".to_owned(),
        "/%252e%252e/secret.txt".to_owned(),
        "/%c0%ae%c0%ae/secret.txt".to_owned(),
        "http://localhost/secret.txt".to_owned(),
        long,
    ];
    for path in &attempts {
        let reply = get(addr, path);
        assert!(
            reply.status == 404 || reply.status == 400,
            "{path} gave {}",
            reply.status
        );
        assert!(!String::from_utf8_lossy(&reply.body).contains("SECRET"), "{path}");
        assert!(!String::from_utf8_lossy(&reply.body).contains("banada-serve-test"), "{path} leaked a path");
    }
    // A raw NUL and a raw backslash in the request line.
    for line in [&b"GET /games.json\0 HTTP/1.1\r\n\r\n"[..], b"GET /..\\secret.txt HTTP/1.1\r\n\r\n"] {
        let reply = raw(addr, line);
        assert!(reply.status == 404 || reply.status == 400, "{}", reply.status);
        assert!(!String::from_utf8_lossy(&reply.body).contains("SECRET"));
    }
    // The real blob is still fine.
    assert_eq!(get(addr, &blob).body, b"shared content");

    // The log never holds more than 200 characters of a path, nor control characters.
    let deadline = Instant::now() + Duration::from_secs(2);
    while log.lock().unwrap().len() < attempts.len() && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(10));
    }
    let log = log.lock().unwrap();
    assert!(log.iter().all(|l| l.path.chars().count() <= 200 && !l.path.chars().any(char::is_control)));
    assert!(log.iter().any(|l| l.path.chars().count() == 200));
}

/// Run `cmd /C mklink /J link target` (no admin rights needed).
fn junction(link: &Path, target: &Path) {
    let ok = Command::new("cmd")
        .args(["/C", "mklink", "/J"])
        .arg(link)
        .arg(target)
        .output()
        .unwrap()
        .status
        .success();
    assert!(ok, "could not make a junction");
}

#[test]
fn junctions_inside_the_site_are_not_followed() {
    let dir = Dir::new("junction");
    let site = dir.site();
    fs::create_dir_all(&site).unwrap();
    write(&site.join("games.json"), b"{}");

    // Outside the site: a folder that looks like site content.
    let outside = dir.path().join("outside");
    let sha = Sha256::of_bytes(b"outside blob");
    write(&outside.join("blob").join(sha.to_hex()), b"outside blob");
    write(&outside.join("manifests").join("alpha.json"), b"{\"outside\": true}");

    // site/blobs/<xx> -> outside/blob, and site/manifests -> outside/manifests
    fs::create_dir_all(site.join("blobs")).unwrap();
    junction(&site.join("blobs").join(sha.prefix()), &outside.join("blob"));
    junction(&site.join("manifests"), &outside.join("manifests"));

    let (server, _) = serve(&site);
    let addr = server.local_addr();
    assert_eq!(get(addr, &format!("/blobs/{}/{sha}", sha.prefix())).status, 404);
    assert_eq!(get(addr, "/manifests/alpha.json").status, 404);
    assert_eq!(get(addr, "/games.json").status, 200);

    // And the whole blobs folder as a junction.
    fs::remove_dir(site.join("blobs").join(sha.prefix())).unwrap();
    fs::remove_dir(site.join("blobs")).unwrap();
    let fake_blobs = dir.path().join("fake-blobs");
    write(&fake_blobs.join(sha.prefix()).join(sha.to_hex()), b"outside blob");
    junction(&site.join("blobs"), &fake_blobs);
    assert_eq!(get(addr, &format!("/blobs/{}/{sha}", sha.prefix())).status, 404);
    drop(server);
    // Remove the junctions themselves (not what they point at) before cleanup.
    let _ = fs::remove_dir(site.join("blobs"));
    let _ = fs::remove_dir(site.join("manifests"));
}

#[test]
fn stop_is_prompt_and_frees_the_port() {
    let dir = Dir::new("stop");
    publish_site(&dir, "http://localhost");
    let (server, _) = serve(&dir.site());
    let addr = server.local_addr();
    assert_eq!(get(addr, "/games.json").status, 200);

    // Clients that connected but never finished asking must not hold it up.
    let idle: Vec<TcpStream> = (0..5).map(|_| TcpStream::connect(addr).unwrap()).collect();
    let mut half = TcpStream::connect(addr).unwrap();
    half.write_all(b"GET /games.json HTTP/1.1\r\nHost: x\r\n").unwrap();
    // A download nobody reads.
    let mut stalled = TcpStream::connect(addr).unwrap();
    stalled
        .write_all(format!("GET {} HTTP/1.1\r\n\r\n", blob_url_path(&big_file())).as_bytes())
        .unwrap();
    std::thread::sleep(Duration::from_millis(100));

    let started = Instant::now();
    server.stop();
    assert!(started.elapsed() < Duration::from_secs(3), "stop took {:?}", started.elapsed());

    // The port is free again straight away, and nothing answers on it.
    let again = TcpListener::bind(addr).expect("the port should be free after stop");
    drop(again);
    assert!(TcpStream::connect_timeout(&addr, Duration::from_millis(500)).is_err());
    drop((idle, half, stalled));

    // A new server can take the same port.
    let mut opts = ServerOptions::new(dir.site());
    opts.addr = addr;
    let second = start_server(opts, quiet()).unwrap();
    assert_eq!(get(addr, "/games.json").status, 200);
    drop(second); // Drop stops it too
    assert!(TcpListener::bind(addr).is_ok());
}

#[test]
fn idle_connections_do_not_block_other_clients() {
    let dir = Dir::new("idle");
    publish_site(&dir, "http://localhost");
    let mut opts = ServerOptions::new(dir.site());
    opts.addr = "127.0.0.1:0".parse().unwrap();
    opts.threads = 2;
    let server = start_server(opts, quiet()).unwrap();
    let addr = server.local_addr();
    let _idle: Vec<TcpStream> = (0..20).map(|_| TcpStream::connect(addr).unwrap()).collect();
    for _ in 0..5 {
        assert_eq!(get(addr, "/games.json").status, 200);
    }
}

#[test]
fn a_port_in_use_is_explained() {
    let dir = Dir::new("in-use");
    fs::create_dir_all(dir.site()).unwrap();
    let taken = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = taken.local_addr().unwrap().port();
    let mut opts = ServerOptions::new(dir.site());
    opts.addr = taken.local_addr().unwrap();
    let err = start_server(opts, quiet()).err().expect("the port is taken").to_string();
    assert_eq!(
        err,
        format!("port {port} is already in use; close whatever is using it or choose another port")
    );
}

#[test]
fn a_missing_site_folder_is_explained() {
    let dir = Dir::new("no-site");
    let mut opts = ServerOptions::new(dir.path().join("nope"));
    opts.addr = "127.0.0.1:0".parse().unwrap();
    let err = start_server(opts, quiet()).err().unwrap().to_string();
    assert!(err.contains("doesn't exist"), "{err}");
}

#[test]
fn a_manifest_published_while_serving_is_seen_at_once() {
    let dir = Dir::new("republish");
    publish_site(&dir, "http://localhost");
    let (server, _) = serve(&dir.site());
    let addr = server.local_addr();
    let before = get(addr, "/manifests/alpha.json").body;
    // Change a file and publish again: the next request sees the new version.
    write(&dir.path().join("mock").join("test-game").join("alpha").join("GAME").join("mods").join("a.txt"), b"v2");
    let opts = PublishOptions {
        notes: None,
        mock: dir.path().join("mock"),
        site: dir.site(),
        base_url: "http://localhost".into(),
        bump: Bump::Patch,
        only: None,
    };
    publish(&opts, &|_: Event| {}).unwrap();
    let after = get(addr, "/manifests/alpha.json").body;
    assert_ne!(before, after);
    assert_eq!(Manifest::parse(&after).unwrap().version, "1.0.1");
}

#[test]
fn app_update_feed_is_served_and_nothing_else_in_app() {
    let dir = Dir::new("app-feed");
    publish_site(&dir, "http://localhost");
    let app = dir.site().join("app");
    write(&app.join("latest.json"), b"{\"version\":\"0.2.0\"}");
    write(&app.join("latest.json.sig"), b"abcd\n");
    write(&app.join("banada-0.2.0-setup.exe"), b"MZ installer");
    write(&app.join("banada-0.2.0-portable.zip"), b"PK zip");
    // Things that sit in app/ (or near it) but must never be served.
    write(&app.join("latest.json.tmp"), b"TOP SECRET");
    write(&app.join("banada-0.2.0-setup.exe.part"), b"TOP SECRET");
    write(&app.join("release-key"), b"TOP SECRET");
    write(&app.join("notes.txt"), b"TOP SECRET");
    write(&dir.site().join("release-key"), b"TOP SECRET");

    let (server, _) = serve(&dir.site());
    let addr = server.local_addr();

    let feed = get(addr, "/app/latest.json");
    assert_eq!(feed.status, 200);
    assert_eq!(feed.header("Cache-Control"), Some("no-cache"));
    assert_eq!(feed.body, b"{\"version\":\"0.2.0\"}");
    let sig = get(addr, "/app/latest.json.sig");
    assert_eq!(sig.status, 200);
    assert_eq!(sig.header("Cache-Control"), Some("no-cache"));

    for (path, body) in [
        ("/app/banada-0.2.0-setup.exe", &b"MZ installer"[..]),
        ("/app/banada-0.2.0-portable.zip", &b"PK zip"[..]),
    ] {
        let r = get(addr, path);
        assert_eq!(r.status, 200, "{path}");
        assert_eq!(r.header("Cache-Control"), Some("public, max-age=31536000, immutable"));
        assert_eq!(r.header("Content-Type"), Some("application/octet-stream"));
        assert_eq!(r.body, body);
    }

    for path in [
        "/app/",
        "/app/latest.json.tmp",
        "/app/banada-0.2.0-setup.exe.part",
        "/app/release-key",
        "/app/notes.txt",
        "/app/../release-key",
        "/app/..%2frelease-key",
        "/app/%2e%2e/release-key",
        "/app/banada-0.3.0-setup.exe", // allowed shape, but not there
        "/app/banada-0.2.0-setup.exe%00",
        "/release-key",
    ] {
        let r = get(addr, path);
        assert_eq!(r.status, 404, "{path}");
        assert!(!r.body.windows(10).any(|w| w == b"TOP SECRET"), "{path}");
    }
}

/// A download cut off part-way continues from where it stopped: the real
/// client asks the real server for the rest and the result checks out.
#[test]
fn an_interrupted_download_resumes_from_the_server() {
    use banada_core::fetch::{download_blob, part_path, Want};
    let dir = Dir::new("resume");
    fs::create_dir_all(dir.site()).unwrap();
    let (server, log) = serve(&dir.site());
    let base = format!("http://{}", server.local_addr());
    publish_site(&dir, &base);
    let client = Server::new(&base).unwrap();
    let catalog = client.fetch_catalog().unwrap();
    let (manifest, _) = client.fetch_manifest(&catalog.entries[0].manifest_url).unwrap();
    let entry = manifest.files.iter().max_by_key(|f| f.size).unwrap();
    assert!(entry.size > 4, "need a file with some bytes");
    let blob = fs::read(dir.site().join("blobs").join(entry.sha256.prefix()).join(entry.sha256.to_hex())).unwrap();

    // What an earlier, cut-off try left behind.
    let dest = dir.path().join("got.bin");
    let part = part_path(&dest);
    let half = blob.len() / 2;
    fs::write(&part, &blob[..half]).unwrap();
    log.lock().unwrap().clear();

    let want = Want { sha256: &entry.sha256, size: entry.size, what: entry.path.as_str() };
    let mut first = None;
    download_blob(&client, want, &part, &AtomicBool::new(false), &mut |n| {
        first.get_or_insert(n);
    })
    .unwrap();
    assert_eq!(first, Some(half as u64));
    assert_eq!(fs::read(&part).unwrap(), blob);
    let log = log.lock().unwrap();
    assert_eq!(log.len(), 1, "one request for the rest");
    assert_eq!(log[0].status, 206);
}

#[test]
fn who_asked_reaches_the_request_log_and_the_usage_file() {
    let dir = Dir::new("usage");
    publish_site(&dir, "http://localhost");
    let (server, log) = serve(&dir.site());
    let addr = server.local_addr();
    let id = "0123456789abcdef0123456789abcdef";
    let headers = format!("X-Banada-Id: {id}\r\nX-Banada-Version: 0.5.0\r\n");
    assert_eq!(request(addr, "GET", "/manifests/alpha.json", &headers).status, 200);
    // A malformed id is ignored rather than trusted.
    assert_eq!(request(addr, "GET", "/catalog.json", "X-Banada-Id: ../../x\r\n").status, 200);
    drop(server);

    let log = log.lock().unwrap();
    let who = log[0].client.as_ref().expect("label read");
    assert_eq!((who.id.as_str(), who.version.as_deref()), (id, Some("0.5.0")));
    assert!(log[1].client.is_none());

    // The same entries, through the usage log.
    let usage = banada_admin::usage::UsageLog::new(dir.site().parent().unwrap().join("usage"));
    for entry in log.iter() {
        usage.record(entry);
    }
    let friends = banada_admin::usage::summarize(&banada_admin::usage::dir_for_site(&dir.site()));
    let zoe = friends.iter().find(|f| f.id.as_deref() == Some(id)).unwrap();
    assert!(zoe.packs.contains_key("alpha"));
    assert_eq!(friends.len(), 2);
}

/// The app's own sender against the real server: pieces, a dropped line,
/// carrying on, cancelling, and only for approved installs.
#[test]
fn friends_can_send_files() {
    use banada_admin::{access::Access, uploads};
    use banada_core::{
        identity::ClientId,
        upload::{new_id, Refusal, SendError, Sender, Start, PIECE_BYTES},
    };
    use std::{
        sync::atomic::{AtomicBool, AtomicU64, Ordering},
        time::Duration,
    };
    let dir = Dir::new("uploads");
    publish_site(&dir, "http://localhost");
    let usage = banada_admin::usage::dir_for_site(&dir.site());
    // Even with access control off, only approved friends.
    let mut access = Access { on: false, ..Access::default() };
    access.set_approved("aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa", true).unwrap();
    access.save(&usage).unwrap();
    let mut opts = ServerOptions::with_inbox(dir.site());
    opts.addr = "127.0.0.1:0".parse().unwrap();
    opts.uploads.keep_free = 0;
    let server = start_server(opts, quiet()).unwrap();
    let addr = server.local_addr();
    let site = |id: &str| {
        let id = ClientId { install_id: id.repeat(32), version: "1.0.0".into(), usage: true };
        Server::new(&format!("http://{addr}")).unwrap().identified(&id).unwrap()
    };
    let (friend, stranger) = (site("a"), site("b"));
    fn sender(server: &Server) -> Sender<'_> {
        Sender { server, cancel: Arc::new(AtomicBool::new(false)), sent: Arc::new(AtomicU64::new(0)), patience: Duration::ZERO }
    }

    let bytes: Vec<u8> = (0..PIECE_BYTES * 2 + 12345).map(|i| (i * 7 % 251) as u8).collect();
    let file = dir.site().parent().unwrap().join("world.zip");
    fs::write(&file, &bytes).unwrap();
    let start = Start { upload: new_id(), batch: new_id(), name: "world.zip".into(), size: bytes.len() as u64, note: "my world".into() };
    assert!(matches!(sender(&stranger).send(&file, &start), Err(SendError::NotApproved)));

    // The first piece arrives, then the line drops; the sender carries on.
    let head = "X-Banada-Id: aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa\r\n";
    let post = |path: &str, body: &[u8]| {
        let mut out = format!("POST {path} HTTP/1.1\r\nHost: x\r\n{head}Content-Length: {}\r\n\r\n", body.len()).into_bytes();
        out.extend_from_slice(body);
        raw(addr, &out).status
    };
    assert_eq!(post("/upload/start", &serde_json::to_vec(&start).unwrap()), 200);
    assert_eq!(post(&format!("/upload/{}/0", start.upload), &bytes[..PIECE_BYTES]), 200);
    let s = sender(&friend);
    s.send(&file, &start).unwrap();
    assert_eq!(s.sent.load(Ordering::Relaxed), start.size);
    // Sending it once more makes no second copy.
    s.send(&file, &start).unwrap();
    let got = uploads::received(&usage);
    assert_eq!(got.len(), 1);
    assert!(fs::read(&got[0].path).unwrap() == bytes);

    // Cancelled: nothing is left behind.
    let other = Start { upload: new_id(), ..start.clone() };
    assert_eq!(post("/upload/start", &serde_json::to_vec(&other).unwrap()), 200);
    let s = sender(&friend);
    s.cancel.store(true, Ordering::Relaxed);
    assert!(matches!(s.send(&file, &other), Err(SendError::Cancelled)));
    assert_eq!(fs::read_dir(uploads::folder(&usage).unwrap().join("unfinished")).unwrap().count(), 0);

    let link = Start { upload: new_id(), name: "x.lnk".into(), ..start.clone() };
    assert!(matches!(sender(&friend).send(&file, &link), Err(SendError::Refused(Refusal::Kind))));
    let empty = dir.site().parent().unwrap().join("empty.txt");
    fs::write(&empty, b"").unwrap();
    sender(&friend).send(&empty, &Start { upload: new_id(), name: "empty.txt".into(), size: 0, ..start.clone() }).unwrap();

    // Never served, and nothing over a piece is taken.
    let upload = format!("/upload/{}", start.upload);
    for path in [upload.as_str(), "/uploads/world.zip", "/upload/start"] {
        assert_eq!(request(addr, "GET", path, head).status, 404, "{path}");
    }
    assert_eq!(post(&format!("{upload}/0"), &vec![0; PIECE_BYTES + 1]), 413);
    drop(server);
    assert!(matches!(sender(&friend).send(&file, &Start { upload: new_id(), ..start }), Err(SendError::Offline(_))));
}

/// What the bot of our own knows.
#[derive(Default)]
struct FakeBot {
    /// Who is in the owner's server.
    members: Vec<String>,
    /// Who has the role "900".
    boys: Vec<String>,
    /// The role "900" was deleted.
    deleted: bool,
    /// A bot from before roles.
    old: bool,
    /// Member lookups answered.
    asked: usize,
}

/// A Discord and a bot of our own: the code "sam" is Sam and "jo" is Jo.
fn fake_discord(bot: Arc<Mutex<FakeBot>>) -> String {
    let server = tiny_http::Server::http("127.0.0.1:0").unwrap();
    let base = format!("http://{}", server.server_addr().to_ip().unwrap());
    std::thread::spawn(move || {
        for mut r in server.incoming_requests() {
            let mut body = String::new();
            r.as_reader().read_to_string(&mut body).unwrap();
            let auth = r.headers().iter().find(|h| h.field.equiv("Authorization")).map(|h| h.value.to_string()).unwrap_or_default();
            let (status, answer) = match r.url() {
                "/oauth2/token" => {
                    let field = |name: &str| body.split('&').find_map(|p| p.strip_prefix(name)).unwrap_or("").to_owned();
                    let right = auth.starts_with("Basic ") && field("grant_type=") == "authorization_code" && field("code_verifier=") == "v";
                    match field("code=") {
                        code if right && (code == "sam" || code == "jo") => (200, format!(r#"{{"access_token":"discord-{code}"}}"#)),
                        _ => (400, r#"{"error":"invalid_grant"}"#.to_owned()),
                    }
                }
                "/users/@me" if auth == "Bearer discord-sam" => {
                    (200, r#"{"id":"1000001","username":"sam","global_name":"Sammy","avatar":"abc123","email":"not@kept"}"#.to_owned())
                }
                "/users/@me" if auth == "Bearer discord-jo" => (200, r#"{"id":"1000002","username":"jo","global_name":null}"#.to_owned()),
                url if auth == "Bearer bot-token" && url.starts_with("/api/banada/member/") => {
                    let id = url.rsplit('/').next().unwrap();
                    let mut bot = bot.lock().unwrap();
                    bot.asked += 1;
                    let member = bot.members.iter().any(|m| m == id);
                    let roles = match bot.boys.iter().any(|m| m == id) && !bot.deleted {
                        true => r#","roles":["5","900"]"#,
                        false => r#","roles":["5"]"#,
                    };
                    (200, format!(r#"{{"member":{member}{}}}"#, if member && !bot.old { roles } else { "" }))
                }
                "/api/banada/roles" if auth == "Bearer bot-token" && !bot.lock().unwrap().old => {
                    let boys = match bot.lock().unwrap().deleted {
                        true => "",
                        false => r##"{"id":"900","name":"the boys","color":"#000000","selfAssign":false},"##,
                    };
                    (200, format!(r##"[{boys}{{"id":"901","name":"visitor","color":"#000000","selfAssign":true}}]"##))
                }
                "/api/banada/play" if auth == "Bearer bot-token" => {
                    let asked: serde_json::Value = serde_json::from_str(&body).unwrap();
                    // Sam is in a voice channel, Jo isn't.
                    let result = match asked["discordId"].as_str() {
                        Some("1000001") if asked["title"] == "Night Drive" && asked["position"] == 61 => "playing",
                        _ => "not_in_voice",
                    };
                    (200, format!(r#"{{"result":"{result}","channel":"Lounge"}}"#))
                }
                // Mojang's: whose account is a name?
                url if url.starts_with("/users/profiles/minecraft/") => match url.rsplit('/').next().unwrap().to_ascii_lowercase().as_str() {
                    "steve" => (200, format!(r#"{{"id":"{}","name":"Steve"}}"#, "1".repeat(32))),
                    "alex" => (200, format!(r#"{{"id":"{}","name":"Alex"}}"#, "2".repeat(32))),
                    "down" => (500, "{}".to_owned()),
                    _ => (404, "{}".to_owned()),
                },
                _ => (404, "{}".to_owned()),
            };
            let _ = r.respond(tiny_http::Response::from_string(answer).with_status_code(status));
        }
    });
    base
}

#[test]
fn signing_in_with_discord() {
    use banada_admin::{
        access::Access,
        accounts::{self, Accounts, SignInSettings},
        discord::BotLink,
        usage,
    };
    use banada_core::{
        account::{parse_me, SignIn, SignedIn, REDIRECT},
        buddy::{parse_lineup, Buddy, Card, CardPost},
        identity::ClientId,
    };
    let dir = Dir::new("signin");
    publish_site(&dir, "http://localhost");
    let folder = usage::dir_for_site(&dir.site());
    let workspace = folder.parent().unwrap().to_owned();
    let (desk, laptop, jos) = ("a".repeat(32), "b".repeat(32), "c".repeat(32));
    // Sam's desk was let in long ago; access control is on.
    let mut access = Access { on: true, ..Access::default() };
    access.set_approved(&desk, true).unwrap();
    access.save(&folder).unwrap();
    usage::set_label(&folder, &desk, "Sam").unwrap();
    let sam_only = || vec!["1000001".to_owned()];
    let bot = Arc::new(Mutex::new(FakeBot { members: sam_only(), boys: sam_only(), ..FakeBot::default() }));
    let fake = fake_discord(bot.clone());
    let link: BotLink = serde_json::from_value(serde_json::json!({ "url": fake, "token": "bot-token" })).unwrap();
    banada_admin::discord::save(&workspace, &link).unwrap();

    let mut opts = ServerOptions::with_inbox(dir.site());
    opts.addr = "127.0.0.1:0".parse().unwrap();
    opts.discord_api = fake;
    let log = Arc::new(Mutex::new(String::new()));
    let sink = log.clone();
    let server = start_server(opts, Arc::new(move |r| sink.lock().unwrap().push_str(&format!("{r:?}")))).unwrap();
    let addr = server.local_addr();
    let site = |id: &str, token: Option<&str>| {
        let id = ClientId { install_id: id.into(), usage: true, version: "0.17.0".into() };
        let server = Server::new(&format!("http://{addr}")).unwrap();
        match token {
            Some(token) => server.signed_in(&id, token).unwrap(),
            None => server.identified(&id).unwrap(),
        }
    };
    let sign_in = |id: &str, code: &str, verifier: &str| {
        let ask = SignIn { code: code.into(), code_verifier: verifier.into(), redirect_uri: REDIRECT.into() };
        let (status, body) = site(id, None).post_answer("/auth/discord", &serde_json::to_value(ask).unwrap()).unwrap();
        (status, serde_json::from_slice::<SignedIn>(&body).ok())
    };
    let post = |id: &str, name: &str| {
        let card = Card { name: name.into(), buddy: Buddy::of(id), days: 1, hat: None, best: 5, extra: 0, feats: vec![], grown: None, night: None, worn: None, pulse: vec![], deck: None, camo: None };
        serde_json::to_value(CardPost { card: Some(card), keep: None, ..CardPost::default() }).unwrap()
    };
    let buddies = |id: &str, name: &str, token: Option<&str>| site(id, token).post_answer("/buddies", &post(id, name)).unwrap();

    // Not set up yet: said so, and nothing else changes, not even when
    // signing in is said to be needed.
    for required in [false, true] {
        SignInSettings { client_secret: "  ".into(), required, role: boys(), friends_role: None }.save(&workspace).unwrap();
        assert!(!site(&jos, None).sign_in_ready().unwrap());
        assert_eq!(sign_in(&desk, "sam", "v").0, 501);
        assert_eq!(buddies(&desk, "Pixel", None).0, 200);
        assert_eq!(buddies(&jos, "Bolt", None).0, 403);
    }
    SignInSettings { client_secret: "hush-hush".into(), required: false, role: boys(), friends_role: None }.save(&workspace).unwrap();
    // Now it is, for everyone, let in or not. The secret stays here.
    let answer = request(addr, "GET", "/auth/discord", &format!("X-Banada-Id: {jos}\r\n"));
    assert_eq!((answer.status, answer.body.as_slice()), (200, &br#"{"signin":true}"#[..]));
    assert!(site(&jos, None).sign_in_ready().unwrap());
    assert_eq!(sign_in(&desk, "wrong", "v").0, 400);
    assert_eq!(sign_in(&desk, "sam", "not-the-verifier").0, 400);

    // The app from before still works on an approved PC, and its buddy comes along.
    assert_eq!(buddies(&desk, "Pixel", None).0, 200);
    let (status, sam) = sign_in(&desk, "sam", "v");
    let sam = sam.unwrap();
    assert_eq!((status, sam.me.name.as_str(), sam.me.approved), (200, "Sammy", true));
    assert_eq!((sam.me.buddy, sam.me.keep.unwrap().name.as_str()), (Buddy::of(&desk), "Pixel"));
    assert_eq!(sam.me.avatar.as_deref(), Some("https://cdn.discordapp.com/avatars/1000001/abc123.png?size=64"));
    // A second PC: let in with them, the same buddy, and packs too.
    assert_eq!(request(addr, "GET", "/catalog.json", &format!("X-Banada-Id: {laptop}\r\n")).status, 403);
    let on_laptop = sign_in(&laptop, "sam", "v").1.unwrap();
    assert_eq!(on_laptop.me.buddy, Buddy::of(&desk));
    assert_eq!(request(addr, "GET", "/catalog.json", &format!("X-Banada-Id: {laptop}\r\n")).status, 200);
    let (status, answer) = buddies(&laptop, "Pixel", Some(&on_laptop.token));
    assert_eq!((status, parse_lineup(&answer).unwrap().len()), (200, 1), "one friend with two PCs");
    assert_eq!(parse_me(&answer).unwrap().key, parse_lineup(&answer).unwrap()[0].key);

    // Jo isn't in the server yet: signed in, waiting. Then they join.
    let jo = sign_in(&jos, "jo", "v").1.unwrap();
    assert!(!jo.me.approved);
    assert_eq!(buddies(&jos, "Bolt", Some(&jo.token)).0, 403);
    bot.lock().unwrap().members.push("1000002".into());
    assert!(!sign_in(&jos, "jo", "v").1.unwrap().me.approved, "being in the server isn't enough");
    bot.lock().unwrap().boys.push("1000002".into());
    let jo = sign_in(&jos, "jo", "v").1.unwrap();
    assert!(jo.me.approved);
    assert_eq!(parse_lineup(&buddies(&jos, "Bolt", Some(&jo.token)).1).unwrap().len(), 2);

    // A token on another PC, or none that we know: 401 on what friends share.
    assert_eq!(buddies(&desk, "Pixel", Some(&jo.token)).0, 401);
    for path in ["/buddies", "/help", "/upload/start"] {
        assert_eq!(site(&desk, Some("made-up")).post_status(path, &post(&desk, "Pixel")).unwrap(), 401, "{path}");
    }
    // Once signing in is required, an approved PC alone isn't enough; packs still are.
    SignInSettings { client_secret: "hush-hush".into(), required: true, role: boys(), friends_role: None }.save(&workspace).unwrap();
    // (`/buddies` says 403: an app repeats it, and starts over on a 401.)
    for (path, status) in [("/buddies", 403), ("/help", 401), ("/upload/start", 401)] {
        assert_eq!(site(&desk, None).post_status(path, &post(&desk, "Pixel")).unwrap(), status, "{path}");
    }
    assert_eq!(request(addr, "GET", "/catalog.json", &format!("X-Banada-Id: {desk}\r\n")).status, 200);
    assert_eq!(buddies(&desk, "Pixel", Some(&sam.token)).0, 200);

    // Signing out ends that PC's session only.
    assert_eq!(site(&laptop, Some(&on_laptop.token)).post_status("/auth/signout", &serde_json::json!({})).unwrap(), 200);
    assert_eq!(buddies(&laptop, "Pixel", Some(&on_laptop.token)).0, 401);
    assert_eq!(buddies(&desk, "Pixel", Some(&sam.token)).0, 200);
    // Blocked: out everywhere, and no way back in.
    accounts::set_blocked(&folder, "1000001", true).unwrap();
    assert_eq!(buddies(&desk, "Pixel", Some(&sam.token)).0, 403);
    assert_eq!(sign_in(&"d".repeat(32), "sam", "v").0, 403);
    assert_eq!(parse_lineup(&buddies(&jos, "Bolt", Some(&jo.token)).1).unwrap().len(), 1);

    // No token, code or secret in a log line, in a file, or served.
    let kept = fs::read_to_string(folder.join("accounts.json")).unwrap();
    for secret in [sam.token.as_str(), jo.token.as_str(), "hush-hush", "discord-sam", "not@kept"] {
        assert!(!log.lock().unwrap().contains(secret) && !kept.contains(secret));
    }
    assert_eq!(Accounts::read(&folder).unwrap().accounts.len(), 2);
    for path in ["/discord-signin.json", "/accounts.json", "/usage/accounts.json", "/../usage/accounts.json", "/auth/signout"] {
        assert_eq!(request(addr, "GET", path, &format!("X-Banada-Id: {jos}\r\n")).status, 404, "{path}");
    }
    let big = "x".repeat(3000);
    let head = format!("POST /auth/discord HTTP/1.1\r\nHost: x\r\nX-Banada-Id: {jos}\r\nContent-Length: 3000\r\n\r\n{big}");
    assert_eq!(raw(addr, head.as_bytes()).status, 413);
}

#[test]
fn a_visit_is_for_friends_and_rings_the_doorbell() {
    use banada_admin::{access::Access, usage};
    use banada_core::{
        buddy::{Buddy, Card, CardPost},
        doorbell::{Answer, Ring},
        identity::ClientId,
        visit::{parse_reply, parse_visits, Word},
    };
    let dir = Dir::new("visit");
    publish_site(&dir, "http://localhost");
    let folder = usage::dir_for_site(&dir.site());
    let (sam, jo, stranger) = ("a".repeat(32), "c".repeat(32), "b".repeat(32));
    let mut access = Access { on: false, ..Access::default() };
    access.set_approved(&sam, true).unwrap();
    access.set_approved(&jo, true).unwrap();
    access.save(&folder).unwrap();
    let mut opts = ServerOptions::with_inbox(dir.site());
    opts.addr = "127.0.0.1:0".parse().unwrap();
    let server = start_server(opts, quiet()).unwrap();
    let addr = server.local_addr();
    let site = |id: &str| {
        let id = ClientId { install_id: id.into(), usage: true, version: "0.21.0".into() };
        Server::new(&format!("http://{addr}")).unwrap().identified(&id).unwrap()
    };
    let check_in = |id: &str| {
        let card = Card { name: "Pixel".into(), buddy: Buddy::of(id), days: 1, hat: None, best: 0, extra: 0, feats: vec![], grown: None, night: None, worn: None, pulse: vec![], deck: None, camo: None };
        let post = serde_json::to_value(CardPost { card: Some(card), visitors: Some(true), ..CardPost::default() }).unwrap();
        site(id).post_answer("/buddies", &post).unwrap().1
    };
    let ring = |had: Option<&str>| {
        let (_, bytes) = site(&jo).wait_for_ring(had).unwrap();
        serde_json::from_slice::<Answer>(&bytes).unwrap()
    };
    // Jo first: had Sam been here already, Sam's buddy would now and then wander
    // over by itself, and the visit below would be the day's second.
    let jos_key = banada_core::buddy::pick_key(&jo);
    check_in(&jo);
    check_in(&sam);
    let had = ring(None).stamp;

    let to_jo = serde_json::json!({ "to": jos_key });
    // The same door as the lineup.
    assert_eq!(site(&stranger).post_status("/visit", &to_jo).unwrap(), 403);
    assert_eq!(request(addr, "GET", "/visit", "").status, 404);
    assert_eq!(site(&sam).post_status("/visit", &serde_json::json!({ "to": "x".repeat(400) })).unwrap(), 413);
    assert_eq!(site(&sam).post_status("/visit", &serde_json::json!([1])).unwrap(), 400);
    let (status, body) = site(&sam).post_answer("/visit", &to_jo).unwrap();
    assert_eq!((status, parse_reply(&body).map(|r| r.visit)), (200, Some(Word::Ok)));
    assert_eq!(parse_reply(&site(&sam).post_answer("/visit", &to_jo).unwrap().1).map(|r| r.visit), Some(Word::Already));

    let rang = ring(Some(&had));
    assert_eq!(rang.ring, [Ring::Visits]);
    assert_eq!(parse_visits(&check_in(&jo)).len(), 1);
    // A stamp of three numbers, from before visits, is still understood.
    let three = rang.stamp.rsplit_once('-').unwrap().0;
    assert_eq!(ring(Some(three)).ring, [Ring::Visits]);
    server.stop();
}

#[test]
fn a_whole_run_of_the_hands_of_the_day() {
    use banada_admin::{access::Access, usage};
    use banada_core::{
        blackjack::Table,
        buddy::{Buddy, Card, CardPost},
        hands::{parse_answer, Answer, Ask, Play, Word},
        identity::ClientId,
    };
    let dir = Dir::new("hands");
    publish_site(&dir, "http://localhost");
    let folder = usage::dir_for_site(&dir.site());
    let (sam, stranger) = ("a".repeat(32), "b".repeat(32));
    let mut access = Access { on: false, ..Access::default() };
    access.set_approved(&sam, true).unwrap();
    access.save(&folder).unwrap();
    let start = || serve_inbox(&dir, |_| {});
    let mut server = start();
    let site = |server: &ServerHandle, id: &str| {
        let id = ClientId { install_id: id.into(), usage: true, version: "0.31.0".into() };
        Server::new(&format!("http://{}", server.local_addr())).unwrap().identified(&id).unwrap()
    };
    // The answer and its raw text.
    let ask = |server: &ServerHandle, ask: &Ask| -> (Answer, String) {
        let (status, body) = site(server, &sam).post_answer("/hands", &serde_json::to_value(ask).unwrap()).unwrap();
        assert_eq!(status, 200);
        (parse_answer(&body).unwrap(), String::from_utf8(body).unwrap())
    };

    // Friends only, small bodies only, and nothing but a post.
    assert_eq!(site(&server, &stranger).post_status("/hands", &serde_json::json!({})).unwrap(), 403);
    assert_eq!(request(server.local_addr(), "GET", "/hands", "").status, 404);
    assert_eq!(site(&server, &sam).post_status("/hands", &serde_json::json!({ "x": "y".repeat(300) })).unwrap(), 413);
    assert_eq!(site(&server, &sam).post_status("/hands", &serde_json::json!({ "play": "peek" })).unwrap(), 400);
    // A friend without a buddy to show is told so.
    assert_eq!(ask(&server, &Ask::default()).0.word, Word::NoCard);
    let card = Card { name: "Pixel".into(), buddy: Buddy::of(&sam), days: 1, hat: None, best: 0, extra: 0, feats: vec![], grown: None, night: None, worn: None, pulse: vec![], deck: None, camo: None };
    let post = serde_json::to_value(CardPost { card: Some(card), ..CardPost::default() }).unwrap();
    site(&server, &sam).post_answer("/buddies", &post).unwrap();

    let (mut answer, _) = ask(&server, &Ask::default());
    assert_eq!((answer.word, answer.chips, answer.step), (Word::Ok, 1000, 0));
    let book = || fs::read_to_string(folder.join("hands-of-the-day.json")).unwrap();
    let kept: serde_json::Value = serde_json::from_str(&book()).unwrap();
    let shoes: Vec<(u64, u64)> = kept["today"]["shoes"].as_array().unwrap().iter().map(|s| (s["player"].as_u64().unwrap(), s["walrus"].as_u64().unwrap())).collect();
    assert_eq!(shoes.len(), 10);
    let mut restarted = false;
    while !answer.finished {
        let play = [Play::Decline, Play::Stand, Play::Deal(10)].into_iter().find(|p| answer.can(*p)).unwrap();
        let next = Ask { day: answer.day, step: answer.step, play: Some(play), got: false };
        let (now, text) = ask(&server, &next);
        assert_eq!(now.step, answer.step + 1);
        // No seed, ever; no hidden card while the round goes on; no board yet.
        for (player, walrus) in &shoes {
            assert!(!text.contains(&player.to_string()) && !text.contains(&walrus.to_string()));
        }
        let round = now.round.as_ref().unwrap();
        if !round.over() {
            let raw: serde_json::Value = serde_json::from_str(&text).unwrap();
            let mut walrus = Table::shuffled(shoes[now.hand as usize - 1].1);
            assert_eq!(raw["round"]["dealer"], serde_json::json!([walrus.draw().0]));
            assert_eq!(raw["past"].as_array().map_or(0, Vec::len), now.hand as usize - 1);
        }
        assert_eq!(now.board.is_empty(), !now.finished);
        // The same again changes nothing.
        assert_eq!(ask(&server, &next).0.step, now.step);
        // Stopped in the middle of a hand, the site carries on there.
        if !restarted && !round.over() {
            server.stop();
            server = start();
            site(&server, &sam).post_answer("/buddies", &post).unwrap();
            // The same twice, but for the seconds left of the day.
            let (first, second) = (ask(&server, &Ask::default()).0, ask(&server, &Ask::default()).0);
            assert_eq!(first, Answer { left: first.left, ..second });
            assert_eq!(ask(&server, &Ask::default()).0.round, now.round);
            restarted = true;
        }
        answer = now;
    }
    assert_eq!((answer.hand, answer.past.len(), answer.board.len(), answer.reward), (10, 10, 1, true));
    assert_eq!(answer.board[0].chips, answer.chips);
    assert!(!ask(&server, &Ask { day: answer.day, step: answer.step, play: None, got: true }).0.reward);
    server.stop();

    // A damaged book is set aside, and the day starts over.
    fs::write(folder.join("hands-of-the-day.json"), b"{nonsense").unwrap();
    let server = start();
    site(&server, &sam).post_answer("/buddies", &post).unwrap();
    assert_eq!(ask(&server, &Ask::default()).0.step, 0);
    assert!(std::fs::read_dir(&folder).unwrap().filter_map(Result::ok).any(|f| f.file_name().to_string_lossy().starts_with("hands-of-the-day.damaged-")));
    server.stop();
}

#[test]
fn one_address_has_only_so_many_hands_posts_an_hour() {
    use banada_admin::{access::Access, usage};
    use banada_core::identity::ClientId;
    let dir = Dir::new("hands-limit");
    publish_site(&dir, "http://localhost");
    let folder = usage::dir_for_site(&dir.site());
    let sam = "a".repeat(32);
    let mut access = Access { on: false, ..Access::default() };
    access.set_approved(&sam, true).unwrap();
    access.save(&folder).unwrap();
    let server = serve_inbox(&dir, |_| {});
    let id = ClientId { install_id: sam, usage: true, version: "0.31.0".into() };
    let site = Server::new(&format!("http://{}", server.local_addr())).unwrap().identified(&id).unwrap();
    let post = || site.post_status("/hands", &serde_json::json!({})).unwrap();
    assert!((0..400).all(|_| post() == 200));
    assert_eq!(post(), 429);
    server.stop();
}

/// Friends at the friends' table, each with their app's `Server`.
struct Tablers {
    server: ServerHandle,
    ids: Vec<String>,
}

impl Tablers {
    /// `n` approved friends with buddies, on a fresh server.
    fn new(dir: &Dir, n: usize) -> Tablers {
        use banada_admin::{access::Access, usage};
        publish_site(dir, "http://localhost");
        let ids: Vec<String> = ('a'..='f').take(n).map(|c| c.to_string().repeat(32)).collect();
        let mut access = Access { on: false, ..Access::default() };
        for id in &ids {
            access.set_approved(id, true).unwrap();
        }
        access.save(&usage::dir_for_site(&dir.site())).unwrap();
        let tablers = Tablers { server: serve_inbox(dir, |_| {}), ids };
        tablers.cards();
        tablers
    }

    fn app(&self, id: &str) -> Server {
        use banada_core::identity::ClientId;
        let id = ClientId { install_id: id.into(), usage: true, version: "0.32.0".into() };
        Server::new(&format!("http://{}", self.server.local_addr())).unwrap().identified(&id).unwrap()
    }

    /// Everyone's card arrives; the last lineup heard.
    fn cards(&self) -> Vec<banada_core::buddy::Friend> {
        use banada_core::buddy::{parse_lineup, Buddy, Card, CardPost};
        let mut lineup = Vec::new();
        for id in &self.ids {
            let card = Card { name: "Pixel".into(), buddy: Buddy::of(id), days: 1, hat: None, best: 0, extra: 0, feats: vec![], grown: None, night: None, worn: None, pulse: vec![], deck: None, camo: None };
            let post = serde_json::to_value(CardPost { card: Some(card), ..CardPost::default() }).unwrap();
            lineup = parse_lineup(&self.app(id).post_answer("/buddies", &post).unwrap().1).unwrap();
        }
        lineup
    }

    /// Friend `i`'s post: the answer and its raw text.
    fn ask(&self, i: usize, ask: banada_core::table::Ask) -> (banada_core::table::Answer, String) {
        let (status, body) = self.app(&self.ids[i]).post_answer("/table", &serde_json::to_value(ask).unwrap()).unwrap();
        assert_eq!(status, 200);
        (banada_core::table::parse_answer(&body).unwrap(), String::from_utf8(body).unwrap())
    }

    fn watch(&self, i: usize, had: Option<u64>) -> banada_core::table::Answer {
        let (status, body) = self.app(&self.ids[i]).wait_for_table(had).unwrap();
        assert_eq!(status, 200);
        banada_core::table::parse_answer(&body).unwrap()
    }
}

#[test]
fn whole_rounds_at_the_friends_table_over_http() {
    use banada_core::{
        hands::{Play, Word},
        table::{Ask, Phase},
    };
    for n in [2, 5] {
        let dir = Dir::new(&format!("table-{n}"));
        let mut t = Tablers::new(&dir, n);
        // Friends only, small bodies only.
        let stranger = "9".repeat(32);
        assert_eq!(t.app(&stranger).post_status("/table", &serde_json::json!({})).unwrap(), 403);
        assert_eq!(t.app(&stranger).wait_for_table(None).unwrap().0, 403);
        assert_eq!(t.app(&t.ids[0]).post_status("/table", &serde_json::json!({ "x": "y".repeat(300) })).unwrap(), 413);
        assert_eq!(t.app(&t.ids[0]).post_status("/table", &serde_json::json!({ "peek": 1 })).unwrap(), 400);

        for i in 0..n {
            assert!(t.ask(i, Ask::Sit { seat: None }).0.me.is_some());
        }
        assert!(t.cards().iter().all(|f| f.at_table), "Home can say so");
        let before = t.watch(0, None);
        let (round, seal) = (before.round, before.seal.expect("sealed before the bets"));
        for i in 0..n {
            t.ask(i, Ask::Bet { round, amount: 10, fun: false, salt: i as u64, unit: Default::default(), sides: [0; 3], third: None, halves: false });
        }
        let mut now = t.watch(0, None);
        assert_ne!((now.phase, now.over), (Phase::Betting, false), "all have bet");
        while !now.over {
            for i in 0..n {
                let (before, text) = t.ask(i, Ask::Look);
                if before.over {
                    break;
                }
                // Only the open card, nobody's pick, no result.
                let raw: serde_json::Value = serde_json::from_str(&text).unwrap();
                assert_eq!(raw["walrus"].as_array().unwrap().len(), 1, "{text}");
                for word in ["stand", "decline", "\"win\"", "\"lose\"", "\"push\"", "\"blackjack\"", "gain", "seed"] {
                    assert!(!text.contains(word), "{word}: {text}");
                }
                let play = if before.phase == Phase::Asking { Play::Decline } else { Play::Stand };
                t.ask(i, Ask::Pick { round, beat: before.beat, play });
            }
            now = t.watch(0, None);
        }
        for i in 0..n {
            let (mine, _) = t.ask(i, Ask::Look);
            assert_eq!((mine.walrus.clone(), mine.owed.len() <= 1), (now.walrus.clone(), true));
            let owed = mine.owed[0];
            assert_eq!((owed.round, owed.staked, i64::from(owed.back) - 10), (round, 10, mine.mine().unwrap().gain.unwrap()));
            // The round opens, and holds for this friend.
            let promise = banada_core::fair::Promise { round, seal, seat: mine.me.unwrap() as u8, bet: 10, salt: i as u64 };
            assert_eq!(banada_core::fair::check(&promise, mine.proof.as_ref().unwrap(), &mine), Ok(()));
        }

        // Restarted in the middle of a round: what was owed is there still and
        // paid once, and the new bet is neither owed nor on the table.
        let next = t.watch(0, None).round;
        t.ask(0, Ask::Bet { round: next, amount: 25, fun: false, salt: 0, unit: Default::default(), sides: [0; 3], third: None, halves: false });
        t.server.stop();
        t.server = serve_inbox(&dir, |_| {});
        t.cards();
        let after = t.watch(0, None);
        assert_eq!((after.owed.len(), after.owed[0].round, after.me), (1, round, None));
        assert!(after.round != next && after.seats.iter().all(|c| c.bet == 0));
        assert!(t.ask(0, Ask::Got { round }).0.owed.is_empty());
        t.server.stop();
        t.server = serve_inbox(&dir, |_| {});
        assert!(t.watch(0, None).owed.is_empty());
        // A friend without a buddy to show is told so.
        fs::remove_file(banada_admin::usage::dir_for_site(&dir.site()).join("buddies.json")).unwrap();
        t.server.stop();
        t.server = serve_inbox(&dir, |_| {});
        assert_eq!(t.watch(0, None).word, Word::NoCard);
        t.server.stop();
    }
}

#[test]
fn held_questions_about_the_table_wake_at_once_and_at_the_deadline() {
    use banada_core::table::{Ask, Phase, BET_SECS, MAX_HELD};
    let dir = Dir::new("table-held");
    let t = Tablers::new(&dir, 3);
    t.ask(0, Ask::Sit { seat: None });
    let had = t.ask(1, Ask::Sit { seat: None }).0.rev;
    // A bet wakes them.
    let round = t.watch(0, None).round;
    let started = Instant::now();
    let bet = std::thread::scope(|s| {
        let held = s.spawn(|| t.watch(1, Some(had)));
        std::thread::sleep(Duration::from_millis(500));
        t.ask(0, Ask::Bet { round, amount: 10, fun: false, salt: 0, unit: Default::default(), sides: [0; 3], third: None, halves: false });
        held.join().unwrap()
    });
    assert!(bet.left_ms > 0 && started.elapsed() < Duration::from_secs(5));
    // So does the clock: the other never bets.
    let started = Instant::now();
    let dealt = t.watch(1, Some(bet.rev));
    assert!(dealt.phase != Phase::Betting || dealt.over, "{dealt:?}");
    let waited = started.elapsed();
    assert!(waited > Duration::from_secs(BET_SECS - 3) && waited < Duration::from_secs(BET_SECS + 3), "{waited:?}");
    // Only so many are held; more are told to come back.
    let rev = t.watch(2, None).rev;
    let ask = |i: usize| format!("GET /table?had={rev} HTTP/1.1\r\nHost: x\r\nCF-Connecting-IP: 10.0.0.{i}\r\nX-Banada-Id: {}\r\n\r\n", t.ids[2]);
    let held: Vec<TcpStream> = (0..MAX_HELD).map(|i| send_only(t.server.local_addr(), ask(i).as_bytes())).collect();
    std::thread::sleep(Duration::from_millis(300));
    let started = Instant::now();
    let more = t.watch(2, Some(rev));
    assert!(more.later && started.elapsed() < Duration::from_secs(3), "{more:?}");
    drop(held);
    // Stopping doesn't wait for them.
    let stopping = Instant::now();
    t.server.stop();
    assert!(stopping.elapsed() < Duration::from_secs(5));
}

#[test]
fn one_address_has_only_so_many_table_posts_an_hour() {
    let dir = Dir::new("table-limit");
    let t = Tablers::new(&dir, 1);
    let site = t.app(&t.ids[0]);
    let post = || site.post_status("/table", &serde_json::json!({})).unwrap();
    assert!((0..1500).all(|_| post() == 200));
    assert_eq!(post(), 429);
    t.server.stop();
}

// --------------------------------------------- Igloo Hold'em's table ---

const HOLDEM_KEYS: &str = "word rev later phase left_ms game kind shells late chairs key you real away reaction what n tell reserved \
    table hand step street button blinds level board pots bet turn seats stack folded all_in out cards last raise to end returned \
    amount winners won words five mine seat legal check call ticket settling queued places place pay tusk owed stake of knockouts \
    marks at";

/// Only known keys; and while somebody is to move with betting still open,
/// nobody else's cards.
fn holdem_answer(body: Vec<u8>) -> banada_core::holdem::Answer {
    fn keys(value: &serde_json::Value, text: &str) {
        match value {
            serde_json::Value::Object(map) => {
                for (key, value) in map {
                    assert!(HOLDEM_KEYS.split_whitespace().any(|k| k == key), "{key}: {text}");
                    keys(value, text);
                }
            }
            serde_json::Value::Array(list) => list.iter().for_each(|v| keys(v, text)),
            _ => {}
        }
    }
    let text = String::from_utf8_lossy(&body);
    keys(&serde_json::from_slice(&body).unwrap(), &text);
    let answer = banada_core::holdem::parse_answer(&body).unwrap();
    if let (banada_core::holdem::Phase::Acting, Some(table)) = (answer.phase, &answer.table) {
        let able = table.seats.iter().filter(|s| !s.out && !s.folded && !s.all_in).count();
        assert!(able <= 1 || table.seats.iter().all(|s| s.cards.is_empty()), "{text}");
    }
    answer
}

impl Tablers {
    fn holdem(&self, i: usize, ask: banada_core::holdem::Ask) -> banada_core::holdem::Answer {
        let (status, body) = self.app(&self.ids[i]).post_answer("/holdem", &serde_json::to_value(ask).unwrap()).unwrap();
        assert_eq!(status, 200);
        holdem_answer(body)
    }

    fn holdem_watch(&self, i: usize, had: Option<u64>) -> banada_core::holdem::Answer {
        let (status, body) = self.app(&self.ids[i]).wait_for_holdem(had).unwrap();
        assert_eq!(status, 200);
        holdem_answer(body)
    }

    /// The first `n` sit and the first deals. Friend `i`'s ticket is `100 + i`.
    fn begin_holdem(&self, n: usize, kind: banada_core::holdem::Kind) -> banada_core::holdem::Answer {
        use banada_core::holdem::Ask;
        let game = self.holdem_watch(0, None).game;
        for i in 0..n {
            let sat = self.holdem(i, Ask::Sit { game, ticket: 100 + i as u64, kind, seat: None });
            assert_eq!(sat.ticket, Some(100 + i as u64));
        }
        self.holdem(0, Ask::Deal { game })
    }

    /// The first `n` shove whenever it's their turn, until the game is written
    /// down.
    fn play_holdem(&self, n: usize) {
        use banada_core::holdem::{Ask, Move, Phase};
        let started = Instant::now();
        let mut rev = None;
        loop {
            let now = self.holdem_watch(0, rev);
            rev = Some(now.rev);
            if now.phase == Phase::Lobby {
                return;
            }
            for i in 0..n {
                let mine = self.holdem_watch(i, None);
                assert!(mine.settling || mine.phase == Phase::Lobby || mine.ticket == Some(100 + i as u64));
                let Some(table) = &mine.table else { continue };
                if mine.phase == Phase::Choosing {
                    self.holdem(i, Ask::Show { game: mine.game, hand: table.hand, cards: 0 });
                } else if let Some(legal) = mine.mine.as_ref().and_then(|m| m.legal) {
                    let play = match (legal.raise, legal.check) {
                        (Some((_, all)), _) => Move::Raise { to: all },
                        (None, true) => Move::Check,
                        (None, false) => Move::Call,
                    };
                    self.holdem(i, Ask::Move { game: mine.game, hand: table.hand, step: table.step, play });
                }
            }
            assert!(started.elapsed() < Duration::from_secs(600), "a game that doesn't end");
        }
    }
}

#[test]
fn whole_games_of_holdem_over_http() {
    use banada_core::{
        hands::Word,
        holdem::{Ask, Kind, Phase},
    };
    let play = |n: usize, kind: Kind| {
        let dir = Dir::new(&format!("holdem-{n}-{}", matches!(kind, Kind::Chips)));
        let mut t = Tablers::new(&dir, 6);
        let stake = match kind {
            Kind::Chips => 0,
            Kind::Shells(s) => s,
        };
        // Restarted in the lobby: the seats and tickets are gone, nothing owed.
        let game = t.holdem_watch(0, None).game;
        t.holdem(0, Ask::Sit { game, ticket: 1, kind, seat: None });
        assert!(t.cards().iter().any(|f| f.at_holdem), "Home can say so");
        t.server.stop();
        t.server = serve_inbox(&dir, |_| {});
        t.cards();
        let after = t.holdem_watch(0, None);
        assert_eq!((after.phase, after.ticket, after.kind, after.owed.len()), (Phase::Lobby, None, None, 0));
        assert_ne!(after.game, game);

        // Restarted mid-game: the same.
        let dealt = t.begin_holdem(n, kind);
        assert_eq!(dealt.phase, Phase::Acting);
        t.server.stop();
        t.server = serve_inbox(&dir, |_| {});
        t.cards();
        let after = t.holdem_watch(0, None);
        assert_eq!((after.phase, after.ticket, after.table.is_none(), after.owed.len()), (Phase::Lobby, None, true, 0));

        // A whole game.
        let dealt = t.begin_holdem(n, kind);
        let seats = dealt.chairs.iter().filter(|c| !c.key.is_empty()).count();
        let filled = if kind == Kind::Chips { n.max(4) } else { n };
        assert_eq!(seats, filled);
        t.play_holdem(n);
        let done = t.holdem_watch(0, None);
        let last = done.last.clone().unwrap();
        assert_eq!((last.places.len(), last.kind), (filled, Some(kind)));
        let pot: u32 = last.places.iter().map(|p| p.pay).sum();
        if kind != Kind::Chips {
            assert_eq!(pot, stake * n as u32);
        }
        let dues: Vec<_> = (0..n).map(|i| t.holdem_watch(i, None).owed).collect();
        for (i, owed) in dues.iter().enumerate() {
            assert_eq!(owed.len(), 1);
            assert_eq!((owed[0].ticket, owed[0].stake, owed[0].real, owed[0].of), (100 + i as u64, stake, n as u8, filled as u8));
        }
        // Three or more, won by a friend: the tusk, at the table and on Home.
        let winner = &last.places[0];
        let tusk = (n >= 3 && winner.real).then(|| winner.key.clone());
        assert_eq!(done.tusk, tusk);
        let holders: Vec<String> = t.cards().into_iter().filter(|f| f.tusk).map(|f| f.key).collect();
        assert_eq!(holders, tusk.into_iter().collect::<Vec<_>>());

        // Restarted with dues: there still, until each is got, once.
        t.server.stop();
        t.server = serve_inbox(&dir, |_| {});
        t.cards();
        for (i, owed) in dues.iter().enumerate() {
            assert_eq!(&t.holdem_watch(i, None).owed, owed);
            assert!(t.holdem(i, Ask::Got { ticket: 100 + i as u64 }).owed.is_empty());
        }
        t.server.stop();
        t.server = serve_inbox(&dir, |_| {});
        t.cards();
        assert!((0..n).all(|i| t.holdem_watch(i, None).owed.is_empty()));
        // A friend without a buddy to show is told so.
        fs::remove_file(banada_admin::usage::dir_for_site(&dir.site()).join("buddies.json")).unwrap();
        t.server.stop();
        t.server = serve_inbox(&dir, |_| {});
        assert_eq!(t.holdem_watch(0, None).word, Word::NoCard);
        t.server.stop();
    };
    std::thread::scope(|s| {
        for (n, kind) in [(2, Kind::Chips), (6, Kind::Chips), (2, Kind::Shells(25)), (6, Kind::Shells(100))] {
            s.spawn(move || play(n, kind));
        }
    });
}

#[test]
fn holdem_is_for_friends_with_small_posts() {
    use banada_core::identity::ClientId;
    let dir = Dir::new("holdem-refused");
    let t = Tablers::new(&dir, 1);
    let site = t.app(&t.ids[0]);
    let stranger = t.app(&"9".repeat(32));
    let look = serde_json::json!({});
    assert_eq!(stranger.post_status("/holdem", &look).unwrap(), 403);
    assert_eq!(stranger.wait_for_holdem(None).unwrap().0, 403);
    let id = ClientId { install_id: t.ids[0].clone(), usage: true, version: "0.32.0".into() };
    let url = format!("http://{}", t.server.local_addr());
    let signed = Server::new(&url).unwrap().signed_in(&id, "made-up").unwrap();
    assert_eq!(signed.post_status("/holdem", &look).unwrap(), 401);
    assert_eq!(signed.wait_for_holdem(None).unwrap().0, 401);
    assert_eq!(site.post_status("/holdem", &serde_json::json!({ "x": "y".repeat(300) })).unwrap(), 413);
    assert_eq!(site.post_status("/holdem", &serde_json::json!({ "peek": 1 })).unwrap(), 400);
    // So many an hour from one address (those two counted).
    assert!((0..1499).all(|_| site.post_status("/holdem", &look).unwrap() == 200));
    assert_eq!(site.post_status("/holdem", &look).unwrap(), 429);
    // Its own count: the other table is still open.
    assert_eq!(site.post_status("/table", &look).unwrap(), 200);
    t.server.stop();
}

#[test]
fn holdem_waits_while_the_list_of_pcs_cant_be_read() {
    use banada_core::holdem::{Ask, Kind};
    let dir = Dir::new("holdem-unread");
    let t = Tablers::new(&dir, 2);
    let game = t.holdem_watch(0, None).game;
    t.holdem(0, Ask::Sit { game, ticket: 100, kind: Kind::Chips, seat: None });
    let list = banada_admin::usage::dir_for_site(&dir.site()).join("approved.json");
    let good = fs::read(&list).unwrap();
    fs::write(&list, "{ nonsense").unwrap();
    let site = t.app(&t.ids[0]);
    assert_eq!(site.post_status("/holdem", &serde_json::json!({})).unwrap(), 503);
    assert_eq!(site.wait_for_holdem(None).unwrap().0, 503);
    fs::write(&list, good).unwrap();
    assert_eq!(t.holdem_watch(0, None).ticket, Some(100), "still in the seat");
    t.server.stop();
}

#[test]
fn held_questions_about_holdem_wake_on_a_move_and_at_the_deadline() {
    use banada_core::holdem::{Ask, Kind, Move, Phase, MAX_HELD};
    let dir = Dir::new("holdem-held");
    let t = Tablers::new(&dir, 2);
    let dealt = t.begin_holdem(2, Kind::Shells(25));
    let turn = dealt.table.as_ref().unwrap().turn.unwrap();
    let mover = usize::from(t.holdem_watch(1, None).mine.unwrap().seat == turn);
    let had = t.holdem_watch(1 - mover, None).rev;
    // A move wakes them.
    let started = Instant::now();
    let woken = std::thread::scope(|s| {
        let held = s.spawn(|| t.holdem_watch(1 - mover, Some(had)));
        std::thread::sleep(Duration::from_millis(500));
        let table = t.holdem_watch(mover, None).table.unwrap();
        t.holdem(mover, Ask::Move { game: dealt.game, hand: table.hand, step: table.step, play: Move::Fold });
        held.join().unwrap()
    });
    assert_eq!(woken.phase, Phase::Choosing);
    assert!(started.elapsed() < Duration::from_secs(4));
    // So does the clock: the winner doesn't choose.
    let started = Instant::now();
    let shown = t.holdem_watch(mover, Some(woken.rev));
    assert_eq!(shown.phase, Phase::Shown);
    let waited = started.elapsed();
    assert!(waited > Duration::from_millis(3500) && waited < Duration::from_secs(8), "{waited:?}");
    // Only so many are held; more are told to come back.
    let rev = t.holdem_watch(0, None).rev;
    let ask = |i: usize| format!("GET /holdem?had={rev} HTTP/1.1\r\nHost: x\r\nCF-Connecting-IP: 10.0.0.{i}\r\nX-Banada-Id: {}\r\n\r\n", t.ids[0]);
    let held: Vec<TcpStream> = (0..MAX_HELD).map(|i| send_only(t.server.local_addr(), ask(i).as_bytes())).collect();
    std::thread::sleep(Duration::from_millis(300));
    let started = Instant::now();
    let more = t.holdem_watch(0, Some(rev));
    assert!(more.later && started.elapsed() < Duration::from_secs(2), "{more:?}");
    drop(held);
    let stopping = Instant::now();
    t.server.stop();
    assert!(stopping.elapsed() < Duration::from_secs(5));
}

// ----------------------------------------------------- Stalled clients ---

/// A server with an inbox, with its limits set by `f`.
fn serve_inbox(dir: &Dir, f: impl FnOnce(&mut ServerOptions)) -> ServerHandle {
    let mut opts = ServerOptions::with_inbox(dir.site());
    opts.addr = "127.0.0.1:0".parse().unwrap();
    f(&mut opts);
    start_server(opts, quiet()).unwrap()
}

fn send_only(addr: SocketAddr, request: &[u8]) -> TcpStream {
    let mut stream = TcpStream::connect(addr).unwrap();
    stream.set_read_timeout(Some(Duration::from_secs(10))).unwrap();
    stream.write_all(request).unwrap();
    stream
}

/// The answer's status line, with whatever came with it.
fn first_line(stream: &mut TcpStream) -> String {
    let mut bytes = Vec::new();
    let mut byte = [0u8; 1];
    while !bytes.ends_with(b"\r\n") && matches!(stream.read(&mut byte), Ok(1)) {
        bytes.push(byte[0]);
    }
    String::from_utf8_lossy(&bytes).trim_end().to_owned()
}

/// A post that announces a body and sends one byte of it.
fn unfinished_post(addr: SocketAddr, ip: &str, length: u64) -> TcpStream {
    let id = "c".repeat(32);
    let head = format!("POST /report HTTP/1.1\r\nHost: x\r\nCF-Connecting-IP: {ip}\r\nX-Banada-Id: {id}\r\nContent-Length: {length}\r\n\r\n{{");
    send_only(addr, head.as_bytes())
}

fn download(addr: SocketAddr, ip: &str, path: &str) -> TcpStream {
    send_only(addr, format!("GET {path} HTTP/1.1\r\nHost: x\r\nCF-Connecting-IP: {ip}\r\n\r\n").as_bytes())
}

const INSTALLER: &str = "/app/banada-0.2.0-setup.exe";
const FEED: &str = "/app/latest.json";

fn site_with_installer(dir: &Dir, size: usize) {
    publish_site(dir, "http://localhost");
    write(&dir.site().join("app/banada-0.2.0-setup.exe"), &vec![7u8; size]);
    write(&dir.site().join("app/latest.json"), b"{}");
}

#[test]
fn unfinished_posts_never_hold_up_other_visitors() {
    let dir = Dir::new("unfinished");
    site_with_installer(&dir, 10);
    let server = serve_inbox(&dir, |o| (o.threads, o.per_address) = (4, 4));
    let addr = server.local_addr();
    // Every thread taken, then many more turned away mid-body.
    let mut held: Vec<TcpStream> = (0..40).map(|i| unfinished_post(addr, &format!("10.0.{i}.1"), 5000)).collect();
    assert!(first_line(&mut held[39]).contains("503"));
    let start = Instant::now();
    let answer = first_line(&mut download(addr, "10.9.9.9", FEED));
    assert!(answer.contains("503"), "{answer}");
    assert!(start.elapsed() < Duration::from_secs(5));
}

#[test]
fn a_stalled_connection_is_given_up() {
    let dir = Dir::new("stalled");
    site_with_installer(&dir, 10);
    let server = serve_inbox(&dir, |o| (o.threads, o.stall) = (2, Duration::from_millis(500)));
    let addr = server.local_addr();
    let mut posts: Vec<TcpStream> = (0..2).map(|i| unfinished_post(addr, &format!("10.0.{i}.1"), 5000)).collect();
    for p in &mut posts {
        assert!(first_line(p).contains("400"));
    }
    // The thread is free a moment after its answer.
    std::thread::sleep(Duration::from_millis(200));
    assert!(first_line(&mut download(addr, "10.9.9.9", FEED)).contains("200"));
}

#[test]
fn downloads_nobody_reads_are_given_up() {
    let dir = Dir::new("unread");
    site_with_installer(&dir, 30_000_000);
    let server = serve_inbox(&dir, |o| (o.threads, o.stall) = (2, Duration::from_millis(500)));
    let addr = server.local_addr();
    let _held: Vec<TcpStream> = (0..2).map(|i| download(addr, &format!("10.0.{i}.1"), INSTALLER)).collect();
    std::thread::sleep(Duration::from_millis(200));
    assert!(first_line(&mut download(addr, "10.9.9.9", FEED)).contains("503"));
    std::thread::sleep(Duration::from_secs(3));
    assert!(first_line(&mut download(addr, "10.9.9.9", FEED)).contains("200"));
}

#[test]
fn a_slow_download_that_keeps_moving_arrives_whole() {
    let dir = Dir::new("slow");
    site_with_installer(&dir, 12_000_000);
    let server = serve_inbox(&dir, |o| o.stall = Duration::from_secs(1));
    let mut stream = download(server.local_addr(), "10.0.0.1", INSTALLER);
    // Much longer than the stall time in all, never that long without reading.
    let start = Instant::now();
    let (mut total, mut buf) = (0usize, vec![0u8; 512 * 1024]);
    loop {
        std::thread::sleep(Duration::from_millis(150));
        match stream.read(&mut buf).unwrap() {
            0 => break,
            n => total += n,
        }
    }
    assert!(total > 12_000_000, "{total}");
    assert!(start.elapsed() > Duration::from_secs(3));
}

#[test]
fn one_address_gets_only_its_share() {
    let dir = Dir::new("share");
    site_with_installer(&dir, 30_000_000);
    let server = serve_inbox(&dir, |o| (o.threads, o.per_address) = (8, 2));
    let addr = server.local_addr();
    // Two addresses of one IPv6 /64 count as one.
    let held: Vec<TcpStream> = ["2001:db8::1", "2001:db8::2"].iter().map(|ip| download(addr, ip, INSTALLER)).collect();
    std::thread::sleep(Duration::from_millis(200));
    assert!(first_line(&mut download(addr, "2001:db8::3", FEED)).contains("503"));
    assert!(first_line(&mut download(addr, "2001:db8:0:1::1", FEED)).contains("200"));
    // Requests with no address share the total only.
    for _ in 0..3 {
        assert_eq!(get(addr, "/app/latest.json").status, 200);
    }
    drop(held);
}

#[test]
fn a_huge_announced_body_is_refused_and_nothing_more() {
    let dir = Dir::new("huge");
    site_with_installer(&dir, 10);
    let server = serve_inbox(&dir, |o| o.stall = Duration::from_millis(500));
    let addr = server.local_addr();
    for path in ["/report", "/help/history", "/nothing"] {
        let head = format!("POST {path} HTTP/1.1\r\nHost: x\r\nContent-Length: 999999999999999\r\n\r\nx");
        let answer = first_line(&mut send_only(addr, head.as_bytes()));
        assert!(answer.contains("413") || answer.contains("404"), "{path}: {answer}");
    }
    std::thread::sleep(Duration::from_secs(1));
    assert_eq!(get(addr, FEED).status, 200);
}

#[test]
fn a_held_doorbell_outlasts_the_stall_time() {
    use banada_admin::{access::Access, usage};
    let dir = Dir::new("long-poll");
    publish_site(&dir, "http://localhost");
    let folder = usage::dir_for_site(&dir.site());
    let id = "a".repeat(32);
    let mut access = Access::default();
    access.set_approved(&id, true).unwrap();
    access.save(&folder).unwrap();
    let server = serve_inbox(&dir, |o| o.stall = Duration::from_millis(500));
    let addr = server.local_addr();
    let ask = |query: &str| request(addr, "GET", &format!("/wait{query}"), &format!("X-Banada-Id: {id}\r\n"));
    let stamp = |r: &Reply| serde_json::from_slice::<serde_json::Value>(&r.body).unwrap()["stamp"].as_str().unwrap().to_owned();
    let had = stamp(&ask(""));
    let ringer = std::thread::spawn({
        let catalog = dir.site().join("catalog.json");
        move || {
            std::thread::sleep(Duration::from_secs(2));
            let mut bytes = fs::read(&catalog).unwrap();
            bytes.push(b'\n');
            fs::write(&catalog, bytes).unwrap();
        }
    });
    let start = Instant::now();
    let answer = ask(&format!("?had={had}"));
    assert_eq!(answer.status, 200);
    assert!(start.elapsed() > Duration::from_millis(1500) && stamp(&answer) != had);
    ringer.join().unwrap();
}

// --------------------------------------------- Accounts and install ids ---

fn boys() -> Option<banada_admin::accounts::ChosenRole> {
    Some(banada_admin::accounts::ChosenRole { id: "900".into(), name: "the boys".into() })
}

fn holder() -> banada_admin::accounts::Heard {
    banada_admin::accounts::Heard { member: true, role: boys(), has_role: Some(true) }
}

fn unix_now() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs()
}

fn person(id: &str, name: &str) -> banada_admin::accounts::Profile {
    banada_admin::accounts::Profile { id: id.into(), username: name.into(), ..Default::default() }
}

#[test]
fn an_install_id_alone_does_not_act_for_an_account() {
    use banada_admin::{access::Access, accounts, usage};
    use banada_core::{
        buddy::{Buddy, Card, CardPost},
        pc_card::PcCard,
        remote_help::{new_password, new_session, HelpPost},
    };
    let dir = Dir::new("claimed");
    publish_site(&dir, "http://localhost");
    let folder = usage::dir_for_site(&dir.site());
    let desk = "a".repeat(32);
    let mut access = Access { on: true, ..Access::default() };
    access.set_approved(&desk, true).unwrap();
    access.save(&folder).unwrap();
    let token = accounts::sign_in(&folder, &desk, &person("1000001", "sam"), Some(&holder()), None, unix_now()).unwrap();
    let server = serve_inbox(&dir, |_| ());
    let addr = server.local_addr();
    let post = |path: &str, token: Option<&str>, body: String| {
        let auth = token.map_or_else(String::new, |t| format!("Authorization: Bearer {t}\r\n"));
        let head = format!("POST {path} HTTP/1.1\r\nHost: x\r\nX-Banada-Id: {desk}\r\n{auth}Content-Length: {}\r\n\r\n", body.len());
        raw(addr, format!("{head}{body}").as_bytes())
    };
    let help = |token| {
        let ask = HelpPost::Ask { session: new_session(), remote_id: "123456789".into(), password: new_password().unwrap(), pc: None };
        post("/help", token, serde_json::to_string(&ask).unwrap()).status
    };
    assert_eq!((help(None), help(Some("made-up")), help(Some(&token))), (401, 401, 200));

    let card = Card { name: "Pixel".into(), buddy: Buddy::of(&desk), days: 1, hat: None, best: 0, extra: 0, feats: vec![], grown: None, night: None, worn: None, pulse: vec![], deck: None, camo: None };
    let pc = PcCard { processor: "Fast One".into(), ..PcCard::default() };
    let lineup = |token, pc: Option<PcCard>| {
        let body = CardPost { card: Some(card.clone()), pc, ..CardPost::default() };
        post("/buddies", token, serde_json::to_string(&body).unwrap())
    };
    let shared = || fs::read_to_string(folder.join("buddies.json")).unwrap().contains("Fast One");
    assert_eq!(lineup(Some(token.as_str()), Some(pc.clone())).status, 200);
    assert!(shared());
    // Without the session nothing is told and nothing is added, but turning a
    // switch off still takes away what this PC shared.
    let answer = lineup(None, None);
    assert_eq!((answer.status, answer.body.as_slice()), (403, &b"sign in first\n"[..]));
    assert!(!shared());
    assert_eq!(lineup(None, Some(pc)).status, 403);
    assert!(!shared());
    // Packs still go by the id.
    assert_eq!(request(addr, "GET", "/catalog.json", &format!("X-Banada-Id: {desk}\r\n")).status, 200);
}

#[test]
fn a_member_who_left_is_noticed_in_the_background() {
    use banada_admin::{access::Access, accounts, discord::BotLink, usage};
    let dir = Dir::new("recheck");
    publish_site(&dir, "http://localhost");
    let folder = usage::dir_for_site(&dir.site());
    let workspace = folder.parent().unwrap().to_owned();
    // Both joined two days ago; only Jo is still there.
    let then = unix_now() - 2 * 86_400;
    let (desk, jos) = ("a".repeat(32), "c".repeat(32));
    accounts::sign_in(&folder, &desk, &person("1000001", "sam"), Some(&holder()), None, then).unwrap();
    accounts::sign_in(&folder, &jos, &person("1000002", "jo"), Some(&holder()), None, then).unwrap();
    let jo_only = || vec!["1000002".to_owned()];
    let fake = fake_discord(Arc::new(Mutex::new(FakeBot { members: jo_only(), boys: jo_only(), ..FakeBot::default() })));
    accounts::SignInSettings { role: boys(), ..Default::default() }.save(&workspace).unwrap();
    let link: BotLink = serde_json::from_value(serde_json::json!({ "url": fake, "token": "bot-token" })).unwrap();
    banada_admin::discord::save(&workspace, &link).unwrap();
    let _server = serve_inbox(&dir, |o| o.recheck_every = Duration::from_millis(100));
    let checked = |id: &str| accounts::Accounts::read(&folder).unwrap().accounts[id].checked;
    let deadline = Instant::now() + Duration::from_secs(10);
    while (checked("1000001") == then || checked("1000002") == then) && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(50));
    }
    let all = accounts::Accounts::read(&folder).unwrap();
    let (sam, jo) = (&all.accounts["1000001"], &all.accounts["1000002"]);
    assert_eq!((sam.approved, sam.denied, jo.approved), (false, false, true));
    let access = Access::read(&folder).unwrap();
    assert!(!access.is_approved(&desk) && access.is_approved(&jos));
}

#[test]
fn a_second_account_waits_for_the_first_to_sign_out() {
    use banada_admin::{accounts, accounts::SignInSettings, usage};
    use banada_core::account::{SignIn, REDIRECT};
    let dir = Dir::new("second");
    publish_site(&dir, "http://localhost");
    let folder = usage::dir_for_site(&dir.site());
    let workspace = folder.parent().unwrap().to_owned();
    let desk = "a".repeat(32);
    let fake = fake_discord(Arc::default());
    SignInSettings { client_secret: "hush".into(), ..Default::default() }.save(&workspace).unwrap();
    let held = accounts::sign_in(&folder, &desk, &person("1000001", "sam"), Some(&holder()), None, unix_now()).unwrap();
    let server = serve_inbox(&dir, |o| o.discord_api = fake);
    let sign_in = |token: Option<&str>| {
        let ask = SignIn { code: "jo".into(), code_verifier: "v".into(), redirect_uri: REDIRECT.into() };
        let body = serde_json::to_string(&ask).unwrap();
        let auth = token.map_or_else(String::new, |t| format!("Authorization: Bearer {t}\r\n"));
        let head = format!("POST /auth/discord HTTP/1.1\r\nHost: x\r\nX-Banada-Id: {desk}\r\n{auth}Content-Length: {}\r\n\r\n", body.len());
        raw(server.local_addr(), format!("{head}{body}").as_bytes()).status
    };
    assert_eq!(sign_in(None), 409);
    assert_eq!(sign_in(Some(&held)), 200);
}

#[test]
fn only_a_definite_answer_about_the_role_ends_an_approval() {
    use banada_admin::{accounts, accounts::ChosenRole, accounts::SignInSettings, discord::BotLink, usage};
    let dir = Dir::new("roles");
    publish_site(&dir, "http://localhost");
    let folder = usage::dir_for_site(&dir.site());
    let workspace = folder.parent().unwrap().to_owned();
    let then = unix_now() - 2 * 86_400;
    accounts::sign_in(&folder, &"a".repeat(32), &person("1000001", "sam"), Some(&holder()), None, then).unwrap();
    // Sam is in the server, but the bot is from before roles.
    let bot = Arc::new(Mutex::new(FakeBot { members: vec!["1000001".into()], old: true, ..FakeBot::default() }));
    let fake = fake_discord(bot.clone());
    let link: BotLink = serde_json::from_value(serde_json::json!({ "url": fake, "token": "bot-token" })).unwrap();
    banada_admin::discord::save(&workspace, &link).unwrap();
    SignInSettings { role: boys(), ..Default::default() }.save(&workspace).unwrap();
    let account = || accounts::Accounts::read(&folder).unwrap().accounts["1000001"].clone();
    let wait = |done: &dyn Fn() -> bool| {
        let deadline = Instant::now() + Duration::from_secs(20);
        while !done() && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(20));
        }
        assert!(done());
    };
    // A new server each time: the old one asks about the unsure only hourly.
    let run = || serve_inbox(&dir, |o| o.recheck_every = Duration::from_millis(50));
    for deleted in [false, true] {
        {
            let mut bot = bot.lock().unwrap();
            (bot.asked, bot.old, bot.deleted) = (0, !deleted, deleted);
        }
        let server = run();
        wait(&|| bot.lock().unwrap().asked > 0);
        std::thread::sleep(Duration::from_millis(300));
        assert_eq!((account().approved, account().checked), (true, then), "deleted: {deleted}");
        assert_eq!(bot.lock().unwrap().asked, 1, "not over and over");
        server.stop();
    }
    // The role is there and Sam has it: checked. Then another role is chosen,
    // which doesn't wait for tomorrow.
    {
        let mut bot = bot.lock().unwrap();
        (bot.deleted, bot.old) = (false, false);
        bot.boys = vec!["1000001".into()];
    }
    let _server = run();
    wait(&|| account().checked > then);
    assert!(account().approved);
    let visitor = Some(ChosenRole { id: "901".into(), name: "visitor".into() });
    SignInSettings { role: visitor, ..Default::default() }.save(&workspace).unwrap();
    wait(&|| !account().approved);
    assert_eq!((account().denied, account().checked_role.as_deref()), (false, Some("901")));
}

#[test]
fn a_buddy_moves_in_once_the_account_is_approved() {
    use banada_admin::{access::Access, accounts, accounts::ApprovedBy, accounts::SignInSettings, buddies::Lineup, discord::BotLink, usage};
    use banada_core::{
        account::{SignIn, SignedIn, REDIRECT},
        buddy::{Buddy, Card, CardPost},
    };
    let dir = Dir::new("movein");
    publish_site(&dir, "http://localhost");
    let folder = usage::dir_for_site(&dir.site());
    let workspace = folder.parent().unwrap().to_owned();
    let (desk, jos) = ("a".repeat(32), "c".repeat(32));
    let mut access = Access { on: true, ..Access::default() };
    access.set_approved(&desk, true).unwrap();
    access.set_approved(&jos, true).unwrap();
    access.save(&folder).unwrap();
    let both = vec!["1000001".to_owned(), "1000002".to_owned()];
    let bot = Arc::new(Mutex::new(FakeBot { members: both, ..FakeBot::default() }));
    let fake = fake_discord(bot.clone());
    let link: BotLink = serde_json::from_value(serde_json::json!({ "url": fake, "token": "bot-token" })).unwrap();
    banada_admin::discord::save(&workspace, &link).unwrap();
    SignInSettings { client_secret: "hush".into(), required: false, role: boys(), friends_role: None }.save(&workspace).unwrap();
    let server = serve_inbox(&dir, |o| o.discord_api = fake);
    let post = |path: &str, id: &str, token: Option<&str>, body: String| {
        let auth = token.map_or_else(String::new, |t| format!("Authorization: Bearer {t}\r\n"));
        let head = format!("POST {path} HTTP/1.1\r\nHost: x\r\nX-Banada-Id: {id}\r\n{auth}Content-Length: {}\r\n\r\n", body.len());
        raw(server.local_addr(), format!("{head}{body}").as_bytes())
    };
    let buddies = |id: &str, name: &str, token: Option<&str>| {
        let card = Card { name: name.into(), buddy: Buddy::of(id), days: 1, hat: None, best: 0, extra: 0, feats: vec![], grown: None, night: None, worn: None, pulse: vec![], deck: None, camo: None };
        let body = CardPost { card: Some(card), ..CardPost::default() };
        post("/buddies", id, token, serde_json::to_string(&body).unwrap()).status
    };
    let sign_in = |id: &str, code: &str| {
        let ask = SignIn { code: code.into(), code_verifier: "v".into(), redirect_uri: REDIRECT.into() };
        let answer = post("/auth/discord", id, None, serde_json::to_string(&ask).unwrap());
        serde_json::from_slice::<SignedIn>(&answer.body).unwrap()
    };
    let kept = |account: &str| Lineup::open(&folder).keep_of(account).map(|k| k.name);

    assert_eq!((buddies(&desk, "Pixel", None), buddies(&jos, "Bolt", None)), (200, 200));
    let (sam, jo) = (sign_in(&desk, "sam"), sign_in(&jos, "jo"));
    assert!(!sam.me.approved && !jo.me.approved);
    assert_eq!((kept("1000001"), kept("1000002")), (None, None), "not before they are let in");
    assert_eq!(buddies(&desk, "Pixel", Some(&sam.token)), 403);
    assert_eq!(kept("1000001"), None);
    // The owner says yes: at the next request the buddy arrives.
    accounts::approve(&folder, "1000001").unwrap();
    assert_eq!(buddies(&desk, "Pixel", Some(&sam.token)), 200);
    assert_eq!(kept("1000001").as_deref(), Some("Pixel"));
    // Jo gets the role while waiting: the same, without the owner.
    bot.lock().unwrap().boys.push("1000002".into());
    assert_eq!(buddies(&jos, "Bolt", Some(&jo.token)), 200);
    assert_eq!(kept("1000002").as_deref(), Some("Bolt"));
    assert_eq!(accounts::Accounts::read(&folder).unwrap().accounts["1000002"].approved_by, Some(ApprovedBy::Role));
}

/// `POST /village`: for friends only, small, taken for once, and everyone's
/// doorbell rings.
#[test]
fn the_village_is_for_friends_and_rings_the_doorbell() {
    use banada_admin::{access::Access, usage};
    use banada_core::{
        buddy::{parse_lineup, Buddy, Card, CardPost},
        doorbell::{Answer, Ring},
        identity::ClientId,
        net::Posted,
        village::{parse_village, Act, Ask, Once, Reply, Word},
    };
    let dir = Dir::new("village");
    publish_site(&dir, "http://localhost");
    let folder = usage::dir_for_site(&dir.site());
    let (sam, jo) = ("a".repeat(32), "c".repeat(32));
    let mut access = Access { on: false, ..Access::default() };
    access.set_approved(&sam, true).unwrap();
    access.set_approved(&jo, true).unwrap();
    access.save(&folder).unwrap();
    let mut opts = ServerOptions::with_inbox(dir.site());
    opts.addr = "127.0.0.1:0".parse().unwrap();
    let server = start_server(opts, quiet()).unwrap();
    let base = format!("http://{}", server.local_addr());
    let site = |id: &str| Server::new(&base).unwrap().identified(&ClientId { install_id: id.into(), usage: true, version: "0.31.0".into() }).unwrap();
    let card = |name: &str| {
        let card = Card { name: name.into(), buddy: Buddy::of(name), days: 3, hat: None, best: 0, extra: 0, feats: vec![], grown: None, night: None, worn: None, pulse: vec![], deck: None, camo: None };
        serde_json::to_value(CardPost { card: Some(card), spot: vec!["flag".into()], ..CardPost::default() }).unwrap()
    };
    let lineup = |id: &str, name: &str| site(id).post_for_answer("/buddies", &card(name)).unwrap();
    let ask = |n: u32| serde_json::to_value(Ask { id: format!("p{n:032x}"), act: Act::Use, thing: "cocoa".into(), shells: 80u32.into(), ends_in: 600, void: false }).unwrap();
    let post = |id: &str, body: &serde_json::Value| match site(id).post_once("/village", body) {
        Posted::Answer(status, bytes) => (status, serde_json::from_slice::<Reply>(&bytes).ok()),
        other => panic!("{other:?}"),
    };

    // Without a card nothing of theirs goes out.
    assert_eq!(post(&sam, &ask(1)).1.map(|r| (r.word, r.taken)), Some((Word::No, 0)));
    lineup(&sam, "Pixel");
    lineup(&jo, "Moose");
    // Strangers, a session that makes no sense, a long body and a wrong id.
    assert_eq!(post(&"b".repeat(32), &ask(2)).0, 403);
    let body = ask(2).to_string();
    let head = |extra: &str, len: usize| format!("POST /village HTTP/1.1\r\nHost: x\r\nX-Banada-Id: {sam}\r\n{extra}Content-Length: {len}\r\n\r\n");
    let bad = head("Authorization: Bearer nonsense\r\n", body.len());
    assert_eq!(raw(server.local_addr(), format!("{bad}{body}").as_bytes()).status, 401);
    assert_eq!(raw(server.local_addr(), format!("{}{}", head("", 1025), " ".repeat(1025)).as_bytes()).status, 413);
    assert_eq!(post(&sam, &serde_json::json!({ "id": "p1", "act": "use", "thing": "cocoa", "shells": 80 })).0, 400);
    assert_eq!(request(server.local_addr(), "GET", "/village", "").status, 404);

    // The doorbell Jo holds rings when Sam's round of cocoa goes out.
    let wait = |had: Option<&str>| {
        let (status, bytes) = site(&jo).wait_for_ring(had).unwrap();
        assert_eq!(status, 200);
        serde_json::from_slice::<Answer>(&bytes).unwrap()
    };
    let had = wait(None).stamp;
    let started = Instant::now();
    std::thread::scope(|s| {
        s.spawn(|| {
            std::thread::sleep(Duration::from_millis(700));
            let (status, reply) = post(&sam, &ask(3));
            let reply = reply.unwrap();
            assert_eq!((status, reply.word, reply.taken), (200, Word::Ok, 80));
            assert_eq!(reply.village.unwrap().left["cocoa"], 0);
        });
        assert_eq!(wait(Some(&had)).ring, [Ring::Visits]);
    });
    assert!(started.elapsed() < Duration::from_secs(5), "{:?}", started.elapsed());

    // The lineup has the village and the spots; an app from before reads the rest.
    let answer = lineup(&jo, "Moose");
    let village = parse_village(&answer).unwrap();
    assert_eq!((village.out[0].thing, village.left["cocoa"], village.closed), (Once::Cocoa, 1, false));
    let friends = parse_lineup(&answer).unwrap();
    let pixel = friends.iter().find(|f| f.card.name == "Pixel").unwrap();
    assert_eq!((pixel.spot.as_slice(), &pixel.key), (["flag".to_owned()].as_slice(), &village.out[0].by));
    // A chip fills a pot; friends see the sum and a first name.
    let chip = serde_json::to_value(Ask { id: format!("p{:032x}", 9), act: Act::Chip, thing: "bell".into(), shells: 50u32.into(), ends_in: 0, void: false }).unwrap();
    let (status, reply) = post(&sam, &chip);
    assert_eq!((status, reply.map(|r| (r.word, r.taken))), (200, Some((Word::Ok, 50))));
    let pot = parse_village(&lineup(&jo, "Moose")).unwrap().pots["bell"].clone();
    assert_eq!(pot.put, 50);
    // A damaged village is left as it is: closed, and 503.
    fs::write(folder.join("village.json"), b"{oops").unwrap();
    assert_eq!(post(&sam, &ask(4)).0, 503);
    let village = parse_village(&lineup(&jo, "Moose")).unwrap();
    assert!(village.closed && village.out.is_empty());
    assert_eq!(fs::read(folder.join("village.json")).unwrap(), b"{oops");
    server.stop();
}

#[test]
fn a_signed_in_friend_links_their_minecraft_name() {
    use banada_admin::{accounts, accounts::SignInSettings, discord::BotLink, mc_friends::McSettings, usage};
    use banada_core::identity::ClientId;
    let dir = Dir::new("minecraft");
    publish_site(&dir, "http://localhost");
    let folder = usage::dir_for_site(&dir.site());
    let workspace = folder.parent().unwrap().to_owned();
    let (sams, jos) = ("a".repeat(32), "c".repeat(32));
    let now = unix_now();
    let sam = accounts::sign_in(&folder, &sams, &person("1000001", "sam"), Some(&holder()), None, now).unwrap();
    let jo = accounts::sign_in(&folder, &jos, &person("1000002", "jo"), Some(&holder()), None, now).unwrap();
    let fake = fake_discord(Arc::new(Mutex::new(FakeBot::default())));
    let link: BotLink = serde_json::from_value(serde_json::json!({ "url": fake, "token": "bot-token" })).unwrap();
    banada_admin::discord::save(&workspace, &link).unwrap();
    SignInSettings { client_secret: "hush".into(), role: boys(), ..Default::default() }.save(&workspace).unwrap();
    let server = serve_inbox(&dir, |o| o.mojang_api = fake.clone());
    let addr = server.local_addr();
    let save = |pc: &str, token: Option<&str>, name: serde_json::Value| {
        let id = ClientId { install_id: pc.into(), usage: true, version: "0.23.0".into() };
        let site = Server::new(&format!("http://{addr}")).unwrap();
        let site = match token {
            Some(token) => site.signed_in(&id, token).unwrap(),
            None => site.identified(&id).unwrap(),
        };
        let (status, body) = site.post_answer("/account/minecraft", &serde_json::json!({ "name": name })).unwrap();
        (status, String::from_utf8_lossy(&body).into_owned())
    };
    let mc = dir.path().join("mc");
    fs::create_dir_all(&mc).unwrap();
    fs::write(mc.join("server.properties"), "online-mode=true\n").unwrap();
    let listed = || fs::read_to_string(mc.join("banada-friends.json")).unwrap_or_default();

    // Off until the owner turns it on.
    assert_eq!(save(&sams, Some(&sam), "Steve".into()).0, 404);
    McSettings { on: true, server: Some(mc.clone()) }.save(&workspace).unwrap();
    // An approved PC without a session never counts.
    assert_eq!(save(&sams, None, "Steve".into()).0, 401);
    assert_eq!(save(&sams, Some("made-up"), "Steve".into()).0, 401);
    assert_eq!(save(&sams, Some(&sam), "no spaces".into()).0, 400);
    assert_eq!(save(&sams, Some(&sam), "Nobody".into()).0, 422);
    assert_eq!(save(&sams, Some(&sam), "down".into()).0, 502);

    let (status, answer) = save(&sams, Some(&sam), "steve".into());
    assert_eq!((status, answer.as_str()), (200, r#"{"name":"Steve"}"#));
    assert!(listed().contains("Steve") && listed().contains(&"1".repeat(32)), "{}", listed());
    assert!(!listed().contains("1000001"), "never the Discord id");
    assert_eq!(save(&jos, Some(&jo), "Steve".into()).0, 409);

    // The owner takes their approval back: the list follows by itself.
    accounts::unapprove(&folder, "1000001").unwrap();
    let deadline = Instant::now() + Duration::from_secs(20);
    while listed().contains("Steve") && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(50));
    }
    assert!(!listed().contains("Steve"), "{}", listed());
    assert_eq!(save(&sams, Some(&sam), "Alex".into()).0, 403);

    // And unlinking.
    assert_eq!(save(&jos, Some(&jo), "Alex".into()).0, 200);
    assert!(listed().contains("Alex"));
    assert_eq!(save(&jos, Some(&jo), serde_json::Value::Null), (200, r#"{"name":null}"#.to_owned()));
    assert!(!listed().contains("Alex"));
    server.stop();
}

#[test]
fn play_in_voice_goes_to_the_bot_as_whoever_is_signed_in() {
    use banada_admin::{accounts, accounts::SignInSettings, discord::BotLink, usage};
    use banada_core::identity::ClientId;
    let dir = Dir::new("voice");
    publish_site(&dir, "http://localhost");
    let folder = usage::dir_for_site(&dir.site());
    let workspace = folder.parent().unwrap().to_owned();
    let (sams, jos) = ("a".repeat(32), "c".repeat(32));
    let now = unix_now();
    let sam = accounts::sign_in(&folder, &sams, &person("1000001", "sam"), Some(&holder()), None, now).unwrap();
    let jo = accounts::sign_in(&folder, &jos, &person("1000002", "jo"), Some(&holder()), None, now).unwrap();
    SignInSettings { client_secret: "hush".into(), role: boys(), ..Default::default() }.save(&workspace).unwrap();
    let server = serve_inbox(&dir, |_| {});
    let addr = server.local_addr();
    let play = |pc: &str, token: Option<&str>, title: &str| {
        let id = ClientId { install_id: pc.into(), usage: true, version: "0.31.0".into() };
        let site = Server::new(&format!("http://{addr}")).unwrap();
        let site = match token {
            Some(token) => site.signed_in(&id, token).unwrap(),
            None => site.identified(&id).unwrap(),
        };
        // Who is asking is the site's to say, whatever the app sends.
        let body = serde_json::json!({ "title": title, "artist": "The Floes", "position": 61, "discordId": "1000001" });
        let (status, answer) = site.post_answer("/voice", &body).unwrap();
        (status, String::from_utf8_lossy(&answer).into_owned())
    };

    // No bot set up: nothing to ask.
    assert_eq!(play(&sams, Some(&sam), "Night Drive").0, 404);
    let fake = fake_discord(Arc::new(Mutex::new(FakeBot::default())));
    let link: BotLink = serde_json::from_value(serde_json::json!({ "url": fake, "token": "bot-token" })).unwrap();
    banada_admin::discord::save(&workspace, &link).unwrap();
    // An approved PC without a session never counts.
    assert_eq!(play(&sams, None, "Night Drive").0, 401);
    assert_eq!(play(&sams, Some("made-up"), "Night Drive").0, 401);
    assert_eq!(play(&sams, Some(&sam), "  ").0, 400);
    assert_eq!(play(&sams, Some(&sam), "Night Drive"), (200, r#"{"result":"playing"}"#.to_owned()));
    assert_eq!(play(&jos, Some(&jo), "Night Drive"), (200, r#"{"result":"not_in_voice"}"#.to_owned()));
    // Six a minute each: three are spent (no bot, no title, the one that played).
    for _ in 0..3 {
        assert_eq!(play(&sams, Some(&sam), "Night Drive").0, 200);
    }
    assert_eq!(play(&sams, Some(&sam), "Night Drive").0, 429);
    assert_eq!(play(&jos, Some(&jo), "Night Drive").0, 200);
    server.stop();
}

#[test]
fn the_music_pack_is_only_for_approved_friends_and_only_with_access_control() {
    use banada_admin::{access::Access, block::Blocked, block::Who, music, usage};
    use banada_core::{fetch, identity::ClientId};
    use ed25519_dalek::SigningKey;
    let dir = Dir::new("music");
    fs::create_dir_all(dir.site()).unwrap();
    let key = SigningKey::from_bytes(&[5; 32]);
    let from = dir.path().join("from");
    let track = [b"OggS".as_slice(), &big_file()].concat();
    write(&from.join("night-3.ogg"), &track);
    let pack = music::publish_music(&dir.site(), &from, &key).unwrap();
    let file = format!("/music/{}", pack.tracks[0].sha256);
    let data = usage::dir_for_site(&dir.site());
    let mut opts = ServerOptions::with_inbox(dir.site());
    opts.addr = "127.0.0.1:0".parse().unwrap();
    let server = start_server(opts, quiet()).unwrap();
    let addr = server.local_addr();
    let friend = "X-Banada-Id: aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa\r\n";
    let stranger = "X-Banada-Id: bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb\r\n";
    let paths = ["/music.json", "/music.json.sig", file.as_str()];

    // Access control off: there is no pack, for anyone.
    for path in paths {
        for who in ["", friend, stranger] {
            assert_eq!(request(addr, "GET", path, who).status, 404, "{path} {who}");
        }
    }

    let mut access = Access { on: true, ..Access::default() };
    access.set_approved("aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa", true).unwrap();
    access.save(&data).unwrap();
    for path in paths {
        let got = request(addr, "GET", path, friend);
        assert_eq!((got.status, got.header("Cache-Control")), (200, Some("private, no-store")), "{path}");
        assert_eq!(request(addr, "GET", path, stranger).status, 403, "{path}");
        assert_eq!(request(addr, "GET", path, "").status, 403, "{path}");
    }
    // Only these shapes.
    for path in ["/music", "/music/", "/music/../approved.json", "/music/abc", "/blobs/music.json"] {
        assert_eq!(request(addr, "GET", path, friend).status, 404, "{path}");
    }

    // The app's side: checked against the key, downloaded and verified.
    let id = ClientId { install_id: "a".repeat(32), version: "1.0.0".into(), usage: false };
    let client = |public| Server::new(&format!("http://{addr}")).unwrap().identified(&id).unwrap().verified(public);
    let got = client(key.verifying_key()).fetch_music().unwrap();
    assert_eq!(got, pack);
    let want = fetch::Want { sha256: &got.tracks[0].sha256, size: got.tracks[0].size, what: "night-3.ogg" };
    let part = dir.path().join("night-3.ogg.part");
    let live = client(key.verifying_key());
    fetch::download_blob(&live.music_files(), want, &part, &AtomicBool::new(false), &mut |_| {}).unwrap();
    assert_eq!(fs::read(&part).unwrap(), track);
    // Signed by somebody else, or no key: refused.
    assert!(client(SigningKey::from_bytes(&[6; 32]).verifying_key()).fetch_music().is_err());
    assert!(Server::new(&format!("http://{addr}")).unwrap().identified(&id).unwrap().fetch_music().is_err());

    // A blocked friend gets nothing.
    let mut blocked = Blocked::default();
    blocked.set(&Who::Id("a".repeat(32)), true).unwrap();
    blocked.save(&data).unwrap();
    for path in paths {
        assert_eq!(request(addr, "GET", path, friend).status, 403, "{path}");
    }
}

#[test]
fn the_owner_alone_gets_a_private_release_and_stays_in_while_closed() {
    use banada_admin::private::{self, Owner};
    const ME: &str = "X-Banada-Id: aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa\r\n";
    const JOSH: &str = "X-Banada-Id: bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb\r\n";
    let dir = Dir::new("owner-first");
    publish_site(&dir, "http://localhost");
    let feed = |site: &Path, v: &str| {
        write(&site.join("app").join("latest.json"), format!("{{\"version\":\"{v}\"}}").as_bytes());
        write(&site.join("app").join(format!("banada-{v}-setup.exe")), v.as_bytes());
    };
    feed(&dir.site(), "0.32.0");
    feed(&private::dir_for_site(&dir.site()), "0.33.0");
    let usage = banada_admin::usage::dir_for_site(&dir.site());
    let mut owner = Owner { pcs: ["aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa".to_owned()].into(), ..Owner::default() };
    owner.save(&usage).unwrap();
    let mut opts = ServerOptions::with_inbox(dir.site());
    opts.addr = "127.0.0.1:0".parse().unwrap();
    let server = start_server(opts, quiet()).unwrap();
    let addr = server.local_addr();
    let ask = |path: &str, id: &str| request(addr, "GET", path, id);
    let text = |r: &Reply| String::from_utf8_lossy(&r.body).into_owned();

    assert!(text(&ask("/app/latest.json", ME)).contains("0.33.0"));
    let exe = ask("/app/banada-0.33.0-setup.exe", ME);
    assert_eq!((exe.status, exe.header("Cache-Control")), (200, Some("private, no-store")));
    for other in [JOSH, ""] {
        assert!(text(&ask("/app/latest.json", other)).contains("0.32.0"));
        assert_eq!(ask("/app/banada-0.33.0-setup.exe", other).status, 404);
        assert_eq!(ask("/app/banada-0.32.0-setup.exe", other).status, 200);
    }

    owner.closed = true;
    owner.message = "Back soon".into();
    owner.save(&usage).unwrap();
    // A new time even on file systems with coarse clocks.
    let file = fs::File::options().write(true).open(usage.join("owner.json")).unwrap();
    file.set_modified(std::time::SystemTime::now() + Duration::from_secs(5)).unwrap();
    assert!(text(&ask("/status", JOSH)).contains("Back soon"));
    assert!(text(&ask("/status", ME)).contains("false"));
    assert_eq!(ask("/catalog.json", JOSH).status, 200);
    assert_eq!(ask("/app/latest.json", JOSH).status, 200);
    assert_eq!(ask("/manifests/alpha.json", JOSH).status, 503);
    assert_eq!(ask("/manifests/alpha.json", ME).status, 200);
    assert_eq!(request(addr, "POST", "/buddies", &format!("{JOSH}Content-Length: 0\r\n")).status, 503);
}

#[test]
fn the_stall_is_only_for_approved_friends_and_only_with_access_control() {
    use banada_admin::{access::Access, block::Blocked, block::Who, stall, usage};
    use banada_core::{fetch, identity::ClientId, stall::Place};
    use ed25519_dalek::SigningKey;
    let dir = Dir::new("stall");
    fs::create_dir_all(dir.site()).unwrap();
    let key = SigningKey::from_bytes(&[5; 32]);
    let mut png_bytes = Vec::new();
    let mut encoder = png::Encoder::new(&mut png_bytes, 16, 16);
    encoder.set_color(png::ColorType::Rgba);
    let mut writer = encoder.write_header().unwrap();
    writer.write_image_data(&[7; 16 * 16 * 4]).unwrap();
    writer.finish().unwrap();
    let words = stall::Words { name: "Paper moon".into(), about: "Round.".into(), price: 40u32.into(), from: None, movement: None };
    let thing = stall::add(&dir.site(), &words, Place::Sky, &png_bytes, &key).unwrap();
    let file = format!("/stall/{}", thing.sha256);
    let data = usage::dir_for_site(&dir.site());
    let mut opts = ServerOptions::with_inbox(dir.site());
    opts.addr = "127.0.0.1:0".parse().unwrap();
    let server = start_server(opts, quiet()).unwrap();
    let addr = server.local_addr();
    let friend = "X-Banada-Id: aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa\r\n";
    let stranger = "X-Banada-Id: bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb\r\n";
    let paths = ["/stall.json", "/stall.json.sig", file.as_str()];

    // Access control off: there is no stall, for anyone.
    for path in paths {
        for who in ["", friend, stranger] {
            assert_eq!(request(addr, "GET", path, who).status, 404, "{path} {who}");
            assert_eq!(request(addr, "HEAD", path, who).status, 404, "{path} {who}");
        }
    }

    let mut access = Access { on: true, ..Access::default() };
    access.set_approved("aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa", true).unwrap();
    access.save(&data).unwrap();
    for path in paths {
        let got = request(addr, "GET", path, friend);
        assert_eq!((got.status, got.header("Cache-Control")), (200, Some("private, no-store")), "{path}");
        for who in ["", stranger] {
            let got = request(addr, "GET", path, who);
            assert_eq!(got.status, 403, "{path}");
            assert!(got.body.len() < 100, "nothing of it: {path}");
        }
    }
    // Only these shapes.
    let upper = file.to_uppercase().replace("/STALL/", "/stall/");
    let tricks = [
        "/stall", "/stall/", "/stall/abc", "/stall/../approved.json", "/stall/%2e%2e%2fusage", "/stall/..%5capproved.json",
        "/stall.json/..", "/stall/stall.json", "/blobs/stall.json", "/Stall.json", upper.as_str(),
    ];
    for path in tricks {
        assert_eq!(request(addr, "GET", path, friend).status, 404, "{path}");
    }

    // The app's side: checked against the key, downloaded and verified.
    let id = ClientId { install_id: "a".repeat(32), version: "1.0.0".into(), usage: false };
    let client = |public| Server::new(&format!("http://{addr}")).unwrap().identified(&id).unwrap().verified(public);
    let (pack, _, _) = client(key.verifying_key()).fetch_stall().unwrap();
    assert_eq!(pack.things, std::slice::from_ref(&thing));
    let want = fetch::Want { sha256: &thing.sha256, size: thing.size, what: "picture" };
    let part = dir.path().join("picture.part");
    let live = client(key.verifying_key());
    fetch::download_blob(&live.stall_files(), want, &part, &AtomicBool::new(false), &mut |_| {}).unwrap();
    assert_eq!(fs::read(&part).unwrap(), png_bytes);
    // Signed by somebody else, or no key: refused.
    assert!(client(SigningKey::from_bytes(&[6; 32]).verifying_key()).fetch_stall().is_err());
    assert!(Server::new(&format!("http://{addr}")).unwrap().identified(&id).unwrap().fetch_stall().is_err());

    // Links out of the site are not followed, neither the folder nor a file.
    #[cfg(unix)]
    {
        use std::os::unix::fs::symlink;
        let folder = dir.site().join("stall");
        let (picture, outside) = (folder.join(thing.sha256.to_hex()), dir.path().join("outside"));
        fs::rename(&folder, &outside).unwrap();
        symlink(&outside, &folder).unwrap();
        assert_eq!(request(addr, "GET", &file, friend).status, 404);
        assert!(stall::add(&dir.site(), &words, Place::Sky, &png_bytes, &key).is_err(), "nor written through");
        fs::remove_file(&folder).unwrap();
        fs::rename(&outside, &folder).unwrap();
        let kept = dir.path().join("kept");
        fs::rename(&picture, &kept).unwrap();
        symlink(&kept, &picture).unwrap();
        assert_eq!(request(addr, "GET", &file, friend).status, 404);
    }

    // A blocked friend gets nothing.
    let mut blocked = Blocked::default();
    blocked.set(&Who::Id("a".repeat(32)), true).unwrap();
    blocked.save(&data).unwrap();
    for path in paths {
        assert_eq!(request(addr, "GET", path, friend).status, 403, "{path}");
    }
}

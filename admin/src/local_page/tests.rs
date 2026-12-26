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

    /// The same for an answer that isn't text.
    fn send_bytes(&self, line: &str, headers: &[(&str, &str)]) -> Vec<u8> {
        let mut stream = TcpStream::connect(self.page.addr()).unwrap();
        let mut text = format!("{line} HTTP/1.1\r\nConnection: close\r\n");
        for (name, value) in headers {
            text.push_str(&format!("{name}: {value}\r\n"));
        }
        text.push_str("\r\n");
        stream.write_all(text.as_bytes()).unwrap();
        let mut answer = Vec::new();
        let _ = stream.read_to_end(&mut answer);
        answer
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
        r#"{"what":"scenery"}"#,
        r#"{"what":"scenery","id":"volcano"}"#,
        r#"{"what":"scenery","id":"sunset","picks":[]}"#,
        "not json",
    ] {
        assert_eq!(site.change(bad), 400, "{bad}");
    }
    assert_eq!(site.change(r#"{"what":"help-connect","id":"1"}"#), 409);
    assert_eq!(site.change(r#"{"what":"rename","name":"Dex"}"#), 400, "no id");
    assert_eq!(site.change(r#"{"what":"remove","id":"nobody"}"#), 400);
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
    assert!(data.contains(r#""playtest":{"#), "{data}");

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
fn the_scenery_is_picked_for_everybody() {
    let site = site();
    let shown = || site.send("GET /data", &[("Host", &site.host()), ("X-Banada-Key", &site.key())], "").1;
    let usage = site.dir.path().join("usage");
    let village = crate::village::Village::open(&usage);
    let heard = || village.news("anybody", &Default::default(), &Default::default(), 1000).scenery;
    assert!(shown().contains(r#""scenery":"sunset""#), "the first, until one is picked");
    assert_eq!(heard(), None);
    for s in Scenery::ALL {
        assert_eq!(site.change(&format!(r#"{{"what":"scenery","id":"{}"}}"#, s.word())), 200);
        assert!(shown().contains(&format!(r#""scenery":"{}""#, s.word())));
        assert_eq!(heard(), Some(s));
    }
}

#[test]
fn the_owners_own_file_is_served_in_place_of_ours() {
    let site = site();
    let own = site.dir.path().join("admin-page");
    fs::create_dir_all(&own).unwrap();
    fs::write(own.join("index.html"), "<p>mine __BANADA_KEY__</p>").unwrap();
    assert!(site.send("GET /", &[("Host", &site.host())], "").1.contains("<p>mine "));
}

#[test]
fn the_playtest_is_opened_closed_and_looked_after_from_the_page() {
    let site = site();
    let data = || site.send("GET /data", &[("Host", &site.host()), ("X-Banada-Key", &site.key())], "").1;
    let json = || -> serde_json::Value {
        let data = data();
        serde_json::from_str(&data[data.find('{').unwrap()..]).unwrap()
    };
    assert_eq!(json()["playtest"]["open"], false);
    assert_eq!(json()["playtest"]["link"], "");
    assert_eq!(site.change(r#"{"what":"open"}"#), 200);
    let link = json()["playtest"]["link"].as_str().unwrap().to_owned();
    let code = link.strip_prefix("https://thomasg.ca/play#").unwrap().to_owned();

    let store = playtest::Store::new(site.dir.path().join("usage"));
    let pc = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
    let (token, _) = store.join(&code, "Sunny", pc, now_secs()).unwrap();
    let guest = store.guest(pc, &token).unwrap();
    let mut png = Vec::new();
    image::RgbImage::new(4, 4).write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png).unwrap();
    store.note(&guest, banada_core::playtest::Place::Igloo21, "<b>hi</b>", Some(&png), now_secs()).unwrap();

    let t = json()["playtest"].clone();
    let person = &t["people"][0];
    assert_eq!((person["name"].as_str(), person["looksLike"].as_bool(), person["online"].as_bool()), (Some("Sunny"), Some(true), Some(true)));
    assert_eq!(person["stats"]["first"], "just now");
    let note = &t["notes"][0];
    assert_eq!((note["text"].as_str(), note["picture"].as_bool(), note["unread"].as_bool()), (Some("<b>hi</b>"), Some(true), Some(true)));
    assert_eq!(t["help"], serde_json::json!([]));
    let id = note["id"].as_str().unwrap();
    let picture = site.send_bytes(&format!("GET /picture?id={id}"), &[("Host", &site.host()), ("X-Banada-Key", &site.key())]);
    assert!(picture.starts_with(b"HTTP/1.1 200") && picture.windows(3).any(|w| w == [0xff, 0xd8, 0xff]));
    assert_eq!(site.send("GET /picture?id=..%2fplaytest", &[("Host", &site.host()), ("X-Banada-Key", &site.key())], "").0, 404);

    let who = person["id"].as_str().unwrap();
    assert_eq!(site.change(r#"{"what":"notes-read"}"#), 200);
    assert_eq!(json()["playtest"]["notes"][0]["unread"], false);
    assert_eq!(site.change(&format!(r#"{{"what":"rename","id":"{who}","name":"Idiot"}}"#)), 400);
    assert_eq!(site.change(&format!(r#"{{"what":"rename","id":"{who}","name":"Dex"}}"#)), 200);
    assert_eq!(json()["playtest"]["people"][0]["name"], "Dex");
    assert_eq!(site.change(r#"{"what":"close"}"#), 200);
    assert_eq!(json()["playtest"]["open"], false);
    assert_eq!(json()["playtest"]["link"].as_str(), Some(link.as_str()));
    assert_eq!(site.change(&format!(r#"{{"what":"remove","id":"{who}"}}"#)), 200);
    assert_eq!(json()["playtest"]["people"], serde_json::json!([]));

    fs::write(site.dir.path().join("usage").join("playtest.json"), "{ nonsense").unwrap();
    assert!(json()["playtest"]["trouble"].as_str().unwrap().contains("can't be read"));
    assert_eq!(site.change(r#"{"what":"open"}"#), 503);
}

#[test]
fn a_call_for_help_is_shown_without_its_password_and_connect_takes_it_once() {
    use std::sync::{Arc, Mutex};

    let dir = scratch();
    let started: Arc<Mutex<Vec<(String, String, bool)>>> = Arc::default();
    let works: Arc<Mutex<bool>> = Arc::default();
    let launch: Launch = {
        let (started, works) = (started.clone(), works.clone());
        Box::new(move |_, to| {
            if !*works.lock().unwrap() {
                return Err("Getting RustDesk.".into());
            }
            started.lock().unwrap().push((to.remote_id.clone(), to.password.clone(), to.mouse));
            Ok(())
        })
    };
    let page = start_with(dir.path(), 0, launch).unwrap();
    let site = Site { dir, page };
    let store = playtest::Store::new(site.dir.path().join("usage"));
    store.open().unwrap();
    let code = store.view(now_secs()).unwrap().code.unwrap().as_str().to_owned();
    let pc = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
    let (token, _) = store.join(&code, "Nova", pc, now_secs()).unwrap();
    let guest = store.guest(pc, &token).unwrap();
    let ask = banada_core::playtest::HelpAsk::Ask {
        session: banada_core::remote_help::new_session(),
        remote_id: "987654321".into(),
        password: "bbbbbbbbbbbbbbbbbbbb".into(),
        mouse: true,
        place: banada_core::playtest::Place::Plinko,
    };
    store.help(&guest, ask, now_secs()).unwrap();

    let data = || site.send("GET /data", &[("Host", &site.host()), ("X-Banada-Key", &site.key())], "").1;
    let seen = data();
    assert!(seen.contains(r#""state":"waiting""#) && seen.contains(r#""where":"Plinko""#), "{seen}");
    assert!(!seen.contains("bbbbbbbbbbbbbbbbbbbb") && !seen.contains("987654321"), "{seen}");
    let id = store.help_rows(now_secs()).remove(0).id;
    let change = |what: &str| site.change(&format!(r#"{{"what":"{what}","id":"{id}"}}"#));
    // It couldn't start: still waiting, and nothing is lost.
    assert_eq!(change("help-connect"), 409);
    assert!(data().contains(r#""state":"waiting""#));
    *works.lock().unwrap() = true;
    assert_eq!(change("help-connect"), 200);
    assert_eq!(*started.lock().unwrap(), [("987654321".to_owned(), "bbbbbbbbbbbbbbbbbbbb".to_owned(), true)]);
    assert!(data().contains(r#""state":"connected""#));
    assert_eq!(change("help-connect"), 409);
    assert_eq!(change("help-stop"), 200);
    assert!(data().contains(r#""help":[]"#));
    assert_eq!(change("help-no"), 409);
}

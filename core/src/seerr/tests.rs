use std::{
    io::{Read, Write},
    net::TcpListener,
    sync::{Arc, Mutex},
    thread,
};

use super::*;

/// What the fake server was asked: the request line, headers and body.
type Seen = Arc<Mutex<Vec<String>>>;

/// A server on this PC that gives these answers in order:
/// (status, extra header lines, body).
fn fake(answers: Vec<(u16, &'static str, &'static str)>) -> (String, Seen) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let base = format!("http://127.0.0.1:{}", listener.local_addr().unwrap().port());
    let seen: Seen = Arc::default();
    let kept = seen.clone();
    thread::spawn(move || {
        for (status, headers, body) in answers {
            let (mut stream, _) = listener.accept().unwrap();
            let mut got = Vec::new();
            let mut piece = [0; 4096];
            loop {
                let n = stream.read(&mut piece).unwrap();
                got.extend_from_slice(&piece[..n]);
                let text = String::from_utf8_lossy(&got).to_string();
                if let Some((head, rest)) = text.split_once("\r\n\r\n") {
                    let length = head
                        .to_lowercase()
                        .lines()
                        .find_map(|l| l.strip_prefix("content-length:").map(|v| v.trim().parse::<usize>().unwrap()))
                        .unwrap_or(0);
                    if rest.len() >= length {
                        break;
                    }
                }
                if n == 0 {
                    break;
                }
            }
            kept.lock().unwrap().push(String::from_utf8_lossy(&got).to_string());
            let _ = write!(
                stream,
                "HTTP/1.1 {status} X\r\n{headers}Content-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                body.len()
            );
        }
    });
    (base, seen)
}

fn signed_in(base: &str) -> Session {
    Session { origin: base.into(), cookies: [("connect.sid".to_owned(), "s%3Aabc".to_owned())].into() }
}

#[test]
fn signing_in_keeps_the_session_and_echoes_the_csrf_token() {
    let (base, seen) = fake(vec![
        (200, "Set-Cookie: _csrf=sec; Path=/; HttpOnly\r\nSet-Cookie: XSRF-TOKEN=tok; Path=/\r\n", "{}"),
        (200, "Set-Cookie: connect.sid=s%3Aabc; Path=/; HttpOnly\r\n", "{}"),
        (200, "", r#"{"id":7,"displayName":"Waffles","permissions":32,"email":"x@y.z"}"#),
    ]);
    let mut seerr = Seerr::new(&base, None).unwrap();
    let me = seerr.sign_in(PlexToken("plex-secret".into())).unwrap();
    assert_eq!((me.id, me.display_name.as_str(), me.manages()), (7, "Waffles", false));
    let seen = seen.lock().unwrap();
    assert!(seen[1].starts_with("POST /api/v1/auth/plex "), "{}", seen[1]);
    assert!(seen[1].contains("x-xsrf-token: tok") && seen[1].contains("_csrf=sec"));
    assert!(seen[1].contains(r#"{"authToken":"plex-secret"}"#));
    // The install id and Banada's headers never go to Seerr.
    assert!(seen.iter().all(|r| !r.to_lowercase().contains("x-banada")));
    // What is saved has no Plex token in it.
    let saved = serde_json::to_string(seerr.session()).unwrap();
    assert!(!seerr.session().is_empty() && !saved.contains("plex-secret"));
}

#[test]
fn a_plex_account_without_a_share_is_told_so() {
    let (base, _) = fake(vec![(200, "", "{}"), (403, "", r#"{"message":"Access denied."}"#)]);
    let mut seerr = Seerr::new(&base, None).unwrap();
    assert_eq!(seerr.sign_in(PlexToken("t".into())), Err(Error::NoAccess));
    assert!(seerr.session().is_empty());
}

#[test]
fn a_403_is_an_ended_session_only_if_me_says_so_too() {
    let (base, _) = fake(vec![(403, "", "{}"), (200, "", r#"{"id":1}"#), (403, "", "{}"), (403, "", "{}")]);
    let mut seerr = Seerr::new(&base, Some(signed_in(&base))).unwrap();
    assert_eq!(seerr.request(Kind::Movie, 5, &[]), Err(Error::NotAllowed));
    assert!(!seerr.session().is_empty());
    assert_eq!(seerr.request(Kind::Movie, 5, &[]), Err(Error::SignedOut));
    assert!(seerr.session().is_empty());
}

#[test]
fn a_session_never_goes_to_another_address() {
    let session = signed_in("https://old.example");
    assert!(Seerr::new("https://new.example", Some(session.clone())).unwrap().session().is_empty());
    assert!(!Seerr::new("https://old.example/", Some(session)).unwrap().session().is_empty());
    // Plain http only to this PC.
    assert!(Seerr::new("http://example.com", None).is_err());
}

#[test]
fn redirects_are_not_followed() {
    let (base, seen) = fake(vec![(302, "Location: http://127.0.0.1:1/steal\r\n", "")]);
    let mut seerr = Seerr::new(&base, Some(signed_in(&base))).unwrap();
    assert_eq!(seerr.search("x"), Err(Error::Status(302)));
    assert_eq!(seen.lock().unwrap().len(), 1);
}

#[test]
fn search_is_encoded_and_people_are_left_out() {
    let (base, seen) = fake(vec![(
        200,
        "",
        r#"{"results":[
            {"id":1,"mediaType":"movie","title":"Northern Light","releaseDate":"2026-02-01","posterPath":"/a1.jpg",
             "mediaInfo":{"status":5,"mediaUrl":"https://app.plex.tv/desktop#!/server/x"}},
            {"id":2,"mediaType":"person","name":"Somebody"},
            {"id":3,"mediaType":"tv","name":"Harbour Nine","posterPath":"//evil.example/x.jpg",
             "mediaInfo":{"status":2,"mediaUrl":"file:///c:/x"}}
        ]}"#,
    )]);
    let mut seerr = Seerr::new(&base, Some(signed_in(&base))).unwrap();
    let found = seerr.search("tom & jerry?").unwrap();
    assert!(seen.lock().unwrap()[0].starts_with("GET /api/v1/search?query=tom%20%26%20jerry%3F&page=1 "));
    assert_eq!(found.len(), 2);
    assert_eq!((found[0].status, found[0].year), (Status::Available, Some(2026)));
    assert!(found[0].plex.is_some());
    assert_eq!((found[1].status, &found[1].poster, &found[1].plex), (Status::Waiting, &None, &None));
}

#[test]
fn seasons_know_what_is_there_and_what_is_asked_for() {
    let value = serde_json::from_str(
        r#"{"id":3,"name":"Harbour Nine","seasons":[
            {"seasonNumber":0,"episodeCount":2},{"seasonNumber":1,"episodeCount":8},{"seasonNumber":2,"episodeCount":8},
            {"seasonNumber":3,"episodeCount":6},{"seasonNumber":4,"episodeCount":6}],
          "mediaInfo":{"status":4,"seasons":[{"seasonNumber":1,"status":5}],
            "requests":[{"status":1,"seasons":[{"seasonNumber":2}]},{"status":3,"seasons":[{"seasonNumber":3}]},
                        {"status":2,"seasons":[{"seasonNumber":4}]}]}}"#,
    )
    .unwrap();
    let d = details_of(&value, Kind::Show).unwrap();
    let got: Vec<_> = d.seasons.iter().map(|s| (s.number, s.status, s.can_request())).collect();
    assert_eq!(
        got,
        [(1, Status::Available, false), (2, Status::Waiting, false), (3, Status::NotAsked, true), (4, Status::Coming, false)]
    );
}

#[test]
fn a_request_says_how_far_it_is() {
    let of = |status: u64, media: &str| {
        let text = format!(r#"{{"id":9,"type":"movie","status":{status},"createdAt":"2026-12-22T01:00:00Z","media":{media},"requestedBy":{{"displayName":"Ollie"}}}}"#);
        request_of(&serde_json::from_str(&text).unwrap()).unwrap()
    };
    assert_eq!(of(1, r#"{"tmdbId":1,"status":2}"#).stage, Stage::Waiting);
    assert_eq!(of(2, r#"{"tmdbId":1,"status":3}"#).stage, Stage::Approved);
    assert_eq!(of(2, r#"{"tmdbId":1,"status":3,"downloadStatus":[{"size":200,"sizeLeft":50}]}"#).stage, Stage::Downloading { percent: 75 });
    assert_eq!(of(2, r#"{"tmdbId":1,"status":5}"#).stage, Stage::Ready);
    assert_eq!(of(3, r#"{"tmdbId":1,"status":1}"#).stage, Stage::Declined);
    let r = of(5, r#"{"tmdbId":4,"status":5}"#);
    assert_eq!((r.stage, r.by.as_str(), r.date.as_str(), r.tmdb), (Stage::Ready, "Ollie", "2026-12-22", 4));
}

#[test]
fn plex_pin_sign_in() {
    let (base, seen) = fake(vec![(201, "", r#"{"id":44,"code":"abc"}"#), (200, "", r#"{"authToken":null}"#), (200, "", r#"{"authToken":"tok"}"#)]);
    let pin = start_pin(&base, "random-id").unwrap();
    assert!(pin.page.starts_with("https://app.plex.tv/auth#?clientID=random-id&code=abc&"));
    assert!(pin.check().unwrap().is_none());
    assert!(pin.check().unwrap().is_some());
    let seen = seen.lock().unwrap();
    assert!(seen[1].starts_with("GET /api/v2/pins/44 ") && seen[1].contains("x-plex-client-identifier: random-id"));
}

#[test]
fn admin_or_manager_may_approve() {
    let may = |permissions| Me { permissions, ..Me::default() }.manages();
    assert!(may(2) && may(16) && may(48) && !may(32) && !may(0));
}

#[test]
fn only_plex_pages_are_opened_and_as_parsed() {
    let link = |url: &str| plex_link(&json!({ "mediaUrl": url }));
    assert_eq!(link("https://app.plex.tv/desktop#!/x a\"b").as_deref(), Some("https://app.plex.tv/desktop#!/x%20a%22b"));
    for bad in ["http://app.plex.tv/x", "https://app.plex.tv.evil.example/x", "https://u@app.plex.tv/x", "https://app.plex.tv:8443/x", "file:///c:/x"] {
        assert_eq!(link(bad), None, "{bad}");
    }
}

#[test]
fn answering_an_answered_request_says_so() {
    let (base, _) = fake(vec![(409, "", "{}")]);
    let mut seerr = Seerr::new(&base, Some(signed_in(&base))).unwrap();
    assert_eq!(seerr.decide(4, true), Err(Error::Decided));
}

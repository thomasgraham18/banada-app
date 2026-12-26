use std::{net::TcpListener, time::Instant};

use super::*;

fn id() -> ClientId {
    ClientId { install_id: banada_core::identity::new_install_id(), version: "1.0.0".into(), usage: true }
}

#[test]
fn closing_waits_two_seconds_at_most() {
    // A site that takes the call and never answers.
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    let site = Site::start(&url, id(), Some("a".repeat(64)), || {});
    let began = Instant::now();
    site.close(Some(Stats { opened: 1, ..Stats::default() }));
    assert!(began.elapsed() < CLOSING + Duration::from_millis(500), "{:?}", began.elapsed());
}

#[test]
fn the_sites_answers_are_told_apart() {
    assert_eq!(join_answer(200, br#"{"token":"t","name":"Dex"}"#), Joined::Yes { token: "t".into(), name: "Dex".into() });
    assert_eq!(join_answer(403, b"closed\n"), Joined::Closed);
    assert_eq!(join_answer(404, b""), Joined::Refused);
    assert_eq!(join_answer(422, b"Please pick another name."), Joined::Name("Please pick another name.".into()));
    assert_eq!(join_answer(429, b""), Joined::TooMany);
    assert_eq!(join_answer(503, b""), Joined::Unreachable);
    assert_eq!(check_answer(200, br#"{"open":false,"name":"Dex"}"#), Checked::Here { open: false, name: "Dex".into() });
    assert_eq!(check_answer(404, b""), Checked::Gone);
    assert_eq!(check_answer(429, b""), Checked::Busy);
    assert_eq!(check_answer(530, b""), Checked::Unreachable);
}

#[test]
fn the_picture_is_made_to_fit_and_under_the_limit() {
    // Noise, which packs badly.
    let (wide, high) = (3000u32, 1900u32);
    let mut state = 1u32;
    let rgba: Vec<u8> = (0..wide * high * 4)
        .map(|_| {
            state = state.wrapping_mul(1_103_515_245).wrapping_add(12_345);
            (state >> 16) as u8
        })
        .collect();
    let bytes = jpeg(&Picture { wide, high, rgba: Arc::new(rgba) }).unwrap();
    assert!(bytes.len() <= wire::PICTURE_BYTES);
    let small = image::load_from_memory(&bytes).unwrap();
    assert!(small.width() <= 1920 && small.height() <= 1080);
}

/// A site that answers every post the same way.
fn answering(status: &'static str, body: &'static str) -> String {
    use std::io::{Read, Write};
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    thread::spawn(move || {
        for mut stream in listener.incoming().flatten() {
            let mut buf = [0u8; 4096];
            let _ = stream.read(&mut buf);
            let _ = write!(stream, "HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len());
        }
    });
    url
}

#[test]
fn a_kept_token_is_checked_at_once_and_then_every_minute() {
    let url = answering("200 OK", r#"{"open":false,"name":"Dex"}"#);
    let site = Site::start(&url, id(), Some("a".repeat(64)), || {});
    let began = Instant::now();
    let heard = loop {
        if let Some(heard) = site.heard() {
            break heard;
        }
        assert!(began.elapsed() < Duration::from_secs(10));
        thread::sleep(Duration::from_millis(20));
    };
    assert!(matches!(heard, Heard::Checked(Checked::Here { open: false, .. })));
    assert!(CHECK_EVERY <= Duration::from_secs(60));
}

#[test]
fn get_help_sends_their_tick_and_nothing_about_the_pc() {
    use banada_core::{pc::PcInfo, remote_help};

    let post = HelpPost::Ask { session: remote_help::new_session(), remote_id: "123456789".into(), password: "a".repeat(20), pc: Some(Box::new(PcInfo::default())) };
    let json = serde_json::to_value(help_ask(&post, false, Place::Plinko)).unwrap();
    let mut keys: Vec<&str> = json.as_object().unwrap().keys().map(String::as_str).collect();
    keys.sort();
    assert_eq!(keys, ["do", "mouse", "password", "place", "remote_id", "session"]);
    assert_eq!((json["mouse"].as_bool(), json["do"].as_str()), (Some(false), Some("ask")));
}

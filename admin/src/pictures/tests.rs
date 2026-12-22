//! Against a stand-in on 127.0.0.1. Nothing here talks to OpenAI.

use std::{
    io::{Read, Write},
    net::{TcpListener, TcpStream},
    thread::JoinHandle,
};

use super::*;

const SECRET: &str = "sk-test-NOT-A-REAL-KEY-0123456789";

fn key() -> Key {
    Key::new(SECRET).unwrap()
}

fn ask() -> Ask {
    Ask { words: "a paper moon".into(), style: STYLE.into(), sky: false, count: 2, model: Model::Quick }
}

/// A PNG whose pixels come from `pixel`.
fn png(width: u32, height: u32, color: png::ColorType, pixel: impl Fn(u32, u32) -> [u8; 4]) -> Vec<u8> {
    let mut out = Vec::new();
    let mut encoder = png::Encoder::new(&mut out, width, height);
    encoder.set_color(color);
    let mut writer = encoder.write_header().unwrap();
    let mut data = Vec::new();
    for y in 0..height {
        for x in 0..width {
            data.extend_from_slice(&pixel(x, y)[..color.samples()]);
        }
    }
    writer.write_image_data(&data).unwrap();
    writer.finish().unwrap();
    out
}

/// A round thing with room around it.
fn disc(side: u32) -> Vec<u8> {
    let half = i64::from(side / 2);
    png(side, side, png::ColorType::Rgba, |x, y| {
        let (dx, dy) = (i64::from(x) - half, i64::from(y) - half);
        let inside = dx * dx + dy * dy < (half * 3 / 4) * (half * 3 / 4);
        [120, 220, 180, if inside { 255 } else { 0 }]
    })
}

fn answer_of(pictures: &[Vec<u8>]) -> String {
    let data: Vec<_> = pictures.iter().map(|p| serde_json::json!({ "b64_json": STANDARD.encode(p) })).collect();
    serde_json::json!({ "created": 1, "data": data }).to_string()
}

fn http(status: &str, headers: &str, body: &str) -> Vec<u8> {
    format!("HTTP/1.1 {status}\r\n{headers}Content-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len()).into_bytes()
}

/// The whole request: the headers, then as many bytes as they say.
fn request(stream: &mut TcpStream) -> String {
    let mut got = Vec::new();
    let mut piece = [0; 4096];
    loop {
        let read = stream.read(&mut piece).unwrap_or(0);
        got.extend_from_slice(&piece[..read]);
        let text = String::from_utf8_lossy(&got).into_owned();
        if let Some((head, body)) = text.split_once("\r\n\r\n") {
            let length = head.lines().find_map(|l| l.to_ascii_lowercase().strip_prefix("content-length:")?.trim().parse().ok());
            if body.len() >= length.unwrap_or(0) {
                return text;
            }
        }
        if read == 0 {
            return text;
        }
    }
}

/// One reply on a port of this PC; hands back what was asked.
fn stand_in(reply: Vec<u8>) -> (String, JoinHandle<String>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    let thread = std::thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        let asked = request(&mut stream);
        // The other end may hang up first (an answer that is too big).
        let _ = stream.write_all(&reply);
        asked
    });
    (base, thread)
}

fn run(reply: Vec<u8>) -> Result<Drawn, DrawError> {
    let (base, asked) = stand_in(reply);
    let got = draw_at(&base, &key(), &ask(), Duration::from_secs(30));
    asked.join().unwrap();
    got
}

#[test]
fn a_good_answer_gives_pictures_the_stall_takes() {
    let (base, asked) = stand_in(http("200 OK", "", &answer_of(&[disc(1024), disc(200)])));
    let drawn = draw_at(&base, &key(), &ask(), Duration::from_secs(30)).unwrap();
    assert_eq!((drawn.pictures.len(), drawn.left_out), (2, 0));
    for made in &drawn.pictures {
        assert_eq!(stall::decode(&made.bytes).unwrap(), made.picture);
        assert!(made.picture.width <= 512 && made.picture.height <= 512);
    }
    // Trimmed to the drawing, then halved until it fits.
    assert_eq!((drawn.pictures[0].picture.width, drawn.pictures[1].picture.width), (384, 149));

    // It can go on the stall as it is.
    let site = std::env::temp_dir().join(format!("banada-pictures-{}", std::process::id()));
    let _ = fs::remove_dir_all(&site);
    fs::create_dir_all(&site).unwrap();
    let signing = ed25519_dalek::SigningKey::from_bytes(&[4; 32]);
    let words = crate::stall::Words { name: "Moon".into(), about: String::new(), price: 5u32.into(), from: None, movement: None };
    crate::stall::add(&site, &words, banada_core::stall::Place::Ground, &drawn.pictures[0].bytes, &signing).unwrap();
    fs::remove_dir_all(site).unwrap();

    let asked = asked.join().unwrap();
    let (head, body) = asked.split_once("\r\n\r\n").unwrap();
    let head = head.to_ascii_lowercase();
    assert!(head.starts_with("post /v1/images/generations http/1.1"));
    assert!(head.contains(&format!("authorization: bearer {}", SECRET.to_ascii_lowercase())));
    let body: serde_json::Value = serde_json::from_str(body).unwrap();
    let mut fields: Vec<&str> = body.as_object().unwrap().keys().map(String::as_str).collect();
    fields.sort_unstable();
    assert_eq!(fields, ["background", "model", "n", "output_format", "prompt", "quality", "size"]);
    assert_eq!(body["model"], "gpt-image-2.6-flare");
    assert_eq!((&body["n"], &body["background"]), (&2.into(), &"transparent".into()));
    assert_eq!((&body["output_format"], &body["size"], &body["quality"]), (&"png".into(), &"1024x1024".into(), &"medium".into()));
    assert_eq!(body["prompt"], format!("{STYLE} The object: a paper moon"));
}

#[test]
fn the_sky_the_model_the_count_and_the_words() {
    let mut ask = Ask { sky: true, model: Model::Finer, count: 9, ..ask() };
    let body = ask.body();
    assert_eq!((body.model, body.n), ("gpt-image-2.6-sunburst", 4));
    assert!(body.prompt.contains("seen from the front, hanging or floating. Transparent"), "{}", body.prompt);
    assert!(!body.prompt.contains("flat base"));
    for (words, fine) in [("ab", false), ("  abc ", true), ("é", false)] {
        ask.words = words.into();
        assert_eq!(ask.check().is_ok(), fine, "{words}");
    }
    ask.words = "é".repeat(300);
    assert!(ask.check().is_ok());
    ask.words.push('é');
    assert!(ask.check().is_err());
    // Nothing is sent for words that are too short.
    ask.words = "a".into();
    let got = draw_at("http://127.0.0.1:1", &key(), &ask, Duration::from_secs(5));
    assert!(matches!(got, Err(DrawError::Ask(_))), "{got:?}");
}

#[test]
fn every_refusal_has_plain_words_and_never_the_key() {
    let error = |status: &str, code: &str, message: &str| {
        let body = serde_json::json!({ "error": { "message": message, "type": "x", "code": code } }).to_string();
        run(http(status, "", &body)).unwrap_err()
    };
    let echo = format!("Incorrect API key provided: {SECRET}");
    for (got, want, words) in [
        (error("401 Unauthorized", "invalid_api_key", &echo), DrawError::Key, "didn't accept the key"),
        (error("403 Forbidden", "", &echo), DrawError::Unverified, "Verify organization"),
        (error("429 Too Many Requests", "insufficient_quota", &echo), DrawError::NoCredit, "no credit left"),
        (error("429 Too Many Requests", "rate_limit_exceeded", &echo), DrawError::TooFast, "too fast"),
        (error("400 Bad Request", "moderation_blocked", &echo), DrawError::Refused, "won't draw that, try other words"),
        (error("500 Internal Server Error", "", &echo), DrawError::Service { status: 500, said: None }, "answered 500"),
    ] {
        assert_eq!(got, want);
        let shown = format!("{got} {got:?} {:?}", got.link());
        assert!(shown.contains(words) && !shown.contains(SECRET), "{shown}");
    }
    assert!(DrawError::NoCredit.link().is_some() && DrawError::Unverified.link().is_some());
    // Other words of the service are shown, cut short and made plain.
    let long = format!("no\n\u{202e}such thing {}", "x".repeat(900));
    let DrawError::Service { said: Some(said), .. } = error("400 Bad Request", "bad", &long) else { panic!() };
    assert!(said.starts_with("no such thing x") && said.chars().count() == 200, "{said}");
    // Not even a part of a key that would be cut.
    let cut = format!("{}{SECRET}", "x".repeat(190));
    assert_eq!(error("400 Bad Request", "bad", &cut), DrawError::Service { status: 400, said: None });
    assert!(!format!("{:?}", key()).contains(SECRET));
}

#[test]
fn a_redirect_is_not_followed_with_the_key() {
    let elsewhere = TcpListener::bind("127.0.0.1:0").unwrap();
    elsewhere.set_nonblocking(true).unwrap();
    let to = format!("Location: http://{}/\r\n", elsewhere.local_addr().unwrap());
    for status in ["302 Found", "307 Temporary Redirect"] {
        let got = run(http(status, &to, "")).unwrap_err();
        assert!(matches!(got, DrawError::Service { said: None, .. }), "{got:?}");
    }
    assert!(elsewhere.accept().is_err(), "nobody came");
}

#[test]
fn huge_or_broken_pictures_are_left_out() {
    // A tiny file that says it is 100000 by 100000.
    let mut bomb = png(1, 1, png::ColorType::Rgba, |_, _| [0; 4]);
    bomb[16..20].copy_from_slice(&100_000u32.to_be_bytes());
    bomb[20..24].copy_from_slice(&100_000u32.to_be_bytes());
    let wide = png(1025, 1, png::ColorType::Rgba, |_, _| [9; 4]);
    let flat = png(8, 8, png::ColorType::Rgb, |_, _| [9; 4]);
    let cut = disc(64)[..50].to_vec();
    for bad in [bomb, wide, flat, cut, b"not a picture".to_vec()] {
        let drawn = run(http("200 OK", "", &answer_of(&[bad, disc(64)]))).unwrap();
        assert_eq!((drawn.pictures.len(), drawn.left_out), (1, 1));
    }
    // Text that isn't base64, a picture too long, and a missing one.
    let long = "A".repeat(MAX_DRAWN as usize * 2);
    for data in [r#"[{"b64_json":"***"}]"#.to_owned(), format!(r#"[{{"b64_json":"{long}"}}]"#), r#"[{"url":"x"}]"#.to_owned()] {
        let drawn = run(http("200 OK", "", &format!(r#"{{"data":{data}}}"#))).unwrap();
        assert_eq!((drawn.pictures.len(), drawn.left_out), (0, 1));
    }
    for nonsense in ["", "<html>", r#"{"data":[]}"#, r#"{"data":"x"}"#] {
        assert_eq!(run(http("200 OK", "", nonsense)).unwrap_err(), DrawError::Nonsense, "{nonsense}");
    }
    // No more than were asked for are looked at.
    let drawn = run(http("200 OK", "", &answer_of(&[disc(16), disc(16), disc(16)]))).unwrap();
    assert_eq!((drawn.pictures.len(), drawn.left_out), (2, 0));
}

#[test]
fn a_picture_too_heavy_for_the_stall_is_shrunk_until_it_fits() {
    // Noise hardly packs: 512 a side is about 1 MB.
    let noise = png(512, 512, png::ColorType::Rgba, |x, y| {
        let n = (x.wrapping_mul(73_856_093) ^ y.wrapping_mul(19_349_663)).wrapping_mul(2_654_435_761).to_be_bytes();
        [n[0], n[1], n[2], 255]
    });
    let made = fitted(&STANDARD.encode(noise)).unwrap();
    assert!(made.bytes.len() as u64 <= MAX_PICTURE);
    assert_eq!((made.picture.width, made.picture.height), (256, 256));
}

#[test]
fn an_answer_over_the_limit_is_dropped() {
    let body = " ".repeat(MAX_ANSWER as usize + 1);
    assert_eq!(run(http("200 OK", "", &body)).unwrap_err(), DrawError::TooBig);
}

#[test]
fn offline_cut_off_and_too_slow_say_so() {
    let gone = TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap();
    let got = draw_at(&format!("http://{gone}"), &key(), &ask(), Duration::from_secs(5));
    assert_eq!(got.unwrap_err(), DrawError::Offline);

    let cut = b"HTTP/1.1 200 OK\r\nContent-Length: 500\r\nConnection: close\r\n\r\n{\"data\":[".to_vec();
    assert_eq!(run(cut).unwrap_err(), DrawError::Broke);

    // It takes the request and never answers. One try only.
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    let thread = std::thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        request(&mut stream);
        std::thread::sleep(Duration::from_millis(1500));
        listener.set_nonblocking(true).unwrap();
        listener.accept().is_ok()
    });
    let got = draw_at(&base, &key(), &ask(), Duration::from_millis(600)).unwrap_err();
    assert_eq!(got, DrawError::TimedOut);
    assert!(got.to_string().contains("may still have been charged"));
    assert!(!thread.join().unwrap(), "it didn't ask again");
}

#[test]
fn the_key_is_saved_replaced_and_forgotten_and_the_month_counted() {
    let dir = std::env::temp_dir().join(format!("banada-pictures-key-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    for bad in ["", "  ", "two words", "caf\u{e9}", "a\r\nb", &"k".repeat(513)] {
        assert!(Key::new(bad).is_err(), "{bad:?}");
    }
    assert!(Key::new(&"k".repeat(512)).is_ok());
    assert_eq!(load_key(&dir), None);
    save_key(&dir, &Key::new(&format!("  {SECRET}\n")).unwrap()).unwrap();
    assert_eq!(load_key(&dir), Some(key()));
    assert!(!key_temp(&dir).exists());

    // 2026-12-22, and 2027-01-01.
    let (december, january) = (1_797_897_600, 1_798_761_600);
    assert_eq!(drawn_this_month(&dir, december), 0);
    count_drawn(&dir, december, 2);
    count_drawn(&dir, december + 60, 3);
    assert_eq!((drawn_this_month(&dir, december), drawn_this_month(&dir, january)), (5, 0));
    count_drawn(&dir, january, 1);
    assert_eq!(drawn_this_month(&dir, january), 1);

    // Another key: its count starts again.
    save_key(&dir, &Key::new("another").unwrap()).unwrap();
    assert_eq!(drawn_this_month(&dir, january), 0);
    count_drawn(&dir, january, 1);
    forget_key(&dir).unwrap();
    forget_key(&dir).unwrap();
    assert_eq!((load_key(&dir), drawn_this_month(&dir, january)), (None, 0));
    fs::remove_dir_all(dir).unwrap();
}

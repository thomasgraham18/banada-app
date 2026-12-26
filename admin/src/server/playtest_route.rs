//! `POST /playtest/...` and `GET /playtest/setup?code=`: the playtest's guests
//! (`playtest`, which has the rules). A guest is not a friend: nothing here
//! asks `friend`, and no other route asks for a guest. A child of `server`,
//! for its helpers.

use banada_core::{
    playtest::{self as wire, CheckAnswer, HelpAsk, JoinAnswer, JoinAsk, NoteAsk, Stats},
    update::installer_name,
};
use base64::{engine::general_purpose::STANDARD, Engine};

use super::*;
use crate::playtest::{help::Said, No, Store};

const JOINS_PER_HOUR: u32 = 60;
const JOINS_PER_IP_PER_HOUR: u32 = 10;
/// Wrong codes at the download, counted apart: the same for one address, and
/// far more in all, so that strangers can't keep the download from a friend of
/// the owner's.
const MISSES_PER_HOUR: u32 = 6000;

/// The one answer to a wrong code, somebody removed and somebody blocked.
const REFUSED: (u16, &str) = (404, "not found\n");

const SETUP: &str = "/playtest/setup";

fn path(url: &str) -> &str {
    url.split(['?', '#']).next().unwrap_or_default()
}

pub(super) fn is_guest_route(url: &str) -> bool {
    path(url).starts_with("/playtest/")
}

pub(super) fn is_setup(url: &str) -> bool {
    path(url) == SETUP
}

/// What the request log may show of `url`: never a code.
pub(super) fn loggable(url: &str) -> Option<String> {
    let low = url.to_ascii_lowercase();
    if !low.contains("playtest") && !low.contains("code=") {
        return None;
    }
    let path = path(url);
    Some(match path {
        "/playtest/join" | "/playtest/check" | "/playtest/note" | "/playtest/stats" | "/playtest/help" | SETUP => path.to_owned(),
        // Another route with a `code=` it doesn't take: the path alone.
        _ if !low.contains("playtest") && !path.contains('%') => clean(path, LOG_PATH_LIMIT),
        _ => "/playtest/…".to_owned(),
    })
}

fn words(no: No) -> (u16, &'static str) {
    match no {
        No::Refused => REFUSED,
        No::Closed => (403, "closed\n"),
        No::Broken => (503, "try again later\n"),
        No::TooMany => (429, "too many, try again later\n"),
        No::Bad => (400, "refused\n"),
        No::Name(why) => (422, why),
    }
}

fn reply(request: tiny_http::Request, shared: &Shared, (status, text): (u16, &str)) -> (u16, u64) {
    let head = *request.method() == Method::Head;
    let bytes = send(request, status, head, &error_headers(), Body::Text(text), shared);
    (status, bytes)
}

fn json(request: tiny_http::Request, shared: &Shared, answer: &impl serde::Serialize) -> (u16, u64) {
    let text = serde_json::to_string(answer).unwrap_or_default();
    let headers = [("Content-Type", "application/json; charset=utf-8".to_owned()), ("Cache-Control", "no-store".to_owned())];
    let bytes = send(request, 200, false, &headers, Body::Text(&text), shared);
    (200, bytes)
}

/// The small page somebody sees in a browser instead of the download.
fn page(request: tiny_http::Request, shared: &Shared, status: u16, line: &str) -> (u16, u64) {
    let head = *request.method() == Method::Head;
    let text = format!(
        "<!DOCTYPE html>\n<meta charset=\"utf-8\">\n<meta name=\"viewport\" content=\"width=device-width,initial-scale=1\">\n<title>Banada</title>\n<body style=\"background:#070b1f;color:#dfe8ff;font:20px system-ui,sans-serif;text-align:center;padding:20vh 20px\">\n<p>{line}</p>\n"
    );
    let headers = [("Content-Type", "text/html; charset=utf-8".to_owned()), ("Cache-Control", "no-store".to_owned())];
    let bytes = send(request, status, head, &headers, Body::Text(&text), shared);
    (status, bytes)
}

const DOESNT_WORK: &str = "This link doesn't work.";

/// A blocked PC or address: the same refusal as a wrong code.
pub(super) fn blocked(request: tiny_http::Request, shared: &Shared) -> (u16, u64) {
    if is_setup(request.url()) {
        page(request, shared, 404, DOESNT_WORK)
    } else {
        reply(request, shared, REFUSED)
    }
}

/// Has `ip` had its share of this hour? Nothing is counted.
fn used_up(counter: &Mutex<Posts>, ip: &str, now: u64) -> bool {
    let ip = block::address_key(ip).unwrap_or_else(|| ip.to_owned());
    let posts = lock(counter);
    posts.0 == now / 3600 && (posts.1 >= MISSES_PER_HOUR || posts.2.get(&ip).is_some_and(|n| *n >= JOINS_PER_IP_PER_HOUR))
}

/// `GET /playtest/setup?code=`: the newest installer that is open to everyone,
/// named so that it carries the code. Never a private release.
pub(super) fn setup(request: tiny_http::Request, shared: &Shared) -> (u16, u64) {
    let Some(dir) = &shared.inbox else { return reply(request, shared, REFUSED) };
    let now = now_secs();
    let ip = origin(&request).ip.unwrap_or_default();
    // Looked at before the code is: past the limit, a right one is no different.
    if used_up(&shared.setup_misses, &ip, now) {
        return page(request, shared, 429, "Too many tries. Please come back in an hour.");
    }
    let code = request.url().split_once("?code=").and_then(|(_, code)| wire::Code::parse(code));
    let answer = match &code {
        Some(code) => Store::new(dir).code_is_open(code.as_str()),
        None => Err(No::Refused),
    };
    match (answer, code) {
        (Ok(()), Some(code)) => download(request, shared, &code),
        (Err(No::Closed), _) => page(request, shared, 403, "The playtest is closed right now."),
        (Err(No::Broken), _) => page(request, shared, 503, "Please try again later."),
        _ => {
            within_limits(&shared.setup_misses, MISSES_PER_HOUR, JOINS_PER_IP_PER_HOUR, ip, now);
            page(request, shared, 404, DOESNT_WORK)
        }
    }
}

fn download(request: tiny_http::Request, shared: &Shared, code: &wire::Code) -> (u16, u64) {
    // `open_target` reads the public site only.
    let found = private::released_in(&shared.site).and_then(|v| open_target(&shared.site, &Target::AppFile(installer_name(&v.to_string()))));
    let Some((file, len)) = found else { return page(request, shared, 503, "The download isn't there right now. Please try again later.") };
    let head = *request.method() == Method::Head;
    let headers = [
        ("Content-Type", "application/octet-stream".to_owned()),
        ("Content-Disposition", format!("attachment; filename=\"Banada-setup-{}.exe\"", code.as_str())),
        ("Cache-Control", "private, no-store".to_owned()),
    ];
    let bytes = send(request, 200, head, &headers, Body::File { file, start: 0, len }, shared);
    (200, bytes)
}

/// The length must be given, and small, before anything is read.
fn length(request: &tiny_http::Request, most: usize) -> Option<usize> {
    request.body_length().filter(|n| *n <= most)
}

pub(super) fn post(mut request: tiny_http::Request, shared: &Shared) -> (u16, u64) {
    let most = match request.url() {
        "/playtest/join" => wire::JOIN_BYTES,
        "/playtest/check" => wire::CHECK_BYTES,
        "/playtest/note" => wire::NOTE_BYTES,
        "/playtest/stats" => wire::STATS_BYTES,
        "/playtest/help" => wire::HELP_BYTES,
        _ => return reply(request, shared, REFUSED),
    };
    let Some(dir) = shared.inbox.clone() else { return reply(request, shared, REFUSED) };
    let store = Store::new(&dir);
    let client = client_info(&request);
    let now = now_secs();
    if request.url() == "/playtest/join" {
        let ip = origin(&request).ip.unwrap_or_default();
        if !within_limits(&shared.join_posts, JOINS_PER_HOUR, JOINS_PER_IP_PER_HOUR, ip.clone(), now) {
            return reply(request, shared, words(No::TooMany));
        }
        let Some(client) = client else { return reply(request, shared, REFUSED) };
        let Some(len) = length(&request, most) else { return reply(request, shared, (413, "too large\n")) };
        let Some(body) = read_body(&mut request, len, BODY_WITHIN) else { return give_up(request, shared) };
        let Ok(ask) = serde_json::from_slice::<JoinAsk>(&body) else { return reply(request, shared, words(No::Bad)) };
        return match store.join(&ask.code, &ask.name, &client.id, now) {
            Ok((token, name)) => json(request, shared, &JoinAnswer { token, name }),
            Err(no) => {
                // Only a right code hears "closed", and a guest waiting for
                // it to open asks every minute: that is no guessing.
                if no == No::Closed {
                    not_counted(&shared.join_posts, &ip, now);
                }
                reply(request, shared, words(no))
            }
        };
    }
    // The token and the PC it was given to, before a byte of the body.
    let guest = match (client, bearer(&request)) {
        (Some(client), Some(token)) => store.guest(&client.id, &token),
        // Damaged is 503 whoever asks.
        _ => Err(store.readable().err().unwrap_or(No::Refused)),
    };
    let guest = match guest {
        Ok(guest) => guest,
        Err(no) => return reply(request, shared, words(no)),
    };
    let Some(len) = length(&request, most) else { return reply(request, shared, (413, "too large\n")) };
    let Some(body) = read_body(&mut request, len, BODY_WITHIN) else { return give_up(request, shared) };
    match request.url() {
        "/playtest/check" => match store.check(&guest, now) {
            Ok((open, name)) => json(request, shared, &CheckAnswer { open, name }),
            Err(no) => reply(request, shared, words(no)),
        },
        "/playtest/stats" => {
            let Ok(stats) = serde_json::from_slice::<Stats>(&body) else { return reply(request, shared, words(No::Bad)) };
            match store.stats(&guest, stats, now) {
                Ok(()) => reply(request, shared, (200, "ok\n")),
                Err(no) => reply(request, shared, words(no)),
            }
        }
        "/playtest/help" => {
            let Ok(ask) = serde_json::from_slice::<HelpAsk>(&body) else { return reply(request, shared, words(No::Bad)) };
            match store.help(&guest, ask, now) {
                Ok(Said::Ok) => reply(request, shared, (200, "ok\n")),
                Ok(Said::Asked(name)) => {
                    crate::discord::alert_playtest_help(&dir, &name);
                    reply(request, shared, (200, "ok\n"))
                }
                Ok(Said::Over) => reply(request, shared, (410, "over\n")),
                Ok(Said::Unknown) => reply(request, shared, (409, "no such session\n")),
                Err(no) => reply(request, shared, words(no)),
            }
        }
        _ => {
            let Ok(ask) = serde_json::from_slice::<NoteAsk>(&body) else { return reply(request, shared, words(No::Bad)) };
            drop(body);
            let picture = match ask.picture.map(|p| STANDARD.decode(p)) {
                Some(Ok(picture)) => Some(picture),
                Some(Err(_)) => return reply(request, shared, words(No::Bad)),
                None => None,
            };
            match store.note(&guest, ask.place, &ask.text, picture.as_deref(), now) {
                Ok((name, text)) => {
                    crate::discord::alert_playtest_note(&dir, &name, ask.place, &text);
                    reply(request, shared, (200, "ok\n"))
                }
                Err(no) => reply(request, shared, words(no)),
            }
        }
    }
}

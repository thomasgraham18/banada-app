//! The owner's own small page, on their PC only. The site server opens it as a
//! second door with its own list of actions; none of them exist on the port
//! the tunnel forwards. It is one HTML file: `admin-page\index.html` in the
//! workspace if the owner put one there, else the one built in
//! (`local_page/page.html`).
//!
//! The lock, in the order it is checked:
//! * it listens on 127.0.0.1 and nowhere else;
//! * `Host` must name this door, so a web address pointed at this PC gets
//!   nothing;
//! * anything that came through a proxy (Cloudflare's headers) is refused, in
//!   case the tunnel is ever set wrong;
//! * every action, reading too, needs a random key made at each start and
//!   written only into the page, in a header another website can't send;
//! * a change must also say it comes from this page (`Origin`);
//! * no other site may read an answer or frame the page, and only the page's
//!   own scripts run.
//!
//! It does not stop a program already running on the owner's PC.

use std::{
    fs, io,
    io::Read,
    net::{Ipv4Addr, SocketAddr},
    path::{Path, PathBuf},
    sync::Arc,
    thread::{self, JoinHandle},
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use banada_core::village::Scenery;
use serde::Deserialize;
use serde_json::json;
use tiny_http::{Header, Method, Request, Response, Server};

use crate::{accounts::SignInSettings, community::Community, discord, picks, playtest, scenery};

mod connect;
mod playtest_data;

pub use connect::{guard, Launch};

pub const DEFAULT_PORT: u16 = 8788;
/// The most a change may weigh.
const MAX_BODY: usize = 4096;
/// How long the member list is kept before the bot is asked again.
const MEMBERS_FOR: Duration = Duration::from_secs(60);
const PAGE: &str = include_str!("local_page/page.html");
/// The changes that belong to the playtest.
const PLAYTEST: [&str; 5] = ["open", "close", "rename", "remove", "notes-read"];
/// Those of "Get help".
const HELP: [&str; 3] = ["help-connect", "help-no", "help-stop"];

pub struct LocalPage {
    server: Arc<Server>,
    addr: SocketAddr,
    thread: Option<JoinHandle<()>>,
}

impl LocalPage {
    pub fn addr(&self) -> SocketAddr {
        self.addr
    }
}

impl Drop for LocalPage {
    fn drop(&mut self) {
        self.server.unblock();
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

fn secret() -> io::Result<String> {
    let mut bytes = [0u8; 32];
    getrandom::fill(&mut bytes).map_err(|e| io::Error::other(e.to_string()))?;
    Ok(bytes.iter().map(|b| format!("{b:02x}")).collect())
}

/// Open the door for this workspace (the folder holding `site` and `usage`).
/// Port 0 takes a free one.
pub fn start(workspace: &Path, port: u16) -> io::Result<LocalPage> {
    start_with(workspace, port, Box::new(connect::rustdesk))
}

/// `start`, with something else to do on Connect.
pub fn start_with(workspace: &Path, port: u16, launch: Launch) -> io::Result<LocalPage> {
    let server = Arc::new(Server::http((Ipv4Addr::LOCALHOST, port)).map_err(|e| io::Error::other(e.to_string()))?);
    let addr = server.server_addr().to_ip().ok_or_else(|| io::Error::other("no address"))?;
    let mut door = Door { workspace: workspace.to_owned(), key: secret()?, port: addr.port(), members: None, launch };
    let incoming = server.clone();
    let thread = thread::Builder::new().name("local-page".into()).spawn(move || {
        for request in incoming.incoming_requests() {
            door.answer(request);
        }
    })?;
    Ok(LocalPage { server, addr, thread: Some(thread) })
}

/// (Discord id, name) of each member, and what went wrong if the bot couldn't
/// say and an older list is shown.
type Members = (Vec<(String, String)>, Option<String>);

fn now_secs() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

struct Door {
    workspace: PathBuf,
    key: String,
    port: u16,
    /// The last answer about who is in the server, good or not, and when
    /// (seconds): a bot that doesn't answer isn't asked again at once.
    members: Option<(u64, Members)>,
    launch: Launch,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Change {
    what: String,
    id: Option<String>,
    name: Option<String>,
    picks: Option<Vec<String>>,
}

struct Reply {
    status: u16,
    kind: &'static str,
    body: Vec<u8>,
    /// The page's script nonce, when this is the page.
    nonce: Option<String>,
}

fn text(status: u16, body: &str) -> Reply {
    Reply { status, kind: "text/plain; charset=utf-8", body: format!("{body}\n").into_bytes(), nonce: None }
}

fn header<'a>(request: &'a Request, name: &'static str) -> Option<&'a str> {
    let mut found = request.headers().iter().filter(|h| h.field.equiv(name));
    let one = found.next()?;
    // Twice is as good as none.
    found.next().is_none().then(|| one.value.as_str())
}

/// Compared without stopping at the first difference.
fn same(a: &str, b: &str) -> bool {
    a.len() == b.len() && a.bytes().zip(b.bytes()).fold(0, |d, (x, y)| d | (x ^ y)) == 0
}

impl Door {
    fn answer(&mut self, mut request: Request) {
        let reply = self.reply(&mut request);
        let script = reply.nonce.map_or("'none'".to_owned(), |n| format!("'nonce-{n}'"));
        let csp = format!(
            "default-src 'none'; script-src {script}; style-src 'unsafe-inline'; img-src data: blob:; font-src data:; \
             connect-src 'self'; base-uri 'none'; form-action 'none'; frame-ancestors 'none'"
        );
        let headers = [
            ("Content-Type", reply.kind),
            ("Content-Security-Policy", &csp),
            ("X-Frame-Options", "DENY"),
            ("X-Content-Type-Options", "nosniff"),
            ("Referrer-Policy", "no-referrer"),
            ("Cross-Origin-Resource-Policy", "same-origin"),
            ("Cache-Control", "no-store"),
        ];
        let mut response = Response::from_data(reply.body).with_status_code(reply.status);
        for (name, value) in headers {
            if let Ok(header) = Header::from_bytes(name.as_bytes(), value.as_bytes()) {
                response.add_header(header);
            }
        }
        let _ = request.respond(response);
    }

    fn reply(&mut self, request: &mut Request) -> Reply {
        let port = self.port;
        let host = header(request, "Host").unwrap_or_default().to_owned();
        if host != format!("127.0.0.1:{port}") && host != format!("localhost:{port}") {
            return text(403, "refused");
        }
        let proxied = request.headers().iter().any(|h| {
            let name = h.field.as_str().as_str().to_ascii_lowercase();
            name.starts_with("cf-") || name.starts_with("x-forwarded") || name == "forwarded" || name == "cdn-loop"
        });
        if proxied {
            return text(403, "refused");
        }
        let url = request.url().to_owned();
        let path = url.split('?').next().unwrap_or_default();
        let get = *request.method() == Method::Get;
        let post = *request.method() == Method::Post;
        if get && path == "/" {
            return self.page();
        }
        if !((get && (path == "/data" || path == "/picture")) || (post && path == "/change")) {
            return text(404, "not found");
        }
        if !header(request, "X-Banada-Key").is_some_and(|k| same(k, &self.key)) {
            return text(403, "refused");
        }
        match path {
            "/data" => Reply { status: 200, kind: "application/json; charset=utf-8", body: self.data().into_bytes(), nonce: None },
            "/picture" => self.picture(&url),
            _ => {
                if header(request, "Origin") != Some(format!("http://{host}").as_str()) {
                    return text(403, "refused");
                }
                self.change(request)
            }
        }
    }

    fn page(&self) -> Reply {
        let own = fs::read_to_string(self.workspace.join("admin-page").join("index.html"));
        let Ok(nonce) = secret() else { return text(500, "no randomness") };
        let body = own
            .unwrap_or_else(|_| PAGE.to_owned())
            .replace("<script>", &format!("<script nonce=\"{nonce}\">"))
            .replace("__BANADA_KEY__", &self.key);
        Reply { status: 200, kind: "text/html; charset=utf-8", body: body.into_bytes(), nonce: Some(nonce) }
    }

    fn playtest(&self) -> playtest::Store {
        playtest::Store::new(self.workspace.join("usage"))
    }

    /// `GET /picture?id=`: a note's picture, the site's own JPEG.
    fn picture(&self, url: &str) -> Reply {
        match url.split_once("?id=").and_then(|(_, id)| self.playtest().picture(id)) {
            Some(body) => Reply { status: 200, kind: "image/jpeg", body, nonce: None },
            None => text(404, "not found"),
        }
    }

    /// The members of the owner's server.
    fn members(&mut self) -> Members {
        let now = now_secs();
        if let Some((at, heard)) = &self.members {
            if now.saturating_sub(*at) < MEMBERS_FOR.as_secs() {
                return heard.clone();
            }
        }
        let pairs = |members: Vec<crate::community::Member>| {
            let mut list: Vec<(String, String)> = members
                .into_iter()
                .map(|m| (m.id, if m.name.is_empty() { m.username } else { m.name }))
                .collect();
            list.sort_by_key(|(_, name)| name.to_lowercase());
            list
        };
        let link = discord::load(&self.workspace);
        let heard = if link.is_set_up() { link.members() } else { Err("The Discord bot isn't set up in Banada Admin.".to_owned()) };
        let (list, trouble) = match heard {
            Ok(members) => (pairs(members), None),
            Err(why) => (pairs(Community::load(&self.workspace.join("usage")).members), Some(why)),
        };
        self.members = Some((now, (list.clone(), trouble.clone())));
        (list, trouble)
    }

    /// Connect, Not now and Stop. The page only names the guest: the number
    /// and the password never come near it.
    fn help(&self, what: &str, id: Option<&str>) -> Reply {
        let store = self.playtest();
        let now = now_secs();
        let Some(id) = id else { return text(400, "refused") };
        if what != "help-connect" {
            return if store.help_end(id, now) { text(200, "saved") } else { text(409, "That's over already.") };
        }
        let Some(to) = store.help_to_connect(id, now) else { return text(409, "That's over already.") };
        match (self.launch)(&self.workspace, &to) {
            Ok(()) => {
                store.help_connected(id, &to.session, now);
                text(200, "saved")
            }
            Err(why) => text(409, &why),
        }
    }

    fn data(&mut self) -> String {
        let usage = self.workspace.join("usage");
        let (members, mut trouble) = self.members();
        let picks = picks::load(&usage).unwrap_or_else(|_| {
            trouble = Some("The file with your picks can't be read.".to_owned());
            Default::default()
        });
        let friends: Vec<_> = members
            .iter()
            .map(|(id, name)| json!({ "id": id, "name": name, "picks": picks.get(id).cloned().unwrap_or_default() }))
            .collect();
        let role = SignInSettings::load(&self.workspace).friends_role.map(|r| r.name);
        let scenery = scenery::load(&usage).unwrap_or_default().word();
        let playtest = playtest_data::data(&self.playtest(), now_secs());
        json!({ "playtest": playtest, "friends": friends, "role": role, "trouble": trouble, "scenery": scenery }).to_string()
    }

    fn change(&mut self, request: &mut Request) -> Reply {
        if !header(request, "Content-Type").is_some_and(|t| t.starts_with("application/json")) {
            return text(415, "refused");
        }
        let Some(len) = request.body_length().filter(|n| *n <= MAX_BODY) else { return text(413, "too large") };
        let mut body = Vec::new();
        if request.as_reader().take(len as u64).read_to_end(&mut body).is_err() {
            return text(400, "refused");
        }
        let Ok(change) = serde_json::from_slice::<Change>(&body) else { return text(400, "refused") };
        let what = change.what.as_str();
        let playtest = PLAYTEST.contains(&what);
        let help = HELP.contains(&what);
        if !(playtest || help || what == "picks" || what == "scenery") || (change.name.is_some() && what != "rename") || (change.picks.is_some() && what != "picks") {
            return text(400, "refused");
        }
        if help {
            return self.help(what, change.id.as_deref());
        }
        if playtest {
            return playtest_data::change(&self.playtest(), what, change.id.as_deref(), change.name.as_deref(), now_secs());
        }
        if what == "scenery" {
            let Some(scenery) = change.id.as_deref().and_then(Scenery::of_word) else { return text(400, "refused") };
            return match scenery::set(&self.workspace.join("usage"), scenery) {
                Ok(()) => text(200, "saved"),
                Err(_) => text(500, "That couldn't be saved."),
            };
        }
        let (Some(id), Some(words)) = (change.id, change.picks) else { return text(400, "refused") };
        if !picks::is_choice(&words) {
            return text(400, "Pick three different ones, or none.");
        }
        // Only for somebody in the list, or to take an old pick away.
        if !words.is_empty() && !self.members().0.iter().any(|(member, _)| *member == id) {
            return text(400, "They aren't in your server's list.");
        }
        match picks::set(&self.workspace.join("usage"), &id, &words) {
            Ok(()) => text(200, "saved"),
            Err(_) => text(500, "That couldn't be saved."),
        }
    }
}

#[cfg(test)]
mod tests;

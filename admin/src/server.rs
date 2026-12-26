//! A small built-in web server for the site folder, so the admin tool itself
//! can be what the Cloudflare Tunnel points at (no Caddy or Python needed).
//!
//! It is exposed to the internet through the tunnel, so it is deliberately
//! narrow:
//!
//! * only `GET` and `HEAD` (anything else gets `405`), plus, when it has an
//!   inbox folder, four small size-capped `POST`s from the app: `/event` (an
//!   install outcome), `/report` ("Send to Thomas"), `/help` ("Request help")
//!   and `/buddies` (the friends' lineup), checked and stored by `inbox`,
//!   `help` and `buddies`, and rate-limited here, and `/upload/...` ("Send
//!   files", in pieces, approved apps only), stored by `uploads` within its
//!   limits;
//! * `POST /help/history` changes nothing: it answers a friend with their own
//!   past help sessions (`help_history`);
//! * `/buddies`, `/help` and `/upload/...` are what friends share: they want
//!   a session from `POST /auth/discord` ("Sign in with Discord", `accounts`),
//!   or, for now, an approved install id. `POST /auth/signout` ends one, and
//!   `GET /auth/discord` says whether signing in is set up;
//! * with access control on (`access`, the owner's approved install ids),
//!   the pack list, manifests, their signatures and pack files go only to
//!   approved apps; everyone else gets `403`. The app-update feed and
//!   installers stay open, so a new friend can still install Banada;
//! * once a PC belongs to an account, only its session counts for what
//!   friends share: the install id alone can do no more than take away what
//!   that PC itself shares (`clear_shares`);
//! * an approval the owner didn't give himself (his chosen Discord role) is
//!   checked with the bot about daily (`recheck`), in the background;
//! * nobody can hold the server up: sockets time out when they stall
//!   (`STALL`), one address gets only part of the request threads, and the
//!   thread that hands requests out never waits for a client;
//! * Polar Pulse's music pack (`/music.json`, `.sig`, `/music/<sha256>`) goes
//!   only to approved apps, and to nobody at all while access control is off;
//!   the owner's Snow Market things (`/stall.json`, `.sig`, `/stall/<sha256>`)
//!   the same;
//! * a PC or address the owner blocked by hand (`block`) gets `403` for
//!   everything, whether access control is on or off;
//! * `/playtest/...` is for the guests of the owner's playtest link
//!   (`playtest`, `server/playtest_route.rs`), who are not friends: no other
//!   route takes their token, and these take nobody else's;
//! * only these URL shapes, everything else is `404` with a tiny body:
//!   `/catalog.json`, `/games.json`, `/manifests/<id>.json`, `/blobs/<xx>/<sha256>`, the
//!   content signatures `/catalog.json.sig` and `/manifests/<id>.json.sig`, and the
//!   app-update feed: `/app/latest.json`, `/app/latest.json.sig` and
//!   `/app/banada-<version>-setup.exe` / `-portable.zip`;
//! * the file path is built from the validated pieces, never from the request
//!   text, and links (symlinks, junctions) inside the site are not followed;
//! * files are streamed from disk with a known length, and a single
//!   `Range: bytes=a-b` is honoured so interrupted downloads can resume.
//!
//! Every response closes its connection (`Connection: close`). That costs a
//! local reconnect per request, but it means no idle keep-alive connection is
//! left behind when the server stops, which would otherwise hang the next
//! request sent over it.
//!
//! [`start`] returns a [`ServerHandle`]; dropping it (or calling
//! [`ServerHandle::stop`]) stops the server and frees the port.

use std::{
    collections::HashMap,
    fs::{self, File, OpenOptions},
    io::{Read, Seek, SeekFrom, Write},
    net::{Ipv4Addr, Ipv6Addr, SocketAddr, TcpListener, TcpStream},
    panic::{catch_unwind, AssertUnwindSafe},
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicBool, AtomicUsize, Ordering},
        Arc, Condvar, Mutex, MutexGuard,
    },
    thread,
    time::{Duration, Instant},
};

use banada_core::{
    doorbell::{self, Stamp},
    manifest::{is_safe_id, RelPath},
    table::MAX_HELD,
    voice::VoicePlay,
};
use tiny_http::Method;

use crate::{
    access,
    accounts::{self, Heard, People, Refusal},
    block,
    buddies::{self, Lineup},
    error::{AdminError, Result},
    inbox,
    scan::is_link,
    holdem, private, rooms, table, uploads,
};

/// The port the Cloudflare Tunnel expects (`http://127.0.0.1:8787`).
pub const DEFAULT_PORT: u16 = 8787;

/// How many responses may be sent at the same time by default. Each one uses
/// a thread for as long as the download takes, so a few friends installing
/// big packs at once must not use them all up.
pub const DEFAULT_THREADS: usize = 96;

/// And how many of them one address may have (`block::address_key`). An app
/// downloads 6 files at once beside a held doorbell and the odd post, and two
/// PCs may share one internet connection.
pub const DEFAULT_PER_ADDRESS: usize = 16;

/// A socket that moves nothing for this long is given up.
const STALL: Duration = Duration::from_secs(30);
/// The longest a post's body may take to arrive, however it trickles.
const BODY_WITHIN: Duration = Duration::from_secs(60);
/// The same for a piece of a file (the app gives one 10 minutes).
const PIECE_WITHIN: Duration = Duration::from_secs(10 * 60);
/// tiny_http reads a body up to this size before handing the request out.
const PRE_READ: usize = 1024;
/// What is still read of a body nobody wanted, so that the client gets to see
/// the answer: at most this much, for about this long, this many at a time.
const DRAIN_BYTES: usize = 8 * 1024 * 1024;
const DRAIN_FOR: Duration = Duration::from_secs(5);
const DRAINING_AT_ONCE: usize = 32;

/// How often one account due for it is looked up (`recheck`).
const RECHECK_EVERY: Duration = Duration::from_secs(60);
/// The same while catching up with a newly chosen role.
const CATCH_UP_EVERY: Duration = Duration::from_secs(3);
/// When the bot couldn't say, about that one again after this long.
const RECHECK_RETRY: Duration = Duration::from_secs(60 * 60);

/// The most doorbells (`GET /wait`) held at once: each holds a thread, and
/// downloads must always find some. More ask again later.
const MAX_WAITING: usize = 16;
/// How often a held doorbell looks whether anything changed.
const LOOK_EVERY: Duration = Duration::from_millis(500);

/// Longest request path (as received) shown in the request log.
const LOG_PATH_LIMIT: usize = 200;

#[derive(Debug, Clone)]
pub struct ServerOptions {
    /// The site folder to serve (`catalog.json`, `manifests/`, `blobs/`).
    pub site: PathBuf,
    /// Where to listen. Use a loopback address (the default, `127.0.0.1:8787`)
    /// so only this PC (and so the tunnel) can reach it. Port 0 picks a free port.
    pub addr: SocketAddr,
    /// The most responses sent at once; more requests than that get
    /// `503 busy` until one finishes.
    pub threads: usize,
    /// The most of those for one address.
    pub per_address: usize,
    /// Read and write timeout of every connection.
    pub stall: Duration,
    /// The pause between two approval checks (tests shorten it).
    pub recheck_every: Duration,
    /// Where `POST /event` and `POST /report` are stored (the usage folder,
    /// `usage::dir_for_site`). `None`: posts are refused like any other.
    /// The owner's `approved.json` (see `access`) and `blocked.json` (see
    /// `block`) are read from here too.
    pub inbox: Option<PathBuf>,
    /// How much friends may send with "Send files".
    pub uploads: uploads::Limits,
    /// Discord's API (tests bring their own).
    pub discord_api: String,
    /// Mojang's API, for Minecraft names (tests bring their own).
    pub mojang_api: String,
}

impl ServerOptions {
    /// Serve `site` on `127.0.0.1:8787` with the default thread limit.
    pub fn new(site: impl Into<PathBuf>) -> Self {
        ServerOptions {
            site: site.into(),
            addr: SocketAddr::from((Ipv4Addr::LOCALHOST, DEFAULT_PORT)),
            threads: DEFAULT_THREADS,
            per_address: DEFAULT_PER_ADDRESS,
            stall: STALL,
            recheck_every: RECHECK_EVERY,
            inbox: None,
            uploads: uploads::Limits::default(),
            discord_api: crate::discord_login::API.to_owned(),
            mojang_api: crate::mojang::API.to_owned(),
        }
    }

    /// The same, also taking friends' outcomes and reports into the usage
    /// folder beside `site`.
    pub fn with_inbox(site: impl Into<PathBuf>) -> Self {
        let site = site.into();
        let inbox = crate::usage::dir_for_site(&site);
        ServerOptions { inbox: Some(inbox), ..ServerOptions::new(site) }
    }
}

/// At most this many posts are taken per hour, from everyone together, so a
/// stranger can't fill the disk or the Usage page.
const POSTS_PER_HOUR: u32 = 300;

/// And at most this many from one address (Cloudflare's `CF-Connecting-IP`),
/// so one stranger can't use up everyone's hour. Room for a few friends
/// sharing one internet connection.
const POSTS_PER_IP_PER_HOUR: u32 = 60;

/// `/help` counts on its own: an open help session posts "still here" every
/// 15 seconds, and that must not use up the hour for reports (or be cut off).
const HELP_PER_HOUR: u32 = 3000;
const HELP_PER_IP_PER_HOUR: u32 = 600;

/// `/help/history`: an app asks at most every few minutes.
const HISTORY_PER_HOUR: u32 = 1500;
const HISTORY_PER_IP_PER_HOUR: u32 = 120;

/// `/account/minecraft`: saving a name is rare.
const NAMES_PER_HOUR: u32 = 120;
const NAMES_PER_IP_PER_HOUR: u32 = 20;
/// Questions to Mojang per friend per hour.
const LOOKUPS_PER_HOUR: usize = 10;
const MAX_NAME_BYTES: usize = 256;
/// `/voice` is a button press: the bot searches and joins for each one.
const PLAYS_PER_HOUR: u32 = 600;
const PLAYS_PER_IP_PER_HOUR: u32 = 90;
const PLAYS_PER_FRIEND_PER_MINUTE: usize = 6;
const MAX_PLAY_BYTES: usize = 2048;
/// How often the list for the Minecraft server is brought up to date.
const FRIENDS_EVERY: Duration = Duration::from_secs(3);
/// How often the playtest is looked over for people to forget.
const TIDY_EVERY: Duration = Duration::from_secs(60 * 60);

/// Pieces of friends' files taken at the same time, in all and per friend. A
/// slow upload holds a thread (and a piece in memory), and packs must still
/// get theirs. An app that is told "busy" tries again by itself.
const UPLOADS_AT_ONCE: usize = 8;
const UPLOADS_AT_ONCE_PER_FRIEND: usize = 3;
/// So does `/buddies`: a running Banada posts its card once a minute.
const BUDDIES_PER_HOUR: u32 = 6000;
const BUDDIES_PER_IP_PER_HOUR: u32 = 600;

/// `/village` is a button press too, and a void is asked again every few
/// minutes at most.
const VILLAGE_PER_HOUR: u32 = 600;
const VILLAGE_PER_IP_PER_HOUR: u32 = 60;

/// `/hatch` is asked once or twice in a buddy's life.
const HATCH_PER_HOUR: u32 = 300;
const HATCH_PER_IP_PER_HOUR: u32 = 30;

/// `/visit` is a button press, at most a few a day per friend.
const VISITS_PER_HOUR: u32 = 600;
const VISITS_PER_IP_PER_HOUR: u32 = 60;

/// `/hands` is a post per play, a few dozen in a run.
const HANDS_PER_HOUR: u32 = 3000;
const HANDS_PER_IP_PER_HOUR: u32 = 400;

/// The activity logs: one every couple of minutes from each open Banada.
const DIAG_PER_HOUR: u32 = 1500;
const DIAG_PER_IP_PER_HOUR: u32 = 120;
/// PCs that aren't friends (yet) have their own, so they can't use up theirs.
const STRANGER_DIAG_PER_HOUR: u32 = 200;
const STRANGER_DIAG_PER_IP_PER_HOUR: u32 = 30;

/// `POST /table` is a post per bet and pick, five friends an evening.
const TABLE_PER_HOUR: u32 = 6000;
const TABLE_PER_IP_PER_HOUR: u32 = 1500;
/// `POST /holdem` is a post per move, six friends an evening.
const HOLDEM_PER_HOUR: u32 = 6000;
const HOLDEM_PER_IP_PER_HOUR: u32 = 1500;
/// `POST /room` is a post per move (or piece of a drawing) of the shared table.
const ROOM_PER_HOUR: u32 = 30000;
const ROOM_PER_IP_PER_HOUR: u32 = 8000;

/// Signing in asks Discord a question each time, and a stranger may try.
const AUTH_PER_HOUR: u32 = 200;
const AUTH_PER_IP_PER_HOUR: u32 = 30;
/// Someone who waits to be let in is looked up in the owner's Discord server
/// (for the chosen role) again at most this often.
const ASK_BOT_EVERY: Duration = Duration::from_secs(60);

/// One answered request, for a log line or a counter.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RequestLog {
    pub method: String,
    /// The path as received (query included), cut to 200 characters and
    /// with control characters removed, so it is safe to print.
    pub path: String,
    pub status: u16,
    /// Body bytes actually sent (0 for HEAD).
    pub bytes: u64,
    /// Who asked, from the `X-Banada-*` headers Banada sends (an install id and the version) (see
    /// `banada_core::identity`). `None` for a browser or an old app. Anyone
    /// can send these headers, so they are for the usage log only.
    pub client: Option<ClientInfo>,
    /// Where the request came from, for the usage log.
    pub origin: Origin,
}

/// Where a request came from. Behind the Cloudflare Tunnel every connection
/// is from 127.0.0.1, so the visitor's address comes from the
/// `CF-Connecting-IP` header Cloudflare adds (and `CF-IPCountry`). The
/// server only listens on this PC, so only the tunnel can set them. They are
/// for the usage log, the hourly limits, and refusing an address the owner
/// blocked (`block`); never for letting anyone in.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Origin {
    /// An IPv4 or IPv6 address, checked to parse as one.
    pub ip: Option<String>,
    /// Two capital letters, as Cloudflare gives them ("CA", or "XX" for unknown).
    pub country: Option<String>,
}

fn origin(request: &tiny_http::Request) -> Origin {
    let header = |name: &'static str| request.headers().iter().find(|h| h.field.equiv(name)).map(|h| h.value.as_str().trim().to_owned());
    let ip = header("CF-Connecting-IP")
        .and_then(|v| v.parse::<std::net::IpAddr>().ok())
        // Without the tunnel: the connection's own address, unless it is
        // this PC (that says nothing about who it is).
        .or_else(|| request.remote_addr().map(|a| a.ip()).filter(|ip| !ip.is_loopback()))
        .map(|ip| ip.to_string());
    let country = header("CF-IPCountry").filter(|c| c.len() == 2 && c.bytes().all(|b| b.is_ascii_uppercase() || b.is_ascii_digit()));
    Origin { ip, country }
}

/// The label an app sends with its requests.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClientInfo {
    /// A valid install id (32 hex digits).
    pub id: String,
    pub version: Option<String>,
    /// False when the app sent `X-Banada-No-Usage` (the player turned the
    /// usage log off): the request is answered, but not logged.
    pub usage: bool,
}

/// Read the label from the request headers; ignore anything malformed.
fn client_info(request: &tiny_http::Request) -> Option<ClientInfo> {
    use banada_core::identity::{is_valid_install_id, ID_HEADER, NO_USAGE_HEADER, VERSION_HEADER};
    let header = |name: &'static str| {
        request
            .headers()
            .iter()
            .find(|h| h.field.equiv(name))
            .map(|h| h.value.as_str().to_owned())
    };
    let id = header(ID_HEADER).filter(|id| is_valid_install_id(id))?;
    Some(ClientInfo {
        id,
        version: header(VERSION_HEADER)
            .map(|v| clean(&v, 32))
            .filter(|v| !v.is_empty()),
        usage: header(NO_USAGE_HEADER).is_none_or(|v| v.trim() != "1"),
    })
}

/// Called once per request, on the thread that answered it. Keep it cheap
/// (print a line, bump a counter, send on a channel): it must not block.
pub type OnRequest = Arc<dyn Fn(RequestLog) + Send + Sync>;

/// State shared by the dispatcher and the response threads.
struct Shared {
    site: PathBuf,
    stopping: AtomicBool,
    /// Responses being sent right now, and a condvar to wait for zero.
    in_flight: Mutex<usize>,
    idle: Condvar,
    /// The same per address.
    addresses: Mutex<HashMap<String, usize>>,
    /// Refused requests whose body is being read away right now.
    draining: AtomicUsize,
    on_request: OnRequest,
    /// Set if the server stopped by itself (the listening socket failed).
    failure: Mutex<Option<String>>,
    inbox: Option<PathBuf>,
    /// The approved ids, when there is an inbox (usage) folder to read them from.
    access: Option<access::Cached>,
    /// The owner's PCs and the "closed for work" switch (`private`), from the
    /// same folder.
    owner: Option<private::Cached>,
    /// Who the owner blocked, from the same folder.
    blocked: Option<block::Cached>,
    /// (hour since 1970, posts taken in it, per address), for
    /// `POSTS_PER_HOUR` and `POSTS_PER_IP_PER_HOUR`.
    posts: Mutex<Posts>,
    /// The same for `/help`.
    help_posts: Mutex<Posts>,
    /// And for `/help/history`.
    history_posts: Mutex<Posts>,
    /// "Send files", when there is an inbox folder.
    uploads: Option<uploads::Receiver>,
    /// The install id of each upload request being answered right now.
    uploading: Mutex<Vec<String>>,
    /// And for `/buddies`.
    buddy_posts: Mutex<Posts>,
    lineup: Option<Arc<Lineup>>,
    /// The village (`village`), and the count of `/village` posts.
    village: Option<crate::village::Village>,
    village_posts: Mutex<Posts>,
    /// And for `/hatch`.
    hatch_posts: Mutex<Posts>,
    /// And for `/visit`.
    visit_posts: Mutex<Posts>,
    /// And for `/hands`.
    hands_posts: Mutex<Posts>,
    diag_posts: Mutex<Posts>,
    stranger_diag_posts: Mutex<Posts>,
    /// And for `/table`.
    table_posts: Mutex<Posts>,
    /// Igloo 21's friends' table, when there is an inbox folder.
    table: Option<table::Live>,
    /// `GET /table` questions held right now (`MAX_HELD`).
    watching: AtomicUsize,
    /// The same three for `/holdem`, Igloo Hold'em's friends' table.
    holdem_posts: Mutex<Posts>,
    holdem: Option<holdem::Live>,
    holdem_watching: AtomicUsize,
    /// And for `/room`, the other games' shared table.
    room_posts: Mutex<Posts>,
    rooms: Option<Arc<rooms::Live>>,
    room_watching: AtomicUsize,
    /// And for `/auth/...`.
    auth_posts: Mutex<Posts>,
    discord_api: String,
    mojang_api: String,
    /// And for `/account/minecraft`.
    name_posts: Mutex<Posts>,
    /// When each account's recent Mojang questions were asked.
    lookups: Mutex<HashMap<String, Vec<Instant>>>,
    /// The same, for `/voice`.
    voice_posts: Mutex<Posts>,
    /// `/playtest/join`, and wrong codes at `/playtest/setup`.
    join_posts: Mutex<Posts>,
    setup_misses: Mutex<Posts>,
    voice_plays: Mutex<HashMap<String, Vec<Instant>>>,
    /// When the bot was last asked about each waiting account.
    asked_bot: Mutex<HashMap<String, Instant>>,
    /// Doorbells held right now (`MAX_WAITING`).
    waiting: AtomicUsize,
}

type Posts = (u64, u32, HashMap<String, u32>);

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    // A panic elsewhere must not take the server down with it.
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// A running server. Dropping it stops the server.
pub struct ServerHandle {
    addr: SocketAddr,
    shared: Arc<Shared>,
    running: Option<Running>,
}

struct Running {
    http: Arc<tiny_http::Server>,
    dispatcher: thread::JoinHandle<()>,
}

impl ServerHandle {
    /// The address actually listened on (useful with port 0).
    pub fn local_addr(&self) -> SocketAddr {
        self.addr
    }

    /// Set if the server stopped on its own (it no longer answers); says why.
    pub fn failure(&self) -> Option<String> {
        lock(&self.shared.failure).clone()
    }

    /// Stop serving and free the port. Downloads in progress are cut off.
    /// Returns within a few seconds even if a client has stalled.
    pub fn stop(mut self) {
        self.shutdown();
    }

    fn shutdown(&mut self) {
        let Some(running) = self.running.take() else { return };
        self.shared.stopping.store(true, Ordering::SeqCst);
        running.http.unblock();
        let _ = running.dispatcher.join();
        // The dispatcher's copy is gone, so this drops the tiny_http server,
        // which wakes its accept thread by connecting to the listening address.
        drop(running.http);
        // That wake-up connection can't reach 0.0.0.0 / [::]; knock on loopback too.
        if self.addr.ip().is_unspecified() {
            let ip = if self.addr.is_ipv4() { Ipv4Addr::LOCALHOST.into() } else { Ipv6Addr::LOCALHOST.into() };
            let _ = TcpStream::connect_timeout(&SocketAddr::new(ip, self.addr.port()), Duration::from_millis(300));
        }
        // Responses notice `stopping` between 64 KiB chunks. A client that has
        // stopped reading can block a write forever, so don't wait for it.
        let deadline = Instant::now() + Duration::from_secs(2);
        let mut n = lock(&self.shared.in_flight);
        while *n > 0 {
            let left = deadline.saturating_duration_since(Instant::now());
            if left.is_zero() {
                break;
            }
            n = self.shared.idle.wait_timeout(n, left).unwrap_or_else(|e| e.into_inner()).0;
        }
        drop(n);
        // The accept thread closes the listening socket a moment after it
        // wakes; wait for that, so a restart on the same port works at once.
        let deadline = Instant::now() + Duration::from_secs(2);
        while TcpListener::bind(self.addr).is_err() && Instant::now() < deadline {
            thread::sleep(Duration::from_millis(10));
        }
    }
}

impl Drop for ServerHandle {
    fn drop(&mut self) {
        self.shutdown();
    }
}

/// Plain-English reason a port couldn't be opened.
fn bind_error(addr: SocketAddr, e: std::io::Error) -> AdminError {
    let port = addr.port();
    let text = match e.kind() {
        std::io::ErrorKind::AddrInUse => {
            format!("port {port} is already in use; close whatever is using it or choose another port")
        }
        std::io::ErrorKind::PermissionDenied => format!(
            "Windows won't let the admin tool use port {port} (another program may have it, or it is \
             reserved); close that program or choose another port"
        ),
        std::io::ErrorKind::AddrNotAvailable => {
            format!("{} is not an address of this PC; use 127.0.0.1", addr.ip())
        }
        _ => format!("could not start the server on {addr}: {e}"),
    };
    AdminError::Invalid(text)
}

/// Start serving `opts.site`. Returns once the port is open.
pub fn start(opts: ServerOptions, on_request: OnRequest) -> Result<ServerHandle> {
    if !fs::metadata(&opts.site).is_ok_and(|m| m.is_dir()) {
        return Err(AdminError::Invalid(format!(
            "the site folder `{}` doesn't exist; publish something first",
            opts.site.display()
        )));
    }
    // Bind ourselves (rather than letting tiny_http do it) to get a real
    // io::Error to explain.
    let listener = TcpListener::bind(opts.addr).map_err(|e| bind_error(opts.addr, e))?;
    let addr = listener.local_addr().map_err(|e| bind_error(opts.addr, e))?;
    // The patched tiny_http (`vendor/tiny_http`): timeouts on every socket.
    let http = tiny_http::Server::from_listener_guarded(listener, opts.stall)
        .map_err(|e| AdminError::Invalid(format!("could not start the server on {addr}: {e}")))?;
    let http = Arc::new(http);
    let shared = Arc::new(Shared {
        site: opts.site,
        stopping: AtomicBool::new(false),
        in_flight: Mutex::new(0),
        idle: Condvar::new(),
        addresses: Mutex::default(),
        draining: AtomicUsize::new(0),
        on_request,
        failure: Mutex::new(None),
        access: opts.inbox.as_ref().map(access::Cached::new),
        uploads: opts.inbox.clone().map(|dir| uploads::Receiver::new(dir, opts.uploads)),
        uploading: Mutex::default(),
        lineup: opts.inbox.as_ref().map(|dir| Arc::new(Lineup::open(dir))),
        village: opts.inbox.as_ref().map(crate::village::Village::open),
        village_posts: Mutex::default(),
        hatch_posts: Mutex::default(),
        blocked: opts.inbox.as_ref().map(block::Cached::new),
        owner: opts.inbox.as_ref().map(private::Cached::new),
        table: opts.inbox.as_ref().map(|dir| table::Live::open(dir, buddies::random)),
        table_posts: Mutex::default(),
        watching: AtomicUsize::new(0),
        holdem: opts.inbox.as_ref().map(holdem::Live::open),
        holdem_posts: Mutex::default(),
        holdem_watching: AtomicUsize::new(0),
        rooms: opts.inbox.as_ref().map(|dir| Arc::new(rooms::Live::open(dir))),
        room_posts: Mutex::default(),
        room_watching: AtomicUsize::new(0),
        inbox: opts.inbox,
        posts: Mutex::default(),
        help_posts: Mutex::default(),
        history_posts: Mutex::default(),
        buddy_posts: Mutex::default(),
        visit_posts: Mutex::default(),
        hands_posts: Mutex::default(),
        diag_posts: Mutex::default(),
        stranger_diag_posts: Mutex::default(),
        auth_posts: Mutex::default(),
        discord_api: opts.discord_api,
        mojang_api: opts.mojang_api,
        name_posts: Mutex::default(),
        lookups: Mutex::default(),
        voice_posts: Mutex::default(),
        join_posts: Mutex::default(),
        setup_misses: Mutex::default(),
        voice_plays: Mutex::default(),
        asked_bot: Mutex::default(),
        waiting: AtomicUsize::new(0),
    });
    let max = opts.threads.max(1);
    let per_address = opts.per_address.max(1);
    if shared.inbox.is_some() {
        let (shared, every) = (shared.clone(), opts.recheck_every);
        // Without it approvals only stop wearing off, so a failure to start
        // it isn't one to start the server.
        drop(thread::Builder::new().name("site-recheck".into()).spawn(move || recheck(&shared, every)));
    }
    if shared.inbox.is_some() {
        let shared = shared.clone();
        drop(thread::Builder::new().name("site-mc-friends".into()).spawn(move || keep_friends_listed(&shared)));
    }
    if shared.inbox.is_some() {
        let shared = shared.clone();
        drop(thread::Builder::new().name("site-host".into()).spawn(move || {
            if let Some(dir) = &shared.inbox {
                crate::host::run(dir, &shared.stopping);
            }
        }));
    }
    let dispatcher = {
        let http = http.clone();
        let shared = shared.clone();
        thread::Builder::new()
            .name("site-server".into())
            .spawn(move || dispatch(&http, &shared, max, per_address))
            .map_err(|e| AdminError::Invalid(format!("could not start the server: {e}")))?
    };
    Ok(ServerHandle {
        addr,
        shared,
        running: Some(Running { http, dispatcher }),
    })
}

/// Whatever changed an approval (a sign-in, the role check, Banada Admin),
/// the Minecraft server's list follows.
fn keep_friends_listed(shared: &Shared) {
    let Some(workspace) = shared.inbox.as_ref().and_then(|dir| dir.parent()) else { return };
    let mut next = Instant::now();
    let mut tidy = Instant::now();
    while !shared.stopping.load(Ordering::SeqCst) {
        // The playtest forgets who is long gone, asked or not.
        if let Some(dir) = shared.inbox.as_ref().filter(|_| Instant::now() >= tidy) {
            tidy = Instant::now() + TIDY_EVERY;
            crate::playtest::Store::new(dir).tidy(now_secs());
        }
        if Instant::now() >= next {
            next = Instant::now() + FRIENDS_EVERY;
            // Banada Admin shows what is wrong; here it is tried again.
            let _ = crate::mc_friends::export(workspace);
        }
        thread::sleep(Duration::from_millis(200));
    }
}

/// Counts one response in flight; uncounts it when dropped (even on panic).
struct InFlight(Arc<Shared>, Option<String>);

impl InFlight {
    /// `None`: all the threads are taken, or all this address may have. Only
    /// the dispatcher counts up, so looking first is safe.
    fn begin(shared: &Arc<Shared>, address: Option<String>, max: usize, per_address: usize) -> Option<InFlight> {
        let mut n = lock(&shared.in_flight);
        if *n >= max {
            return None;
        }
        if let Some(address) = &address {
            let mut addresses = lock(&shared.addresses);
            let held = addresses.entry(address.clone()).or_default();
            if *held >= per_address {
                return None;
            }
            *held += 1;
        }
        *n += 1;
        Some(InFlight(shared.clone(), address))
    }
}

impl Drop for InFlight {
    fn drop(&mut self) {
        if let Some(address) = &self.1 {
            let mut addresses = lock(&self.0.addresses);
            if let Some(held) = addresses.get_mut(address) {
                *held -= 1;
                if *held == 0 {
                    addresses.remove(address);
                }
            }
        }
        let mut n = lock(&self.0.in_flight);
        *n -= 1;
        if *n == 0 {
            self.0.idle.notify_all();
        }
    }
}

/// Takes requests off tiny_http's queue and answers each on its own thread,
/// so one slow download never holds up anyone else. It never waits for a
/// client itself, not even to turn one away.
fn dispatch(http: &tiny_http::Server, shared: &Arc<Shared>, max: usize, per_address: usize) {
    loop {
        let request = match http.recv() {
            Ok(r) => r,
            Err(e) => {
                // `unblock` (from stop) also lands here.
                if !shared.stopping.load(Ordering::SeqCst) {
                    *lock(&shared.failure) = Some(format!("the server stopped unexpectedly: {e}"));
                }
                break;
            }
        };
        if shared.stopping.load(Ordering::SeqCst) {
            refuse(request, shared, 503, "the server is stopping\n");
            continue;
        }
        let address = origin(&request).ip.and_then(|ip| block::address_key(&ip));
        let Some(guard) = InFlight::begin(shared, address, max, per_address) else {
            refuse(request, shared, 503, "busy, try again in a moment\n");
            continue;
        };
        let spawned = thread::Builder::new().name("site-request".into()).spawn(move || {
            let shared = guard.0.clone();
            handle(request, &shared);
            drop(guard);
        });
        // If no thread could be made, the closure (and the request) was
        // dropped: tiny_http answers 500 and the guard uncounted it.
        drop(spawned);
    }
    // Anything that queued up while we were stopping gets a quick answer
    // instead of waiting forever.
    while let Ok(Some(request)) = http.try_recv() {
        refuse(request, shared, 503, "the server is stopping\n");
    }
}

/// Answer from the dispatcher (the answer is tiny, so writing it never waits).
/// What is left of a body is read away on a thread of its own, if one is free.
fn refuse(request: tiny_http::Request, shared: &Arc<Shared>, status: u16, text: &str) {
    let log = start_log(&request);
    let head = *request.method() == Method::Head;
    let unread = request.body_length().is_some_and(|n| n > PRE_READ);
    let (writer, rest) = request.into_parts();
    let bytes = write_response(writer, status, head, &error_headers(), Body::Text(text), shared);
    report(shared, log, status, bytes);
    let Some(rest) = rest.filter(|_| unread) else { return };
    if shared.draining.fetch_add(1, Ordering::SeqCst) < DRAINING_AT_ONCE {
        let shared = shared.clone();
        drop(thread::Builder::new().name("site-drain".into()).spawn(move || {
            drain(rest, &shared);
            shared.draining.fetch_sub(1, Ordering::SeqCst);
        }));
    } else {
        shared.draining.fetch_sub(1, Ordering::SeqCst);
    }
}

/// Read and throw away what a client still sends after its answer (closing
/// with it unread would lose the answer). Bounded in bytes and time.
fn drain(mut rest: Box<dyn Read + Send>, shared: &Shared) {
    let started = Instant::now();
    let mut buf = [0u8; 16 * 1024];
    let mut left = DRAIN_BYTES;
    while left > 0 && started.elapsed() < DRAIN_FOR && !shared.stopping.load(Ordering::Relaxed) {
        match rest.read(&mut buf) {
            Ok(0) | Err(_) => break,
            Ok(n) => left = left.saturating_sub(n),
        }
    }
}

/// The body of a post, `len` bytes as the client announced. `None`: it broke
/// off, stalled, or took longer than `within`.
fn read_body(request: &mut tiny_http::Request, len: usize, within: Duration) -> Option<Vec<u8>> {
    let started = Instant::now();
    let reader = request.as_reader();
    let mut body = Vec::with_capacity(len.min(64 * 1024));
    let mut buf = [0u8; 16 * 1024];
    while body.len() < len {
        if started.elapsed() > within {
            return None;
        }
        let want = buf.len().min(len - body.len());
        match reader.read(&mut buf[..want]) {
            Ok(0) | Err(_) => return None,
            Ok(n) => body.extend_from_slice(&buf[..n]),
        }
    }
    Some(body)
}

/// Automatic approval wears off: about daily, and soon after another role is
/// chosen, ask the bot about each account that has it, one at a time and never
/// on a request's thread. Only a definite answer changes anything.
fn recheck(shared: &Shared, every: Duration) {
    let Some(dir) = &shared.inbox else { return };
    // By account and the role asked about, so another role is asked at once.
    let mut unsure: HashMap<(String, Option<String>), Instant> = HashMap::new();
    let mut pause = every;
    loop {
        let paused = Instant::now();
        while paused.elapsed() < pause {
            if shared.stopping.load(Ordering::SeqCst) {
                return;
            }
            thread::sleep(Duration::from_millis(100).min(pause));
        }
        pause = every;
        let workspace = dir.parent().unwrap_or(dir);
        if !crate::discord::load(workspace).is_set_up() {
            continue;
        }
        if let Some((account, waiting)) = roles_due(dir, &unsure) {
            if waiting {
                pause = every.min(CATCH_UP_EVERY);
            }
            if !note_roles(dir, &account) {
                unsure.insert((account, Some(ROLES_ASKED.to_owned())), Instant::now());
            }
        }
        unsure.retain(|_, at| at.elapsed() < RECHECK_RETRY);
        let role = accounts::SignInSettings::load(workspace).role.map(|r| r.id);
        let due = accounts::due_for_check(dir, now_secs(), role.as_deref());
        let Some((account, changed)) = due.into_iter().find(|(id, _)| !unsure.contains_key(&(id.clone(), role.clone()))) else {
            continue;
        };
        if changed {
            pause = every.min(CATCH_UP_EVERY);
        }
        let done = ask_bot(dir, &account).is_some_and(|heard| accounts::heard(dir, &account, &heard, now_secs()).is_ok() && heard.is_definite());
        if !done {
            unsure.insert((account, role), Instant::now());
        }
    }
}

/// Stands for "their roles" among the questions that went unanswered.
const ROLES_ASKED: &str = "roles";

/// While a role is let into a closed game: whose roles to ask the bot about
/// next, the longest ago first, and whether that one was never heard of.
fn roles_due(dir: &Path, unsure: &HashMap<(String, Option<String>), Instant>) -> Option<(String, bool)> {
    let choice = crate::open_games::Choice::read(dir).ok()?;
    if choice.roles.values().all(|r| r.is_empty()) {
        return None;
    }
    let seen = crate::open_games::member_roles(dir);
    let now = now_secs();
    let asked = Some(ROLES_ASKED.to_owned());
    let all = accounts::Accounts::read(dir).ok()?;
    all.accounts
        .into_iter()
        .filter(|(id, a)| a.approved && !a.blocked && !unsure.contains_key(&(id.clone(), asked.clone())))
        .map(|(id, _)| (seen.get(&id).map_or(0, |s| s.at), id))
        .filter(|(at, _)| now.saturating_sub(*at) >= crate::open_games::ROLES_FRESH)
        .min()
        .map(|(at, id)| (id, at == 0))
}

/// Ask the bot for `account`'s roles and note them. `false`: it can't say.
fn note_roles(dir: &Path, account: &str) -> bool {
    let link = crate::discord::load(dir.parent().unwrap_or(dir));
    let Ok(answer) = link.member(account) else { return false };
    let roles = match answer.roles {
        Some(roles) if answer.member => roles.into_iter().collect(),
        _ if !answer.member => Default::default(),
        _ => return false,
    };
    crate::open_games::saw_roles(dir, account, roles, now_secs()).is_ok()
}

/// Method and path as received, made safe to print.
fn start_log(request: &tiny_http::Request) -> RequestLog {
    RequestLog {
        method: clean(request.method().as_str(), 16),
        path: playtest_route::loggable(request.url()).unwrap_or_else(|| clean(request.url(), LOG_PATH_LIMIT)),
        status: 0,
        bytes: 0,
        client: client_info(request),
        origin: origin(request),
    }
}

fn clean(text: &str, limit: usize) -> String {
    text.chars().filter(|c| !c.is_control()).take(limit).collect()
}

fn report(shared: &Shared, mut log: RequestLog, status: u16, bytes: u64) {
    log.status = status;
    log.bytes = bytes;
    // A panicking callback must not take a response thread with it.
    let _ = catch_unwind(AssertUnwindSafe(|| (shared.on_request)(log)));
}

fn handle(request: tiny_http::Request, shared: &Shared) {
    let log = start_log(&request);
    // Never panics in practice; if it does, tiny_http answers 500 when the
    // request is dropped during unwinding.
    let (status, bytes) = catch_unwind(AssertUnwindSafe(|| answer(request, shared))).unwrap_or((500, 0));
    report(shared, log, status, bytes);
}

// ------------------------------------------------------------- Routing ---

/// The only things the server will ever serve.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Target {
    /// `catalog.json`, or `games.json` (the stub that tells old apps to update).
    List(&'static str),
    /// A pack id (already checked with `is_safe_id`).
    Manifest(String),
    /// `catalog.json.sig`.
    CatalogSig,
    /// A pack id's `manifests/<id>.json.sig`.
    ManifestSig(String),
    /// A blob's SHA-256 as 64 lowercase hex digits.
    Blob(String),
    /// `latest.json` or `latest.json.sig` in `app/` (exact names).
    AppFeed(&'static str),
    /// A release file in `app/`: `banada-<version>-setup.exe` or
    /// `banada-<version>-portable.zip`, the version a plain semantic version.
    AppFile(String),
    /// `music.json` or `music.json.sig` (Polar Pulse's music pack).
    Music(&'static str),
    /// One of its files, `music/<sha256>`.
    MusicFile(String),
    /// `stall.json` or `stall.json.sig` (the owner's own Snow Market things).
    Stall(&'static str),
    /// One of their pictures, `stall/<sha256>`.
    StallFile(String),
}

impl Target {
    /// The music pack and the stall are for approved friends only: they are
    /// not there at all while access control is off (see `answer`).
    fn friends_only(&self) -> bool {
        matches!(self, Target::Music(_) | Target::MusicFile(_) | Target::Stall(_) | Target::StallFile(_))
    }

    /// Packs and their lists: only for approved apps when access control is
    /// on. The app-update feed, installers and the `games.json` stub (which
    /// only tells very old apps to update) stay open to all.
    fn needs_approval(&self) -> bool {
        match self {
            Target::List(name) => *name == "catalog.json",
            Target::Manifest(_) | Target::CatalogSig | Target::ManifestSig(_) | Target::Blob(_) => true,
            Target::AppFeed(_) | Target::AppFile(_) => false,
            Target::Music(_) | Target::MusicFile(_) | Target::Stall(_) | Target::StallFile(_) => true,
        }
    }
}

/// May this request get packs? Always, unless the owner turned access control on.
fn allowed(shared: &Shared, client: Option<&ClientInfo>) -> bool {
    shared.access.as_ref().is_none_or(|a| a.allows(client.map(|c| c.id.as_str())))
}

/// Did the owner block this PC or the address it comes from?
fn is_blocked(shared: &Shared, request: &tiny_http::Request) -> bool {
    shared.blocked.as_ref().is_some_and(|b| {
        let client = client_info(request);
        b.refuses(client.as_ref().map(|c| c.id.as_str()), origin(request).ip.as_deref())
    })
}

/// Is `name` exactly a release file name for some valid version?
fn is_release_file(name: &str) -> bool {
    use banada_core::update::{installer_name, parse_version, portable_name};
    let Some(rest) = name.strip_prefix("banada-") else {
        return false;
    };
    let version = rest
        .strip_suffix("-setup.exe")
        .or_else(|| rest.strip_suffix("-portable.zip"));
    // parse_version allows only digits, letters, '.' and '-', with no build
    // metadata; rebuilding the name and comparing rules out anything else.
    version.is_some_and(|v| {
        v.len() <= 64
            && parse_version(v).is_ok()
            && (name == installer_name(v) || name == portable_name(v))
    })
}

/// Decode `%xx` escapes. `None` for a broken escape, an encoded `/` or `\`,
/// or text that isn't UTF-8.
fn percent_decode(text: &str) -> Option<String> {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' {
            let hex = std::str::from_utf8(bytes.get(i + 1..i + 3)?).ok()?;
            if !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
                return None;
            }
            let byte = u8::from_str_radix(hex, 16).ok()?;
            // An encoded separator is never needed and only ever a trick.
            if byte == b'/' || byte == b'\\' {
                return None;
            }
            out.push(byte);
            i += 3;
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }
    String::from_utf8(out).ok()
}

fn is_lower_hex(text: &str) -> bool {
    text.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

/// Match a request target against the allowlist. The decoded path must be
/// exactly one of the three shapes, and every piece kept is made only of
/// letters, digits, `-` and `_` (plus the `.json` we add back), so nothing
/// like `..`, `/`, `\` or `:` can get through.
fn route(url: &str) -> Option<Target> {
    let path = url.split(['?', '#']).next()?;
    // The longest valid path is under 100 characters; even fully %-encoded
    // that's under 300.
    if !path.starts_with('/') || path.len() > 300 {
        return None;
    }
    let decoded = percent_decode(path)?;
    let parts: Vec<&str> = decoded.split('/').collect();
    match parts.as_slice() {
        ["", "catalog.json"] => Some(Target::List("catalog.json")),
        ["", "games.json"] => Some(Target::List("games.json")),
        ["", "catalog.json.sig"] => Some(Target::CatalogSig),
        ["", "manifests", file] if file.ends_with(".json.sig") => {
            let id = file.strip_suffix(".json.sig")?;
            let json = format!("{id}.json");
            (is_safe_id(id) && RelPath::new(&json).is_ok()).then(|| Target::ManifestSig(id.to_owned()))
        }
        ["", "manifests", file] => {
            let id = file.strip_suffix(".json")?;
            // RelPath also refuses Windows device names (con.json, nul.json).
            (is_safe_id(id) && RelPath::new(*file).is_ok()).then(|| Target::Manifest(id.to_owned()))
        }
        ["", "blobs", prefix, hash] => {
            let ok = hash.len() == 64 && is_lower_hex(hash) && *prefix == &hash[..2];
            ok.then(|| Target::Blob((*hash).to_owned()))
        }
        ["", "music.json"] => Some(Target::Music("music.json")),
        ["", "music.json.sig"] => Some(Target::Music("music.json.sig")),
        ["", "music", hash] => (hash.len() == 64 && is_lower_hex(hash)).then(|| Target::MusicFile((*hash).to_owned())),
        ["", "stall.json"] => Some(Target::Stall("stall.json")),
        ["", "stall.json.sig"] => Some(Target::Stall("stall.json.sig")),
        ["", "stall", hash] => (hash.len() == 64 && is_lower_hex(hash)).then(|| Target::StallFile((*hash).to_owned())),
        ["", "app", "latest.json"] => Some(Target::AppFeed("latest.json")),
        ["", "app", "latest.json.sig"] => Some(Target::AppFeed("latest.json.sig")),
        ["", "app", file] if is_release_file(file) => Some(Target::AppFile((*file).to_owned())),
        _ => None,
    }
}

/// A folder inside the site that is really a folder, not a link.
fn plain_dir(path: &Path) -> Option<()> {
    let md = fs::symlink_metadata(path).ok()?;
    (md.is_dir() && !is_link(&md)).then_some(())
}

/// Open a regular file without following a link at the last step either.
fn open_plain_file(path: &Path) -> Option<(File, u64)> {
    let md = fs::symlink_metadata(path).ok()?;
    if !md.is_file() || is_link(&md) {
        return None;
    }
    let mut options = OpenOptions::new();
    options.read(true);
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        // FILE_FLAG_OPEN_REPARSE_POINT: if a link was swapped in after the
        // check above, open the link itself, which the check below refuses.
        options.custom_flags(0x0020_0000);
    }
    let file = options.open(path).ok()?;
    let md = file.metadata().ok()?;
    if !md.is_file() || is_link(&md) {
        return None;
    }
    Some((file, md.len()))
}

/// The file for a target, built only from the validated pieces.
fn open_target(site: &Path, target: &Target) -> Option<(File, u64)> {
    let path = match target {
        Target::List(name) => site.join(name),
        Target::CatalogSig => site.join("catalog.json.sig"),
        Target::Manifest(id) => {
            let dir = site.join("manifests");
            plain_dir(&dir)?;
            dir.join(format!("{id}.json"))
        }
        Target::ManifestSig(id) => {
            let dir = site.join("manifests");
            plain_dir(&dir)?;
            dir.join(format!("{id}.json.sig"))
        }
        Target::Blob(hash) => {
            let blobs = site.join("blobs");
            plain_dir(&blobs)?;
            let dir = blobs.join(&hash[..2]);
            plain_dir(&dir)?;
            dir.join(hash)
        }
        Target::AppFeed(name) => {
            let dir = site.join("app");
            plain_dir(&dir)?;
            dir.join(name)
        }
        Target::AppFile(name) => {
            let dir = site.join("app");
            plain_dir(&dir)?;
            dir.join(name)
        }
        Target::Music(name) => site.join(name),
        Target::MusicFile(hash) => {
            let dir = site.join("music");
            plain_dir(&dir)?;
            dir.join(hash)
        }
        Target::Stall(name) => site.join(name),
        Target::StallFile(hash) => {
            let dir = site.join("stall");
            plain_dir(&dir)?;
            dir.join(hash)
        }
    };
    open_plain_file(&path)
}

/// The same file from the private release, for the owner's PCs: its feed
/// while it is newer than the public one, and any release file it holds.
fn open_private(site: &Path, target: &Target) -> Option<(File, u64)> {
    match target {
        Target::AppFeed(_) => private::pending(site)?,
        Target::AppFile(_) => return open_target(&private::dir_for_site(site), target),
        _ => return None,
    };
    open_target(&private::dir_for_site(site), target)
}

/// Is this PC shut out by "closed for work"?
fn shut_out(shared: &Shared, request: &tiny_http::Request) -> bool {
    shared.owner.as_ref().is_some_and(|o| o.get().shuts_out(client_info(request).as_ref().map(|c| c.id.as_str())))
}

/// What still answers while closed: the pack list (it carries the message
/// every version shows on Home), app updates, the doorbell, and what a PC
/// tells the owner about trouble. Packs and what friends share do not.
fn open_while_closed(method: &Method, url: &str) -> bool {
    if *method == Method::Post {
        return matches!(url, "/event" | "/report" | "/diag" | "/auth/signout");
    }
    // The shared tables can still be read, so a round already played is paid;
    // nothing can be bet or joined (those are posts).
    let table = url.split('?').next().is_some_and(|path| matches!(path, "/table" | "/holdem" | "/room"));
    table
        || url == "/status"
        || url == "/wait"
        || url.starts_with("/wait?")
        || matches!(route(url), Some(Target::List(_) | Target::CatalogSig | Target::AppFeed(_) | Target::AppFile(_)))
}

/// Posts to Discord that would show others what only the owner has so far.
fn hushed(site: &Path, owner: Option<&private::Cached>) -> bool {
    owner.is_some_and(|o| o.get().closed) || private::pending(site).is_some()
}

// --------------------------------------------------------------- Ranges ---

#[derive(Debug, PartialEq, Eq)]
enum Range {
    /// No usable Range header: send everything.
    Full,
    /// Inclusive byte positions.
    Part(u64, u64),
    /// Asks for bytes past the end: 416.
    Unsatisfiable,
}

fn number(text: &str) -> Option<u64> {
    let text = text.trim();
    if text.is_empty() || !text.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    text.parse().ok()
}

/// One `bytes=a-b`, `bytes=a-` or `bytes=-n`. As HTTP says, a Range header
/// we don't understand (or a multi-range one) is ignored: the whole file is sent.
fn parse_range(header: &str, len: u64) -> Range {
    let header = header.trim();
    let Some(spec) = header.get(..6).filter(|u| u.eq_ignore_ascii_case("bytes=")).map(|_| &header[6..]) else {
        return Range::Full;
    };
    if spec.contains(',') {
        return Range::Full;
    }
    let Some((first, last)) = spec.split_once('-') else { return Range::Full };
    if first.trim().is_empty() {
        // The last n bytes.
        return match number(last) {
            None => Range::Full,
            Some(0) => Range::Unsatisfiable,
            Some(_) if len == 0 => Range::Unsatisfiable,
            Some(n) => Range::Part(len.saturating_sub(n), len - 1),
        };
    }
    let Some(start) = number(first) else { return Range::Full };
    let end = if last.trim().is_empty() {
        u64::MAX
    } else {
        match number(last) {
            Some(end) if end >= start => end,
            _ => return Range::Full,
        }
    };
    if start >= len {
        return Range::Unsatisfiable;
    }
    Range::Part(start, end.min(len - 1))
}

// ------------------------------------------------------------ Responses ---

enum Body<'a> {
    Text(&'a str),
    File { file: File, start: u64, len: u64 },
}

fn reason(status: u16) -> &'static str {
    match status {
        200 => "OK",
        206 => "Partial Content",
        400 => "Bad Request",
        401 => "Unauthorized",
        403 => "Forbidden",
        404 => "Not Found",
        405 => "Method Not Allowed",
        409 => "Conflict",
        410 => "Gone",
        413 => "Content Too Large",
        416 => "Range Not Satisfiable",
        422 => "Unprocessable Content",
        429 => "Too Many Requests",
        500 => "Internal Server Error",
        501 => "Not Implemented",
        502 => "Bad Gateway",
        503 => "Service Unavailable",
        _ => "",
    }
}

/// Headers for small plain-text error answers. `no-store` so Cloudflare never
/// keeps a 404 for a file that is about to be published.
fn error_headers() -> Vec<(&'static str, String)> {
    vec![
        ("Content-Type", "text/plain; charset=utf-8".into()),
        ("Cache-Control", "no-store".into()),
    ]
}

/// Answer a request from its own thread, then read away what is left of its
/// body. Returns the body bytes sent.
fn send(request: tiny_http::Request, status: u16, head: bool, headers: &[(&str, String)], body: Body, shared: &Shared) -> u64 {
    let (writer, rest) = request.into_parts();
    let sent = write_response(writer, status, head, headers, body, shared);
    if let Some(rest) = rest {
        drain(rest, shared);
    }
    sent
}

/// The answer to a body that broke off or stalled: what is left of it isn't
/// waited for a second time. Returns (status, body bytes).
fn give_up(request: tiny_http::Request, shared: &Shared) -> (u16, u64) {
    let (writer, _) = request.into_parts();
    (400, write_response(writer, 400, false, &error_headers(), Body::Text("bad request\n"), shared))
}

/// Write the whole response by hand (status, headers, body) so that every
/// response has a Content-Length (tiny_http would switch big ones to chunked)
/// and closes the connection. Returns the body bytes sent.
fn write_response(
    mut writer: Box<dyn Write + Send>,
    status: u16,
    head: bool,
    headers: &[(&str, String)],
    body: Body,
    shared: &Shared,
) -> u64 {
    let len = match &body {
        Body::Text(text) => text.len() as u64,
        Body::File { len, .. } => *len,
    };
    let mut out = format!("HTTP/1.1 {status} {}\r\nContent-Length: {len}\r\n", reason(status));
    for (name, value) in headers {
        out.push_str(&format!("{name}: {value}\r\n"));
    }
    out.push_str("X-Content-Type-Options: nosniff\r\nConnection: close\r\n\r\n");

    if writer.write_all(out.as_bytes()).is_err() {
        return 0;
    }
    let sent = if head {
        0
    } else {
        match body {
            Body::Text(text) => {
                if writer.write_all(text.as_bytes()).is_ok() {
                    len
                } else {
                    0
                }
            }
            Body::File { mut file, start, len } => copy_file(&mut file, start, len, &mut writer, shared),
        }
    };
    let _ = writer.flush();
    sent
}

/// Stream `len` bytes from `start`, a chunk at a time (never the whole file
/// in memory), stopping early if the server is stopping or the client left.
fn copy_file(file: &mut File, start: u64, len: u64, writer: &mut dyn Write, shared: &Shared) -> u64 {
    if file.seek(SeekFrom::Start(start)).is_err() {
        return 0;
    }
    let mut buf = vec![0u8; 64 * 1024];
    let mut sent = 0u64;
    while sent < len && !shared.stopping.load(Ordering::Relaxed) {
        let want = buf.len().min((len - sent) as usize);
        let n = match file.read(&mut buf[..want]) {
            Ok(0) | Err(_) => break,
            Ok(n) => n,
        };
        if writer.write_all(&buf[..n]).is_err() {
            break;
        }
        sent += n as u64;
    }
    sent
}

/// Counts one upload request; uncounts it when dropped (even on panic).
struct Uploading<'a>(&'a Shared, String);

impl<'a> Uploading<'a> {
    fn begin(shared: &'a Shared, id: &str) -> Option<Uploading<'a>> {
        let mut now = lock(&shared.uploading);
        if now.len() >= UPLOADS_AT_ONCE || now.iter().filter(|i| *i == id).count() >= UPLOADS_AT_ONCE_PER_FRIEND {
            return None;
        }
        now.push(id.to_owned());
        Some(Uploading(shared, id.to_owned()))
    }
}

impl Drop for Uploading<'_> {
    fn drop(&mut self) {
        let mut now = lock(&self.0.uploading);
        if let Some(i) = now.iter().position(|id| *id == self.1) {
            now.swap_remove(i);
        }
    }
}

fn now_secs() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

/// The session token a request brought along. One that makes no sense is
/// still one (""): it is refused, and doesn't pass for an app without.
fn bearer(request: &tiny_http::Request) -> Option<String> {
    let header = request.headers().iter().find(|h| h.field.equiv("Authorization"))?;
    let token = header.value.as_str().strip_prefix("Bearer ").unwrap_or("").trim();
    Some(if banada_core::account::is_code(token) { token.to_owned() } else { String::new() })
}

/// What the bot says about this Discord user and the chosen role. `None`: the
/// bot can't say anything.
fn ask_bot(dir: &Path, account: &str) -> Option<Heard> {
    let workspace = dir.parent().unwrap_or(dir);
    let link = crate::discord::load(workspace);
    if !link.is_set_up() {
        return None;
    }
    let answer = link.member(account).ok()?;
    let role = accounts::SignInSettings::load(workspace).role;
    let has_role = match (&role, &answer.roles) {
        (Some(role), Some(theirs)) if answer.member => {
            if theirs.contains(&role.id) {
                Some(true)
            } else {
                // A role that is gone from the server would be missing for
                // everyone: that is "can't tell", not "no".
                link.roles().ok().filter(|all| all.iter().any(|r| r.id == role.id)).map(|_| false)
            }
        }
        _ => None,
    };
    Some(Heard { member: answer.member, role, has_role })
}

/// An approved account's PC brings its own buddy into the account; the older
/// of the two stays.
fn move_buddy_in(dir: &Path, village: Option<&crate::village::Village>, lineup: &Lineup, install_id: &str, account: &str) {
    // Both move, or neither: an unread lineup can't be written.
    if !lineup.readable() {
        return;
    }
    if let Some(village) = village {
        village.rename(install_id, account);
    }
    if lineup.move_in(install_id, account, now_secs()).unwrap_or(false) {
        let _ = accounts::use_buddy_of(dir, account, install_id);
    }
}

/// May this request use what friends share? `Err` is the answer to give.
fn friend(shared: &Shared, request: &tiny_http::Request) -> std::result::Result<accounts::Friend, (u16, &'static str)> {
    let (Some(dir), Some(access)) = (&shared.inbox, &shared.access) else { return Err((404, "not found\n")) };
    let client = client_info(request);
    let id = client.as_ref().map(|c| c.id.as_str());
    let token = bearer(request);
    let required = accounts::SignInSettings::load(dir.parent().unwrap_or(dir)).must_sign_in();
    let ask = || accounts::authorize(dir, id, token.as_deref(), &access.get(), required, now_secs());
    let mut answer = ask();
    if let Err(Refusal::Waiting(account)) = &answer {
        // The bot was off, or they joined the server since.
        let due = {
            let mut asked = lock(&shared.asked_bot);
            asked.retain(|_, at| at.elapsed() < ASK_BOT_EVERY);
            let due = !asked.contains_key(account);
            if due {
                asked.insert(account.clone(), Instant::now());
            }
            due
        };
        // Not if the owner removed their approval: `heard` sees to that.
        if due && ask_bot(dir, account).is_some_and(|heard| accounts::heard(dir, account, &heard, now_secs()).is_ok()) {
            answer = ask();
        }
    }
    // Let in since they signed in: the buddy of this PC moves in now.
    if let (Ok(accounts::Friend { install_id, account: Some(account) }), Some(lineup)) = (&answer, &shared.lineup) {
        move_buddy_in(dir, shared.village.as_ref(), lineup, install_id, account);
    }
    answer.map_err(|refusal| match refusal {
        Refusal::SignIn => (401, "sign in first\n"),
        Refusal::Waiting(_) => (403, "waiting to be let in\n"),
        Refusal::No => (403, "not approved\n"),
        Refusal::Trouble => (503, "try again later\n"),
    })
}

/// The refusal for what an app asks by itself, over and over (`/buddies`,
/// `/wait`, `/help/history`). Without a session there is nothing for a 401 to
/// end, and apps up to 0.21.0 start over at once on one, again and again.
fn unprompted(signed_in: bool, status: u16) -> u16 {
    if status == 401 && !signed_in { 403 } else { status }
}

/// The account a PC without a session belongs to, unless it is blocked.
fn signed_out_owner(shared: &Shared, request: &tiny_http::Request) -> Option<(String, ClientInfo)> {
    if bearer(request).is_some() {
        return None;
    }
    let client = client_info(request)?;
    let all = accounts::Accounts::read(shared.inbox.as_ref()?).ok()?;
    let account = all.of_device(&client.id).filter(|a| !all.accounts[*a].blocked)?.clone();
    Some((account, client))
}

/// `/buddies` from a PC that belongs to an account but isn't signed in: it may
/// take away what it shared (usage or a sharing switch turned off), and learns
/// nothing. Returns (status, body bytes).
fn clear_shares(mut request: tiny_http::Request, shared: &Shared, account: &str, client: &ClientInfo, len: usize) -> (u16, u64) {
    let reply = |request: tiny_http::Request, status: u16, text: &str| {
        let bytes = send(request, status, false, &error_headers(), Body::Text(text), shared);
        (status, bytes)
    };
    let ip = origin(&request).ip.unwrap_or_default();
    if !within_limits(&shared.buddy_posts, BUDDIES_PER_HOUR, BUDDIES_PER_IP_PER_HOUR, ip, now_secs()) {
        return reply(request, 429, "too many, try again later\n");
    }
    let Some(body) = read_body(&mut request, len, BODY_WITHIN) else { return give_up(request, shared) };
    let Some(lineup) = &shared.lineup else { return reply(request, 404, "not found\n") };
    match lineup.clear(account, &client.id, client.usage, &body) {
        Ok(()) => reply(request, 403, "sign in first\n"),
        Err(refused) => reply(request, refused.status(), "refused\n"),
    }
}

/// Where the site is for friend `key`: the pack list, the app feed, the
/// owner's gifts for them and the buddies come to visit (`doorbell`). A missing file is 0.
fn stamp(shared: &Shared, key: &str) -> Stamp {
    let changed = |path: PathBuf| {
        fs::metadata(path).ok().map_or(0, |m| {
            let at = m.modified().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map_or(0, |d| d.as_nanos() as u64);
            at ^ m.len().rotate_left(48)
        })
    };
    Stamp {
        catalog: changed(shared.site.join("catalog.json")),
        // A private release rings for everyone; only the owner's apps find it.
        app: changed(shared.site.join("app").join("latest.json")) ^ changed(private::dir_for_site(&shared.site).join("app").join("latest.json")).rotate_left(17),
        gifts: shared.lineup.as_ref().map_or(0, |l| l.waiting_gifts(key)),
        // With the village's number: something used or built rings for everyone.
        visits: shared.lineup.as_ref().map_or(0, |l| l.waiting_visits(key)) ^ shared.village.as_ref().map_or(0, |v| v.serial().wrapping_mul(0x9e37_79b9_7f4a_7c15)),
    }
}

mod hatch_route;
mod playtest_route;
#[cfg(test)]
mod playtest_tests;
mod village_route;

/// Keeps `Shared::waiting` right, also if the thread panics.
struct Waiting<'a>(&'a AtomicUsize);

impl Drop for Waiting<'_> {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::SeqCst);
    }
}

/// `GET /wait?had=<stamp>`: the doorbell. For friends, like `/buddies`.
/// Answers once the stamp differs from `had`, or with nothing rung after
/// `HOLD_SECS`, or at once without `had`. Returns (status, body bytes).
fn answer_wait(request: tiny_http::Request, shared: &Shared, head: bool) -> (u16, u64) {
    let key = match friend(shared, &request) {
        Ok(friend) => friend.key().to_owned(),
        Err((status, text)) => {
            let status = unprompted(bearer(&request).is_some(), status);
            let bytes = send(request, status, head, &error_headers(), Body::Text(text), shared);
            return (status, bytes);
        }
    };
    let had = request.url().split_once("?had=").and_then(|(_, w)| Stamp::parse(w));
    let mut now = stamp(shared, &key);
    let mut later = false;
    if let (Some(had), false) = (had, head) {
        if shared.waiting.fetch_add(1, Ordering::SeqCst) >= MAX_WAITING {
            later = true;
        }
        let _waiting = Waiting(&shared.waiting);
        let start = Instant::now();
        while !later && had == now && start.elapsed() < Duration::from_secs(doorbell::HOLD_SECS) && !shared.stopping.load(Ordering::SeqCst) {
            thread::sleep(LOOK_EVERY);
            now = stamp(shared, &key);
        }
    }
    let ring = had.map(|h| h.rings(&now)).unwrap_or_default();
    let answer = doorbell::Answer { stamp: now.word(), ring, later };
    let text = serde_json::to_string(&answer).unwrap_or_default();
    let headers = [("Content-Type", "application/json; charset=utf-8".to_owned()), ("Cache-Control", "no-store".to_owned())];
    let bytes = send(request, 200, head, &headers, Body::Text(&text), shared);
    (200, bytes)
}

/// The friends as the lineup and the table know them. Someone blocked by hand
/// is nobody's friend there either.
fn people(shared: &Shared, dir: &Path, access: &access::Cached) -> People {
    let mut access = access.get();
    access.ids.retain(|id| !shared.blocked.as_ref().is_some_and(|b| b.refuses(Some(id), None)));
    People::load(dir, access)
}

/// `people` for Hold'em: `None` while the accounts or the list of PCs can't
/// be read. Its table is left alone then, rather than told there is nobody.
fn holdem_people(shared: &Shared, dir: &Path, access: &access::Cached) -> Option<People> {
    let mut list = access.try_get()?;
    list.ids.retain(|id| !shared.blocked.as_ref().is_some_and(|b| b.refuses(Some(id), None)));
    People::try_load(dir, list).ok()
}

/// `GET /table?had=<rev>` and `GET /holdem?had=<rev>`: a friends' table, held
/// until it changes. For friends, like `/wait`. `watch` gets who asks (their
/// key and their PC) and the revision to wait on, and answers in JSON;
/// `most` are held at once, counted in `held`, and the rest are answered
/// straight away with `later` (`watch`'s last word). Returns (status, body
/// bytes).
fn answer_held(
    request: tiny_http::Request,
    shared: &Shared,
    head: bool,
    held: (&AtomicUsize, usize),
    watch: impl FnOnce(&str, &str, &Path, &access::Cached, &Lineup, Option<u64>, bool) -> std::result::Result<String, (u16, &'static str)>,
) -> (u16, u64) {
    let refuse = |request: tiny_http::Request, status: u16, text: &str| {
        let bytes = send(request, status, head, &error_headers(), Body::Text(text), shared);
        (status, bytes)
    };
    let (key, pc) = match friend(shared, &request) {
        Ok(friend) => (friend.key().to_owned(), friend.install_id),
        Err((status, text)) => {
            let status = unprompted(bearer(&request).is_some(), status);
            return refuse(request, status, text);
        }
    };
    let (Some(dir), Some(access), Some(lineup)) = (&shared.inbox, &shared.access, &shared.lineup) else {
        return refuse(request, 404, "not found\n");
    };
    if !lineup.readable() {
        return refuse(request, 503, "try again later\n");
    }
    let had = request.url().split_once("?had=").and_then(|(_, rev)| rev.parse().ok()).filter(|_| !head);
    let (count, most) = held;
    let holding = had.map(|_| {
        let others = count.fetch_add(1, Ordering::SeqCst);
        (Waiting(count), others)
    });
    let later = holding.as_ref().is_some_and(|(_, others)| *others >= most);
    let text = watch(&key, &pc, dir, access, lineup, had.filter(|_| !later), later);
    drop(holding);
    night_news(shared);
    let text = match text {
        Ok(text) => text,
        Err((status, text)) => return refuse(request, status, text),
    };
    let headers = [("Content-Type", "application/json; charset=utf-8".to_owned()), ("Cache-Control", "no-store".to_owned())];
    let bytes = send(request, 200, head, &headers, Body::Text(&text), shared);
    (200, bytes)
}

fn answer_table(request: tiny_http::Request, shared: &Shared, head: bool) -> (u16, u64) {
    answer_held(request, shared, head, (&shared.watching, MAX_HELD), |key, pc, dir, access, lineup, had, later| {
        let friends = lineup.table_friends(&people(shared, dir, access));
        let table = shared.table.as_ref().ok_or((404, "not found\n"))?;
        if !table.readable() {
            return Err((503, "try again later\n"));
        }
        let mut answer = table.watch(key, pc, friends, had, &shared.stopping);
        answer.later = later;
        Ok(serde_json::to_string(&answer).unwrap_or_default())
    })
}

fn answer_holdem(request: tiny_http::Request, shared: &Shared, head: bool) -> (u16, u64) {
    const LATER: (u16, &str) = (503, "try again later\n");
    if let (Some(dir), Some(access)) = (&shared.inbox, &shared.access) {
        if holdem_people(shared, dir, access).is_none() {
            let bytes = send(request, LATER.0, head, &error_headers(), Body::Text(LATER.1), shared);
            return (LATER.0, bytes);
        }
    }
    answer_held(request, shared, head, (&shared.holdem_watching, banada_core::holdem::MAX_HELD), |key, pc, dir, access, lineup, had, later| {
        // The lineup's lock is let go before the table's is taken.
        let friends = lineup.holdem_friends(&holdem_people(shared, dir, access).ok_or(LATER)?);
        let holdem = shared.holdem.as_ref().ok_or((404, "not found\n"))?;
        let mut answer = holdem.watch(key, pc, friends, had, &shared.stopping).ok_or(LATER)?;
        answer.later = later;
        Ok(serde_json::to_string(&answer).unwrap_or_default())
    })
}

/// `GET /room?had=<rev>`: the other games' rooms.
fn answer_room(request: tiny_http::Request, shared: &Shared, head: bool) -> (u16, u64) {
    const LATER: (u16, &str) = (503, "try again later\n");
    answer_held(request, shared, head, (&shared.room_watching, banada_core::rooms::MAX_HELD), |key, pc, dir, access, lineup, had, later| {
        let friends = lineup.holdem_friends(&holdem_people(shared, dir, access).ok_or(LATER)?);
        let rooms = shared.rooms.as_ref().ok_or((404, "not found\n"))?;
        if !rooms.readable() {
            return Err(LATER);
        }
        let mut answer = rooms.watch(key, pc, friends, had, &shared.stopping);
        answer.later = later;
        Ok(serde_json::to_string(&answer).unwrap_or_default())
    })
}

/// Tell Game Night what the two older tables finished.
fn night_news(shared: &Shared) {
    // What the tables finished waits there while the book can't be read.
    let Some(rooms) = shared.rooms.as_ref().filter(|r| r.readable()) else { return };
    let finished = shared.holdem.as_ref().map(holdem::Live::take_finished).unwrap_or_default();
    let rounds = shared.table.as_ref().map(table::Live::take_scored).unwrap_or_default();
    rooms.heard(finished, rounds);
    let posts = rooms.take_posts();
    if posts.is_empty() {
        return;
    }
    let (Some(dir), Some(access), Some(lineup)) = (&shared.inbox, &shared.access, &shared.lineup) else { return };
    let names = lineup.night_names(&people(shared, dir, access));
    let told = rooms.clone();
    if hushed(&shared.site, shared.owner.as_ref()) {
        return;
    }
    crate::discord::night(dir, posts, names, move |at, message| told.announced(at, message));
}

/// Count a post from `ip` (an IPv6 address with all of its /64); false when
/// that was too many this hour.
fn within_limits(counter: &Mutex<Posts>, per_hour: u32, per_ip: u32, ip: String, now: u64) -> bool {
    let ip = block::address_key(&ip).unwrap_or(ip);
    let mut posts = lock(counter);
    if posts.0 != now / 3600 {
        *posts = (now / 3600, 0, HashMap::new());
    }
    let from_ip = posts.2.get(&ip).copied().unwrap_or(0);
    if posts.1 >= per_hour || from_ip >= per_ip {
        return false;
    }
    posts.1 += 1;
    posts.2.insert(ip, from_ip + 1);
    true
}

/// Take one post of `ip`'s back out of this hour's count.
fn not_counted(counter: &Mutex<Posts>, ip: &str, now: u64) {
    let ip = block::address_key(ip).unwrap_or_else(|| ip.to_owned());
    let mut posts = lock(counter);
    if posts.0 != now / 3600 {
        return;
    }
    if let Some(n) = posts.2.get_mut(&ip).filter(|n| **n > 0) {
        *n -= 1;
        posts.1 = posts.1.saturating_sub(1);
    }
}

/// `POST /auth/discord` and `/auth/signout`. Returns (status, body bytes).
fn answer_auth(mut request: tiny_http::Request, shared: &Shared) -> (u16, u64) {
    use crate::discord_login::{self, LoginError};
    let reply = |request: tiny_http::Request, status: u16, text: &str| {
        let bytes = send(request, status, false, &error_headers(), Body::Text(text), shared);
        (status, bytes)
    };
    let signing_in = match request.url() {
        "/auth/discord" => true,
        "/auth/signout" => false,
        _ => return reply(request, 404, "not found\n"),
    };
    let (Some(dir), Some(lineup)) = (&shared.inbox, &shared.lineup) else { return reply(request, 404, "not found\n") };
    // Signing in without the buddy kept here would look like having none.
    if !lineup.readable() {
        return reply(request, 503, "try again later\n");
    }
    let len = match request.body_length() {
        Some(n) if n <= banada_core::account::MAX_AUTH_BYTES => n,
        _ => return reply(request, 413, "too large\n"),
    };
    let now = now_secs();
    let ip = origin(&request).ip.unwrap_or_default();
    if !within_limits(&shared.auth_posts, AUTH_PER_HOUR, AUTH_PER_IP_PER_HOUR, ip, now) {
        return reply(request, 429, "too many, try again later\n");
    }
    if !signing_in {
        let done = bearer(&request).map_or(Ok(()), |token| accounts::sign_out(dir, &token));
        return if done.is_ok() { reply(request, 200, "ok\n") } else { reply(request, 503, "try again later\n") };
    }
    let Some(client) = client_info(&request) else { return reply(request, 400, "bad request\n") };
    let Some(body) = read_body(&mut request, len, BODY_WITHIN) else { return give_up(request, shared) };
    let Ok(ask) = serde_json::from_slice::<banada_core::account::SignIn>(&body) else { return reply(request, 400, "bad request\n") };
    let settings = accounts::SignInSettings::load(dir.parent().unwrap_or(dir));
    if !settings.is_set_up() {
        return reply(request, 501, "signing in isn't set up\n");
    }
    let profile = match discord_login::profile(&shared.discord_api, &settings.client_secret, &ask) {
        Ok(profile) => profile,
        Err(LoginError::Code) => return reply(request, 400, "discord refused the code\n"),
        // The owner's to fix: Health's "Check" says so too.
        Err(LoginError::Secret) => return reply(request, 501, "signing in isn't set up\n"),
        Err(LoginError::Discord(_)) => return reply(request, 502, "discord doesn't answer\n"),
    };
    let holding = bearer(&request);
    let heard = ask_bot(dir, &profile.id);
    let token = match accounts::sign_in(dir, &client.id, &profile, heard.as_ref(), holding.as_deref(), now) {
        Ok(token) => token,
        Err(accounts::NoEntry::Blocked) => return reply(request, 403, "not allowed\n"),
        Err(accounts::NoEntry::OtherAccount) => return reply(request, 409, "somebody else is signed in on this PC\n"),
        Err(accounts::NoEntry::File(_)) => return reply(request, 503, "try again later\n"),
    };
    // The PC's own buddy moves in with the account's, once that is approved
    // (if that comes later, `friend` does it).
    if accounts::Accounts::read(dir).ok().and_then(|all| all.accounts.get(&profile.id).map(|a| a.approved)) == Some(true) {
        move_buddy_in(dir, shared.village.as_ref(), lineup, &client.id, &profile.id);
    }
    let me = accounts::Accounts::read(dir).ok().and_then(|all| {
        let mut me = all.me(&profile.id, lineup.keep_of(&profile.id))?;
        crate::mc_friends::fill(dir.parent().unwrap_or(dir), &all, &profile.id, &mut me);
        Some(me)
    });
    let Some(me) = me else { return reply(request, 503, "try again later\n") };
    let answer = serde_json::to_string(&banada_core::account::SignedIn { token, me }).unwrap_or_default();
    let headers = [("Content-Type", "application/json; charset=utf-8".to_owned()), ("Cache-Control", "no-store".to_owned())];
    let bytes = send(request, 200, false, &headers, Body::Text(&answer), shared);
    (200, bytes)
}

/// `POST /voice` ("Play in voice"): a signed-in friend's song, passed to the
/// bot as theirs. Nothing of it is logged or kept.
fn answer_voice(mut request: tiny_http::Request, shared: &Shared) -> (u16, u64) {
    let reply = |request: tiny_http::Request, status: u16, text: &str| {
        let bytes = send(request, status, false, &error_headers(), Body::Text(text), shared);
        (status, bytes)
    };
    let Some(dir) = &shared.inbox else { return reply(request, 404, "not found\n") };
    let workspace = dir.parent().unwrap_or(dir);
    let len = match request.body_length() {
        Some(n) if n <= MAX_PLAY_BYTES => n,
        _ => return reply(request, 413, "too large\n"),
    };
    // Only a session says who they are, and so whose voice channel it is.
    if bearer(&request).is_none() {
        return reply(request, 401, "sign in first\n");
    }
    let account = match friend(shared, &request) {
        Ok(accounts::Friend { account: Some(account), .. }) => account,
        Ok(_) => return reply(request, 401, "sign in first\n"),
        Err((status, text)) => return reply(request, status, text),
    };
    let ip = origin(&request).ip.unwrap_or_default();
    let allowed = within_limits(&shared.voice_posts, PLAYS_PER_HOUR, PLAYS_PER_IP_PER_HOUR, ip, now_secs()) && {
        let mut plays = lock(&shared.voice_plays);
        let theirs = plays.entry(account.clone()).or_default();
        theirs.retain(|at| at.elapsed() < Duration::from_secs(60));
        let allowed = theirs.len() < PLAYS_PER_FRIEND_PER_MINUTE;
        if allowed {
            theirs.push(Instant::now());
        }
        allowed
    };
    if !allowed {
        return reply(request, 429, "too many, try again later\n");
    }
    let bot = crate::discord::load(workspace);
    if !bot.is_set_up() {
        return reply(request, 404, "not found\n");
    }
    let Some(body) = read_body(&mut request, len, BODY_WITHIN) else { return give_up(request, shared) };
    let Some(song) = serde_json::from_slice::<VoicePlay>(&body).ok().and_then(|song| song.cleaned()) else {
        return reply(request, 400, "bad request\n");
    };
    // What they listen to is passed on and forgotten: not logged, not kept.
    let Ok(answer) = bot.play(&account, &song) else { return reply(request, 502, "the bot doesn't answer\n") };
    let answer = serde_json::to_string(&answer).unwrap_or_default();
    let headers = [("Content-Type", "application/json; charset=utf-8".to_owned()), ("Cache-Control", "no-store".to_owned())];
    let bytes = send(request, 200, false, &headers, Body::Text(&answer), shared);
    (200, bytes)
}

/// `POST /account/minecraft`, `{"name": "Steve"}` or `{"name": null}`: a
/// signed-in friend links their Minecraft account. Returns (status, body bytes).
fn answer_minecraft(mut request: tiny_http::Request, shared: &Shared) -> (u16, u64) {
    use crate::mojang::{self, LookupError};
    let reply = |request: tiny_http::Request, status: u16, text: &str| {
        let bytes = send(request, status, false, &error_headers(), Body::Text(text), shared);
        (status, bytes)
    };
    let Some(dir) = &shared.inbox else { return reply(request, 404, "not found\n") };
    let workspace = dir.parent().unwrap_or(dir);
    let len = match request.body_length() {
        Some(n) if n <= MAX_NAME_BYTES => n,
        _ => return reply(request, 413, "too large\n"),
    };
    // Only a session says who they are: an approved PC alone never counts.
    if bearer(&request).is_none() {
        return reply(request, 401, "sign in first\n");
    }
    let account = match friend(shared, &request) {
        Ok(accounts::Friend { account: Some(account), .. }) => account,
        Ok(_) => return reply(request, 401, "sign in first\n"),
        Err((status, text)) => return reply(request, status, text),
    };
    // Counted only now, so strangers can't use up the friends' hour.
    let now = now_secs();
    let ip = origin(&request).ip.unwrap_or_default();
    if !within_limits(&shared.name_posts, NAMES_PER_HOUR, NAMES_PER_IP_PER_HOUR, ip, now) {
        return reply(request, 429, "too many, try again later\n");
    }
    let settings = crate::mc_friends::McSettings::load(workspace);
    if !settings.on || settings.server.is_none() {
        return reply(request, 404, "not found\n");
    }
    let Some(body) = read_body(&mut request, len, BODY_WITHIN) else { return give_up(request, shared) };
    let name = match serde_json::from_slice::<serde_json::Value>(&body) {
        Ok(v) if v["name"].is_null() && v.get("name").is_some() => None,
        Ok(v) => match v["name"].as_str().map(str::trim).filter(|n| mccp_core::mcplayers::valid_name(n)) {
            Some(name) => Some(name.to_owned()),
            None => return reply(request, 400, "not a minecraft name\n"),
        },
        Err(_) => return reply(request, 400, "bad request\n"),
    };
    let spelled = match name {
        None => match accounts::clear_minecraft(dir, &account) {
            Ok(()) => None,
            Err(_) => return reply(request, 503, "try again later\n"),
        },
        Some(name) => {
            let allowed = {
                let mut lookups = lock(&shared.lookups);
                let theirs = lookups.entry(account.clone()).or_default();
                theirs.retain(|at| at.elapsed() < Duration::from_secs(3600));
                let allowed = theirs.len() < LOOKUPS_PER_HOUR;
                if allowed {
                    theirs.push(Instant::now());
                }
                allowed
            };
            if !allowed {
                return reply(request, 429, "too many, try again later\n");
            }
            let player = match mojang::player(&shared.mojang_api, &name) {
                Ok(player) => player,
                Err(LookupError::Nobody) => return reply(request, 422, "no such account\n"),
                Err(LookupError::Trouble) => return reply(request, 502, "mojang doesn't answer\n"),
            };
            match accounts::set_minecraft(dir, &account, &player.uuid, &player.name, now) {
                Ok(Ok(new)) => {
                    if new {
                        crate::discord::alert_minecraft(dir, &account, &player.name);
                    }
                    Some(player.name)
                }
                Ok(Err(accounts::NotLinked::Taken)) => return reply(request, 409, "somebody else's\n"),
                Ok(Err(accounts::NotLinked::TooOften)) => return reply(request, 429, "changed too often\n"),
                Err(_) => return reply(request, 503, "try again later\n"),
            }
        }
    };
    let _ = crate::mc_friends::export(workspace);
    let answer = serde_json::json!({ "name": spelled }).to_string();
    let headers = [("Content-Type", "application/json; charset=utf-8".to_owned()), ("Cache-Control", "no-store".to_owned())];
    let bytes = send(request, 200, false, &headers, Body::Text(&answer), shared);
    (200, bytes)
}

/// `POST /upload/...` ("Send files"). Returns (status, body bytes).
fn answer_upload(mut request: tiny_http::Request, shared: &Shared) -> (u16, u64) {
    let reply = |request: tiny_http::Request, status: u16, text: &str| {
        let bytes = send(request, status, false, &error_headers(), Body::Text(text), shared);
        (status, bytes)
    };
    let ask = request.url().split(['?', '#']).next().and_then(uploads::Ask::from_path);
    let (Some(ask), Some(receiver), Some(dir)) = (ask, &shared.uploads, &shared.inbox) else {
        return reply(request, 404, "not found\n");
    };
    // Like `/help`: only friends, even while access control is off.
    let id = match friend(shared, &request) {
        Ok(friend) => friend.install_id,
        Err((status, text)) => return reply(request, status, text),
    };
    let len = match request.body_length() {
        Some(n) if n <= ask.max_bytes() => n,
        _ => return reply(request, 413, "too large\n"),
    };
    let Some(_counted) = Uploading::begin(shared, &id) else {
        return reply(request, 503, "busy, try again in a moment\n");
    };
    // Cut off on the way: nothing of the piece is kept.
    let Some(body) = read_body(&mut request, len, PIECE_WITHIN) else { return give_up(request, shared) };
    let now = now_secs();
    match receiver.accept(&ask, &id, &body, now) {
        Ok(at) => {
            if matches!(ask, uploads::Ask::Done(_)) && receiver.worth_telling(&id, now) {
                crate::discord::alert_files(dir, &id);
            }
            reply(request, 200, &serde_json::to_string(&at).unwrap_or_default())
        }
        Err(refusal) => reply(request, refusal.status(), refusal.word()),
    }
}

/// `POST /help/history`: the asking friend's own past help sessions, newest
/// first. A signed-in one gets those of all their PCs. The body is ignored.
/// Returns (status, body bytes).
fn answer_history(request: tiny_http::Request, shared: &Shared) -> (u16, u64) {
    let reply = |request: tiny_http::Request, status: u16, text: &str| {
        let bytes = send(request, status, false, &error_headers(), Body::Text(text), shared);
        (status, bytes)
    };
    if request.body_length().is_none_or(|n| n > crate::help::MAX_BYTES) {
        return reply(request, 413, "too large\n");
    }
    let friend = match friend(shared, &request) {
        Ok(friend) => friend,
        Err((status, text)) => {
            let status = unprompted(bearer(&request).is_some(), status);
            return reply(request, status, text);
        }
    };
    let Some(dir) = &shared.inbox else { return reply(request, 404, "not found\n") };
    let ip = origin(&request).ip.unwrap_or_default();
    if !within_limits(&shared.history_posts, HISTORY_PER_HOUR, HISTORY_PER_IP_PER_HOUR, ip, now_secs()) {
        return reply(request, 429, "too many, try again later\n");
    }
    // Only a session proves who they are; an approved PC alone sees only
    // what happened on it.
    let signed_in = bearer(&request).is_some();
    let mut installs = vec![friend.install_id.clone()];
    if let (true, Some(account)) = (signed_in, &friend.account) {
        let Ok(all) = accounts::Accounts::read(dir) else { return reply(request, 503, "try again later\n") };
        installs.extend(all.accounts.get(account).into_iter().flat_map(|a| a.devices.iter().cloned()));
    }
    let Ok(sessions) = crate::help_history::of_friend(dir, &installs, friend.account.as_deref(), signed_in) else {
        return reply(request, 503, "try again later\n");
    };
    let answer = serde_json::to_string(&banada_core::remote_help::HelpHistory { sessions }).unwrap_or_default();
    let headers = [("Content-Type", "application/json; charset=utf-8".to_owned()), ("Cache-Control", "no-store".to_owned())];
    let bytes = send(request, 200, false, &headers, Body::Text(&answer), shared);
    (200, bytes)
}

/// `POST /event`, `/report`, `/help`, `/buddies`, `/visit`, `/hands`, `/table` or `/holdem` into the inbox. Returns (status, body bytes).
fn answer_post(mut request: tiny_http::Request, shared: &Shared) -> (u16, u64) {
    use crate::inbox::Post;
    let reply = |request: tiny_http::Request, status: u16, text: &str| {
        let bytes = send(request, status, false, &error_headers(), Body::Text(text), shared);
        (status, bytes)
    };
    let post = match request.url().split(['?', '#']).next() {
        Some("/event") => Post::Event,
        Some("/report") => Post::Report,
        Some("/help") => Post::Help,
        Some("/buddies") => Post::Buddies,
        Some("/visit") => Post::Visit,
        Some("/hands") => Post::Hands,
        Some("/diag") => Post::Diag,
        Some("/table") => Post::Table,
        Some("/holdem") => Post::Holdem,
        Some("/room") => Post::Room,
        Some("/talk") => Post::Talk,
        _ => return reply(request, 404, "not found\n"),
    };
    // The length must be given, and small, before anything is read.
    let len = match request.body_length() {
        Some(n) if n <= post.max_bytes() => n,
        _ => return reply(request, 413, "too large\n"),
    };
    if post == Post::Buddies {
        if let Some((account, client)) = signed_out_owner(shared, &request) {
            return clear_shares(request, shared, &account, &client, len);
        }
    }
    let client = client_info(&request);
    // An outcome is usage from an app that should be getting packs; a report
    // may come from a PC that isn't approved yet (asking to be let in). Help
    // and the lineup are for friends even while access control is off: a
    // stranger must not reach the owner's screen, or see the friends' names.
    // Checked before counting, so refused posts don't use up the hour.
    let (mut key, mut pc) = (String::new(), String::new());
    // Before who asks is looked up: a list that can't be read must not read
    // as "not approved" here.
    if let (Post::Holdem | Post::Room | Post::Talk, Some(dir), Some(access)) = (post, &shared.inbox, &shared.access) {
        if holdem_people(shared, dir, access).is_none() {
            return reply(request, 503, "try again later\n");
        }
    }
    // Whose log: a friend's (approved or signed in, also with access control
    // off) or a stranger's.
    let mut let_in = false;
    match post {
        Post::Report => {}
        // A PC that can't get in yet is one to hear from, but only a real one.
        Post::Diag => {
            let Some(id) = client.as_ref().map(|c| c.id.as_str()) else { return reply(request, 403, "not approved\n") };
            let_in = shared.access.as_ref().is_some_and(|a| a.get().is_approved(id)) || friend(shared, &request).is_ok();
        }
        Post::Event if allowed(shared, client.as_ref()) => {}
        Post::Event => return reply(request, 403, "not approved\n"),
        Post::Help | Post::Buddies | Post::Visit | Post::Hands | Post::Table | Post::Holdem | Post::Room | Post::Talk => match friend(shared, &request) {
            Ok(friend) => (key, pc) = (friend.key().to_owned(), friend.install_id),
            Err((status, text)) => {
                let status = if post == Post::Buddies { unprompted(bearer(&request).is_some(), status) } else { status };
                return reply(request, status, text);
            }
        },
    }
    let now = now_secs();
    let ip = origin(&request).ip.unwrap_or_default();
    {
        let (counter, per_hour, per_ip) = match post {
            Post::Help => (&shared.help_posts, HELP_PER_HOUR, HELP_PER_IP_PER_HOUR),
            Post::Buddies => (&shared.buddy_posts, BUDDIES_PER_HOUR, BUDDIES_PER_IP_PER_HOUR),
            Post::Visit => (&shared.visit_posts, VISITS_PER_HOUR, VISITS_PER_IP_PER_HOUR),
            Post::Hands => (&shared.hands_posts, HANDS_PER_HOUR, HANDS_PER_IP_PER_HOUR),
            Post::Diag if let_in => (&shared.diag_posts, DIAG_PER_HOUR, DIAG_PER_IP_PER_HOUR),
            Post::Diag => (&shared.stranger_diag_posts, STRANGER_DIAG_PER_HOUR, STRANGER_DIAG_PER_IP_PER_HOUR),
            Post::Table => (&shared.table_posts, TABLE_PER_HOUR, TABLE_PER_IP_PER_HOUR),
            Post::Holdem => (&shared.holdem_posts, HOLDEM_PER_HOUR, HOLDEM_PER_IP_PER_HOUR),
            // The board is looked at from the rooms' pages: one allowance.
            Post::Room | Post::Talk => (&shared.room_posts, ROOM_PER_HOUR, ROOM_PER_IP_PER_HOUR),
            Post::Event | Post::Report => (&shared.posts, POSTS_PER_HOUR, POSTS_PER_IP_PER_HOUR),
        };
        if !within_limits(counter, per_hour, per_ip, ip, now) {
            return reply(request, 429, "too many, try again later\n");
        }
    }
    let Some(body) = read_body(&mut request, len, BODY_WITHIN) else { return give_up(request, shared) };
    let Some(dir) = &shared.inbox else { return reply(request, 405, "method not allowed\n") };
    if post == Post::Diag {
        return match crate::diag::accept(dir, client.as_ref(), let_in, &body) {
            Ok(answer) => {
                let headers = [("Content-Type", "application/json; charset=utf-8".to_owned()), ("Cache-Control", "no-store".to_owned())];
                let bytes = send(request, 200, false, &headers, Body::Text(&answer), shared);
                (200, bytes)
            }
            Err(refused) => reply(request, refused.status(), "refused\n"),
        };
    }
    if let (Post::Buddies | Post::Visit | Post::Hands | Post::Table | Post::Holdem | Post::Room | Post::Talk, Some(client), Some(lineup), Some(access)) = (post, &client, &shared.lineup, &shared.access) {
        let people = match post {
            Post::Holdem | Post::Room | Post::Talk => match holdem_people(shared, dir, access) {
                Some(people) => people,
                None => return reply(request, 503, "try again later\n"),
            },
            _ => people(shared, dir, access),
        };
        // Nothing is answered from a file that can't be read: it would be
        // taken for empty.
        let unread = !lineup.readable()
            || (post == Post::Table && shared.table.as_ref().is_some_and(|t| !t.readable()))
            || (matches!(post, Post::Room | Post::Talk) && shared.rooms.as_ref().is_some_and(|r| !r.readable()));
        if unread {
            return reply(request, 503, "try again later\n");
        }
        if let (Post::Buddies, Some(table)) = (post, &shared.table) {
            lineup.set_at_table(table.sitting());
        }
        if let (Post::Buddies, Some(holdem)) = (post, &shared.holdem) {
            let (sitting, tusk) = holdem.lineup();
            lineup.set_holdem(sitting, tusk);
        }
        if let (Post::Buddies, Some(rooms)) = (post, &shared.rooms) {
            lineup.set_night_crown(rooms.crown());
            lineup.set_talk(rooms.talk_view());
        }
        let answered = match post {
            Post::Visit => lineup.visit(&key, &body, &people, now),
            Post::Hands => lineup.hands(&key, &body, &people, now),
            Post::Table => table_post(shared, lineup, &key, &pc, &body, &people),
            Post::Holdem => holdem_post(shared, lineup, &key, &pc, &body, &people),
            Post::Room => room_post(shared, lineup, &key, &pc, &body, &people),
            Post::Talk => crate::talk::post(shared.rooms.as_deref(), lineup, &key, &pc, &body, &people, now),
            _ => lineup.post(&key, &pc, client.usage, &body, &people, now).inspect(|_| {
                crate::discord::faces(dir, lineup, &people);
                if !hushed(&shared.site, shared.owner.as_ref()) {
                    crate::discord::welcome(dir, lineup, &key, &people, now)
                }
            }),
        };
        night_news(shared);
        return match answered {
            Ok(answer) => {
                let answer = if post == Post::Buddies { village_route::add(shared, &key, &people, now, answer) } else { answer };
                let headers = [("Content-Type", "application/json; charset=utf-8".to_owned()), ("Cache-Control", "no-store".to_owned())];
                let bytes = send(request, 200, false, &headers, Body::Text(&answer), shared);
                (200, bytes)
            }
            Err(refused) => reply(request, refused.status(), "refused\n"),
        };
    }
    match inbox::accept(dir, post, client.as_ref(), &body, now) {
        Ok(()) => {
            // A report or a failed install: tell the owner on Discord (if set up).
            crate::discord::alert_after_post(dir, post, &body, client.as_ref().map(|c| c.id.as_str()));
            reply(request, 200, "ok\n")
        }
        Err(refused) => reply(request, refused.status(), "refused\n"),
    }
}

/// `POST /table`: what `key` asks of the friends' table, and how it then stands.
fn table_post(shared: &Shared, lineup: &Lineup, key: &str, pc: &str, body: &[u8], people: &People) -> std::result::Result<String, inbox::Refused> {
    let ask = banada_core::table::parse_ask(body).ok_or(inbox::Refused::Bad)?;
    let table = shared.table.as_ref().ok_or(inbox::Refused::Bad)?;
    let answer = table.ask(key, pc, lineup.table_friends(people), ask);
    serde_json::to_string(&answer).map_err(|_| inbox::Refused::Bad)
}

/// `POST /holdem`: what `key` asks of Hold'em's table, and how it then stands.
fn holdem_post(shared: &Shared, lineup: &Lineup, key: &str, pc: &str, body: &[u8], people: &People) -> std::result::Result<String, inbox::Refused> {
    let ask = banada_core::holdem::parse_ask(body).ok_or(inbox::Refused::Bad)?;
    let holdem = shared.holdem.as_ref().ok_or(inbox::Refused::Bad)?;
    let friends = lineup.holdem_friends(people);
    let answer = holdem.ask(key, pc, friends, ask).ok_or(inbox::Refused::Full)?;
    serde_json::to_string(&answer).map_err(|_| inbox::Refused::Bad)
}

/// `POST /room`: what `key` asks of the shared table, and how it then stands.
fn room_post(shared: &Shared, lineup: &Lineup, key: &str, pc: &str, body: &[u8], people: &People) -> std::result::Result<String, inbox::Refused> {
    let ask = banada_core::rooms::parse_ask(body).ok_or(inbox::Refused::Bad)?;
    let rooms = shared.rooms.as_ref().ok_or(inbox::Refused::Bad)?;
    let friends = lineup.holdem_friends(people);
    serde_json::to_string(&rooms.ask(key, pc, friends, ask)).map_err(|_| inbox::Refused::Bad)
}

/// Work out and send the answer to one request. Returns (status, body bytes).
fn answer(request: tiny_http::Request, shared: &Shared) -> (u16, u64) {
    // Before anything else, so a block covers every URL and every post.
    if is_blocked(shared, &request) {
        // A guest hears what a wrong code hears.
        if playtest_route::is_guest_route(request.url()) {
            return playtest_route::blocked(request, shared);
        }
        let head = *request.method() == Method::Head;
        let bytes = send(request, 403, head, &error_headers(), Body::Text("not allowed\n"), shared);
        return (403, bytes);
    }
    // Closed for work: everyone but the owner's PCs.
    if shut_out(shared, &request) && !open_while_closed(request.method(), request.url()) {
        let head = *request.method() == Method::Head;
        let bytes = send(request, 503, head, &error_headers(), Body::Text("closed for now\n"), shared);
        return (503, bytes);
    }
    let head = match request.method() {
        Method::Get => false,
        Method::Head => true,
        Method::Post if shared.inbox.is_some() && request.url().starts_with("/upload/") => return answer_upload(request, shared),
        Method::Post if shared.inbox.is_some() && request.url().starts_with("/playtest/") => return playtest_route::post(request, shared),
        Method::Post if shared.inbox.is_some() && request.url().starts_with("/auth/") => return answer_auth(request, shared),
        Method::Post if shared.inbox.is_some() && request.url() == "/help/history" => return answer_history(request, shared),
        Method::Post if shared.inbox.is_some() && request.url() == "/village" => return village_route::answer(request, shared),
        Method::Post if shared.inbox.is_some() && request.url() == "/hatch" => return hatch_route::answer(request, shared),
        Method::Post if shared.inbox.is_some() && request.url() == "/account/minecraft" => return answer_minecraft(request, shared),
        Method::Post if shared.inbox.is_some() && request.url() == "/voice" => return answer_voice(request, shared),
        Method::Post if shared.inbox.is_some() => return answer_post(request, shared),
        _ => {
            let mut headers = error_headers();
            headers.push(("Allow", "GET, HEAD".into()));
            let bytes = send(request, 405, false, &headers, Body::Text("method not allowed\n"), shared);
            return (405, bytes);
        }
    };
    // What the app says while the site is closed to it.
    if request.url() == "/status" {
        let owner = shared.owner.as_ref().map(private::Cached::get).unwrap_or_default();
        let closed = shut_out(shared, &request);
        let text = serde_json::json!({ "closed": closed, "message": if closed { owner.closed_message() } else { "" } }).to_string();
        let headers = [("Content-Type", "application/json; charset=utf-8".to_owned()), ("Cache-Control", "no-store".to_owned())];
        let bytes = send(request, 200, head, &headers, Body::Text(&text), shared);
        return (200, bytes);
    }
    // Is there a way to sign in at all? The apps show nothing of it before.
    if let (Some(dir), "/auth/discord") = (&shared.inbox, request.url()) {
        let ready = accounts::SignInSettings::load(dir.parent().unwrap_or(dir)).is_set_up();
        let text = serde_json::json!({ "signin": ready }).to_string();
        let headers = [("Content-Type", "application/json; charset=utf-8".to_owned()), ("Cache-Control", "no-store".to_owned())];
        let bytes = send(request, 200, head, &headers, Body::Text(&text), shared);
        return (200, bytes);
    }
    if playtest_route::is_setup(request.url()) {
        return playtest_route::setup(request, shared);
    }
    if request.url() == "/wait" || request.url().starts_with("/wait?") {
        return answer_wait(request, shared, head);
    }
    if shared.inbox.is_some() && (request.url() == "/table" || request.url().starts_with("/table?")) {
        return answer_table(request, shared, head);
    }
    if shared.inbox.is_some() && (request.url() == "/holdem" || request.url().starts_with("/holdem?")) {
        return answer_holdem(request, shared, head);
    }
    if shared.inbox.is_some() && (request.url() == "/room" || request.url().starts_with("/room?")) {
        return answer_room(request, shared, head);
    }
    let mut target = route(request.url());
    // Never to everyone: without access control there is no music pack and no
    // stall. One look at the list for both questions, so it can't change in
    // between.
    let private_things = target.as_ref().is_some_and(Target::friends_only);
    let list = shared.access.as_ref().filter(|_| private_things).map(|a| a.get());
    if private_things && !list.as_ref().is_some_and(|a| a.on) {
        target = None;
    }
    let client = client_info(&request);
    let let_in = match &list {
        Some(list) => list.allows(client.as_ref().map(|c| c.id.as_str())),
        None => allowed(shared, client.as_ref()),
    };
    if target.as_ref().is_some_and(Target::needs_approval) && !let_in {
        let text = "this PC isn't approved to get packs; ask the owner to approve it\n";
        let bytes = send(request, 403, head, &error_headers(), Body::Text(text), shared);
        return (403, bytes);
    }
    // The owner's PCs get a private release where there is one.
    let owners = shared.owner.as_ref().is_some_and(|o| o.get().is_owner(client.as_ref().map(|c| c.id.as_str())));
    let mut private_file = false;
    let found = target.and_then(|t| {
        if owners {
            if let Some(f) = open_private(&shared.site, &t) {
                private_file = true;
                return Some((t, f));
            }
        }
        open_target(&shared.site, &t).map(|f| (t, f))
    });
    let Some((target, (file, size))) = found else {
        let bytes = send(request, 404, head, &error_headers(), Body::Text("not found\n"), shared);
        return (404, bytes);
    };

    let (content_type, cache) = match target {
        Target::List(_) | Target::Manifest(_) => ("application/json; charset=utf-8", "no-cache"),
        // Must change together with the file they sign.
        Target::CatalogSig | Target::ManifestSig(_) => ("text/plain; charset=utf-8", "no-cache"),
        // Named by their hash, so a blob's contents never change. `private`:
        // with access control on, a shared cache (Cloudflare) must not hand
        // a copy to someone the server would refuse.
        Target::Blob(_) => ("application/octet-stream", "private, max-age=31536000, immutable"),
        // Must never be cached: it's how clients learn about a new version.
        Target::AppFeed(_) => ("application/octet-stream", "no-cache"),
        // A version's files are never changed once released.
        Target::AppFile(_) => ("application/octet-stream", "public, max-age=31536000, immutable"),
        // Friends only: no cache on the way may keep it for someone else.
        Target::Music(_) | Target::MusicFile(_) | Target::Stall(_) | Target::StallFile(_) => ("application/octet-stream", "private, no-store"),
    };
    // Cloudflare caches .exe and .zip by itself: a private build kept there
    // would be handed to anyone who guesses its name.
    let cache = if private_file { "private, no-store" } else { cache };
    let mut headers: Vec<(&str, String)> = vec![
        ("Content-Type", content_type.into()),
        ("Cache-Control", cache.into()),
        ("Accept-Ranges", "bytes".into()),
    ];
    let range = request
        .headers()
        .iter()
        .find(|h| h.field.equiv("Range"))
        .map_or(Range::Full, |h| parse_range(h.value.as_str(), size));
    let (status, start, len) = match range {
        Range::Full => (200, 0, size),
        Range::Part(first, last) => {
            headers.push(("Content-Range", format!("bytes {first}-{last}/{size}")));
            (206, first, last - first + 1)
        }
        Range::Unsatisfiable => {
            let mut headers = error_headers();
            headers.push(("Content-Range", format!("bytes */{size}")));
            let bytes = send(request, 416, head, &headers, Body::Text("range not satisfiable\n"), shared);
            return (416, bytes);
        }
    };
    let bytes = send(request, status, head, &headers, Body::File { file, start, len }, shared);
    (status, bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accounts_that_cant_be_read_are_not_nobody_to_holdem() {
        let dir = std::env::temp_dir().join(format!("banada-holdem-people-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("accounts.json"), "{ nonsense").unwrap();
        assert!(People::try_load(&dir, Default::default()).is_err());
        std::fs::remove_file(dir.join("accounts.json")).unwrap();
        assert!(People::try_load(&dir, Default::default()).is_ok());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_buddy_moving_in_takes_its_village_things_along() {
        const PC: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
        let dir = std::env::temp_dir().join(format!("banada-move-village-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("village.json");
        std::fs::write(&file, format!(r#"{{"pots":{{"bell":{{"in":50,"who":["{PC}"]}}}},"receipts":[]}}"#)).unwrap();
        let village = crate::village::Village::open(&dir);
        move_buddy_in(&dir, Some(&village), &Lineup::open(&dir), PC, "1000001");
        let kept = std::fs::read_to_string(&file).unwrap();
        assert!(kept.contains("1000001") && !kept.contains(PC), "{kept}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    const HASH: &str = "ab0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcd";

    #[test]
    fn routes_only_the_three_shapes() {
        assert_eq!(route("/catalog.json"), Some(Target::List("catalog.json")));
        assert_eq!(route("/catalog.json?x=1"), Some(Target::List("catalog.json")));
        assert_eq!(route("/catalog%2Ejson"), Some(Target::List("catalog.json")));
        assert_eq!(route("/games.json"), Some(Target::List("games.json")));
        assert_eq!(route("/catalog.json.sig"), Some(Target::CatalogSig));
        assert_eq!(route("/manifests/a-b_1.json.sig"), Some(Target::ManifestSig("a-b_1".into())));
        assert_eq!(route("/manifests/con.json.sig"), None);
        assert_eq!(route("/manifests/..%5Cx.json.sig"), None);
        assert_eq!(route("/games.json.sig"), None);
        assert_eq!(route("/manifests/alpha-1_x.json"), Some(Target::Manifest("alpha-1_x".into())));
        assert_eq!(route(&format!("/blobs/ab/{HASH}")), Some(Target::Blob(HASH.into())));
        assert_eq!(route("/app/latest.json"), Some(Target::AppFeed("latest.json")));
        assert_eq!(route("/app/latest.json.sig"), Some(Target::AppFeed("latest.json.sig")));
        for good in [
            "banada-0.2.0-setup.exe",
            "banada-0.2.0-portable.zip",
            "banada-1.10.3-test.1-setup.exe",
        ] {
            assert_eq!(route(&format!("/app/{good}")), Some(Target::AppFile(good.into())), "{good}");
        }
        for bad in [
            "/app",
            "/app/",
            "/app/Latest.json",
            "/app/latest.json.tmp",
            "/app/latest.json/",
            "/app/banada.exe",
            "/app/banada-0.2-setup.exe",
            "/app/banada-v0.2.0-setup.exe",
            "/app/banada-0.2.0+x-setup.exe",
            "/app/banada-0.2.0-setup.exe.part",
            "/app/banada-0.2.0-setup.zip",
            "/app/banada-0.2.0-portable.exe",
            "/app/banada-00.2.0-setup.exe",
            "/app/banada-0.2.0-setup.exe::$DATA",
            "/app/..%2flatest.json",
            "/app/%2e%2e/games.json",
            "/app/sub/latest.json",
            "/app/release-key",
        ] {
            assert_eq!(route(bad), None, "{bad}");
        }
        for bad in [
            "",
            "/",
            "games.json",
            "//games.json",
            "/games.json/",
            "/Games.json",
            "/games.json.",
            "/games.json::$DATA",
            "/games.tmp",
            "/manifests/",
            "/manifests/alpha.tmp",
            "/manifests/alpha.json.tmp",
            "/manifests/con.json",
            "/manifests/NUL.json",
            "/manifests/..%2fgames.json",
            "/manifests/%2e%2e%2fgames.json",
            "/manifests/a.b.json",
            "/manifests/a%00.json",
            "/manifests\\alpha.json",
            "/blobs/ab",
            "/blobs/ab/",
            "/blobs/cd/ab0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcd",
            "/blobs/AB/AB0123456789ABCDEF0123456789ABCDEF0123456789ABCDEF0123456789ABCD",
            "/blobs/../x",
            "/blobs/%2e%2e/%2e%2e/secret",
            "/blobs/ab/ab0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcd.part",
            "/blobs/ab%2fab0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcd",
            "/%",
            "/%zz",
            "/%c0%ae",
            "http://example.com/games.json",
        ] {
            assert_eq!(route(bad), None, "{bad}");
        }
        assert_eq!(route(&format!("/{}", "a/".repeat(1000))), None);
    }

    #[test]
    fn parses_ranges_like_http_says() {
        assert_eq!(parse_range("bytes=0-9", 100), Range::Part(0, 9));
        assert_eq!(parse_range("bytes=90-", 100), Range::Part(90, 99));
        assert_eq!(parse_range("bytes=90-500", 100), Range::Part(90, 99));
        assert_eq!(parse_range("bytes=-10", 100), Range::Part(90, 99));
        assert_eq!(parse_range("bytes=-500", 100), Range::Part(0, 99));
        assert_eq!(parse_range("BYTES=1-1", 100), Range::Part(1, 1));
        assert_eq!(parse_range("bytes=100-", 100), Range::Unsatisfiable);
        assert_eq!(parse_range("bytes=-0", 100), Range::Unsatisfiable);
        assert_eq!(parse_range("bytes=0-", 0), Range::Unsatisfiable);
        // Ignored (whole file): multi-range, nonsense, backwards.
        assert_eq!(parse_range("bytes=0-1,5-6", 100), Range::Full);
        assert_eq!(parse_range("bytes=x-1", 100), Range::Full);
        assert_eq!(parse_range("bytes=5-1", 100), Range::Full);
        assert_eq!(parse_range("bytes=+5-", 100), Range::Full);
        assert_eq!(parse_range("items=0-1", 100), Range::Full);
        assert_eq!(parse_range("bytes", 100), Range::Full);
        assert_eq!(parse_range("by", 100), Range::Full);
    }

    #[test]
    fn log_text_is_cleaned_and_cut() {
        assert_eq!(clean("/a\u{0}b\r\nc", 200), "/abc");
        assert_eq!(clean(&"x".repeat(500), LOG_PATH_LIMIT).len(), LOG_PATH_LIMIT);
    }
}

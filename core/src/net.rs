//! Talking to the mod server (blocking HTTP; call from a worker thread).

use std::{
    io::Read,
    path::PathBuf,
    sync::atomic::{AtomicBool, Ordering},
    time::Duration,
};

use crate::{
    error::{Error, Result},
    identity::ClientId,
    install::BlobSource,
    catalog::{Catalog, CatalogEntry},
    manifest::{Manifest, Sha256},
    signed,
};
use ed25519_dalek::VerifyingKey;

fn build_client(base_url: &str, id: Option<&ClientId>) -> Result<reqwest::blocking::Client> {
    let mut builder = reqwest::blocking::Client::builder().connect_timeout(Duration::from_secs(10));
    if let Some(id) = id {
        builder = builder.default_headers(id.headers());
    }
    builder.build().map_err(|e| Error::Network {
        url: base_url.to_owned(),
        message: e.to_string(),
    })
}

/// An error and what caused it. On its own, reqwest's text only says that a
/// request failed, not that (say) the connection was reset.
/// Send a request, noting one that failed, was slow or was refused. The
/// doorbell's long wait and the log's own upload don't come through here.
fn traced(request: reqwest::blocking::RequestBuilder, url: &str) -> reqwest::Result<reqwest::blocking::Response> {
    let started = std::time::Instant::now();
    let result = request.send();
    let took = started.elapsed();
    let path = url.split_once("://").and_then(|(_, rest)| rest.find('/').map(|at| &rest[at..])).unwrap_or(url);
    match &result {
        Err(e) => crate::trace::note(format!("request {path} failed after {}: {}", crate::trace::secs(took), with_causes(e))),
        Ok(r) if r.status().is_server_error() => crate::trace::note(format!("request {path}: status {} after {}", r.status().as_u16(), crate::trace::secs(took))),
        Ok(_) if took >= crate::trace::SLOW => crate::trace::note(format!("request {path} was slow: answered after {}", crate::trace::secs(took))),
        Ok(_) => {}
    }
    result
}

/// The same for a piece of an upload: only trouble is worth a line.
fn traced_upload(request: reqwest::blocking::RequestBuilder, url: &str) -> reqwest::Result<reqwest::blocking::Response> {
    let result = request.send();
    if let Err(e) = &result {
        let path = url.rsplit_once("/upload/").map_or("", |(_, rest)| rest);
        crate::trace::note(format!("upload {path} failed: {}", with_causes(e)));
    }
    result
}

fn with_causes(e: &dyn std::error::Error) -> String {
    let mut text = e.to_string();
    let mut cause = e.source();
    while let Some(c) = cause {
        text.push_str(&format!(": {c}"));
        cause = c.source();
    }
    text
}

/// What became of a post that must not be sent twice (`Server::post_once`).
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Posted {
    /// The site's status and its answer.
    Answer(u16, Vec<u8>),
    /// No connection: the site never saw it.
    NotSent,
    /// It may or may not have arrived.
    Unsure,
}

pub struct Server {
    base_url: String,
    client: reqwest::blocking::Client,
    /// When set, the pack list and manifests must carry a valid signature.
    key: Option<VerifyingKey>,
    /// Where verified pack lists and manifests are saved (with their
    /// signatures), so the app still works while the server is off.
    saved: Option<PathBuf>,
    /// No pack list issued before this is accepted (see `not_before`).
    floor: u64,
    /// Use a saved copy when the server can't be reached (lists only: an
    /// install always wants the live server).
    use_saved: bool,
    /// Set once anything was answered from a saved copy.
    served_saved: AtomicBool,
    /// See `only_here`.
    only_here: bool,
}

impl Server {
    pub fn new(base_url: &str) -> Result<Self> {
        Ok(Server {
            base_url: base_url.trim_end_matches('/').to_owned(),
            client: build_client(base_url, None)?,
            key: None,
            saved: None,
            floor: 0,
            use_saved: false,
            served_saved: AtomicBool::new(false),
            only_here: false,
        })
    }

    /// Ask only this site, also for a file list the pack list places somewhere
    /// else (it holds full addresses): for a pretend site serving the real
    /// site's signed files (`pretend`).
    pub fn only_here(mut self) -> Self {
        self.only_here = true;
        self
    }

    /// Where the file list at `url` is asked for.
    fn file_list_url(&self, url: &str) -> String {
        if !self.only_here {
            return url.to_owned();
        }
        let name = url.rsplit_once("/manifests/").map_or("unknown.json", |(_, name)| name);
        format!("{}/manifests/{name}", self.base_url)
    }

    /// Send `id`'s headers with every request, so the site's owner can see
    /// which friends use Banada (see `identity`). Only for our own site.
    pub fn identified(mut self, id: &ClientId) -> Result<Self> {
        self.client = build_client(&self.base_url, Some(id))?;
        Ok(self)
    }

    /// The same, signed in: `token` (see `account`) goes with every request.
    /// Only for what friends share, which is all on our own site, so it
    /// follows no redirects: the token must never reach another one.
    pub fn signed_in(mut self, id: &ClientId, token: &str) -> Result<Self> {
        let mut headers = id.headers();
        if let Ok(mut value) = reqwest::header::HeaderValue::from_str(&format!("Bearer {token}")) {
            value.set_sensitive(true);
            headers.insert(reqwest::header::AUTHORIZATION, value);
        }
        self.client = reqwest::blocking::Client::builder()
            .connect_timeout(Duration::from_secs(10))
            .redirect(reqwest::redirect::Policy::none())
            .default_headers(headers)
            .build()
            .map_err(|e| Error::Network { url: self.base_url.clone(), message: e.to_string() })?;
        Ok(self)
    }

    /// Only accept a pack list and manifests signed with `key` (see `signed`).
    pub fn verified(mut self, key: VerifyingKey) -> Self {
        self.key = Some(key);
        self
    }

    /// Save every verified pack list and manifest in `dir` (only with a key:
    /// unsigned content is never saved).
    pub fn saving_to(mut self, dir: PathBuf) -> Self {
        self.saved = Some(dir);
        self
    }

    /// Refuse a live pack list issued before `issued` (`Catalog::issued`),
    /// the newest one this build knows of. Only with a key.
    pub fn not_before(mut self, issued: u64) -> Self {
        self.floor = issued;
        self
    }

    /// When the server can't be reached, answer from the copies saved by
    /// `saving_to`, checked against the key again. `served_saved` says if
    /// that happened. Only for showing lists, never for installing.
    pub fn or_saved(mut self) -> Self {
        self.use_saved = true;
        self
    }

    /// True if anything this server returned came from a saved copy.
    pub fn served_saved(&self) -> bool {
        self.served_saved.load(Ordering::Relaxed)
    }

    /// The bytes at `url`, checked against `<url>.sig` when a key is set.
    /// Saved for later when that check and `accept` pass; read back from the
    /// saved copy (see `or_saved`) when the server is off.
    fn get_signed(&self, what: &str, url: &str, accept: impl Fn(&[u8]) -> Result<()>) -> Result<Vec<u8>> {
        match self.get_signed_live(what, url) {
            Ok((bytes, sig)) => {
                accept(&bytes)?;
                if let (Some(dir), Some(sig)) = (&self.saved, sig) {
                    // Best effort: a full disk must not break the list.
                    let _ = saved::store(dir, url, &bytes, &sig);
                }
                Ok(bytes)
            }
            Err(e) if self.use_saved && is_offline(&e) => {
                let (Some(dir), Some(key)) = (&self.saved, &self.key) else { return Err(e) };
                let Some((bytes, sig)) = saved::load(dir, url) else { return Err(e) };
                // Checked again: the folder is the player's, and could be changed.
                signed::check(what, &bytes, &sig, key)?;
                self.served_saved.store(true, Ordering::Relaxed);
                Ok(bytes)
            }
            Err(e) => Err(e),
        }
    }

    /// `get_signed` from the server only: the bytes, and the signature when a
    /// key is set.
    fn get_signed_live(&self, what: &str, url: &str) -> Result<(Vec<u8>, Option<Vec<u8>>)> {
        let bytes = self.get_bytes(url)?;
        if let Some(key) = &self.key {
            let sig_url = signed::sig_path(url);
            let mut sig = Vec::new();
            match self.get(&sig_url, Duration::from_secs(30)) {
                Ok(response) => {
                    response
                        .take(signed::MAX_SIG_BYTES)
                        .read_to_end(&mut sig)
                        .map_err(|e| Error::Network { url: sig_url.clone(), message: e.to_string() })?;
                }
                // No signature on the server: refused, not a network problem.
                Err(Error::Network { message, .. }) if message.contains("404") => {
                    return Err(Error::ContentRejected(format!("{what} isn't signed")));
                }
                Err(e) => return Err(e),
            }
            signed::check(what, &bytes, &sig, key)?;
            return Ok((bytes, Some(sig)));
        }
        Ok((bytes, None))
    }

    /// Small JSON files should arrive quickly; blobs may be big and slow.
    fn get(&self, url: &str, timeout: Duration) -> Result<reqwest::blocking::Response> {
        let net = |e: reqwest::Error| Error::Network {
            url: url.to_owned(),
            message: with_causes(&e),
        };
        let response = traced(self.client.get(url).timeout(timeout), url).map_err(net)?;
        // Access control on the site: this install isn't approved.
        if response.status() == reqwest::StatusCode::FORBIDDEN {
            return Err(Error::NotApproved);
        }
        response.error_for_status().map_err(net)
    }

    fn get_bytes(&self, url: &str) -> Result<Vec<u8>> {
        let mut bytes = Vec::new();
        // Manifests are small; the cap stops a bad server from filling memory.
        self.get(url, Duration::from_secs(30))?
            .take(10 * 1024 * 1024)
            .read_to_end(&mut bytes)
            .map_err(|e| Error::Network {
                url: url.to_owned(),
                message: e.to_string(),
            })?;
        Ok(bytes)
    }

    /// The owner's message if the site is closed to this PC for work
    /// (`GET /status`); `None`: open.
    pub fn closed_message(&self) -> Result<Option<String>> {
        let url = format!("{}/status", self.base_url);
        let mut bytes = Vec::new();
        self.get(&url, Duration::from_secs(20))?
            .take(4 * 1024)
            .read_to_end(&mut bytes)
            .map_err(|e| Error::Network { url: url.clone(), message: e.to_string() })?;
        #[derive(serde::Deserialize)]
        struct Status {
            closed: bool,
            #[serde(default)]
            message: String,
        }
        let status: Status = serde_json::from_slice(&bytes).map_err(|source| Error::Parse { what: "the site's status", source })?;
        Ok(status.closed.then_some(status.message))
    }

    /// Send a small JSON body to `path` on the site (`/event`, `/report`).
    /// Short timeout: this is never worth waiting long for.
    pub fn post_json(&self, path: &str, body: &serde_json::Value) -> Result<()> {
        match self.post_status(path, body)? {
            200..=299 => Ok(()),
            status => Err(Error::Network { url: format!("{}{path}", self.base_url), message: format!("the site answered {status}") }),
        }
    }

    /// The same, giving back the site's answer (its HTTP status) for callers
    /// that treat refusals differently (`/help`).
    pub fn post_status(&self, path: &str, body: &serde_json::Value) -> Result<u16> {
        let url = format!("{}{path}", self.base_url);
        let net = |e: reqwest::Error| Error::Network { url: url.clone(), message: with_causes(&e) };
        let request = self
            .client
            .post(&url)
            .timeout(Duration::from_secs(20))
            .header(reqwest::header::CONTENT_TYPE, "application/json")
            .body(serde_json::to_vec(body).unwrap_or_default());
        let response = traced(request, &url).map_err(net)?;
        Ok(response.status().as_u16())
    }

    /// `POST` raw bytes to `path` on the site ("Send files", see `upload`):
    /// the answer's status and its (short) text.
    pub(crate) fn post_raw(&self, path: &str, body: reqwest::blocking::Body, timeout: Duration) -> Result<(u16, String)> {
        let url = format!("{}{path}", self.base_url);
        let net = |message: String| Error::Network { url: url.clone(), message };
        let request = self.client.post(&url).timeout(timeout).header(reqwest::header::CONTENT_TYPE, "application/octet-stream").body(body);
        // Sending a piece of a file takes as long as the line needs.
        let response = traced_upload(request, &url)
            .map_err(|e| net(with_causes(&e)))?;
        let status = response.status().as_u16();
        let mut text = Vec::new();
        response.take(4096).read_to_end(&mut text).map_err(|e| net(e.to_string()))?;
        Ok((status, String::from_utf8_lossy(&text).into_owned()))
    }

    /// `post_status` with the answer's body (JSON of at most 1 MB). It isn't
    /// signed, so it may only ever be shown.
    pub fn post_for_answer(&self, path: &str, body: &serde_json::Value) -> Result<Vec<u8>> {
        match self.post_answer(path, body)? {
            (200..=299, bytes) => Ok(bytes),
            (status, _) => Err(Error::Network { url: format!("{}{path}", self.base_url), message: format!("the site answered {status}") }),
        }
    }

    /// The same with the status, for callers that tell refusals apart.
    pub fn post_answer(&self, path: &str, body: &serde_json::Value) -> Result<(u16, Vec<u8>)> {
        // The biggest is `/hands`, with two days' boards.
        const MAX: u64 = 1024 * 1024;
        let url = format!("{}{path}", self.base_url);
        let net = |message: String| Error::Network { url: url.clone(), message };
        let request = self
            .client
            .post(&url)
            .timeout(Duration::from_secs(20))
            .header(reqwest::header::CONTENT_TYPE, "application/json")
            .body(serde_json::to_vec(body).unwrap_or_default());
        // The log's own upload isn't noted: it would write about itself.
        let response = if path == "/diag" { request.send() } else { traced(request, &url) }.map_err(|e| net(with_causes(&e)))?;
        let status = response.status().as_u16();
        let mut bytes = Vec::new();
        response.take(MAX + 1).read_to_end(&mut bytes).map_err(|e| net(e.to_string()))?;
        if bytes.len() as u64 > MAX {
            return Err(net("the answer is too long".into()));
        }
        Ok((status, bytes))
    }

    /// `post_answer` for what spends something: whether the site can have
    /// seen it is told apart from an answer. Sent once, never again by itself.
    pub fn post_once(&self, path: &str, body: &serde_json::Value) -> Posted {
        const MAX: u64 = 256 * 1024;
        let response = match self
            .client
            .post(format!("{}{path}", self.base_url))
            .timeout(Duration::from_secs(20))
            .header(reqwest::header::CONTENT_TYPE, "application/json")
            .body(serde_json::to_vec(body).unwrap_or_default())
            .send()
        {
            Ok(response) => response,
            Err(e) if e.is_connect() => return Posted::NotSent,
            Err(_) => return Posted::Unsure,
        };
        let status = response.status().as_u16();
        let mut bytes = Vec::new();
        match response.take(MAX + 1).read_to_end(&mut bytes) {
            Ok(_) if bytes.len() as u64 <= MAX => Posted::Answer(status, bytes),
            // A refusal is one, however its words arrive.
            _ if status != 200 => Posted::Answer(status, Vec::new()),
            _ => Posted::Unsure,
        }
    }

    /// Can friends sign in with Discord yet? A site from before that can't
    /// say, which is a no. An error: nobody knows right now.
    pub fn sign_in_ready(&self) -> Result<bool> {
        let url = format!("{}/auth/discord", self.base_url);
        let net = |message: String| Error::Network { url: url.clone(), message };
        let response = traced(self.client.get(&url).timeout(Duration::from_secs(20)), &url).map_err(|e| net(with_causes(&e)))?;
        match response.status().as_u16() {
            200 => {
                let mut bytes = Vec::new();
                response.take(1024).read_to_end(&mut bytes).map_err(|e| net(e.to_string()))?;
                crate::account::parse_ready(&bytes).ok_or_else(|| net("the answer makes no sense".into()))
            }
            404 => Ok(false),
            status => Err(net(format!("the site answered {status}"))),
        }
    }

    /// Ring the doorbell (`doorbell`): `GET /wait`, held by the site until
    /// something changes or `HOLD_SECS` pass. Gives the status and the answer.
    pub fn wait_for_ring(&self, had: Option<&str>) -> Result<(u16, Vec<u8>)> {
        let url = match had {
            Some(had) => format!("{}/wait?had={had}", self.base_url),
            None => format!("{}/wait", self.base_url),
        };
        let net = |message: String| Error::Network { url: url.clone(), message };
        let timeout = Duration::from_secs(crate::doorbell::ASK_TIMEOUT_SECS);
        let response = self.client.get(&url).timeout(timeout).send().map_err(|e| net(with_causes(&e)))?;
        let status = response.status().as_u16();
        let mut bytes = Vec::new();
        response.take(4096).read_to_end(&mut bytes).map_err(|e| net(e.to_string()))?;
        Ok((status, bytes))
    }

    /// `GET /table` (`table`), held by the site until the friends' table is
    /// no longer at revision `had`. Gives the status and the answer.
    pub fn wait_for_table(&self, had: Option<u64>) -> Result<(u16, Vec<u8>)> {
        // Five seats and what is owed are a few KB.
        self.wait_for("/table", had, Duration::from_secs(crate::table::ASK_TIMEOUT_SECS))
    }

    /// `GET /holdem` (`holdem`), the same for Igloo Hold'em's table.
    pub fn wait_for_holdem(&self, had: Option<u64>) -> Result<(u16, Vec<u8>)> {
        // At most 200 dues of one friend's: well under the limit.
        self.wait_for("/holdem", had, Duration::from_secs(crate::holdem::ASK_TIMEOUT_SECS))
    }

    /// `GET /room` (`rooms`), the same for the other games' shared table.
    pub fn wait_for_room(&self, had: Option<u64>) -> Result<(u16, Vec<u8>)> {
        self.wait_for("/room", had, Duration::from_secs(crate::rooms::HOLD_SECS + 15))
    }

    fn wait_for(&self, path: &str, had: Option<u64>, timeout: Duration) -> Result<(u16, Vec<u8>)> {
        const MAX: u64 = 256 * 1024;
        let url = match had {
            Some(had) => format!("{}{path}?had={had}", self.base_url),
            None => format!("{}{path}", self.base_url),
        };
        let net = |message: String| Error::Network { url: url.clone(), message };
        let response = self.client.get(&url).timeout(timeout).send().map_err(|e| net(with_causes(&e)))?;
        let status = response.status().as_u16();
        let mut bytes = Vec::new();
        response.take(MAX).read_to_end(&mut bytes).map_err(|e| net(e.to_string()))?;
        Ok((status, bytes))
    }

    /// With a key set, a list from the server that is older than the saved
    /// one (or than `not_before`) is refused: signed once isn't current.
    pub fn fetch_catalog(&self) -> Result<Catalog> {
        let url = format!("{}/catalog.json", self.base_url);
        Catalog::parse(&self.get_signed("the pack list", &url, |bytes| self.not_older(&url, bytes))?)
    }

    fn not_older(&self, url: &str, bytes: &[u8]) -> Result<()> {
        let Some(key) = &self.key else { return Ok(()) };
        // Only a saved copy that is still properly signed counts.
        let saved = self.saved.as_deref().and_then(|dir| saved::load(dir, url));
        let had = saved.filter(|(b, sig)| signed::check("", b, sig, key).is_ok()).map_or(0, |(b, _)| issued(&b));
        if issued(bytes) < had.max(self.floor) {
            return Err(Error::ContentRejected("the pack list is older than one this PC already had".into()));
        }
        Ok(())
    }

    /// The owner's own Snow Market things (see `stall`), signed: the pack,
    /// and the bytes and signature to keep. Never from a saved copy, and
    /// never without a key.
    pub fn fetch_stall(&self) -> Result<(crate::stall::Pack, Vec<u8>, Vec<u8>)> {
        let url = format!("{}/stall.json", self.base_url);
        let (bytes, Some(sig)) = self.get_signed_live("the stall", &url)? else {
            return Err(Error::ContentRejected("the stall needs the content key".into()));
        };
        Ok((crate::stall::Pack::parse(&bytes)?, bytes, sig))
    }

    /// Where the stall's pictures are downloaded from.
    pub fn stall_files(&self) -> FilesIn<'_> {
        FilesIn(self, "stall")
    }

    /// Polar Pulse's music pack (see `music`), signed. Never from a saved
    /// copy, and never without a key.
    pub fn fetch_music(&self) -> Result<crate::music::Pack> {
        let url = format!("{}/music.json", self.base_url);
        if self.key.is_none() {
            return Err(Error::ContentRejected("the music pack needs the content key".into()));
        }
        let (bytes, _) = self.get_signed_live("the music pack", &url)?;
        crate::music::Pack::parse(&bytes)
    }

    /// Where the music pack's files are downloaded from.
    pub fn music_files(&self) -> FilesIn<'_> {
        FilesIn(self, "music")
    }

    /// Returns the manifest plus the hash of the exact bytes received
    /// (stored in receipts). With a key set, the signature is checked first.
    pub fn fetch_manifest(&self, url: &str) -> Result<(Manifest, Sha256)> {
        let url = &self.file_list_url(url);
        let bytes = self.get_signed("a pack's file list", url, |_| Ok(()))?;
        Ok((Manifest::parse(&bytes)?, Sha256::of_bytes(&bytes)))
    }
}

impl Server {
    /// The manifest a (signed) catalog entry points at, which must be that
    /// pack at that version: an older manifest, even one validly signed, is
    /// refused, so it can't be served again to roll friends back.
    pub fn fetch_manifest_for(&self, entry: &CatalogEntry) -> Result<(Manifest, Sha256)> {
        let (manifest, hash) = self.fetch_manifest(&entry.manifest_url)?;
        if manifest.id != entry.id {
            return Err(Error::InvalidManifest("the pack's file list is for another pack".into()));
        }
        if manifest.version != entry.version {
            return Err(Error::InvalidManifest(format!(
                "the pack list says version {}, its file list says {}",
                entry.version, manifest.version
            )));
        }
        Ok((manifest, hash))
    }
}

/// Blobs may be big and the connection slow.
const BLOB_TIMEOUT: Duration = Duration::from_secs(30 * 60);

impl Server {
    fn blob_url(&self, sha256: &Sha256) -> String {
        format!("{}/blobs/{}/{}", self.base_url, sha256.prefix(), sha256)
    }
}

impl Server {
    /// `url` from byte `offset` on (see `BlobSource::open_from`).
    fn open_file(&self, url: String, offset: u64) -> Result<(Box<dyn Read + '_>, u64)> {
        let whole = || -> Result<Box<dyn Read + '_>> { Ok(Box::new(self.get(&url, BLOB_TIMEOUT)?)) };
        if offset == 0 {
            return Ok((whole()?, 0));
        }
        let net = |e: reqwest::Error| Error::Network {
            url: url.clone(),
            message: e.to_string(),
        };
        let request = self.client.get(&url).timeout(BLOB_TIMEOUT).header(reqwest::header::RANGE, format!("bytes={offset}-"));
        let response = traced(request, &url).map_err(net)?;
        match response.status().as_u16() {
            200 => Ok((Box::new(response), 0)),
            206 if content_range_start(&response) == Some(offset) => Ok((Box::new(response), offset)),
            206 | 416 => {
                drop(response);
                Ok((whole()?, 0))
            }
            403 => Err(Error::NotApproved),
            code => Err(Error::Network {
                url: url.clone(),
                message: format!("HTTP status {code}"),
            }),
        }
    }
}

impl BlobSource for Server {
    fn open(&self, sha256: &Sha256) -> Result<Box<dyn Read + '_>> {
        Ok(Box::new(self.get(&self.blob_url(sha256), BLOB_TIMEOUT)?))
    }

    /// Asks for `Range: bytes=<offset>-`. A 206 whose Content-Range starts
    /// at `offset` continues the file; a 200 (the server ignored the range)
    /// starts it over. Anything else is an error, or (a range the server
    /// won't serve, or a 206 for some other part) a plain full request.
    fn open_from(&self, sha256: &Sha256, offset: u64) -> Result<(Box<dyn Read + '_>, u64)> {
        self.open_file(self.blob_url(sha256), offset)
    }
}

/// The files of the music pack or the stall (`/music/<sha256>`,
/// `/stall/<sha256>`).
pub struct FilesIn<'a>(&'a Server, &'static str);

impl BlobSource for FilesIn<'_> {
    fn open(&self, sha256: &Sha256) -> Result<Box<dyn Read + '_>> {
        Ok(self.open_from(sha256, 0)?.0)
    }

    fn open_from(&self, sha256: &Sha256, offset: u64) -> Result<(Box<dyn Read + '_>, u64)> {
        self.0.open_file(format!("{}/{}/{sha256}", self.0.base_url, self.1), offset)
    }
}

/// A pack list's `Catalog::issued` (0: none), also of one whose schema is too
/// new to read.
fn issued(bytes: &[u8]) -> u64 {
    #[derive(serde::Deserialize)]
    struct Stamp {
        #[serde(default)]
        issued: u64,
    }
    serde_json::from_slice::<Stamp>(bytes).map_or(0, |s| s.issued)
}

/// Did `e` happen because the server couldn't be reached? Its PC may be off:
/// no connection, a timeout, or the tunnel answering 5xx for it. A 404 (or
/// any other answer from the site itself) and a bad signature are not.
fn is_offline(e: &Error) -> bool {
    match e {
        Error::Network { message, .. } => !message.contains("(4"),
        _ => false,
    }
}

/// The saved copies of verified content: `<dir>/<sha256 of url>` and
/// `<dir>/<sha256 of url>.sig`. Hashing the URL gives a safe file name.
mod saved {
    use std::{fs, path::Path};

    use crate::manifest::Sha256;

    fn name(url: &str) -> String {
        Sha256::of_bytes(url.as_bytes()).to_string()
    }

    pub fn store(dir: &Path, url: &str, bytes: &[u8], sig: &[u8]) -> std::io::Result<()> {
        fs::create_dir_all(dir)?;
        let base = name(url);
        // Signature first, then the bytes: a crash in between leaves a pair
        // that fails the check (and is ignored), never an unchecked file.
        write_replacing(&dir.join(format!("{base}.sig")), sig)?;
        write_replacing(&dir.join(base), bytes)
    }

    pub fn load(dir: &Path, url: &str) -> Option<(Vec<u8>, Vec<u8>)> {
        let base = name(url);
        let bytes = fs::read(dir.join(&base)).ok()?;
        let sig = fs::read(dir.join(format!("{base}.sig"))).ok()?;
        Some((bytes, sig))
    }

    /// Write to a temp file, then rename it over the old one. The temp name
    /// is unique, because two lists may load the same file at once.
    fn write_replacing(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
        use std::sync::atomic::{AtomicU64, Ordering};
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let n = NEXT.fetch_add(1, Ordering::Relaxed);
        let tmp = path.with_extension(format!("{}-{n}.tmp", std::process::id()));
        fs::write(&tmp, bytes)?;
        fs::rename(&tmp, path)
    }
}

/// The first byte of a `Content-Range: bytes <first>-<last>/<len>` header.
pub(crate) fn content_range_start(response: &reqwest::blocking::Response) -> Option<u64> {
    let value = response.headers().get(reqwest::header::CONTENT_RANGE)?.to_str().ok()?;
    let (first, _) = value.strip_prefix("bytes ")?.split_once('-')?;
    first.trim().parse().ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_here_never_follows_a_file_list_elsewhere() {
        let listed = "https://banada.example/manifests/pack.json";
        let here = Server::new("http://127.0.0.1:5000").unwrap().only_here();
        assert_eq!(here.file_list_url(listed), "http://127.0.0.1:5000/manifests/pack.json");
        assert!(here.file_list_url("https://evil.example/x").starts_with("http://127.0.0.1:5000/"));
        assert_eq!(Server::new("http://127.0.0.1:5000").unwrap().file_list_url(listed), listed);
    }

    use std::{
        io::Write,
        net::{TcpListener, TcpStream},
        thread,
    };

    #[test]
    fn no_connection_means_the_post_was_never_sent() {
        // A port nobody listens on any more.
        let port = TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
        let server = Server::new(&format!("http://127.0.0.1:{port}")).unwrap();
        assert!(matches!(server.post_once("/village", &serde_json::json!({})), Posted::NotSent));
    }

    /// A tiny one-shot HTTP server: answers each incoming request with the
    /// next (status line, body) pair, then stops. Returns its base URL and the
    /// request lines it saw (via the join handle).
    fn serve(responses: Vec<(&'static str, Vec<u8>)>) -> (String, thread::JoinHandle<Vec<String>>) {
        let (url, handle) = serve_with(responses.into_iter().map(|(s, b)| (s, String::new(), b)).collect());
        let lines = thread::spawn(move || {
            handle.join().unwrap().iter().map(|h| h.lines().next().unwrap_or("").to_owned()).collect()
        });
        (url, lines)
    }

    /// Like `serve`, with extra response header lines (each ending in
    /// `\r\n`); the handle gives each request's full head.
    fn serve_with(responses: Vec<(&'static str, String, Vec<u8>)>) -> (String, thread::JoinHandle<Vec<String>>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        let handle = thread::spawn(move || {
            let mut seen = Vec::new();
            for (status, extra, body) in responses {
                let (mut stream, _) = listener.accept().unwrap();
                seen.push(read_request_head(&mut stream));
                let head = format!(
                    "HTTP/1.1 {status}\r\nContent-Length: {}\r\n{extra}Connection: close\r\n\r\n",
                    body.len()
                );
                stream.write_all(head.as_bytes()).unwrap();
                stream.write_all(&body).unwrap();
            }
            seen
        });
        (url, handle)
    }

    /// Read up to the blank line that ends the request headers.
    fn read_request_head(stream: &mut TcpStream) -> String {
        let mut buf = Vec::new();
        let mut byte = [0u8; 1];
        while !buf.ends_with(b"\r\n\r\n") {
            if stream.read(&mut byte).unwrap() == 0 {
                break;
            }
            buf.push(byte[0]);
        }
        String::from_utf8_lossy(&buf).into_owned()
    }

    const CATALOG: &str = include_str!("../../example-server/catalog.json");
    const MANIFEST: &str = include_str!("../../example-server/manifests/example-game.json");

    #[test]
    fn fetches_the_catalog() {
        let (url, handle) = serve(vec![("200 OK", CATALOG.as_bytes().to_vec())]);
        // A trailing slash on the base URL must not produce `//catalog.json`.
        let catalog = Server::new(&format!("{url}/")).unwrap().fetch_catalog().unwrap();
        assert!(catalog.entries.iter().any(|g| g.id == "example-game"));
        assert_eq!(handle.join().unwrap(), ["GET /catalog.json HTTP/1.1"]);
    }

    #[test]
    fn whether_friends_can_sign_in() {
        let ask = |status, body: &str| {
            let (url, _h) = serve(vec![(status, body.as_bytes().to_vec())]);
            Server::new(&url).unwrap().sign_in_ready().ok()
        };
        assert_eq!(ask("200 OK", r#"{"signin":true}"#), Some(true));
        assert_eq!(ask("200 OK", r#"{"signin":false}"#), Some(false));
        assert_eq!(ask("404 Not Found", "not found"), Some(false), "a site from before");
        // Not our site's answer: nobody knows.
        assert_eq!(ask("200 OK", "<html>hotel wifi</html>"), None);
        assert_eq!(ask("502 Bad Gateway", "off"), None);
    }

    #[test]
    fn a_refused_pc_is_told_it_is_not_approved() {
        let (url, _h) = serve(vec![("403 Forbidden", b"not approved\n".to_vec())]);
        let err = Server::new(&url).unwrap().fetch_catalog().unwrap_err();
        assert!(matches!(err, Error::NotApproved), "{err:?}");
        // Not "offline": saved lists must not hide it.
        assert!(!is_offline(&err));
    }

    #[test]
    fn manifest_hash_is_of_the_received_bytes() {
        let (url, _h) = serve(vec![("200 OK", MANIFEST.as_bytes().to_vec())]);
        let (manifest, hash) = Server::new(&url)
            .unwrap()
            .fetch_manifest(&format!("{url}/manifests/example-game.json"))
            .unwrap();
        assert_eq!(manifest.id, "example-game");
        assert_eq!(hash, Sha256::of_bytes(MANIFEST.as_bytes()));
    }

    #[test]
    fn a_signed_server_needs_a_valid_signature() {
        use ed25519_dalek::{Signer, SigningKey};
        let k = SigningKey::from_bytes(&[5; 32]);
        let good = crate::update::to_hex(&k.sign(CATALOG.as_bytes()).to_bytes()).into_bytes();
        let (url, handle) = serve(vec![("200 OK", CATALOG.as_bytes().to_vec()), ("200 OK", good)]);
        let catalog = Server::new(&url).unwrap().verified(k.verifying_key()).fetch_catalog().unwrap();
        assert!(catalog.entries.iter().any(|g| g.id == "example-game"));
        assert_eq!(handle.join().unwrap(), ["GET /catalog.json HTTP/1.1", "GET /catalog.json.sig HTTP/1.1"]);

        // Changed on the way.
        let sig = crate::update::to_hex(&k.sign(CATALOG.as_bytes()).to_bytes()).into_bytes();
        let mut changed = CATALOG.as_bytes().to_vec();
        changed.push(b' ');
        let (url, _h) = serve(vec![("200 OK", changed), ("200 OK", sig.clone())]);
        let err = Server::new(&url).unwrap().verified(k.verifying_key()).fetch_catalog().unwrap_err();
        assert!(matches!(err, Error::ContentRejected(_)), "got {err:?}");

        // Signed with another key.
        let other = SigningKey::from_bytes(&[6; 32]);
        let (url, _h) = serve(vec![("200 OK", CATALOG.as_bytes().to_vec()), ("200 OK", sig.clone())]);
        let err = Server::new(&url).unwrap().verified(other.verifying_key()).fetch_catalog().unwrap_err();
        assert!(matches!(err, Error::ContentRejected(_)), "got {err:?}");

        // Not signed at all (what a site published by an older admin tool has).
        let (url, _h) = serve(vec![("200 OK", MANIFEST.as_bytes().to_vec()), ("404 Not Found", b"nope".to_vec())]);
        let err = Server::new(&url)
            .unwrap()
            .verified(k.verifying_key())
            .fetch_manifest(&format!("{url}/manifests/example-game.json"))
            .unwrap_err();
        assert!(matches!(err, Error::ContentRejected(_)), "got {err:?}");
        assert!(err.user_message().contains("isn't signed"), "{}", err.user_message());
    }

    #[test]
    fn saved_lists_are_used_only_when_the_server_is_off() {
        use ed25519_dalek::{Signer, SigningKey};
        let k = SigningKey::from_bytes(&[5; 32]);
        let sig = crate::update::to_hex(&k.sign(CATALOG.as_bytes()).to_bytes()).into_bytes();
        let dir = std::env::temp_dir().join(format!("banada-saved-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let server = |url: &str| Server::new(url).unwrap().verified(k.verifying_key()).saving_to(dir.clone());

        // Online: fetched, verified and saved.
        let (url, handle) = serve(vec![("200 OK", CATALOG.as_bytes().to_vec()), ("200 OK", sig.clone())]);
        let live = server(&url).or_saved();
        live.fetch_catalog().unwrap();
        assert!(!live.served_saved());
        handle.join().unwrap();

        // The server is gone now (its port is closed): lists use the saved copy...
        let off = server(&url).or_saved();
        assert!(off.fetch_catalog().unwrap().entries.iter().any(|g| g.id == "example-game"));
        assert!(off.served_saved());
        // ...but an install never does.
        assert!(matches!(server(&url).fetch_catalog(), Err(Error::Network { .. })));

        // The tunnel answering 502 for an off PC counts as off.
        let (url502, _h) = serve(vec![("502 Bad Gateway", b"down".to_vec())]);
        let dir502 = dir.join("other");
        let save = Server::new(&url502).unwrap().verified(k.verifying_key()).saving_to(dir502.clone());
        // (Nothing saved for that address: the error stays.)
        assert!(matches!(save.or_saved().fetch_catalog(), Err(Error::Network { .. })));
        assert!(is_offline(&Error::Network { url: "x".into(), message: "HTTP status server error (502 Bad Gateway) for url".into() }));
        assert!(!is_offline(&Error::Network { url: "x".into(), message: "HTTP status client error (404 Not Found) for url".into() }));

        // A saved copy changed on disk is refused.
        for entry in std::fs::read_dir(&dir).unwrap().flatten() {
            let p = entry.path();
            if p.is_file() && p.extension().is_none() {
                std::fs::write(&p, b"{}").unwrap();
            }
        }
        assert!(matches!(server(&url).or_saved().fetch_catalog(), Err(Error::ContentRejected(_))));

        // Without a key nothing is saved.
        let plain = std::env::temp_dir().join(format!("banada-saved-plain-{}", std::process::id()));
        let (url, h) = serve(vec![("200 OK", CATALOG.as_bytes().to_vec())]);
        Server::new(&url).unwrap().saving_to(plain.clone()).fetch_catalog().unwrap();
        h.join().unwrap();
        assert!(!plain.exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn an_old_pack_list_is_not_taken_for_the_current_one() {
        use ed25519_dalek::{Signer, SigningKey};
        let k = SigningKey::from_bytes(&[5; 32]);
        let dir = std::env::temp_dir().join(format!("banada-issued-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let list = |issued: u64| format!(r#"{{"schema_version":1,"entries":[],"issued":{issued}}}"#).into_bytes();
        // One address for every fetch: the saved copy is filed by it.
        let lists = [100, 99, 100, 101, 100];
        let responses = lists
            .iter()
            .chain(&[149, 150, 7])
            .flat_map(|n| {
                let sig = crate::update::to_hex(&k.sign(&list(*n)).to_bytes()).into_bytes();
                [("200 OK", list(*n)), ("200 OK", sig)]
            })
            .collect();
        let (url, handle) = serve(responses);
        let server = |floor| Server::new(&url).unwrap().verified(k.verifying_key()).saving_to(dir.clone()).not_before(floor);
        let fetch = |floor| server(floor).fetch_catalog().map(|c| c.issued);
        let refused = |r: Result<u64>| matches!(r, Err(Error::ContentRejected(why)) if why.contains("older"));
        let saved_issued = || issued(&saved::load(&dir, &format!("{url}/catalog.json")).unwrap().0);

        assert_eq!(fetch(0).unwrap(), 100);
        assert!(refused(fetch(0)), "replayed");
        assert_eq!(saved_issued(), 100, "a refused list isn't saved");
        assert_eq!(fetch(0).unwrap(), 100, "the same one");
        assert_eq!(fetch(0).unwrap(), 101);
        assert_eq!(saved_issued(), 101);
        assert!(refused(fetch(0)));
        // A newer build knows of a newer list than was ever saved here.
        assert!(refused(fetch(150)));
        assert_eq!(fetch(150).unwrap(), 150);
        // A saved copy that was changed counts for nothing.
        for entry in std::fs::read_dir(&dir).unwrap().flatten() {
            if entry.path().extension().is_none() {
                std::fs::write(entry.path(), list(u64::MAX)).unwrap();
            }
        }
        assert_eq!(fetch(0).unwrap(), 7);
        handle.join().unwrap();
        // The saved copy, with the site off, isn't held to the floor.
        assert_eq!(server(1_000).or_saved().fetch_catalog().unwrap().issued, 7);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_manifest_must_match_its_catalog_entry() {
        let entry = |version: &str| CatalogEntry {
            version: version.into(),
            ..serde_json::from_str(r#"{"id":"example-game","name":"E","manifest_url":"x"}"#).unwrap()
        };
        let m = Manifest::parse(MANIFEST.as_bytes()).unwrap();
        for (e, ok) in [(entry(&m.version), true), (entry("99.0.0"), false)] {
            let (url, _h) = serve(vec![("200 OK", MANIFEST.as_bytes().to_vec())]);
            let e = CatalogEntry { manifest_url: format!("{url}/manifests/example-game.json"), ..e };
            let result = Server::new(&url).unwrap().fetch_manifest_for(&e);
            assert_eq!(result.is_ok(), ok, "{result:?}");
        }
    }

    #[test]
    fn http_error_status_becomes_network_error() {
        let (url, _h) = serve(vec![("404 Not Found", b"nope".to_vec())]);
        let err = Server::new(&url).unwrap().fetch_catalog().unwrap_err();
        assert!(matches!(err, Error::Network { .. }), "got {err:?}");
    }

    #[test]
    fn broken_json_is_a_parse_error_not_a_network_error() {
        let (url, _h) = serve(vec![("200 OK", b"not json".to_vec())]);
        let err = Server::new(&url).unwrap().fetch_catalog().unwrap_err();
        assert!(matches!(err, Error::Parse { .. }), "got {err:?}");
    }

    #[test]
    fn unreachable_server_is_a_network_error() {
        // Bind then drop to get a port nothing is listening on.
        let port = TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
        let err = Server::new(&format!("http://127.0.0.1:{port}"))
            .unwrap()
            .fetch_catalog()
            .unwrap_err();
        assert!(matches!(err, Error::Network { .. }), "got {err:?}");
    }

    #[test]
    fn blob_is_requested_by_prefix_and_hash() {
        let body = b"hello blob".to_vec();
        let hash = Sha256::of_bytes(&body);
        let (url, handle) = serve(vec![("200 OK", body.clone())]);
        let mut got = Vec::new();
        Server::new(&url).unwrap().open(&hash).unwrap().read_to_end(&mut got).unwrap();
        assert_eq!(got, body);
        let expected = format!("GET /blobs/{}/{} HTTP/1.1", hash.prefix(), hash);
        assert_eq!(handle.join().unwrap(), [expected]);
    }

    fn blob_bytes() -> (Vec<u8>, Sha256) {
        let body: Vec<u8> = (0..5000u32).map(|i| (i % 251) as u8).collect();
        let hash = Sha256::of_bytes(&body);
        (body, hash)
    }

    #[test]
    fn resume_asks_for_the_rest_and_continues_on_206() {
        let (body, hash) = blob_bytes();
        let range = "Content-Range: bytes 1000-4999/5000\r\n".to_owned();
        let (url, handle) = serve_with(vec![("206 Partial Content", range, body[1000..].to_vec())]);
        let server = Server::new(&url).unwrap();
        let (mut reader, start) = server.open_from(&hash, 1000).unwrap();
        let mut got = Vec::new();
        reader.read_to_end(&mut got).unwrap();
        assert_eq!((start, &got[..]), (1000, &body[1000..]));
        let head = handle.join().unwrap().remove(0);
        assert!(head.to_ascii_lowercase().contains("range: bytes=1000-\r\n"), "{head}");
    }

    #[test]
    fn a_server_that_ignores_the_range_starts_over() {
        let (body, hash) = blob_bytes();
        let (url, _h) = serve_with(vec![("200 OK", String::new(), body.clone())]);
        let server = Server::new(&url).unwrap();
        let (mut reader, start) = server.open_from(&hash, 1000).unwrap();
        let mut got = Vec::new();
        reader.read_to_end(&mut got).unwrap();
        assert_eq!((start, got), (0, body));
    }

    #[test]
    fn a_206_for_the_wrong_part_or_a_416_asks_for_everything() {
        let (body, hash) = blob_bytes();
        for (status, extra) in [
            ("206 Partial Content", "Content-Range: bytes 0-99/5000\r\n".to_owned()),
            ("416 Range Not Satisfiable", String::new()),
        ] {
            let (url, handle) = serve_with(vec![(status, extra, vec![0; 100]), ("200 OK", String::new(), body.clone())]);
            let server = Server::new(&url).unwrap();
        let (mut reader, start) = server.open_from(&hash, 1000).unwrap();
            let mut got = Vec::new();
            reader.read_to_end(&mut got).unwrap();
            assert_eq!((start, &got), (0, &body), "{status}");
            let heads = handle.join().unwrap();
            assert!(!heads[1].to_ascii_lowercase().contains("range:"), "{status}: {}", heads[1]);
        }
    }

    #[test]
    fn a_failed_ranged_request_is_a_network_error() {
        let (_, hash) = blob_bytes();
        let (url, _h) = serve_with(vec![("500 Internal Server Error", String::new(), b"x".to_vec())]);
        let err = Server::new(&url).unwrap().open_from(&hash, 10).err().unwrap();
        assert!(matches!(err, Error::Network { .. }), "got {err:?}");
    }
}

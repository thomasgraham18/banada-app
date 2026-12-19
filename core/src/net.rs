//! Talking to the mod server (blocking HTTP; call from a worker thread).

use std::{io::Read, time::Duration};

use crate::{
    error::{Error, Result},
    install::BlobSource,
    catalog::{Catalog, CatalogEntry},
    manifest::{Manifest, Sha256},
    signed,
};
use ed25519_dalek::VerifyingKey;

pub struct Server {
    base_url: String,
    client: reqwest::blocking::Client,
    /// When set, the pack list and manifests must carry a valid signature.
    key: Option<VerifyingKey>,
}

impl Server {
    pub fn new(base_url: &str) -> Result<Self> {
        let client = reqwest::blocking::Client::builder()
            .connect_timeout(Duration::from_secs(10))
            .build()
            .map_err(|e| Error::Network {
                url: base_url.to_owned(),
                message: e.to_string(),
            })?;
        Ok(Server {
            base_url: base_url.trim_end_matches('/').to_owned(),
            client,
            key: None,
        })
    }

    /// Only accept a pack list and manifests signed with `key` (see `signed`).
    pub fn verified(mut self, key: VerifyingKey) -> Self {
        self.key = Some(key);
        self
    }

    /// The bytes at `url`, checked against `<url>.sig` when a key is set.
    fn get_signed(&self, what: &str, url: &str) -> Result<Vec<u8>> {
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
        }
        Ok(bytes)
    }

    /// Small JSON files should arrive quickly; blobs may be big and slow.
    fn get(&self, url: &str, timeout: Duration) -> Result<reqwest::blocking::Response> {
        let net = |e: reqwest::Error| Error::Network {
            url: url.to_owned(),
            message: e.to_string(),
        };
        self.client
            .get(url)
            .timeout(timeout)
            .send()
            .map_err(net)?
            .error_for_status()
            .map_err(net)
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

    pub fn fetch_catalog(&self) -> Result<Catalog> {
        Catalog::parse(&self.get_signed("the pack list", &format!("{}/catalog.json", self.base_url))?)
    }

    /// Returns the manifest plus the hash of the exact bytes received
    /// (stored in receipts). With a key set, the signature is checked first.
    pub fn fetch_manifest(&self, url: &str) -> Result<(Manifest, Sha256)> {
        let bytes = self.get_signed("a pack's file list", url)?;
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

impl BlobSource for Server {
    fn open(&self, sha256: &Sha256) -> Result<Box<dyn Read + '_>> {
        Ok(Box::new(self.get(&self.blob_url(sha256), BLOB_TIMEOUT)?))
    }

    /// Asks for `Range: bytes=<offset>-`. A 206 whose Content-Range starts
    /// at `offset` continues the file; a 200 (the server ignored the range)
    /// starts it over. Anything else is an error, or (a range the server
    /// won't serve, or a 206 for some other part) a plain full request.
    fn open_from(&self, sha256: &Sha256, offset: u64) -> Result<(Box<dyn Read + '_>, u64)> {
        if offset == 0 {
            return Ok((self.open(sha256)?, 0));
        }
        let url = self.blob_url(sha256);
        let net = |e: reqwest::Error| Error::Network {
            url: url.clone(),
            message: e.to_string(),
        };
        let response = self
            .client
            .get(&url)
            .timeout(BLOB_TIMEOUT)
            .header(reqwest::header::RANGE, format!("bytes={offset}-"))
            .send()
            .map_err(net)?;
        match response.status().as_u16() {
            200 => Ok((Box::new(response), 0)),
            206 if content_range_start(&response) == Some(offset) => Ok((Box::new(response), offset)),
            206 | 416 => {
                drop(response);
                Ok((self.open(sha256)?, 0))
            }
            code => Err(Error::Network {
                url: url.clone(),
                message: format!("HTTP status {code}"),
            }),
        }
    }
}

/// The first byte of a `Content-Range: bytes <first>-<last>/<len>` header.
fn content_range_start(response: &reqwest::blocking::Response) -> Option<u64> {
    let value = response.headers().get(reqwest::header::CONTENT_RANGE)?.to_str().ok()?;
    let (first, _) = value.strip_prefix("bytes ")?.split_once('-')?;
    first.trim().parse().ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        io::Write,
        net::{TcpListener, TcpStream},
        thread,
    };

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

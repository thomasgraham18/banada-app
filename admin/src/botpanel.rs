//! Banada Admin's way into Banada Bot's web panel API (the Bot page).
//!
//! This uses the bot's **panel** password, which can do everything, so it is
//! kept apart from the link token in [`crate::discord`]:
//!
//! * The site server, which friends reach from the internet, reads only the
//!   workspace (`discord.json`). The panel password is never written there:
//!   it lives in Admin's own folder, encrypted for this Windows user, and
//!   nothing but the admin GUI loads it.
//! * The only thing kept of the address is its port. Every call goes to
//!   `127.0.0.1`, with no proxy and no redirects, so the password can't be
//!   sent off this PC.
//! * It is never logged, shown, or put on a command line.
//!
//! The encryption keeps it from other users and from copies of the file, not
//! from a program already running as this Windows user.

use std::{
    fmt, fs,
    path::{Path, PathBuf},
    time::Duration,
};

use serde_json::Value;

const FILE: &str = "bot-panel.dat";
/// Publishing and member search can take the bot a few seconds.
const TIMEOUT: Duration = Duration::from_secs(15);
pub const DEFAULT_PORT: u16 = 3000;

/// Where the panel is, and its password.
#[derive(Clone, PartialEq, Eq)]
pub struct Panel {
    port: u16,
    token: String,
}

/// Never prints the password.
impl fmt::Debug for Panel {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Panel(127.0.0.1:{})", self.port)
    }
}

/// Why a call failed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CallError {
    /// Nothing answered: the bot (or Docker) is off.
    Offline,
    /// The password was not accepted.
    Refused,
    /// The bot doesn't have this route: it is older than this Admin.
    TooOld,
    /// The bot's own words.
    Other(String),
}

impl fmt::Display for CallError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            CallError::Offline => "The bot isn't answering. Check that Docker Desktop is running.",
            CallError::Refused => "The bot didn't accept the password. Paste the panel link again.",
            CallError::TooOld => "The bot can't do this yet. Update and restart it.",
            CallError::Other(why) => why,
        })
    }
}

impl Panel {
    /// From what the owner pasted: the link the bot prints when it starts
    /// (`http://127.0.0.1:3000/#token=…`), or just the password.
    pub fn from_link(pasted: &str) -> Result<Panel, String> {
        // The log line may be pasted whole.
        let text = pasted.split_whitespace().last().unwrap_or("");
        if text.is_empty() {
            return Err("Paste the panel link the bot printed.".into());
        }
        let Some((scheme, rest)) = text.split_once("://") else {
            return Self::new(DEFAULT_PORT, text);
        };
        if scheme != "http" {
            return Err("The link starts with http://".into());
        }
        let (host_port, after) = rest.split_once('/').unwrap_or((rest, ""));
        let (host, port) = match host_port.rsplit_once(':') {
            Some((host, port)) => (host, port.parse::<u16>().map_err(|_| "The link's port isn't a number.".to_owned())?),
            None => (host_port, 80),
        };
        if host != "127.0.0.1" && !host.eq_ignore_ascii_case("localhost") {
            return Err("Only a bot on this PC (127.0.0.1) can be connected.".into());
        }
        let token = after
            .split_once("#token=")
            .map(|(_, t)| t)
            .ok_or("The link has no password in it. Copy the whole line, up to the end.")?;
        Self::new(port, token)
    }

    fn new(port: u16, token: &str) -> Result<Panel, String> {
        // It goes into a header: printable ASCII only.
        if token.is_empty() || token.len() > 512 || !token.bytes().all(|b| b.is_ascii_graphic()) {
            return Err("That doesn't look like the panel password.".into());
        }
        Ok(Panel { port, token: token.to_owned() })
    }

    /// Is this the panel password (or the whole link with it in)?
    pub fn is_password(&self, typed: &str) -> bool {
        let typed = typed.trim();
        typed == self.token || typed.contains("#token=")
    }

    /// The panel's page, without the password (the browser remembers it).
    pub fn web_url(&self) -> String {
        format!("http://127.0.0.1:{}/", self.port)
    }

    /// One call. `path` starts with `/api/`.
    pub fn call(&self, method: &str, path: &str, body: Option<&Value>) -> Result<Value, CallError> {
        let other = |e: String| CallError::Other(e);
        let method = reqwest::Method::from_bytes(method.as_bytes()).map_err(|e| other(e.to_string()))?;
        if !path.starts_with("/api/") {
            return Err(other("not an API path".into()));
        }
        let client = reqwest::blocking::Client::builder()
            .timeout(TIMEOUT)
            .no_proxy()
            .redirect(reqwest::redirect::Policy::none())
            .build()
            .map_err(|e| other(format!("Couldn't start a connection: {e}")))?;
        let mut request = client
            .request(method, format!("http://127.0.0.1:{}{path}", self.port))
            .bearer_auth(&self.token);
        if let Some(body) = body {
            request = request.header("Content-Type", "application/json").body(body.to_string());
        }
        let response = request.send().map_err(|e| {
            if e.is_connect() || e.is_timeout() {
                CallError::Offline
            } else {
                other(format!("Couldn't reach the bot: {}", e.without_url()))
            }
        })?;
        let status = response.status();
        let answer: Option<Value> = response.text().ok().and_then(|t| serde_json::from_str(&t).ok());
        if status.is_success() {
            return answer.ok_or_else(|| other("The bot's answer makes no sense.".into()));
        }
        let said = answer.as_ref().and_then(|a| a["error"].as_str());
        Err(match (status.as_u16(), said) {
            (401, _) => CallError::Refused,
            (404, Some("Unknown API route.")) => CallError::TooOld,
            (_, Some(why)) => other(why.to_owned()),
            (_, None) => other(format!("The bot answered {status}.")),
        })
    }
}

fn file(dir: &Path) -> PathBuf {
    dir.join(FILE)
}

/// The saved connection, if there is one this Windows user can read.
pub fn load(dir: &Path) -> Option<Panel> {
    let plain = unprotect(&fs::read(file(dir)).ok()?)?;
    let text = String::from_utf8(plain).ok()?;
    let (port, token) = text.split_once('\n')?;
    Panel::new(port.parse().ok()?, token).ok()
}

pub fn save(dir: &Path, panel: &Panel) -> std::io::Result<()> {
    fs::create_dir_all(dir)?;
    let bytes = protect(format!("{}\n{}", panel.port, panel.token).as_bytes())
        .ok_or_else(|| std::io::Error::other("Windows couldn't encrypt it"))?;
    let temp = file(dir).with_extension("dat.tmp");
    fs::write(&temp, bytes)?;
    fs::rename(&temp, file(dir))
}

pub fn forget(dir: &Path) -> std::io::Result<()> {
    match fs::remove_file(file(dir)) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e),
        _ => Ok(()),
    }
}

#[cfg(windows)]
fn protect(bytes: &[u8]) -> Option<Vec<u8>> {
    dpapi(bytes, true)
}

#[cfg(windows)]
fn unprotect(bytes: &[u8]) -> Option<Vec<u8>> {
    dpapi(bytes, false)
}

/// Windows' own encryption for the signed-in user (DPAPI).
#[cfg(windows)]
fn dpapi(bytes: &[u8], protect: bool) -> Option<Vec<u8>> {
    use std::ptr::{null, null_mut};
    use windows_sys::Win32::{
        Foundation::LocalFree,
        Security::Cryptography::{CryptProtectData, CryptUnprotectData, CRYPTPROTECT_UI_FORBIDDEN, CRYPT_INTEGER_BLOB},
    };
    let input = CRYPT_INTEGER_BLOB { cbData: u32::try_from(bytes.len()).ok()?, pbData: bytes.as_ptr().cast_mut() };
    let mut out = CRYPT_INTEGER_BLOB { cbData: 0, pbData: null_mut() };
    // SAFETY: `input` points at `bytes`, which is only read; Windows fills
    // `out` with memory of its own, copied and freed below.
    unsafe {
        let ok = if protect {
            CryptProtectData(&input, null(), null(), null(), null(), CRYPTPROTECT_UI_FORBIDDEN, &mut out)
        } else {
            CryptUnprotectData(&input, null_mut(), null(), null(), null(), CRYPTPROTECT_UI_FORBIDDEN, &mut out)
        };
        if ok == 0 || out.pbData.is_null() {
            return None;
        }
        let result = std::slice::from_raw_parts(out.pbData, out.cbData as usize).to_vec();
        LocalFree(out.pbData.cast());
        Some(result)
    }
}

/// Banada Admin only ships for Windows; other systems are for test runs.
#[cfg(not(windows))]
fn protect(bytes: &[u8]) -> Option<Vec<u8>> {
    Some(bytes.to_vec())
}

#[cfg(not(windows))]
fn unprotect(bytes: &[u8]) -> Option<Vec<u8>> {
    Some(bytes.to_vec())
}

#[cfg(test)]
mod tests {
    use std::{
        io::{Read, Write},
        net::TcpListener,
    };

    use super::*;

    #[test]
    fn the_password_is_recognised_where_it_does_not_belong() {
        let panel = Panel::from_link("abc123").unwrap();
        assert!(panel.is_password(" abc123 "));
        assert!(panel.is_password("http://127.0.0.1:3000/#token=other"));
        assert!(!panel.is_password("a-link-token"));
    }

    #[test]
    fn only_a_bot_on_this_pc_can_be_connected() {
        let ok = Panel::from_link("  Web panel: http://127.0.0.1:3000/#token=abc_DEF-123\n").unwrap();
        assert_eq!(ok.web_url(), "http://127.0.0.1:3000/");
        assert_eq!(Panel::from_link("http://localhost:3100/#token=abc").unwrap().web_url(), "http://127.0.0.1:3100/");
        assert_eq!(Panel::from_link("abc123").unwrap().web_url(), "http://127.0.0.1:3000/");
        for bad in [
            "",
            "http://192.168.1.4:3000/#token=abc",
            "http://example.com/#token=abc",
            "http://127.0.0.1.example.com:3000/#token=abc",
            "http://127.0.0.1@example.com:3000/#token=abc",
            "http://example.com:80@127.0.0.1:3000/#token=abc",
            "https://127.0.0.1:3000/#token=abc",
            "http://127.0.0.1:3000/",
            "http://127.0.0.1:3000/#token=",
        ] {
            assert!(Panel::from_link(bad).is_err(), "{bad}");
        }
        assert!(!format!("{ok:?}").contains("abc"), "the password is never printed");
    }

    #[test]
    fn saved_loaded_and_forgotten() {
        let dir = std::env::temp_dir().join(format!("banada-botpanel-{}", std::process::id()));
        let panel = Panel::from_link("http://127.0.0.1:3000/#token=secret").unwrap();
        assert_eq!(load(&dir), None);
        save(&dir, &panel).unwrap();
        assert_eq!(load(&dir), Some(panel));
        forget(&dir).unwrap();
        forget(&dir).unwrap();
        assert_eq!(load(&dir), None);
        let _ = std::fs::remove_dir_all(dir);
    }

    /// One answer on a port of this PC; hands back what was asked.
    fn answer_once(reply: &'static str) -> (Panel, std::thread::JoinHandle<String>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let thread = std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let mut buf = [0u8; 4096];
            let n = stream.read(&mut buf).unwrap();
            stream.write_all(reply.as_bytes()).unwrap();
            String::from_utf8_lossy(&buf[..n]).into_owned()
        });
        (Panel::new(port, "secret").unwrap(), thread)
    }

    #[test]
    fn answers_and_errors_in_plain_words() {
        let (panel, asked) = answer_once("HTTP/1.1 200 OK\r\nContent-Length: 10\r\nConnection: close\r\n\r\n{\"ok\":true}");
        let got = panel.call("GET", "/api/status", None);
        let asked = asked.join().unwrap().to_ascii_lowercase();
        assert!(asked.starts_with("get /api/status "));
        assert!(asked.contains("authorization: bearer secret"));
        // (Content-Length cuts the body short on purpose.)
        assert!(got.is_err());

        for (reply, want) in [
            ("HTTP/1.1 401 Unauthorized\r\nContent-Length: 0\r\nConnection: close\r\n\r\n", CallError::Refused),
            (
                "HTTP/1.1 404 Not Found\r\nContent-Length: 30\r\nConnection: close\r\n\r\n{\"error\":\"Unknown API route.\"}",
                CallError::TooOld,
            ),
            (
                "HTTP/1.1 400 Bad Request\r\nContent-Length: 16\r\nConnection: close\r\n\r\n{\"error\":\"Nope\"}",
                CallError::Other("Nope".into()),
            ),
            (
                "HTTP/1.1 302 Found\r\nLocation: http://example.com/\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
                CallError::Other("The bot answered 302 Found.".into()),
            ),
        ] {
            let (panel, asked) = answer_once(reply);
            assert_eq!(panel.call("GET", "/api/status", None), Err(want));
            asked.join().unwrap();
        }
    }

    #[test]
    fn a_bot_that_is_off_says_so() {
        let port = TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
        let panel = Panel::new(port, "secret").unwrap();
        assert_eq!(panel.call("GET", "/api/status", None), Err(CallError::Offline));
    }
}

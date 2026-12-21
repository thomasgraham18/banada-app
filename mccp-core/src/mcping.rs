//! Ask a Minecraft server how it is doing, the way the game's own server
//! list does (Server List Ping, Minecraft 1.7 and on): is it up, and how
//! many are playing. No login, and nothing about the player is sent.
//!
//! The answer comes off the internet, so it is size-capped, time-capped and
//! only two numbers are taken from it.

use std::{
    io::{self, Read, Write},
    net::{TcpStream, ToSocketAddrs},
    time::{Duration, Instant},
};

const DEFAULT_PORT: u16 = 25565;
/// The whole question and answer may take this long.
const PATIENCE: Duration = Duration::from_secs(6);
/// The answer holds the server's icon, so it can be tens of KB.
const MAX_ANSWER: usize = 1024 * 1024;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Online {
    pub players: u32,
    pub max: u32,
}

/// Ask the server at `address` ("host" or "host:port"). Blocks for a few
/// seconds at worst (plus the system's name lookup). An error means it
/// can't be reached from here, or isn't a Minecraft server.
pub fn ping(address: &str) -> io::Result<Online> {
    let (host, port) = match address.rsplit_once(':') {
        Some((host, port)) => (host.to_owned(), port.parse().map_err(|_| bad("not a port"))?),
        // Like the game: without a port, the domain may name another server.
        None => srv_record(address).unwrap_or_else(|| (address.to_owned(), DEFAULT_PORT)),
    };
    let deadline = Instant::now() + PATIENCE;
    let mut last = bad("no address for that name");
    for addr in (host.as_str(), port).to_socket_addrs()? {
        let Some(left) = left(deadline) else { break };
        // Half of what's left, so a dead IPv6 address leaves time for IPv4.
        match TcpStream::connect_timeout(&addr, (left / 2).max(Duration::from_millis(1))) {
            Ok(stream) => return ask(&mut Timed { stream, deadline }, &host, port),
            Err(e) => last = e,
        }
    }
    Err(last)
}

fn bad(why: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, why)
}

fn left(deadline: Instant) -> Option<Duration> {
    deadline.checked_duration_since(Instant::now()).filter(|d| !d.is_zero())
}

/// A stream whose every read and write must end by one deadline, so a server
/// that sends a byte now and then can't hold us.
struct Timed {
    stream: TcpStream,
    deadline: Instant,
}

impl Timed {
    fn time(&self) -> io::Result<Duration> {
        left(self.deadline).ok_or_else(|| io::ErrorKind::TimedOut.into())
    }
}

impl Read for Timed {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        self.stream.set_read_timeout(Some(self.time()?))?;
        self.stream.read(buf)
    }
}

impl Write for Timed {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        self.stream.set_write_timeout(Some(self.time()?))?;
        self.stream.write(buf)
    }
    fn flush(&mut self) -> io::Result<()> {
        self.stream.flush()
    }
}

fn ask(stream: &mut (impl Read + Write), host: &str, port: u16) -> io::Result<Online> {
    // Handshake: packet 0, protocol "just asking" (-1), address, port, next state 1 (status).
    let mut hello = vec![0];
    put_varint(&mut hello, -1);
    put_varint(&mut hello, host.len() as i32);
    hello.extend(host.as_bytes());
    hello.extend(port.to_be_bytes());
    hello.push(1);
    let mut out = Vec::new();
    put_varint(&mut out, hello.len() as i32);
    out.extend(hello);
    // Status request: an empty packet 0.
    out.extend([1, 0]);
    stream.write_all(&out)?;

    let size = |n: i32| usize::try_from(n).ok().filter(|n| *n <= MAX_ANSWER).ok_or_else(|| bad("answer too big"));
    size(get_varint(stream)?)?;
    if get_varint(stream)? != 0 {
        return Err(bad("not a status answer"));
    }
    let len = size(get_varint(stream)?)?;
    let mut text = Vec::new();
    stream.take(len as u64).read_to_end(&mut text)?;
    if text.len() < len {
        return Err(io::ErrorKind::UnexpectedEof.into());
    }
    parse(&text)
}

fn parse(json: &[u8]) -> io::Result<Online> {
    let v: serde_json::Value = serde_json::from_slice(json).map_err(|_| bad("not a status answer"))?;
    if !v.is_object() {
        return Err(bad("not a status answer"));
    }
    // A server may hide its players: then it is just up.
    let number = |key: &str| v["players"][key].as_u64().and_then(|n| u32::try_from(n).ok()).unwrap_or(0);
    Ok(Online { players: number("online"), max: number("max") })
}

fn put_varint(out: &mut Vec<u8>, value: i32) {
    let mut v = value as u32;
    while v >= 0x80 {
        out.push(v as u8 | 0x80);
        v >>= 7;
    }
    out.push(v as u8);
}

fn get_varint(from: &mut impl Read) -> io::Result<i32> {
    let mut value = 0u32;
    for shift in (0..35).step_by(7) {
        let mut byte = [0u8];
        from.read_exact(&mut byte)?;
        value |= u32::from(byte[0] & 0x7f) << shift;
        if byte[0] & 0x80 == 0 {
            return Ok(value as i32);
        }
    }
    Err(bad("not a Minecraft server"))
}

/// Where `_minecraft._tcp.<host>` points, if the domain has that record.
#[cfg(windows)]
fn srv_record(host: &str) -> Option<(String, u16)> {
    use windows_sys::Win32::NetworkManagement::Dns::{DnsFree, DnsFreeRecordList, DnsQuery_W, DNS_QUERY_STANDARD, DNS_RECORDW, DNS_TYPE_SRV};
    // An IP address has no records.
    if host.parse::<std::net::IpAddr>().is_ok() {
        return None;
    }
    let name: Vec<u16> = format!("_minecraft._tcp.{host}").encode_utf16().chain(Some(0)).collect();
    let mut list: *mut DNS_RECORDW = std::ptr::null_mut();
    // SAFETY: `name` is NUL-terminated; on success `list` is a record list
    // that stays valid until DnsFree below.
    unsafe {
        let status = DnsQuery_W(name.as_ptr(), DNS_TYPE_SRV, DNS_QUERY_STANDARD, std::ptr::null_mut(), (&raw mut list).cast(), std::ptr::null_mut());
        if status != 0 || list.is_null() {
            return None;
        }
        let mut found = None;
        let mut record = list;
        while !record.is_null() && found.is_none() {
            if (*record).wType == DNS_TYPE_SRV {
                let srv = (*record).Data.SRV;
                if !srv.pNameTarget.is_null() {
                    let len = (0..256).take_while(|i| *srv.pNameTarget.add(*i) != 0).count();
                    let target = String::from_utf16_lossy(std::slice::from_raw_parts(srv.pNameTarget, len));
                    let target = target.trim_end_matches('.');
                    if !target.is_empty() && srv.wPort != 0 {
                        found = Some((target.to_owned(), srv.wPort));
                    }
                }
            }
            record = (*record).pNext;
        }
        DnsFree(list.cast(), DnsFreeRecordList);
        found
    }
}

#[cfg(not(windows))]
fn srv_record(_host: &str) -> Option<(String, u16)> {
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::TcpListener;

    /// A one-visit server that checks the question and sends `answer`.
    fn serve(answer: Vec<u8>) -> String {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        std::thread::spawn(move || {
            let (mut s, _) = listener.accept().unwrap();
            let len = get_varint(&mut s).unwrap();
            let mut hello = vec![0u8; len as usize];
            s.read_exact(&mut hello).unwrap();
            assert_eq!((hello[0], *hello.last().unwrap()), (0, 1));
            assert!(hello.windows(9).any(|w| w == b"127.0.0.1"));
            let mut request = [0u8; 2];
            s.read_exact(&mut request).unwrap();
            assert_eq!(request, [1, 0]);
            let _ = s.write_all(&answer);
        });
        addr.to_string()
    }

    fn packet(json: &str) -> Vec<u8> {
        let mut body = vec![0];
        put_varint(&mut body, json.len() as i32);
        body.extend(json.as_bytes());
        let mut out = Vec::new();
        put_varint(&mut out, body.len() as i32);
        out.extend(body);
        out
    }

    #[test]
    fn reads_who_is_playing() {
        let icon = "x".repeat(40_000);
        let at = serve(packet(&format!(r#"{{"players":{{"online":3,"max":20}},"favicon":"{icon}"}}"#)));
        assert_eq!(ping(&at).unwrap(), Online { players: 3, max: 20 });
        let hidden = serve(packet(r#"{"description":"hi"}"#));
        assert_eq!(ping(&hidden).unwrap(), Online { players: 0, max: 0 });
    }

    #[test]
    fn anything_else_is_an_error() {
        for answer in [b"HTTP/1.1 400 Bad Request\r\n\r\n".to_vec(), vec![0xff; 20], packet("[]"), packet("nope"), Vec::new()] {
            assert!(ping(&serve(answer)).is_err());
        }
        // Says it is long, then hangs up.
        let mut short = packet(r#"{"players":{}}"#);
        short.truncate(8);
        assert!(ping(&serve(short)).is_err());
        assert!(ping("127.0.0.1:notaport").is_err());
        // Nobody listens there.
        let free = TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap();
        assert!(ping(&free.to_string()).is_err());
    }

    #[test]
    fn varints_round_trip() {
        for n in [0, 1, 127, 128, 25565, i32::MAX, -1] {
            let mut out = Vec::new();
            put_varint(&mut out, n);
            assert_eq!(get_varint(&mut out.as_slice()).unwrap(), n);
        }
    }
}

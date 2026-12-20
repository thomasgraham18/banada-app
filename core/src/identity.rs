//! Who is asking: the small label Banada sends with every request to its own
//! site, so the owner can see which friends use the app and what they fetch.
//!
//! It is two plain headers and nothing else:
//! * `X-Banada-Id`: a random install id (made once, never tied to the PC or
//!   the person; the owner decides which friend an id belongs to);
//! * `X-Banada-Version`: the app version.
//!
//! The server only ever reads these to write its own usage log. They are
//! never trusted for anything else (anyone can send any header).

use reqwest::header::{HeaderMap, HeaderName, HeaderValue};

pub const ID_HEADER: &str = "x-banada-id";
pub const VERSION_HEADER: &str = "x-banada-version";

/// Longest label kept, in characters.
pub const MAX_NAME_CHARS: usize = 32;

const ID_LEN: usize = 32;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClientId {
    /// 32 lowercase hex digits (see `new_install_id`).
    pub install_id: String,
    pub version: String,
}

/// A fresh random install id.
pub fn new_install_id() -> String {
    let mut bytes = [0u8; ID_LEN / 2];
    // getrandom only fails if the OS has no randomness; a fixed fallback
    // would make every friend look like one person, so use the clock then.
    if getrandom::fill(&mut bytes).is_err() {
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_nanos());
        bytes.copy_from_slice(&now.to_le_bytes());
    }
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// Is `id` the shape `new_install_id` makes? (Anything else is ignored.)
pub fn is_valid_install_id(id: &str) -> bool {
    id.len() == ID_LEN && id.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

/// Tidy a label the owner typed: trim, drop control characters, cut to the limit.
/// `None` if nothing is left.
pub fn clean_name(text: &str) -> Option<String> {
    let name: String = text.chars().filter(|c| !c.is_control()).collect();
    let name: String = name.trim().chars().take(MAX_NAME_CHARS).collect();
    let name = name.trim().to_owned();
    (!name.is_empty()).then_some(name)
}

impl ClientId {
    /// The headers to send. A bad install id sends none of the id headers.
    pub fn headers(&self) -> HeaderMap {
        let mut map = HeaderMap::new();
        let mut put = |name: &'static str, value: &str| {
            if let Ok(v) = HeaderValue::from_str(value) {
                map.insert(HeaderName::from_static(name), v);
            }
        };
        if is_valid_install_id(&self.install_id) {
            put(ID_HEADER, &self.install_id);
        }
        put(VERSION_HEADER, &self.version.chars().take(32).collect::<String>());
        map
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn install_ids_are_valid_and_differ() {
        let (a, b) = (new_install_id(), new_install_id());
        assert!(is_valid_install_id(&a));
        assert_ne!(a, b);
        assert!(!is_valid_install_id("nope"));
    }

    #[test]
    fn labels_are_cleaned() {
        assert_eq!(clean_name("  Alex \n"), Some("Alex".into()));
        assert_eq!(clean_name("   "), None);
        assert_eq!(clean_name(&"x".repeat(100)).unwrap().chars().count(), MAX_NAME_CHARS);
    }

    #[test]
    fn headers_carry_the_label() {
        let id = ClientId { install_id: new_install_id(), version: "0.5.0".into() };
        let h = id.headers();
        assert_eq!(h.get(ID_HEADER).unwrap(), id.install_id.as_str());
        assert_eq!(h.get(VERSION_HEADER).unwrap(), "0.5.0");
        let bad = ClientId { install_id: "x".into(), ..id };
        assert!(bad.headers().get(ID_HEADER).is_none());
    }
}

//! Who is asking: the small label Banada sends with every request to its own
//! site, so the owner can see which friends use the app and what they fetch.
//!
//! It is plain headers and nothing else:
//! * `X-Banada-Id`: a random install id (made once, never tied to the PC or
//!   the person; the owner decides which friend an id belongs to);
//! * `X-Banada-Version`: the app version;
//! * `X-Banada-No-Usage: 1` when the player turned the usage log off.
//!
//! The id is also how the owner lets a PC get packs: with access control on,
//! the server only hands the pack list, manifests and files to approved ids.
//! It works like a password made on the friend's PC: 128 random bits, sent
//! only over HTTPS to Banada's own site. So it is always sent there, and the
//! player's switch only asks the server not to log what they fetch.
//!
//! Because of that the id is never shown. What a friend reads out to the
//! owner is the PC's `public_code`, which is made from it and lets nobody in.

use reqwest::header::{HeaderMap, HeaderName, HeaderValue};
use sha2::{Digest, Sha256};

pub const ID_HEADER: &str = "x-banada-id";
pub const VERSION_HEADER: &str = "x-banada-version";
pub const NO_USAGE_HEADER: &str = "x-banada-no-usage";

/// Longest label kept, in characters.
pub const MAX_NAME_CHARS: usize = 32;

const ID_LEN: usize = 32;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClientId {
    /// 32 lowercase hex digits (see `new_install_id`).
    pub install_id: String,
    pub version: String,
    /// False when the player asked the site not to log their requests.
    pub usage: bool,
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

/// How many hex digits `public_code` has.
const CODE_DIGITS: usize = 12;

fn grouped(digits: &str) -> String {
    format!("{}-{}-{}", &digits[..4], &digits[4..8], &digits[8..])
}

/// The short code of a PC, as `ab12-cd34-ef56`: safe to show and to send.
pub fn public_code(install_id: &str) -> String {
    let hash = Sha256::digest(format!("banada-pc-code:{install_id}").as_bytes());
    let digits: String = hash.iter().take(CODE_DIGITS / 2).map(|b| format!("{b:02x}")).collect();
    grouped(&digits)
}

/// A typed or pasted `public_code` (any case, with or without the dashes), in
/// its usual shape. `None`: it isn't one.
pub fn read_code(text: &str) -> Option<String> {
    let digits: String = text.chars().filter(|c| *c != '-' && !c.is_whitespace()).map(|c| c.to_ascii_lowercase()).collect();
    (digits.len() == CODE_DIGITS && digits.bytes().all(|b| b.is_ascii_hexdigit())).then(|| grouped(&digits))
}

/// `text` without the invisible marks that turn writing around. A Discord name
/// with one in it printed the words after it backwards.
pub fn plain_direction(text: &str) -> String {
    let turns = |c: char| matches!(c, '\u{61c}' | '\u{200e}' | '\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}');
    text.chars().filter(|&c| !turns(c)).collect()
}

/// Tidy a label the owner typed: trim, drop control characters, cut to the limit.
/// `None` if nothing is left.
pub fn clean_name(text: &str) -> Option<String> {
    let name: String = plain_direction(text).chars().filter(|c| !c.is_control()).collect();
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
        if !self.usage {
            put(NO_USAGE_HEADER, "1");
        }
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
    fn the_short_code_is_fixed_and_is_not_part_of_the_id() {
        let id = "0123456789abcdef0123456789abcdef";
        let code = public_code(id);
        assert_eq!(code, public_code(id));
        assert_eq!(code.len(), CODE_DIGITS + 2);
        assert_eq!(read_code(&code).as_deref(), Some(code.as_str()));
        assert!(!id.contains(&code.replace('-', "")), "made from the id, not cut out of it");
        assert_ne!(code, public_code(&"a".repeat(32)));
    }

    #[test]
    fn a_typed_code_is_tidied() {
        assert_eq!(read_code(" AB12 cd34-EF56 ").as_deref(), Some("ab12-cd34-ef56"));
        assert_eq!(read_code("ab12cd34ef56").as_deref(), Some("ab12-cd34-ef56"));
        for bad in ["", "ab12-cd34-ef5", "ab12-cd34-ef567", "ab12-cd34-efgh", &"a".repeat(32)] {
            assert_eq!(read_code(bad), None, "{bad}");
        }
    }

    #[test]
    fn labels_are_cleaned() {
        assert_eq!(clean_name("  Alex \n"), Some("Alex".into()));
        assert_eq!(clean_name("   "), None);
        assert_eq!(clean_name(&"x".repeat(100)).unwrap().chars().count(), MAX_NAME_CHARS);
    }

    #[test]
    fn headers_carry_the_label() {
        let id = ClientId { install_id: new_install_id(), version: "0.5.0".into(), usage: true };
        let h = id.headers();
        assert_eq!(h.get(ID_HEADER).unwrap(), id.install_id.as_str());
        assert_eq!(h.get(VERSION_HEADER).unwrap(), "0.5.0");
        assert!(h.get(NO_USAGE_HEADER).is_none());
        let quiet = ClientId { usage: false, ..id.clone() };
        assert_eq!(quiet.headers().get(NO_USAGE_HEADER).unwrap(), "1");
        assert_eq!(quiet.headers().get(ID_HEADER).unwrap(), id.install_id.as_str());
        let bad = ClientId { install_id: "x".into(), ..id };
        assert!(bad.headers().get(ID_HEADER).is_none());
    }
}

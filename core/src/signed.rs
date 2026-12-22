//! Signed content: `catalog.json` and every manifest come with a detached
//! ed25519 signature next to them (`catalog.json.sig`, `<id>.json.sig`), 128
//! hex characters over the file's *exact bytes*. The admin tool signs with
//! the owner's content key; the app has the matching public key built in
//! (`client/content_pubkey.txt`) and checks the signature before parsing.
//! Blobs need no signature: the signed manifest names their SHA-256.
//!
//! The content key is separate from the release key (`update`), so a leak
//! of one doesn't let anyone fake the other.

use ed25519_dalek::Signature;
pub use ed25519_dalek::VerifyingKey;

use crate::{
    error::{Error, Result},
    update::hex_bytes,
};

/// A signature file is 128 hex characters (plus maybe a newline).
pub const MAX_SIG_BYTES: u64 = 1024;

/// The file a signature is kept in, next to what it signs.
pub fn sig_path(path: &str) -> String {
    format!("{path}.sig")
}

/// The content public key: 64 hex characters.
pub fn parse_key(text: &str) -> Result<VerifyingKey> {
    let bytes: [u8; 32] = hex_bytes(text.trim())
        .ok_or_else(|| Error::ContentRejected("the content public key isn't 64 hex characters".into()))?;
    VerifyingKey::from_bytes(&bytes)
        .map_err(|_| Error::ContentRejected("the content public key isn't a valid ed25519 key".into()))
}

/// Check `sig` (a signature file's contents) against `key` over the exact
/// `bytes`. Only then may the bytes be parsed.
pub fn check(what: &str, bytes: &[u8], sig: &[u8], key: &VerifyingKey) -> Result<()> {
    let bad = |why: &str| Error::ContentRejected(format!("{what}: {why}"));
    let text = std::str::from_utf8(sig).map_err(|_| bad("the signature file isn't text"))?;
    let sig: [u8; 64] = hex_bytes(text.trim()).ok_or_else(|| bad("the signature isn't 128 hex characters"))?;
    key.verify_strict(bytes, &Signature::from_bytes(&sig))
        .map_err(|_| bad("the signature doesn't match (changed, or signed with another key)"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::update::to_hex;
    use ed25519_dalek::{Signer, SigningKey};

    fn key(seed: u8) -> SigningKey {
        SigningKey::from_bytes(&[seed; 32])
    }

    #[test]
    fn only_the_exact_bytes_signed_with_the_right_key_pass() {
        let k = key(7);
        let data = br#"{"schema_version": 1}"#;
        let sig = to_hex(&k.sign(data).to_bytes());
        let public = k.verifying_key();
        assert!(check("catalog", data, sig.as_bytes(), &public).is_ok());
        assert!(check("catalog", data, format!("{sig}\r\n").as_bytes(), &public).is_ok());
        // Changed by one byte.
        assert!(matches!(
            check("catalog", br#"{"schema_version": 2}"#, sig.as_bytes(), &public),
            Err(Error::ContentRejected(_))
        ));
        // Signed with another key.
        let other = to_hex(&key(8).sign(data).to_bytes());
        assert!(check("catalog", data, other.as_bytes(), &public).is_err());
        // Not a signature at all.
        assert!(check("catalog", data, b"<html>404</html>", &public).is_err());
        assert!(check("catalog", data, b"", &public).is_err());
    }

    #[test]
    fn public_keys_are_64_hex_characters() {
        let k = key(3);
        let text = to_hex(k.verifying_key().as_bytes());
        assert_eq!(parse_key(&format!("{text}\n")).unwrap(), k.verifying_key());
        assert!(parse_key("abc").is_err());
    }
}

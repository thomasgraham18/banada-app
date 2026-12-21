//! A seal on a small file: an HMAC (SHA-256) keyed with the install id, so a
//! file edited by hand, or copied from another PC, is noticed. It is not a
//! secret from the player, whose own PC holds the key: only for things that
//! don't matter beyond the fun of them.

use sha2::{Digest, Sha256};

fn hmac_sha256(key: &[u8], message: &[u8]) -> [u8; 32] {
    const BLOCK: usize = 64;
    let mut padded = [0u8; BLOCK];
    if key.len() > BLOCK {
        padded[..32].copy_from_slice(&Sha256::digest(key));
    } else {
        padded[..key.len()].copy_from_slice(key);
    }
    let inner = Sha256::new().chain_update(padded.map(|b| b ^ 0x36)).chain_update(message).finalize();
    Sha256::new().chain_update(padded.map(|b| b ^ 0x5c)).chain_update(inner).finalize().into()
}

/// The seal for these bytes on this install, as 64 hex digits.
pub fn seal(purpose: &str, install_id: &str, bytes: &[u8]) -> String {
    hmac_sha256(format!("{purpose}:{install_id}").as_bytes(), bytes).iter().map(|b| format!("{b:02x}")).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hex(bytes: [u8; 32]) -> String {
        bytes.iter().map(|b| format!("{b:02x}")).collect()
    }

    #[test]
    fn matches_the_standards_examples() {
        // RFC 4231, cases 2 and 6 (a key longer than a block).
        assert_eq!(
            hex(hmac_sha256(b"Jefe", b"what do ya want for nothing?")),
            "5bdcc146bf60754e6a042426089575c75a003f089d2739839dec58b964ec3843"
        );
        assert_eq!(
            hex(hmac_sha256(&[0xaa; 131], b"Test Using Larger Than Block-Size Key - Hash Key First")),
            "60e431591ee0b67f0d8a26aacbf5b77f8e0bc6213728c5140546040f0ee37f54"
        );
    }

    #[test]
    fn another_pc_or_another_byte_breaks_it() {
        let ours = seal("igloo", "a", b"shells 5");
        assert_eq!(ours, seal("igloo", "a", b"shells 5"));
        assert_ne!(ours, seal("igloo", "b", b"shells 5"));
        assert_ne!(ours, seal("igloo", "a", b"shells 6"));
    }
}

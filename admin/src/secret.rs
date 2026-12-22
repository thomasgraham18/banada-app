//! How Admin keeps a password or a key at rest: Windows' own encryption for
//! the signed-in user (DPAPI). Used for the bot's panel password (`botpanel`)
//! and the picture service's key (`pictures`).
//!
//! It keeps them from other users and from copies of the file, not from a
//! program already running as this Windows user.

#[cfg(windows)]
pub(crate) fn protect(bytes: &[u8]) -> Option<Vec<u8>> {
    dpapi(bytes, true)
}

#[cfg(windows)]
pub(crate) fn unprotect(bytes: &[u8]) -> Option<Vec<u8>> {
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
pub(crate) fn protect(bytes: &[u8]) -> Option<Vec<u8>> {
    Some(bytes.to_vec())
}

#[cfg(not(windows))]
pub(crate) fn unprotect(bytes: &[u8]) -> Option<Vec<u8>> {
    Some(bytes.to_vec())
}

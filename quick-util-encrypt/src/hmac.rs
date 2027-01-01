//! Keyed message authentication codes (HMAC).

use hmac::{EagerHash, Hmac, KeyInit, Mac};
use md5::Md5;
use sha1::Sha1;
use sha2::{Sha256, Sha512};

use crate::random::constant_time_eq;

fn tag<D, const N: usize>(key: &[u8], data: &[u8]) -> [u8; N]
where
    D: EagerHash,
    Hmac<D>: KeyInit + Mac,
{
    let mut mac =
        <Hmac<D> as KeyInit>::new_from_slice(key).expect("HMAC accepts keys of any length");
    mac.update(data);
    let output = mac.finalize().into_bytes();
    let mut bytes = [0u8; N];
    bytes.copy_from_slice(output.as_slice());
    bytes
}

/// Computes HMAC-MD5 of `data` with `key`.
///
/// MD5 is not collision resistant; use this only for compatibility with existing
/// protocols. Prefer [`hmac_sha256`].
pub fn hmac_md5(key: &[u8], data: &[u8]) -> [u8; 16] {
    tag::<Md5, 16>(key, data)
}

/// Computes HMAC-SHA1 of `data` with `key`.
///
/// SHA-1 is not collision resistant; use this only for compatibility with existing
/// protocols. Prefer [`hmac_sha256`].
pub fn hmac_sha1(key: &[u8], data: &[u8]) -> [u8; 20] {
    tag::<Sha1, 20>(key, data)
}

/// Computes HMAC-SHA256 of `data` with `key`.
pub fn hmac_sha256(key: &[u8], data: &[u8]) -> [u8; 32] {
    tag::<Sha256, 32>(key, data)
}

/// Computes HMAC-SHA512 of `data` with `key`.
pub fn hmac_sha512(key: &[u8], data: &[u8]) -> [u8; 64] {
    tag::<Sha512, 64>(key, data)
}

/// Verifies an HMAC-MD5 tag in constant time.
///
/// `expected` is the raw tag (16 bytes), not its hex or Base64 text.
pub fn verify_hmac_md5(key: &[u8], data: &[u8], expected: &[u8]) -> bool {
    constant_time_eq(&hmac_md5(key, data), expected)
}

/// Verifies an HMAC-SHA1 tag in constant time.
///
/// `expected` is the raw tag (20 bytes), not its hex or Base64 text.
pub fn verify_hmac_sha1(key: &[u8], data: &[u8], expected: &[u8]) -> bool {
    constant_time_eq(&hmac_sha1(key, data), expected)
}

/// Verifies an HMAC-SHA256 tag in constant time.
///
/// `expected` is the raw tag (32 bytes), not its hex or Base64 text.
pub fn verify_hmac_sha256(key: &[u8], data: &[u8], expected: &[u8]) -> bool {
    constant_time_eq(&hmac_sha256(key, data), expected)
}

/// Verifies an HMAC-SHA512 tag in constant time.
///
/// `expected` is the raw tag (64 bytes), not its hex or Base64 text.
pub fn verify_hmac_sha512(key: &[u8], data: &[u8], expected: &[u8]) -> bool {
    constant_time_eq(&hmac_sha512(key, data), expected)
}

#[cfg(test)]
mod test {
    use quick_util_encode::hex_encode;

    use super::*;
    use crate::test_support::ensure_eq;

    const KEY: &[u8] = b"key";
    const DATA: &[u8] = b"The quick brown fox jumps over the lazy dog";

    #[test]
    fn hmacs_match_known_vectors() -> Result<(), String> {
        ensure_eq(
            hex_encode(&hmac_md5(KEY, DATA)),
            "80070713463e7749b90c2dc24911e275",
        )?;
        ensure_eq(
            hex_encode(&hmac_sha1(KEY, DATA)),
            "de7c9b85b8b78aa6bc8a7a36f70a90701c9db4d9",
        )?;
        ensure_eq(
            hex_encode(&hmac_sha256(KEY, DATA)),
            "f7bc83f430538424b13298e6aa6fb143ef4d59a14946175997479dbc2d1a3cd8",
        )?;
        ensure_eq(
            hex_encode(&hmac_sha512(KEY, DATA)),
            "b42af09057bac1e2d41708e48a902e09b5ff7f12ab428a4fe86653c73dd248fb82f948a549f7b791a5b41915ee4d1ec3935357e4e2317250d0372afa2ebeeb3a",
        )?;
        Ok(())
    }

    #[test]
    fn verify_accepts_only_the_matching_tag() -> Result<(), String> {
        let tag = hmac_sha256(KEY, DATA);
        ensure_eq(verify_hmac_sha256(KEY, DATA, &tag), true)?;
        ensure_eq(verify_hmac_sha256(KEY, b"other", &tag), false)?;
        ensure_eq(verify_hmac_sha256(b"other", DATA, &tag), false)?;
        ensure_eq(verify_hmac_sha256(KEY, DATA, &tag[..31]), false)?;
        ensure_eq(verify_hmac_sha256(KEY, DATA, &[]), false)?;
        Ok(())
    }
}

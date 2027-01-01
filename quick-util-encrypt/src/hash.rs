//! Cryptographic hash functions.

use md5::Md5;
use sha1::Sha1;
use sha2::{Digest, Sha256, Sha512};

fn copy_digest<const N: usize>(source: &[u8]) -> [u8; N] {
    let mut bytes = [0u8; N];
    bytes.copy_from_slice(source);
    bytes
}

/// Computes the MD5 digest of `data`.
///
/// MD5 is not collision resistant; use it only for compatibility with existing
/// protocols or non-security checksums. Prefer [`sha256`].
pub fn md5(data: impl AsRef<[u8]>) -> [u8; 16] {
    let output = Md5::digest(data);
    copy_digest(output.as_slice())
}

/// Computes the SHA-1 digest of `data`.
///
/// SHA-1 is not collision resistant; use it only for compatibility with existing
/// protocols. Prefer [`sha256`].
pub fn sha1(data: impl AsRef<[u8]>) -> [u8; 20] {
    let output = Sha1::digest(data);
    copy_digest(output.as_slice())
}

/// Computes the SHA-256 digest of `data`.
pub fn sha256(data: impl AsRef<[u8]>) -> [u8; 32] {
    let output = Sha256::digest(data);
    copy_digest(output.as_slice())
}

/// Computes the SHA-512 digest of `data`.
pub fn sha512(data: impl AsRef<[u8]>) -> [u8; 64] {
    let output = Sha512::digest(data);
    copy_digest(output.as_slice())
}

#[cfg(test)]
mod test {
    use quick_util_encode::hex_encode;

    use super::*;
    use crate::test_support::ensure_eq;

    #[test]
    fn hashes_match_known_vectors() -> Result<(), String> {
        ensure_eq(hex_encode(&md5("")), "d41d8cd98f00b204e9800998ecf8427e")?;
        ensure_eq(hex_encode(&md5("abc")), "900150983cd24fb0d6963f7d28e17f72")?;
        ensure_eq(
            hex_encode(&sha1("abc")),
            "a9993e364706816aba3e25717850c26c9cd0d89d",
        )?;
        ensure_eq(
            hex_encode(&sha256("abc")),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad",
        )?;
        ensure_eq(
            hex_encode(&sha256("")),
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855",
        )?;
        ensure_eq(
            hex_encode(&sha512("abc")),
            "ddaf35a193617abacc417349ae20413112e6fa4e89a97ea20a9eeee64b55d39a2192992a274fc1a836ba3c23a3feebbd454d4423643ce80e2a9ac94fa54ca49f",
        )?;
        Ok(())
    }

    #[test]
    fn hashes_accept_bytes_and_strings() -> Result<(), String> {
        ensure_eq(sha256(b"abc"), sha256("abc"))?;
        ensure_eq(sha256(b"abc"), sha256(String::from("abc")))?;
        Ok(())
    }
}

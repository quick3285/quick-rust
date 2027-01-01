//! Random byte generation and constant-time comparison.

use subtle::ConstantTimeEq;

use crate::EncryptError;

pub(crate) fn fill_random(destination: &mut [u8]) -> Result<(), EncryptError> {
    getrandom::fill(destination).map_err(|error| EncryptError::RandomUnavailable {
        message: error.to_string(),
    })
}

/// Fills a new vector of `len` bytes from the operating system's secure random source.
///
/// # Errors
///
/// Returns [`EncryptError::RandomUnavailable`] when the operating system random
/// source cannot be read.
pub fn random_bytes(len: usize) -> Result<Vec<u8>, EncryptError> {
    let mut bytes = vec![0u8; len];
    fill_random(&mut bytes)?;
    Ok(bytes)
}

/// Compares two byte slices without leaking their contents through timing.
///
/// Slices of different lengths are always unequal; the lengths themselves are not
/// treated as secret.
pub fn constant_time_eq(left: &[u8], right: &[u8]) -> bool {
    left.len() == right.len() && bool::from(left.ct_eq(right))
}

#[cfg(test)]
mod test {
    use super::*;
    use crate::test_support::ensure_eq;

    #[test]
    fn random_bytes_returns_requested_length() -> Result<(), String> {
        ensure_eq(random_bytes(0).map_err(|e| e.to_string())?.len(), 0)?;
        ensure_eq(random_bytes(32).map_err(|e| e.to_string())?.len(), 32)?;
        Ok(())
    }

    #[test]
    fn constant_time_eq_matches_equality() -> Result<(), String> {
        ensure_eq(constant_time_eq(b"abc", b"abc"), true)?;
        ensure_eq(constant_time_eq(b"abc", b"abd"), false)?;
        ensure_eq(constant_time_eq(b"abc", b"ab"), false)?;
        ensure_eq(constant_time_eq(b"", b""), true)?;
        Ok(())
    }
}

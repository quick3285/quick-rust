//! Base64 encoding and decoding.
//!
//! Encoding always emits padding. Decoding accepts input with or without
//! padding, but rejects whitespace and non-alphabet characters.

use base64::Engine;
use base64::engine::general_purpose::{STANDARD, STANDARD_NO_PAD, URL_SAFE, URL_SAFE_NO_PAD};

use crate::EncodeError;

/// Encodes bytes as standard Base64 with padding.
pub fn base64_encode(bytes: &[u8]) -> String {
    STANDARD.encode(bytes)
}

/// Decodes standard Base64, accepting input with or without padding.
pub fn base64_decode(value: &str) -> Result<Vec<u8>, EncodeError> {
    STANDARD
        .decode(value)
        .or_else(|_| STANDARD_NO_PAD.decode(value))
        .map_err(|_| EncodeError::InvalidBase64)
}

/// Encodes bytes as URL-safe Base64 with padding.
pub fn base64_url_encode(bytes: &[u8]) -> String {
    URL_SAFE.encode(bytes)
}

/// Decodes URL-safe Base64, accepting input with or without padding.
pub fn base64_url_decode(value: &str) -> Result<Vec<u8>, EncodeError> {
    URL_SAFE
        .decode(value)
        .or_else(|_| URL_SAFE_NO_PAD.decode(value))
        .map_err(|_| EncodeError::InvalidBase64)
}

#[cfg(test)]
mod test {
    use super::*;
    use crate::test_support::{ensure, ensure_eq};

    #[test]
    fn standard_round_trip_with_and_without_padding() -> Result<(), Box<dyn std::error::Error>> {
        ensure_eq(base64_encode(b"f"), "Zg==")?;
        ensure_eq(base64_encode(b"fo"), "Zm8=")?;
        ensure_eq(base64_encode(b"foo"), "Zm9v")?;
        ensure_eq(base64_decode("Zg==")?, b"f")?;
        ensure_eq(base64_decode("Zg")?, b"f")?;
        ensure_eq(base64_decode("Zm8")?, b"fo")?;
        ensure_eq(base64_encode(&[0xfb, 0xff]), "+/8=")?;
        Ok(())
    }

    #[test]
    fn url_safe_round_trip() -> Result<(), Box<dyn std::error::Error>> {
        ensure_eq(base64_url_encode(&[0xfb, 0xff]), "-_8=")?;
        ensure_eq(base64_url_decode("-_8=")?, [0xfb, 0xff])?;
        ensure_eq(base64_url_decode("-_8")?, [0xfb, 0xff])?;
        Ok(())
    }

    #[test]
    fn invalid_input_is_rejected() -> Result<(), Box<dyn std::error::Error>> {
        ensure(
            base64_decode("!!!").is_err(),
            "punctuation must be rejected",
        )?;
        ensure(
            base64_decode("Zg=").is_err(),
            "partial padding must be rejected",
        )?;
        ensure(
            base64_url_decode("+/8=").is_err(),
            "standard alphabet must be rejected by url-safe decoder",
        )?;
        Ok(())
    }
}

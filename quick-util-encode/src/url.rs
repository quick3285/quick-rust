//! Percent-encoding for URL components.
//!
//! `url_encode` keeps RFC 3986 unreserved characters (`A-Z`, `a-z`, `0-9`,
//! `-`, `.`, `_`, `~`) and encodes every other byte. Spaces become `%20`.
//! `url_decode` does not treat `+` as a space.

use crate::EncodeError;
use crate::hex::hex_value;

const UPPER_DIGITS: &[u8; 16] = b"0123456789ABCDEF";

fn is_unreserved(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'.' | b'_' | b'~')
}

fn push_escaped(out: &mut String, byte: u8) {
    out.push('%');
    out.push(UPPER_DIGITS[(byte >> 4) as usize] as char);
    out.push(UPPER_DIGITS[(byte & 0x0f) as usize] as char);
}

/// Percent-encodes a URL component.
pub fn url_encode(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    for &byte in value.as_bytes() {
        if is_unreserved(byte) {
            out.push(byte as char);
        } else {
            push_escaped(&mut out, byte);
        }
    }
    out
}

/// Decodes a percent-encoded string.
///
/// Malformed escapes and byte sequences that are not valid UTF-8 are
/// reported as errors. `+` is left as a literal plus.
pub fn url_decode(value: &str) -> Result<String, EncodeError> {
    let bytes = value.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut index = 0;
    while index < bytes.len() {
        if bytes[index] == b'%' {
            let escape_end = index + 3;
            if escape_end > bytes.len() {
                return Err(EncodeError::InvalidPercentEncoding { position: index });
            }
            let high = hex_value(bytes[index + 1])
                .ok_or(EncodeError::InvalidPercentEncoding { position: index })?;
            let low = hex_value(bytes[index + 2])
                .ok_or(EncodeError::InvalidPercentEncoding { position: index })?;
            out.push((high << 4) | low);
            index = escape_end;
            continue;
        }
        out.push(bytes[index]);
        index += 1;
    }
    String::from_utf8(out).map_err(|_| EncodeError::InvalidUtf8)
}

#[cfg(test)]
mod test {
    use super::*;
    use crate::test_support::ensure_eq;

    #[test]
    fn leaves_unreserved_characters_alone() -> Result<(), Box<dyn std::error::Error>> {
        ensure_eq(url_encode("AZaz09-._~"), "AZaz09-._~")?;
        ensure_eq(url_encode(""), "")?;
        Ok(())
    }

    #[test]
    fn encodes_reserved_and_non_ascii_bytes() -> Result<(), Box<dyn std::error::Error>> {
        ensure_eq(url_encode("a b+c/?"), "a%20b%2Bc%2F%3F")?;
        ensure_eq(url_encode("你好"), "%E4%BD%A0%E5%A5%BD")?;
        Ok(())
    }

    #[test]
    fn decodes_percent_escapes_without_touching_plus() -> Result<(), Box<dyn std::error::Error>> {
        ensure_eq(url_decode("a%20b%2Bc%2F%3F")?, "a b+c/?")?;
        ensure_eq(url_decode("a+b%20c")?, "a+b c")?;
        ensure_eq(url_decode("%e4%bd%a0%e5%a5%bd")?, "你好")?;
        ensure_eq(url_decode("plain")?, "plain")?;
        Ok(())
    }

    #[test]
    fn rejects_malformed_escapes_and_invalid_utf8() -> Result<(), Box<dyn std::error::Error>> {
        ensure_eq(
            url_decode("%"),
            Err(EncodeError::InvalidPercentEncoding { position: 0 }),
        )?;
        ensure_eq(
            url_decode("ab%2"),
            Err(EncodeError::InvalidPercentEncoding { position: 2 }),
        )?;
        ensure_eq(
            url_decode("a%GG"),
            Err(EncodeError::InvalidPercentEncoding { position: 1 }),
        )?;
        ensure_eq(url_decode("%FF"), Err(EncodeError::InvalidUtf8))?;
        Ok(())
    }
}

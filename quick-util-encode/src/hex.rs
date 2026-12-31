//! Hexadecimal encoding and decoding.

use crate::EncodeError;

const LOWER_DIGITS: &[u8; 16] = b"0123456789abcdef";
const UPPER_DIGITS: &[u8; 16] = b"0123456789ABCDEF";

pub(crate) fn hex_value(byte: u8) -> Option<u8> {
    match byte {
        b'0'..=b'9' => Some(byte - b'0'),
        b'a'..=b'f' => Some(byte - b'a' + 10),
        b'A'..=b'F' => Some(byte - b'A' + 10),
        _ => None,
    }
}

/// Encodes bytes as lowercase hexadecimal.
pub fn hex_encode(bytes: &[u8]) -> String {
    encode_with_digits(bytes, LOWER_DIGITS)
}

/// Encodes bytes as uppercase hexadecimal.
pub fn hex_encode_upper(bytes: &[u8]) -> String {
    encode_with_digits(bytes, UPPER_DIGITS)
}

fn encode_with_digits(bytes: &[u8], digits: &[u8; 16]) -> String {
    let mut out = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        out.push(digits[(byte >> 4) as usize] as char);
        out.push(digits[(byte & 0x0f) as usize] as char);
    }
    out
}

/// Decodes hexadecimal input, accepting both uppercase and lowercase letters.
pub fn hex_decode(value: &str) -> Result<Vec<u8>, EncodeError> {
    let bytes = value.as_bytes();
    if !bytes.len().is_multiple_of(2) {
        return Err(EncodeError::OddHexLength);
    }
    let mut out = Vec::with_capacity(bytes.len() / 2);
    for (pair_index, pair) in bytes.as_chunks::<2>().0.iter().enumerate() {
        let high = hex_value(pair[0]).ok_or(EncodeError::InvalidHexCharacter {
            position: pair_index * 2,
        })?;
        let low = hex_value(pair[1]).ok_or(EncodeError::InvalidHexCharacter {
            position: pair_index * 2 + 1,
        })?;
        out.push((high << 4) | low);
    }
    Ok(out)
}

#[cfg(test)]
mod test {
    use super::*;
    use crate::test_support::ensure_eq;

    #[test]
    fn hex_encodes_to_both_cases() -> Result<(), Box<dyn std::error::Error>> {
        ensure_eq(hex_encode(&[0x00, 0x0f, 0xff]), "000fff")?;
        ensure_eq(hex_encode_upper(&[0x00, 0x0f, 0xff]), "000FFF")?;
        ensure_eq(hex_encode(&[]), "")?;
        Ok(())
    }

    #[test]
    fn hex_decodes_both_cases() -> Result<(), Box<dyn std::error::Error>> {
        ensure_eq(hex_decode("000Fff")?, [0x00, 0x0f, 0xff])?;
        ensure_eq(hex_decode("")?, Vec::<u8>::new())?;
        Ok(())
    }

    #[test]
    fn hex_rejects_bad_input_with_position() -> Result<(), Box<dyn std::error::Error>> {
        ensure_eq(hex_decode("abc"), Err(EncodeError::OddHexLength))?;
        ensure_eq(
            hex_decode("00zz"),
            Err(EncodeError::InvalidHexCharacter { position: 2 }),
        )?;
        ensure_eq(
            hex_decode("0g"),
            Err(EncodeError::InvalidHexCharacter { position: 1 }),
        )?;
        Ok(())
    }
}

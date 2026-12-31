use std::fmt;

/// Error returned when encoding or decoding fails.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EncodeError {
    /// Input is not valid Base64 for the selected alphabet.
    InvalidBase64,
    /// Hex input has an odd number of characters.
    OddHexLength,
    /// Hex input contains a non-hex character at this byte offset.
    InvalidHexCharacter {
        /// Byte offset of the offending character.
        position: usize,
    },
    /// Percent-encoding is malformed at this byte offset.
    InvalidPercentEncoding {
        /// Byte offset of the offending `%` or escape sequence.
        position: usize,
    },
    /// Decoded bytes are not valid UTF-8.
    InvalidUtf8,
}

impl fmt::Display for EncodeError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidBase64 => formatter.write_str("invalid base64 input"),
            Self::OddHexLength => formatter.write_str("hex input has an odd number of characters"),
            Self::InvalidHexCharacter { position } => {
                write!(formatter, "invalid hex character at byte {position}")
            }
            Self::InvalidPercentEncoding { position } => {
                write!(formatter, "invalid percent-encoding at byte {position}")
            }
            Self::InvalidUtf8 => formatter.write_str("decoded bytes are not valid UTF-8"),
        }
    }
}

impl std::error::Error for EncodeError {}

use std::fmt;

/// Error returned when a time value cannot be parsed, formatted, or converted.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TimeError {
    /// Input is not a valid RFC 3339 timestamp.
    InvalidRfc3339,
    /// The strftime pattern contains an invalid specifier.
    InvalidFormat,
    /// Input does not match the given pattern.
    ParseFailed,
    /// The format pattern does not identify a timezone or absolute instant.
    MissingTimezone,
    /// A timestamp is outside the range representable by `DateTime<Utc>`.
    OutOfRange,
    /// Duration text is malformed.
    InvalidDuration,
    /// Duration exceeds the range of [`std::time::Duration`].
    DurationOverflow,
}

impl fmt::Display for TimeError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidRfc3339 => formatter.write_str("invalid RFC 3339 timestamp"),
            Self::InvalidFormat => formatter.write_str("invalid time format pattern"),
            Self::ParseFailed => formatter.write_str("input does not match the time format"),
            Self::MissingTimezone => {
                formatter.write_str("time format pattern does not include a timezone")
            }
            Self::OutOfRange => formatter.write_str("timestamp is outside the supported range"),
            Self::InvalidDuration => formatter.write_str("invalid duration text"),
            Self::DurationOverflow => formatter.write_str("duration exceeds the supported range"),
        }
    }
}

impl std::error::Error for TimeError {}

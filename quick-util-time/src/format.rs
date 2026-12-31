//! RFC 3339 helpers and pattern-based parsing and formatting.
//!
//! Parsing requires the timezone to come from the input or the pattern:
//! RFC 3339 text carries its own offset, and pattern-based parsing requires an
//! offset specifier (such as `%z` or `%:z`) or a Unix timestamp (`%s`). There
//! is no implicit UTC fallback.

use chrono::format::{Fixed, Item, Parsed, StrftimeItems, parse};
use chrono::{DateTime, SecondsFormat, Utc};

use crate::TimeError;

fn collect_pattern(pattern: &str) -> Result<Vec<Item<'_>>, TimeError> {
    let items: Vec<Item<'_>> = StrftimeItems::new(pattern).collect();
    if items.iter().any(|item| matches!(item, Item::Error)) {
        Err(TimeError::InvalidFormat)
    } else {
        Ok(items)
    }
}

fn pattern_has_timezone_name(items: &[Item<'_>]) -> bool {
    items
        .iter()
        .any(|item| matches!(item, Item::Fixed(Fixed::TimezoneName)))
}

/// Parses an RFC 3339 timestamp and converts it to UTC.
///
/// The input must carry a timezone designator: `Z` or a numeric offset such as
/// `+08:00`. A timestamp without one is rejected with
/// [`TimeError::InvalidRfc3339`].
pub fn parse_rfc3339(value: &str) -> Result<DateTime<Utc>, TimeError> {
    DateTime::parse_from_rfc3339(value)
        .map(|parsed| parsed.with_timezone(&Utc))
        .map_err(|_| TimeError::InvalidRfc3339)
}

/// Formats a UTC time as RFC 3339 with a trailing `Z`.
///
/// Fractional seconds appear only when non-zero, using the shortest form that
/// keeps the value exact.
pub fn format_rfc3339(time: DateTime<Utc>) -> String {
    time.to_rfc3339_opts(SecondsFormat::AutoSi, true)
}

/// Formats a UTC time with a chrono-compatible strftime pattern.
///
/// Invalid patterns return [`TimeError::InvalidFormat`] instead of panicking.
pub fn format(time: DateTime<Utc>, pattern: &str) -> Result<String, TimeError> {
    collect_pattern(pattern)?;
    Ok(time.format(pattern).to_string())
}

/// Parses a date-time with a chrono-compatible strftime pattern.
///
/// The pattern must determine the instant: it either contains an offset
/// specifier such as `%z` or `%:z`, which is applied and converted to UTC, or
/// parses a Unix timestamp with `%s`. Patterns without either return
/// [`TimeError::MissingTimezone`] instead of assuming an offset. Invalid
/// patterns return [`TimeError::InvalidFormat`]; values that do not match,
/// including timezone names (`%Z`), return [`TimeError::ParseFailed`].
pub fn parse_with_format(value: &str, pattern: &str) -> Result<DateTime<Utc>, TimeError> {
    let items = collect_pattern(pattern)?;
    if pattern_has_timezone_name(&items) {
        return Err(TimeError::ParseFailed);
    }
    let mut parsed = Parsed::new();
    parse(&mut parsed, value, items.iter()).map_err(|_| TimeError::ParseFailed)?;
    if parsed.offset.is_none() && parsed.timestamp.is_none() {
        return Err(TimeError::MissingTimezone);
    }
    parsed
        .to_datetime()
        .map(|parsed| parsed.with_timezone(&Utc))
        .map_err(|_| TimeError::ParseFailed)
}

#[cfg(test)]
mod test {
    use super::*;
    use crate::test_support::ensure_eq;
    use crate::timestamp::from_unix_millis;

    #[test]
    fn parses_and_formats_rfc3339() -> Result<(), String> {
        let utc = parse_rfc3339("2024-05-01T12:30:45Z").map_err(|error| error.to_string())?;
        ensure_eq(format_rfc3339(utc), "2024-05-01T12:30:45Z")?;

        let offset_time =
            parse_rfc3339("2024-05-01T14:30:45+02:00").map_err(|error| error.to_string())?;
        ensure_eq(format_rfc3339(offset_time), "2024-05-01T12:30:45Z")?;

        ensure_eq(
            parse_rfc3339("2024-05-01T12:30:45"),
            Err(TimeError::InvalidRfc3339),
        )?;
        ensure_eq(
            parse_rfc3339("not-a-timestamp"),
            Err(TimeError::InvalidRfc3339),
        )?;

        let millis = from_unix_millis(1_700_000_000_123).map_err(|error| error.to_string())?;
        ensure_eq(format_rfc3339(millis), "2023-11-14T22:13:20.123Z")?;
        Ok(())
    }

    #[test]
    fn formats_with_pattern() -> Result<(), String> {
        let epoch = from_unix_millis(0).map_err(|error| error.to_string())?;
        ensure_eq(
            format(epoch, "%Y-%m-%d %H:%M:%S").map_err(|e| e.to_string())?,
            "1970-01-01 00:00:00",
        )?;
        ensure_eq(format(epoch, "%Q"), Err(TimeError::InvalidFormat))?;
        Ok(())
    }

    #[test]
    fn applies_offsets_in_patterns() -> Result<(), String> {
        let parsed = parse_with_format("2024-05-01 12:30:45+02:00", "%Y-%m-%d %H:%M:%S%z")
            .map_err(|error| error.to_string())?;
        ensure_eq(format_rfc3339(parsed), "2024-05-01T10:30:45Z")?;

        let colon = parse_with_format("2024-05-01 12:30:45+02:00", "%Y-%m-%d %H:%M:%S%:z")
            .map_err(|error| error.to_string())?;
        ensure_eq(format_rfc3339(colon), "2024-05-01T10:30:45Z")?;

        ensure_eq(
            parse_with_format("2024-05-01 12:30:45 UTC", "%Y-%m-%d %H:%M:%S %Z"),
            Err(TimeError::ParseFailed),
        )?;
        Ok(())
    }

    #[test]
    fn rejects_pattern_without_timezone() -> Result<(), String> {
        ensure_eq(
            parse_with_format("1970-01-01 00:00:00", "%Y-%m-%d %H:%M:%S"),
            Err(TimeError::MissingTimezone),
        )?;
        ensure_eq(
            parse_with_format("bad", "%Y-%m-%d"),
            Err(TimeError::ParseFailed),
        )?;
        ensure_eq(
            parse_with_format("2024-01-01", "%Q"),
            Err(TimeError::InvalidFormat),
        )?;
        Ok(())
    }

    #[test]
    fn parses_unix_timestamp_pattern() -> Result<(), String> {
        let parsed = parse_with_format("1700000000", "%s").map_err(|error| error.to_string())?;
        ensure_eq(crate::unix_seconds(parsed), 1_700_000_000)?;
        Ok(())
    }
}

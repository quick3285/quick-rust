//! Human-readable duration formatting and parsing.

use std::time::Duration;

use crate::TimeError;

const NANOS_PER_MICRO: u64 = 1_000;
const NANOS_PER_MILLI: u64 = 1_000_000;
const NANOS_PER_SECOND: u64 = 1_000_000_000;
const SECONDS_PER_MINUTE: u64 = 60;
const SECONDS_PER_HOUR: u64 = 3_600;
const SECONDS_PER_DAY: u64 = 86_400;

fn unit_nanos(unit: &str) -> Option<u64> {
    match unit {
        "ns" => Some(1),
        "us" | "µs" => Some(NANOS_PER_MICRO),
        "ms" => Some(NANOS_PER_MILLI),
        "s" => Some(NANOS_PER_SECOND),
        "m" => Some(60 * NANOS_PER_SECOND),
        "h" => Some(3_600 * NANOS_PER_SECOND),
        "d" => Some(86_400 * NANOS_PER_SECOND),
        _ => None,
    }
}

/// Formats a duration as a compact sequence of units.
///
/// Zero formats as `0s`. Otherwise non-zero components are emitted in
/// descending order with units `d`, `h`, `m`, `s`, `ms`, `µs`, `ns`,
/// separated by single spaces, for example `2d 3h 4m`, `1s 500ms`, `250ms`.
pub fn format_duration(duration: Duration) -> String {
    if duration.is_zero() {
        return String::from("0s");
    }
    let total_seconds = duration.as_secs();
    let days = total_seconds / SECONDS_PER_DAY;
    let hours = total_seconds % SECONDS_PER_DAY / SECONDS_PER_HOUR;
    let minutes = total_seconds % SECONDS_PER_HOUR / SECONDS_PER_MINUTE;
    let seconds = total_seconds % SECONDS_PER_MINUTE;
    let nanos = u64::from(duration.subsec_nanos());

    let mut parts: Vec<String> = Vec::new();
    if days > 0 {
        parts.push(format!("{days}d"));
    }
    if hours > 0 {
        parts.push(format!("{hours}h"));
    }
    if minutes > 0 {
        parts.push(format!("{minutes}m"));
    }
    if seconds > 0 {
        parts.push(format!("{seconds}s"));
    }
    if nanos > 0 {
        let millis = nanos / NANOS_PER_MILLI;
        let micros = nanos % NANOS_PER_MILLI / NANOS_PER_MICRO;
        let remaining_nanos = nanos % NANOS_PER_MICRO;
        if millis > 0 {
            parts.push(format!("{millis}ms"));
        }
        if micros > 0 {
            parts.push(format!("{micros}µs"));
        }
        if remaining_nanos > 0 {
            parts.push(format!("{remaining_nanos}ns"));
        }
    }
    parts.join(" ")
}

/// Parses a compact duration such as `1h30m`, `2d 3h`, or `500ms`.
///
/// Components are an unsigned integer followed immediately by a unit; units
/// are `d`, `h`, `m`, `s`, `ms`, `µs` (`us` is also accepted), and `ns`.
/// Components may be separated by whitespace. Empty input, missing units,
/// unknown units, and non-digit characters return
/// [`TimeError::InvalidDuration`]; values outside the range of
/// [`Duration`] return [`TimeError::DurationOverflow`].
pub fn parse_duration(value: &str) -> Result<Duration, TimeError> {
    let mut rest = value.trim();
    if rest.is_empty() {
        return Err(TimeError::InvalidDuration);
    }
    let mut total_nanos: u128 = 0;
    while !rest.is_empty() {
        let digit_end = rest
            .find(|ch: char| !ch.is_ascii_digit())
            .unwrap_or(rest.len());
        if digit_end == 0 {
            return Err(TimeError::InvalidDuration);
        }
        let number: u128 = rest[..digit_end]
            .parse()
            .map_err(|_| TimeError::DurationOverflow)?;
        let after_digits = &rest[digit_end..];
        let unit_end = after_digits
            .find(|ch: char| ch.is_ascii_digit() || ch.is_whitespace())
            .unwrap_or(after_digits.len());
        if unit_end == 0 {
            return Err(TimeError::InvalidDuration);
        }
        let unit = &after_digits[..unit_end];
        let scale = unit_nanos(unit).ok_or(TimeError::InvalidDuration)?;
        let component = number
            .checked_mul(u128::from(scale))
            .ok_or(TimeError::DurationOverflow)?;
        total_nanos = total_nanos
            .checked_add(component)
            .ok_or(TimeError::DurationOverflow)?;
        rest = after_digits[unit_end..].trim_start();
    }
    let seconds = total_nanos / u128::from(NANOS_PER_SECOND);
    let seconds = u64::try_from(seconds).map_err(|_| TimeError::DurationOverflow)?;
    let subsec_nanos = (total_nanos % u128::from(NANOS_PER_SECOND)) as u32;
    Ok(Duration::new(seconds, subsec_nanos))
}

#[cfg(test)]
mod test {
    use super::*;
    use crate::test_support::ensure_eq;

    #[test]
    fn formats_durations() -> Result<(), String> {
        ensure_eq(format_duration(Duration::ZERO), "0s")?;
        ensure_eq(format_duration(Duration::from_secs(45)), "45s")?;
        ensure_eq(format_duration(Duration::from_secs(90)), "1m 30s")?;
        ensure_eq(format_duration(Duration::from_secs(90_061)), "1d 1h 1m 1s")?;
        ensure_eq(format_duration(Duration::from_millis(1_500)), "1s 500ms")?;
        ensure_eq(format_duration(Duration::from_millis(250)), "250ms")?;
        ensure_eq(format_duration(Duration::from_micros(500)), "500µs")?;
        ensure_eq(format_duration(Duration::from_nanos(1)), "1ns")?;
        Ok(())
    }

    #[test]
    fn parses_durations() -> Result<(), String> {
        ensure_eq(parse_duration("1h30m"), Ok(Duration::from_secs(5_400)))?;
        ensure_eq(
            parse_duration("2d 3h 4m 5s"),
            Ok(Duration::from_secs(183_845)),
        )?;
        ensure_eq(parse_duration("500ms"), Ok(Duration::from_millis(500)))?;
        ensure_eq(parse_duration("1s 500ms"), Ok(Duration::from_millis(1_500)))?;
        ensure_eq(parse_duration("1us"), Ok(Duration::from_micros(1)))?;
        ensure_eq(parse_duration("1µs"), Ok(Duration::from_micros(1)))?;
        ensure_eq(parse_duration("0s"), Ok(Duration::ZERO))?;
        Ok(())
    }

    #[test]
    fn rejects_malformed_and_overflowing_durations() -> Result<(), String> {
        ensure_eq(parse_duration(""), Err(TimeError::InvalidDuration))?;
        ensure_eq(parse_duration("abc"), Err(TimeError::InvalidDuration))?;
        ensure_eq(parse_duration("1x"), Err(TimeError::InvalidDuration))?;
        ensure_eq(parse_duration("1h 30"), Err(TimeError::InvalidDuration))?;
        ensure_eq(parse_duration("-1s"), Err(TimeError::InvalidDuration))?;
        ensure_eq(
            parse_duration("18446744073709551616s"),
            Err(TimeError::DurationOverflow),
        )?;
        Ok(())
    }

    #[test]
    fn formatting_round_trips_through_parsing() -> Result<(), String> {
        let samples = [
            Duration::from_millis(1_500),
            Duration::from_secs(90_061),
            Duration::from_micros(2_500),
            Duration::ZERO,
        ];
        for sample in samples {
            let text = format_duration(sample);
            ensure_eq(parse_duration(&text), Ok(sample))?;
        }
        Ok(())
    }
}

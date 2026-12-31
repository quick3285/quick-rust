//! Current time and Unix timestamp conversion.

use chrono::{DateTime, Utc};

use crate::TimeError;

/// Returns the current UTC time.
pub fn now() -> DateTime<Utc> {
    Utc::now()
}

/// Returns seconds since the Unix epoch.
pub fn unix_seconds(time: DateTime<Utc>) -> i64 {
    time.timestamp()
}

/// Returns milliseconds since the Unix epoch.
pub fn unix_millis(time: DateTime<Utc>) -> i64 {
    time.timestamp_millis()
}

/// Builds a UTC time from seconds since the Unix epoch.
///
/// Returns [`TimeError::OutOfRange`] when the value cannot be represented.
pub fn from_unix_seconds(seconds: i64) -> Result<DateTime<Utc>, TimeError> {
    DateTime::from_timestamp(seconds, 0).ok_or(TimeError::OutOfRange)
}

/// Builds a UTC time from milliseconds since the Unix epoch.
///
/// Returns [`TimeError::OutOfRange`] when the value cannot be represented.
pub fn from_unix_millis(millis: i64) -> Result<DateTime<Utc>, TimeError> {
    DateTime::from_timestamp_millis(millis).ok_or(TimeError::OutOfRange)
}

#[cfg(test)]
mod test {
    use super::*;
    use crate::test_support::ensure;

    #[test]
    fn converts_unix_seconds() -> Result<(), String> {
        let time = from_unix_seconds(1_700_000_000).map_err(|error| error.to_string())?;
        ensure(unix_seconds(time) == 1_700_000_000, "seconds round-trip")?;
        ensure(unix_millis(time) == 1_700_000_000_000, "millis conversion")?;
        ensure(
            from_unix_seconds(i64::MAX) == Err(TimeError::OutOfRange),
            "i64::MAX is out of range",
        )?;
        Ok(())
    }

    #[test]
    fn converts_unix_millis() -> Result<(), String> {
        let time = from_unix_millis(1_700_000_000_123).map_err(|error| error.to_string())?;
        ensure(unix_millis(time) == 1_700_000_000_123, "millis round-trip")?;
        ensure(
            from_unix_millis(i64::MAX) == Err(TimeError::OutOfRange),
            "i64::MAX millis is out of range",
        )?;
        Ok(())
    }

    #[test]
    fn current_time_is_after_twenty_twenty() -> Result<(), String> {
        ensure(
            unix_seconds(now()) > 1_600_000_000,
            "current time should be later than 2020",
        )
    }
}

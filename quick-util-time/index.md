# Module Index

Crate: `quick-util-time`
Role: time utilities for server-side development; UTC only, no local timezone or timezone database.
Dependencies: `chrono` (features `clock`, `std`), re-exported as `DateTime` and `Utc`.
Conventions: parsing and formatting never panic; errors use `TimeError`. Parsing never assumes a timezone: RFC 3339 carries its own offset, and pattern-based parsing requires an offset specifier or a Unix timestamp in the pattern.

## Source layout

| File | Responsibility |
| --- | --- |
| `src/lib.rs` | Crate entry, module declarations, root re-exports, chrono type re-exports |
| `src/error.rs` | `TimeError` definition |
| `src/timestamp.rs` | Current time and Unix second/millisecond conversion |
| `src/format.rs` | RFC 3339 helpers and pattern-based parsing/formatting |
| `src/duration.rs` | Human-readable duration formatting and parsing |
| `src/test_support.rs` | Test helpers only (`cfg(test)`) |

## Public API

### timestamp

| Function | Purpose |
| --- | --- |
| `now() -> DateTime<Utc>` | Current UTC time |
| `unix_seconds(time) -> i64` | Seconds since the Unix epoch |
| `unix_millis(time) -> i64` | Milliseconds since the Unix epoch |
| `from_unix_seconds(seconds) -> Result<DateTime<Utc>, TimeError>` | Build UTC time from Unix seconds; out of range returns `OutOfRange` |
| `from_unix_millis(millis) -> Result<DateTime<Utc>, TimeError>` | Build UTC time from Unix milliseconds; out of range returns `OutOfRange` |

### format

| Function | Purpose |
| --- | --- |
| `parse_rfc3339(value) -> Result<DateTime<Utc>, TimeError>` | Parse RFC 3339 with `Z` or numeric offset, convert to UTC |
| `format_rfc3339(time) -> String` | Format as RFC 3339 with trailing `Z`; fractional seconds only when non-zero |
| `format(time, pattern) -> Result<String, TimeError>` | Format in UTC with a chrono strftime pattern; invalid pattern returns `InvalidFormat` |
| `parse_with_format(value, pattern) -> Result<DateTime<Utc>, TimeError>` | Parse with a pattern that carries an offset (`%z`, `%:z`, ...) or a Unix timestamp (`%s`); patterns with neither return `MissingTimezone`; `%Z` names return `ParseFailed` |

### duration

| Function | Purpose |
| --- | --- |
| `format_duration(duration) -> String` | Compact format using `d`, `h`, `m`, `s`, `ms`, `µs`, `ns`; zero is `0s` |
| `parse_duration(value) -> Result<Duration, TimeError>` | Parse compact text such as `1h30m`, `2d 3h`, `500ms`; units `d/h/m/s/ms/us/µs/ns` |

### error

`TimeError` variants: `InvalidRfc3339`, `InvalidFormat`, `ParseFailed`, `MissingTimezone`, `OutOfRange`, `InvalidDuration`, `DurationOverflow`; implements `Display` and `std::error::Error`.

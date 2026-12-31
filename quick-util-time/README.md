# quick-util-time

Time utilities for server-side development, working in UTC only. No local timezone or timezone database is used. `chrono` types are re-exported as `DateTime` and `Utc`, so callers do not need to depend on `chrono` directly.

Parsing and formatting never panic: malformed input or patterns return `TimeError`.

## Install

```toml
[dependencies]
quick-util-time = { path = "quick-util-time" }
```

## Quick start

```rust
use quick_util_time::{
    format, format_duration, format_rfc3339, from_unix_seconds, now, parse_duration,
    parse_rfc3339, parse_with_format, unix_seconds,
};

let current = now();
let text = format_rfc3339(current);                          // "2024-01-02T03:04:05Z"
let time = parse_rfc3339("2024-01-02T03:04:05+08:00")?;      // converted to UTC
let seconds = unix_seconds(time);
let restored = from_unix_seconds(seconds)?;
let date = format(restored, "%Y-%m-%d")?;                    // "2024-01-01"
let offset = parse_with_format(
    "2024-01-02 03:04:05+08:00",
    "%Y-%m-%d %H:%M:%S%:z",
)?;
let duration = parse_duration("1h30m")?;
format_duration(duration);                                   // "1h 30m"
```

## Behavior notes

- **UTC only.** `now()` returns `DateTime<Utc>`; `format` renders in UTC with a chrono strftime pattern.
- **Parsing never assumes a timezone.** RFC 3339 input carries its own offset and is converted to UTC. Pattern-based parsing requires the pattern to contain an offset specifier (`%z`, `%:z`, …) or a Unix timestamp (`%s`); otherwise it returns `TimeError::MissingTimezone`. `%Z` timezone names return `ParseFailed`.
- **Durations** use compact units `d`, `h`, `m`, `s`, `ms`, `µs`/`us`, `ns`, e.g. `2d 3h`, `1s 500ms`, `250ms`. `format_duration` emits non-zero components in descending order separated by single spaces; zero formats as `0s`.
- **Errors** are reported through `TimeError`: `InvalidRfc3339`, `InvalidFormat`, `ParseFailed`, `MissingTimezone`, `OutOfRange`, `InvalidDuration`, `DurationOverflow`.

## API

Full function and error tables: [index.md](index.md)

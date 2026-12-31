//! Time utilities for server-side development.
//!
//! All functions work in UTC only. Chrono types are re-exported at the crate
//! root so callers do not need to depend on chrono directly. Parsing and
//! formatting never panic: malformed input or patterns return [`TimeError`].
//! Parsing never assumes a timezone: RFC 3339 text carries its own offset,
//! and pattern-based parsing requires the pattern to provide an offset or a
//! Unix timestamp.

#![forbid(unsafe_code)]
#![deny(missing_docs)]

mod duration;
mod error;
mod format;
mod timestamp;

#[cfg(test)]
mod test_support;

pub use chrono::{DateTime, Utc};
pub use duration::{format_duration, parse_duration};
pub use error::TimeError;
pub use format::{format, format_rfc3339, parse_rfc3339, parse_with_format};
pub use timestamp::{from_unix_millis, from_unix_seconds, now, unix_millis, unix_seconds};

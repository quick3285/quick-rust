//! Timestamp formatting for text log lines.

use chrono::{Local, Utc};
use tracing_subscriber::fmt::format::Writer;
use tracing_subscriber::fmt::time::FormatTime;

use crate::config::Timezone;

/// Formats event timestamps with a chrono strftime pattern.
#[derive(Debug, Clone)]
pub(crate) struct TimestampTimer {
    format: String,
    timezone: Timezone,
}

impl TimestampTimer {
    /// Creates a timer; an empty `format` disables timestamps.
    pub(crate) fn new(format: String, timezone: Timezone) -> Self {
        Self { format, timezone }
    }
}

impl FormatTime for TimestampTimer {
    fn format_time(&self, writer: &mut Writer<'_>) -> std::fmt::Result {
        if self.format.is_empty() {
            return Ok(());
        }
        match self.timezone {
            Timezone::Utc => write!(writer, "{}", Utc::now().format(&self.format)),
            Timezone::Local => write!(writer, "{}", Local::now().format(&self.format)),
        }
    }
}

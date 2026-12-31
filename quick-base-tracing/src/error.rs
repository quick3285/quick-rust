//! Error type for `quick-base-tracing`.

use std::fmt;
use std::path::PathBuf;

/// Errors returned while loading `[tracing]` configuration or installing the subscriber.
#[derive(Debug)]
pub enum TracingError {
    /// A `[tracing]` configuration value has the wrong type or an invalid value.
    Config {
        /// Dotted configuration key, for example `tracing.console.format`.
        key: String,
        /// Human-readable reason.
        message: String,
    },
    /// A log directory or file could not be created or opened.
    Io {
        /// Path involved in the failed operation.
        path: PathBuf,
        /// Underlying I/O error message.
        message: String,
    },
    /// A global tracing subscriber has already been installed in this process.
    AlreadyInitialized,
}

impl fmt::Display for TracingError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Config { key, message } => {
                write!(formatter, "invalid configuration `{key}`: {message}")
            }
            Self::Io { path, message } => write!(formatter, "{}: {message}", path.display()),
            Self::AlreadyInitialized => formatter.write_str("tracing is already initialized"),
        }
    }
}

impl std::error::Error for TracingError {}

/// Builds a configuration error for `key`.
pub(crate) fn config_error(key: &str, message: impl Into<String>) -> TracingError {
    TracingError::Config {
        key: key.to_string(),
        message: message.into(),
    }
}

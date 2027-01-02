//! Error type for `quick-base-lang`.

use std::fmt;
use std::path::PathBuf;

/// Errors returned while reading language configuration or language files.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
    /// A `langFile` configuration value is not a non-empty string.
    Config {
        /// Dotted configuration key, for example `web.langFile` or `lang.web.langFile`.
        key: String,
        /// Description of the problem.
        message: String,
    },
    /// A configured language file does not exist.
    FileNotFound {
        /// Module whose `langFile` points to the missing file.
        module: String,
        /// Path of the missing file.
        path: PathBuf,
    },
    /// A language file cannot be read.
    Io {
        /// Module whose `langFile` points to the file.
        module: String,
        /// Path of the file being read.
        path: PathBuf,
        /// Operating system error message.
        message: String,
    },
    /// A language file contains a malformed line.
    InvalidLine {
        /// Module whose `langFile` points to the file.
        module: String,
        /// Path of the invalid file.
        path: PathBuf,
        /// One-based line number of the offending line.
        line: usize,
        /// Description of the problem.
        message: String,
    },
}

impl fmt::Display for Error {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Config { key, message } => {
                write!(formatter, "invalid configuration `{key}`: {message}")
            }
            Self::FileNotFound { module, path } => {
                write!(
                    formatter,
                    "language file for module {module} not found: {}",
                    path.display()
                )
            }
            Self::Io {
                module,
                path,
                message,
            } => write!(
                formatter,
                "failed to read language file for module {module} at {}: {message}",
                path.display()
            ),
            Self::InvalidLine {
                module,
                path,
                line,
                message,
            } => write!(
                formatter,
                "invalid language file for module {module} at {}:{line}: {message}",
                path.display()
            ),
        }
    }
}

impl std::error::Error for Error {}

/// Builds a configuration error for `key`.
pub(crate) fn config_error(key: &str, message: impl Into<String>) -> Error {
    Error::Config {
        key: key.to_string(),
        message: message.into(),
    }
}

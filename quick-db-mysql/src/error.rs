//! Error type for `quick-db-mysql`.

use std::fmt;

/// Errors reported by configuration parsing, driver setup, and row decoding.
///
/// Errors from `sqlx` that happen while executing a query are wrapped directly
/// as `quick_db_api::DatabaseError::Backend`; errors produced by this crate are
/// wrapped the same way when they cross the `quick-db-api` boundary.
#[derive(Debug)]
pub enum MysqlError {
    /// A `[mysql]` configuration value has the wrong type or an invalid value.
    Config {
        /// Dotted configuration key, for example `mysql.port`.
        key: String,
        /// Human-readable reason.
        message: String,
    },
    /// A scope passed to `Pool::connect_with_scope` or
    /// `Pool::connect_driver_with_scope` is not defined under `[mysql]`.
    UnknownScope {
        /// Requested scope name.
        scope: String,
    },
    /// Opening the connection pool for a scope failed.
    Connect {
        /// Scope name; `None` is the default scope (`[mysql]`).
        scope: Option<String>,
        /// Underlying connection error message.
        message: String,
    },
    /// A result cell could not be decoded into an API value.
    Decode {
        /// Column name.
        column: String,
        /// Underlying decoding error message.
        message: String,
    },
    /// The driver could not be registered with `quick-db-api`.
    Register {
        /// Underlying registration error message.
        message: String,
    },
    /// An operation was attempted on a transaction that was already finished.
    TransactionClosed,
}

impl fmt::Display for MysqlError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Config { key, message } => {
                write!(formatter, "invalid configuration `{key}`: {message}")
            }
            Self::UnknownScope { scope } => {
                write!(formatter, "unknown MySQL scope `{scope}`")
            }
            Self::Connect { scope, message } => match scope {
                Some(scope) => {
                    write!(
                        formatter,
                        "failed to connect MySQL scope `{scope}`: {message}"
                    )
                }
                None => write!(
                    formatter,
                    "failed to connect MySQL default scope: {message}"
                ),
            },
            Self::Decode { column, message } => {
                write!(
                    formatter,
                    "failed to decode MySQL column `{column}`: {message}"
                )
            }
            Self::Register { message } => {
                write!(formatter, "failed to register MySQL driver: {message}")
            }
            Self::TransactionClosed => formatter.write_str("transaction is already finished"),
        }
    }
}

impl std::error::Error for MysqlError {}

/// Builds a configuration error for `key`.
pub(crate) fn config_error(key: impl Into<String>, message: impl Into<String>) -> MysqlError {
    MysqlError::Config {
        key: key.into(),
        message: message.into(),
    }
}

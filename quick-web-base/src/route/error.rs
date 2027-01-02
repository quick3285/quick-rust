//! Structural errors of the operation registry.
//!
//! These errors describe program defects (invalid names, duplicate
//! registration, missing lookups, unserializable output) and are wrapped in the
//! `System` layer through [`Error::system`](crate::error::Error::system).

use std::fmt;

/// Problems detected while registering or looking up operations.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RouteError {
    /// An operation name is empty or contains whitespace.
    InvalidOperationName {
        /// The rejected operation name.
        name: String,
    },
    /// Another operation is already registered under the same name.
    DuplicateOperation {
        /// The conflicting operation name.
        name: String,
    },
    /// No operation is registered under the requested name.
    OperationNotFound {
        /// The requested operation name.
        name: String,
    },
    /// The handler's output could not be serialized to the neutral payload.
    OutputNotSerializable {
        /// Name of the operation whose handler produced the output.
        operation: String,
        /// Underlying serializer error message.
        message: String,
    },
}

impl fmt::Display for RouteError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidOperationName { name } => {
                write!(formatter, "invalid operation name `{name}`")
            }
            Self::DuplicateOperation { name } => {
                write!(formatter, "operation `{name}` is already registered")
            }
            Self::OperationNotFound { name } => {
                write!(formatter, "operation `{name}` is not registered")
            }
            Self::OutputNotSerializable { operation, message } => write!(
                formatter,
                "output of operation `{operation}` cannot be serialized: {message}"
            ),
        }
    }
}

impl std::error::Error for RouteError {}

//! Error types split into three independent domains.
//!
//! - [`CompileError`]: SQL placeholders and parameter binding, detected before
//!   any database work happens.
//! - [`DatabaseError`]: driver registration, connection, and statement
//!   execution errors reported by the backend (for example `sqlx`).
//! - [`MappingError`]: result row conversion into Rust values or structs.
//!
//! [`Error`] wraps one of the three domains so callers can match the domain
//! first and the concrete cause second.

use std::fmt;

/// Top-level error returned by database operations.
#[derive(Debug)]
pub enum Error {
    /// SQL parsing or parameter binding failed before execution.
    Compile(CompileError),
    /// The driver, connection, or statement execution failed.
    Database(DatabaseError),
    /// A result row could not be converted or mapped into the requested type.
    Mapping(MappingError),
}

impl Error {
    /// Wraps a driver error as [`DatabaseError::Backend`].
    pub fn backend(source: impl std::error::Error + Send + Sync + 'static) -> Self {
        Self::Database(DatabaseError::backend(source))
    }
}

impl From<CompileError> for Error {
    fn from(error: CompileError) -> Self {
        Self::Compile(error)
    }
}

impl From<DatabaseError> for Error {
    fn from(error: DatabaseError) -> Self {
        Self::Database(error)
    }
}

impl From<MappingError> for Error {
    fn from(error: MappingError) -> Self {
        Self::Mapping(error)
    }
}

impl fmt::Display for Error {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Compile(error) => write!(formatter, "SQL compile error: {error}"),
            Self::Database(error) => write!(formatter, "database error: {error}"),
            Self::Mapping(error) => write!(formatter, "row mapping error: {error}"),
        }
    }
}

impl std::error::Error for Error {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Compile(error) => Some(error),
            Self::Database(error) => Some(error),
            Self::Mapping(error) => Some(error),
        }
    }
}

/// Identifies the target of a placeholder in compile errors.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PlaceholderKey {
    /// Named placeholder target, such as `{name}` or `@{name}`.
    Named(String),
    /// Zero-based positional placeholder target, such as `{0}` or `@{0}`.
    Position(usize),
}

impl fmt::Display for PlaceholderKey {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Named(name) => write!(formatter, "`{name}`"),
            Self::Position(index) => write!(formatter, "position {index}"),
        }
    }
}

/// Errors produced while compiling a [`Fragment`](crate::Fragment) into SQL.
///
/// These errors only involve SQL text, placeholders, and the bound arguments;
/// no database connection is involved.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CompileError {
    /// A named placeholder has no bound parameter.
    MissingParam {
        /// Placeholder name without braces.
        name: String,
    },
    /// A named parameter was bound but no placeholder references it.
    UnusedParam {
        /// Bound parameter name.
        name: String,
    },
    /// A positional placeholder (indexed or anonymous) has no argument.
    MissingArg {
        /// Zero-based positional index that was requested.
        index: usize,
    },
    /// A positional argument is not referenced by any placeholder.
    UnusedArg {
        /// Zero-based positional index that was bound but never used.
        index: usize,
    },
    /// A raw placeholder `@{...}` refers to a value that is not text.
    RawNotText {
        /// Placeholder target that produced the raw SQL slot.
        target: PlaceholderKey,
        /// Kind of the actual value (`null`, `bool`, `int`, `uint`, `float`, `text`, `bytes`).
        actual: &'static str,
    },
    /// The same argument is used both as a bound value and as raw SQL.
    ConflictingUse {
        /// Argument that was used in both roles.
        target: PlaceholderKey,
    },
    /// Anonymous and indexed placeholders of the same kind cannot be mixed in
    /// one fragment.
    MixedPlaceholders {
        /// `true` for raw placeholders (`@{}` mixed with `@{N}`), `false` for
        /// bound placeholders (`{}` mixed with `{N}`).
        raw: bool,
    },
    /// A struct could not be serialized into named parameters by [`fields!`](crate::fields).
    SerializeParams {
        /// Description reported by serde.
        message: String,
    },
}

impl fmt::Display for CompileError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::MissingParam { name } => {
                write!(formatter, "missing value for placeholder {{{name}}}")
            }
            Self::UnusedParam { name } => {
                write!(formatter, "parameter {name} is not used by the SQL text")
            }
            Self::MissingArg { index } => {
                write!(
                    formatter,
                    "missing argument for positional placeholder at {index}"
                )
            }
            Self::UnusedArg { index } => {
                write!(
                    formatter,
                    "positional argument {index} is not used by the SQL text"
                )
            }
            Self::RawNotText { target, actual } => {
                write!(
                    formatter,
                    "raw placeholder {target} requires a text value, got {actual}"
                )
            }
            Self::ConflictingUse { target } => {
                write!(
                    formatter,
                    "argument {target} is used both as a value and as raw SQL"
                )
            }
            Self::MixedPlaceholders { raw: true } => {
                formatter.write_str("raw placeholders @{} and @{N} cannot be mixed")
            }
            Self::MixedPlaceholders { raw: false } => {
                formatter.write_str("placeholders {} and {N} cannot be mixed")
            }
            Self::SerializeParams { message } => {
                write!(formatter, "cannot serialize parameters: {message}")
            }
        }
    }
}

impl std::error::Error for CompileError {}

/// Errors reported by driver registration, connections, and statement execution.
#[derive(Debug)]
pub enum DatabaseError {
    /// [`Pool::connect`](crate::Pool::connect) was called before any driver was
    /// registered.
    NoDriverRegistered,
    /// No driver is registered under the requested name.
    DriverNotFound {
        /// Driver name that was looked up.
        name: String,
    },
    /// A driver with the same name has already been registered.
    DriverAlreadyRegistered {
        /// Driver name that was registered before.
        name: String,
    },
    /// Error reported by the underlying database driver.
    Backend {
        /// Driver error that caused the failure.
        source: Box<dyn std::error::Error + Send + Sync>,
    },
}

impl DatabaseError {
    /// Wraps a driver error as [`DatabaseError::Backend`].
    pub fn backend(source: impl std::error::Error + Send + Sync + 'static) -> Self {
        Self::Backend {
            source: Box::new(source),
        }
    }
}

impl fmt::Display for DatabaseError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoDriverRegistered => formatter.write_str("no database driver registered"),
            Self::DriverNotFound { name } => {
                write!(formatter, "database driver not registered: {name}")
            }
            Self::DriverAlreadyRegistered { name } => {
                write!(formatter, "database driver already registered: {name}")
            }
            Self::Backend { source } => write!(formatter, "database backend error: {source}"),
        }
    }
}

impl std::error::Error for DatabaseError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Backend { source } => Some(source.as_ref()),
            _ => None,
        }
    }
}

/// Errors produced while reading a result row or mapping it into a Rust type.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MappingError {
    /// A requested column does not exist in the row.
    ColumnNotFound {
        /// Column name as requested.
        name: String,
    },
    /// A column index is outside the row.
    ColumnOutOfRange {
        /// Requested zero-based index.
        index: usize,
        /// Number of columns in the row.
        count: usize,
    },
    /// A row value cannot be converted to the requested Rust type.
    TypeMismatch {
        /// Name of the requested type.
        expected: &'static str,
        /// Kind of the actual value (`null`, `bool`, `int`, `uint`, `float`, `text`, `bytes`).
        actual: &'static str,
    },
    /// serde could not deserialize a row into the requested type.
    Deserialize {
        /// Description reported by serde.
        message: String,
    },
}

impl fmt::Display for MappingError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ColumnNotFound { name } => write!(formatter, "column not found: {name}"),
            Self::ColumnOutOfRange { index, count } => {
                write!(
                    formatter,
                    "column index {index} is out of range ({count} columns)"
                )
            }
            Self::TypeMismatch { expected, actual } => {
                write!(formatter, "cannot convert {actual} value to {expected}")
            }
            Self::Deserialize { message } => write!(formatter, "cannot map row: {message}"),
        }
    }
}

impl std::error::Error for MappingError {}

#[cfg(test)]
mod test {
    use super::*;
    use crate::test_support::ensure_eq;

    #[test]
    fn wraps_domain_errors() -> Result<(), String> {
        let compile: Error = CompileError::MissingParam {
            name: "id".to_string(),
        }
        .into();
        ensure_eq(
            compile.to_string(),
            "SQL compile error: missing value for placeholder {id}".to_string(),
        )?;

        let database: Error = DatabaseError::DriverNotFound {
            name: "mysql".to_string(),
        }
        .into();
        ensure_eq(
            database.to_string(),
            "database error: database driver not registered: mysql".to_string(),
        )?;

        let mapping: Error = MappingError::ColumnNotFound {
            name: "id".to_string(),
        }
        .into();
        ensure_eq(
            mapping.to_string(),
            "row mapping error: column not found: id".to_string(),
        )?;

        let backend = Error::backend(std::io::Error::other("boom"));
        if !matches!(
            backend,
            Error::Database(DatabaseError::Backend { ref source }) if source.to_string() == "boom"
        ) {
            return Err("expected DatabaseError::Backend".to_string());
        }
        Ok(())
    }

    #[test]
    fn formats_compile_and_mapping_errors() -> Result<(), String> {
        ensure_eq(
            CompileError::UnusedParam {
                name: "x".to_string(),
            }
            .to_string(),
            "parameter x is not used by the SQL text".to_string(),
        )?;
        ensure_eq(
            CompileError::MissingArg { index: 2 }.to_string(),
            "missing argument for positional placeholder at 2".to_string(),
        )?;
        ensure_eq(
            CompileError::RawNotText {
                target: PlaceholderKey::Position(1),
                actual: "int",
            }
            .to_string(),
            "raw placeholder position 1 requires a text value, got int".to_string(),
        )?;
        ensure_eq(
            CompileError::MixedPlaceholders { raw: false }.to_string(),
            "placeholders {} and {N} cannot be mixed".to_string(),
        )?;
        ensure_eq(
            CompileError::MixedPlaceholders { raw: true }.to_string(),
            "raw placeholders @{} and @{N} cannot be mixed".to_string(),
        )?;
        ensure_eq(
            DatabaseError::NoDriverRegistered.to_string(),
            "no database driver registered".to_string(),
        )?;
        ensure_eq(
            MappingError::Deserialize {
                message: "bad".to_string(),
            }
            .to_string(),
            "cannot map row: bad".to_string(),
        )?;
        Ok(())
    }
}

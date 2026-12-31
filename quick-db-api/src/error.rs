use std::fmt;

/// Error returned by SQL construction, row reading, and database drivers.
#[derive(Debug)]
pub enum Error {
    /// A `:name` placeholder has no matching parameter.
    MissingParam {
        /// Placeholder name without the leading colon.
        name: String,
    },
    /// A parameter was bound but never referenced by the SQL text.
    UnusedParam {
        /// Bound parameter name.
        name: String,
    },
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
    /// A query expected one row but none was returned.
    RowNotFound,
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

impl Error {
    /// Wraps a driver error as [`Error::Backend`].
    pub fn backend(source: impl std::error::Error + Send + Sync + 'static) -> Self {
        Self::Backend {
            source: Box::new(source),
        }
    }
}

impl fmt::Display for Error {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::MissingParam { name } => {
                write!(formatter, "missing value for placeholder :{name}")
            }
            Self::UnusedParam { name } => {
                write!(formatter, "parameter {name} is not used by the SQL text")
            }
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
            Self::RowNotFound => formatter.write_str("query returned no rows"),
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

impl std::error::Error for Error {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Backend { source } => Some(source.as_ref()),
            _ => None,
        }
    }
}

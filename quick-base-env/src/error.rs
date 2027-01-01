use std::fmt;
use std::path::PathBuf;

/// Error returned when environment configuration cannot be loaded or read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EnvError {
    /// A configuration file cannot be read.
    Io {
        /// Path of the file being accessed.
        path: PathBuf,
        /// Operating system error message.
        message: String,
    },
    /// A configuration file referenced by the configuration does not exist.
    FileNotFound {
        /// Path of the missing file.
        path: PathBuf,
    },
    /// A configuration file is not valid TOML.
    Toml {
        /// Path of the invalid file.
        path: PathBuf,
        /// TOML parser error message.
        message: String,
    },
    /// The current executable path cannot be determined.
    ExecutablePath(String),
    /// `[env]` exists but is not a table.
    InvalidSection {
        /// Path of the file containing the section.
        file: PathBuf,
    },
    /// `[env].files` is not an array of strings, or contains an empty path.
    InvalidFiles {
        /// Path of the file containing `[env].files`.
        file: PathBuf,
    },
    /// A file imported through `files` declares `[env].files` itself.
    NestedFiles {
        /// Path of the imported file that declares `files`.
        file: PathBuf,
    },
    /// A `--env:` command-line argument is malformed.
    InvalidArgument {
        /// The offending argument text.
        argument: String,
    },
    /// A requested key is absent from the loaded configuration.
    KeyNotFound {
        /// Dotted key path that was requested.
        key: String,
    },
    /// A value does not have the expected type, or cannot be parsed as it.
    TypeMismatch {
        /// Dotted key path of the offending value.
        key: String,
        /// Name of the expected type.
        expected: String,
    },
    /// A `${` placeholder has no matching `}`.
    UnterminatedPlaceholder,
    /// A placeholder references a variable that is not defined.
    UnknownPlaceholder {
        /// Variable name as written in the placeholder.
        name: String,
    },
    /// Context variables reference each other in a cycle.
    PlaceholderCycle {
        /// Variable chain that forms the cycle.
        chain: String,
    },
    /// A placeholder references a context variable that is not a scalar.
    PlaceholderNotScalar {
        /// Context variable name.
        name: String,
    },
    /// Placeholder nesting or context variable chaining is too deep.
    PlaceholderTooDeep,
    /// The decryption key cannot be read, parsed, or used for a scheme.
    InvalidKey {
        /// Description of the problem; never contains key material.
        message: String,
    },
    /// A `@enc(...)` value is malformed or uses an unsupported scheme.
    InvalidEncryptedValue {
        /// Dotted key path of the offending value.
        key: String,
        /// Description of the problem.
        message: String,
    },
    /// Decrypting a `@enc(...)` value failed.
    DecryptionFailed {
        /// Dotted key path of the offending value.
        key: String,
        /// Underlying failure message.
        message: String,
    },
    /// The process-wide configuration has already been installed.
    GlobalAlreadyInitialized,
}

impl fmt::Display for EnvError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io { path, message } => {
                write!(formatter, "failed to read {}: {message}", path.display())
            }
            Self::FileNotFound { path } => {
                write!(formatter, "file not found: {}", path.display())
            }
            Self::Toml { path, message } => {
                write!(formatter, "invalid TOML in {}: {message}", path.display())
            }
            Self::ExecutablePath(message) => {
                write!(formatter, "cannot determine executable path: {message}")
            }
            Self::InvalidSection { file } => {
                write!(formatter, "[env] must be a table in {}", file.display())
            }
            Self::InvalidFiles { file } => {
                write!(
                    formatter,
                    "[env].files must be an array of non-empty strings in {}",
                    file.display()
                )
            }
            Self::NestedFiles { file } => {
                write!(
                    formatter,
                    "imported file {} must not declare [env].files",
                    file.display()
                )
            }
            Self::InvalidArgument { argument } => {
                write!(formatter, "invalid argument: {argument}")
            }
            Self::KeyNotFound { key } => write!(formatter, "key not found: {key}"),
            Self::TypeMismatch { key, expected } => {
                write!(formatter, "value of {key} is not a valid {expected}")
            }
            Self::UnterminatedPlaceholder => formatter.write_str("unterminated placeholder"),
            Self::UnknownPlaceholder { name } => {
                write!(formatter, "unknown placeholder variable: {name}")
            }
            Self::PlaceholderCycle { chain } => {
                write!(formatter, "placeholder reference cycle: {chain}")
            }
            Self::PlaceholderNotScalar { name } => {
                write!(formatter, "placeholder variable {name} is not a scalar")
            }
            Self::PlaceholderTooDeep => formatter.write_str("placeholder nesting is too deep"),
            Self::InvalidKey { message } => write!(formatter, "invalid decryption key: {message}"),
            Self::InvalidEncryptedValue { key, message } => {
                write!(formatter, "invalid encrypted value at {key}: {message}")
            }
            Self::DecryptionFailed { key, message } => {
                write!(formatter, "failed to decrypt {key}: {message}")
            }
            Self::GlobalAlreadyInitialized => {
                formatter.write_str("environment configuration is already initialized globally")
            }
        }
    }
}

impl std::error::Error for EnvError {}

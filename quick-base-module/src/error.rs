//! Error types for module registration and initialization.

use std::fmt;

/// Errors returned by the module registry.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RegistryError {
    /// The requested module has no registered value.
    NotRegistered {
        /// Module name that was looked up.
        module: &'static str,
    },
    /// The module exists but its registered value has a different type.
    TypeMismatch {
        /// Module name that was looked up.
        module: &'static str,
        /// Type requested by the caller.
        expected: &'static str,
        /// Type actually registered for the module.
        actual: &'static str,
    },
    /// The module name is already registered.
    AlreadyRegistered {
        /// Module name that was already taken.
        module: &'static str,
    },
    /// The global write lock is poisoned because a writer panicked.
    WriteLockPoisoned,
}

impl fmt::Display for RegistryError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotRegistered { module } => {
                write!(formatter, "module `{module}` is not registered")
            }
            Self::TypeMismatch {
                module,
                expected,
                actual,
            } => write!(
                formatter,
                "module `{module}` is registered as `{actual}`, not `{expected}`"
            ),
            Self::AlreadyRegistered { module } => {
                write!(formatter, "module `{module}` is already registered")
            }
            Self::WriteLockPoisoned => {
                formatter.write_str("module registry write lock is poisoned")
            }
        }
    }
}

impl std::error::Error for RegistryError {}

/// Error returned by [`crate::Module::init`].
#[derive(Debug)]
pub enum ModuleInitError<E> {
    /// The module's own [`crate::Module::bootstrap`] failed.
    Module(E),
    /// Registering the initialized module failed.
    Registry(RegistryError),
}

impl<E: fmt::Display> fmt::Display for ModuleInitError<E> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Module(error) => error.fmt(formatter),
            Self::Registry(error) => error.fmt(formatter),
        }
    }
}

impl<E: std::error::Error + 'static> std::error::Error for ModuleInitError<E> {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Module(error) => Some(error),
            Self::Registry(error) => Some(error),
        }
    }
}

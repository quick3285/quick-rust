//! The [`Web`] module: module type, `Module` implementation, process-wide
//! entry points, and the operation registry.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard};

use quick_base_module::{InitError, Module, get_optional};

use crate::error::Error;
use crate::route::{Operation, RouteError};

/// Process-wide web foundation: owns the operation registry.
///
/// Initializing the module only creates the registry; it never binds a port or
/// performs I/O. Business modules register operations during initialization and
/// capability modules bind transport routes to those operations. Binding and
/// serving belong to the capability modules.
#[derive(Debug)]
pub struct Web {
    operations: Mutex<HashMap<String, Arc<Operation>>>,
}

impl Web {
    /// Creates an empty web instance.
    pub fn new() -> Self {
        Self {
            operations: Mutex::new(HashMap::new()),
        }
    }

    /// Locks the registry; a poisoned lock still hands back its map because the
    /// critical sections here cannot leave it inconsistent.
    fn lock(&self) -> MutexGuard<'_, HashMap<String, Arc<Operation>>> {
        self.operations
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    /// Registers an operation under its name.
    ///
    /// The name must be non-empty and contain no whitespace. Duplicate names
    /// and invalid names fail with a `System` error carrying [`RouteError`].
    pub fn register(&self, operation: Operation) -> Result<(), Error> {
        let name = operation.name().to_string();
        if name.is_empty() || name.chars().any(char::is_whitespace) {
            return Err(Error::system(RouteError::InvalidOperationName { name }));
        }
        let mut operations = self.lock();
        if operations.contains_key(&name) {
            return Err(Error::system(RouteError::DuplicateOperation { name }));
        }
        operations.insert(name, Arc::new(operation));
        Ok(())
    }

    /// Looks up a registered operation by name.
    ///
    /// Capability modules call this while binding transport routes so a missing
    /// operation is reported during initialization. A missing name fails with a
    /// `System` error carrying [`RouteError::OperationNotFound`].
    pub fn operation(&self, name: &str) -> Result<Arc<Operation>, Error> {
        self.lock().get(name).cloned().ok_or_else(|| {
            Error::system(RouteError::OperationNotFound {
                name: name.to_string(),
            })
        })
    }

    /// Snapshot of every registered operation.
    pub fn operations(&self) -> Vec<Arc<Operation>> {
        self.lock().values().cloned().collect()
    }
}

impl Default for Web {
    fn default() -> Self {
        Self::new()
    }
}

impl Module for Web {
    const NAME: &'static str = "web";
    type Error = Error;

    fn bootstrap() -> Result<Self, Self::Error> {
        Ok(Self::new())
    }
}

/// Initializes and registers the process-wide [`Web`] instance.
///
/// Idempotent; equivalent to `<Web as Module>::init()`.
pub fn init() -> Result<&'static Web, InitError<Error>> {
    <Web as Module>::init()
}

/// Returns the process-wide [`Web`] instance registered by [`init`].
///
/// Panics before initialization.
pub fn global() -> &'static Web {
    <Web as Module>::global()
}

/// Returns the process-wide [`Web`] instance, or `None` before [`init`].
pub fn try_global() -> Option<&'static Web> {
    get_optional::<Web>(Web::NAME)
}

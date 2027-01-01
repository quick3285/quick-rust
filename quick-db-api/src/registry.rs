//! Driver registry: drivers register a [`Driver`] implementation at startup and
//! [`Pool::connect`](crate::Pool::connect) dispatches through the first
//! registered driver while
//! [`Pool::connect_driver`](crate::Pool::connect_driver) picks one by name.

use std::sync::{Mutex, OnceLock};

use crate::backend::{BoxFuture, PoolBackend};
use crate::dialect::Dialect;
use crate::error::DatabaseError;

/// A registered database driver that opens pools on request.
///
/// Driver crates implement this trait for a `'static` value and pass it to
/// [`register_driver`] from their startup function (for example
/// `quick_db_mysql::init()`). The crate keeps the value for the rest of the
/// process.
pub trait Driver: Send + Sync {
    /// Driver name used with
    /// [`Pool::connect_driver`](crate::Pool::connect_driver), such as
    /// `"mysql"` or `"postgres"`.
    fn name(&self) -> &'static str;

    /// SQL dialect of the driver.
    fn dialect(&self) -> Dialect;

    /// Opens a connection pool for an optional driver-defined scope.
    ///
    /// `None` selects the default scope (`[<driver>]`); `Some(scope)` selects
    /// the named scope (`[<driver>.<scope>]`).
    fn connect<'a>(
        &'a self,
        scope: Option<&'a str>,
    ) -> BoxFuture<'a, Result<Box<dyn PoolBackend>, DatabaseError>>;
}

fn drivers() -> &'static Mutex<Vec<&'static dyn Driver>> {
    static DRIVERS: OnceLock<Mutex<Vec<&'static dyn Driver>>> = OnceLock::new();
    DRIVERS.get_or_init(|| Mutex::new(Vec::new()))
}

fn lock() -> std::sync::MutexGuard<'static, Vec<&'static dyn Driver>> {
    drivers()
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// Registers `driver` so [`Pool::connect_driver`](crate::Pool::connect_driver)
/// can dispatch to it by [`Driver::name`].
///
/// Registration is process-wide and permanent. The first driver registered in
/// the process becomes the default driver used by
/// [`Pool::connect`](crate::Pool::connect). Registering a second driver with
/// the same name fails with [`DatabaseError::DriverAlreadyRegistered`].
pub fn register_driver(driver: &'static dyn Driver) -> Result<(), DatabaseError> {
    let name = driver.name();
    let mut registered = lock();
    if registered.iter().any(|existing| existing.name() == name) {
        return Err(DatabaseError::DriverAlreadyRegistered {
            name: name.to_string(),
        });
    }
    registered.push(driver);
    Ok(())
}

/// Returns the driver registered under `name`, if any.
pub fn registered_driver(name: &str) -> Option<&'static dyn Driver> {
    lock().iter().copied().find(|driver| driver.name() == name)
}

/// Returns the default driver used by [`Pool::connect`](crate::Pool::connect):
/// the first driver registered in the process.
pub fn default_driver() -> Option<&'static dyn Driver> {
    let registered = lock();
    registered.first().copied()
}

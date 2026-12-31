//! Driver registry: drivers register a [`Driver`] implementation at startup and
//! [`Pool::connect`](crate::Pool::connect) dispatches through it.

use std::sync::{Mutex, OnceLock};

use crate::backend::{BoxFuture, PoolBackend};
use crate::dialect::Dialect;
use crate::error::Error;

/// A registered database driver that opens pools on request.
///
/// Driver crates implement this trait for a `'static` value and pass it to
/// [`register_driver`] from their startup function (for example
/// `quick_db_mysql::init()`). The crate keeps the value for the rest of the
/// process.
pub trait Driver: Send + Sync {
    /// Driver name used with [`Pool::connect`](crate::Pool::connect), such as
    /// `"mysql"` or `"postgres"`.
    fn name(&self) -> &'static str;

    /// SQL dialect of the driver.
    fn dialect(&self) -> Dialect;

    /// Opens a connection pool for the driver-defined data source `name`.
    fn connect<'a>(&'a self, name: &'a str) -> BoxFuture<'a, Result<Box<dyn PoolBackend>, Error>>;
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

/// Registers `driver` so [`Pool::connect`](crate::Pool::connect) can dispatch
/// to it by [`Driver::name`].
///
/// Registration is process-wide and permanent. Registering a second driver with
/// the same name fails with [`Error::DriverAlreadyRegistered`].
pub fn register_driver(driver: &'static dyn Driver) -> Result<(), Error> {
    let name = driver.name();
    let mut registered = lock();
    if registered.iter().any(|existing| existing.name() == name) {
        return Err(Error::DriverAlreadyRegistered {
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

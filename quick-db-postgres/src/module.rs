//! The [`Postgres`] module: module type, `Module` implementation, and crate-level
//! process-wide entry points.

use std::sync::Mutex;

use quick_base_module::{Module, ModuleInitError, get_optional, register};
use quick_db::{Driver, register_driver, registered_driver};

use crate::config::Config;
use crate::error::PostgresError;

static INIT_LOCK: Mutex<()> = Mutex::new(());

/// PostgreSQL driver handle returned by [`init`](crate::init) and
/// [`global`](crate::global).
///
/// It owns the parsed `[postgres]` configuration and implements
/// [`quick_db::Driver`], so `quick_db::Pool::connect()` (default
/// driver, scope `None`), `Pool::connect_driver("postgres")`, or
/// `Pool::connect_with_scope(Some(scope))` /
/// `Pool::connect_driver_with_scope("postgres", Some(scope))` opens a pool
/// using the resolved scope from that configuration.
#[derive(Debug)]
pub struct Postgres {
    pub(crate) config: Config,
}

impl Module for Postgres {
    const NAME: &'static str = "postgres";
    type Error = PostgresError;

    fn bootstrap() -> Result<Self, Self::Error> {
        let environment = quick_base_env::global();
        let config = Config::from_env(environment)?;
        Ok(Self::new(config))
    }

    fn init() -> Result<&'static Self, ModuleInitError<Self::Error>> {
        let _guard = INIT_LOCK
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        if let Some(handle) = get_optional::<Self>(Self::NAME) {
            ensure_registered(handle).map_err(ModuleInitError::Module)?;
            return Ok(handle);
        }
        let handle = register(
            Self::NAME,
            Self::bootstrap().map_err(ModuleInitError::Module)?,
        )
        .map_err(ModuleInitError::Registry)?;
        ensure_registered(handle).map_err(ModuleInitError::Module)?;
        Ok(handle)
    }
}

/// Parses `[postgres]` from the process-wide environment and registers the driver.
///
/// Call `quick_base_env::init()` before calling this function. The first call
/// validates the `[postgres]` configuration, registers the driver handle, and
/// registers it with `quick-db` under the name `"postgres"`; later calls
/// return the registered handle without parsing or registering again.
/// Equivalent to `<Postgres as Module>::init()`.
pub fn init() -> Result<&'static Postgres, ModuleInitError<PostgresError>> {
    <Postgres as Module>::init()
}

/// Returns the process-wide PostgreSQL driver handle registered by [`init`].
///
/// Panics when [`init`] has not been called.
pub fn global() -> &'static Postgres {
    <Postgres as Module>::global()
}

fn ensure_registered(handle: &'static Postgres) -> Result<(), PostgresError> {
    match registered_driver(handle.name()) {
        Some(existing) => {
            let existing_ptr = existing as *const dyn Driver as *const ();
            let handle_ptr = handle as *const Postgres as *const ();
            if std::ptr::eq(existing_ptr, handle_ptr) {
                Ok(())
            } else {
                Err(PostgresError::Register {
                    message: format!(
                        "the `{}` driver name is already registered by another crate",
                        handle.name()
                    ),
                })
            }
        }
        None => register_driver(handle).map_err(|error| PostgresError::Register {
            message: error.to_string(),
        }),
    }
}

#[cfg(test)]
mod test {
    use super::*;
    use crate::test_support::{TempDir, block_on, ensure_eq};
    use quick_base_env::Env;
    use quick_db::{DatabaseError, Dialect, Pool};

    #[test]
    fn requires_init_and_registers_driver() -> Result<(), String> {
        let previous = std::panic::take_hook();
        std::panic::set_hook(Box::new(|_| {}));
        let outcome = std::panic::catch_unwind(global);
        std::panic::set_hook(previous);
        if outcome.is_ok() {
            return Err("expected global() to panic before init()".to_string());
        }

        let dir = TempDir::new()?;
        dir.write(
            "env.toml",
            r#"
[postgres]
host = "127.0.0.1"
port = 5432
user = "app"
password = "secret"
database = "news"
"#,
        )?;
        let environment = Env::builder()
            .path(dir.path())
            .args(Vec::<String>::new())
            .os_env(Vec::<(String, String)>::new())
            .load()
            .map_err(|error| error.to_string())?;
        quick_base_env::init_with(environment).map_err(|error| error.to_string())?;

        let handle = init().map_err(|error| error.to_string())?;
        if !std::ptr::eq(handle, global()) {
            return Err("global() returned a different handle".to_string());
        }
        ensure_eq(handle.dialect(), Dialect::Postgres)?;
        ensure_eq(handle.name(), "postgres")?;

        let registered =
            registered_driver("postgres").ok_or_else(|| "postgres not registered".to_string())?;
        ensure_eq(registered.name(), "postgres")?;
        ensure_eq(registered.dialect(), Dialect::Postgres)?;

        let repeated = init().map_err(|error| error.to_string())?;
        if !std::ptr::eq(repeated, handle) {
            return Err("init() returned a different handle".to_string());
        }

        // Selecting an unknown scope fails before any network connection.
        let error = block_on(Pool::connect_driver_with_scope("postgres", Some("missing")))
            .err()
            .ok_or_else(|| "expected connect error".to_string())?;
        if !matches!(
            &error,
            DatabaseError::Backend { source }
                if source.to_string().contains("unknown PostgreSQL scope `missing`")
        ) {
            return Err(format!(
                "expected UnknownScope backend error, got {error:?}"
            ));
        }
        Ok(())
    }
}

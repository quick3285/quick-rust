//! Process-wide PostgreSQL driver initialization and access.

use std::sync::{Mutex, OnceLock};

use quick_db_api::{Driver, register_driver, registered_driver};

use crate::config::Config;
use crate::driver::Postgres;
use crate::error::PostgresError;

static GLOBAL: OnceLock<Postgres> = OnceLock::new();
static INIT_LOCK: Mutex<()> = Mutex::new(());

/// Parses `[postgres]` from the process-wide environment and registers the driver.
///
/// Call `quick_base_env::init(None)` before calling this function. The first call
/// validates the `[postgres]` configuration, installs the driver handle, and
/// registers it with `quick-db-api` under the name `"postgres"`; later calls
/// return the installed handle without parsing or registering again.
pub fn init() -> Result<&'static Postgres, PostgresError> {
    let _guard = INIT_LOCK
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    if let Some(handle) = GLOBAL.get() {
        ensure_registered(handle)?;
        return Ok(handle);
    }
    let environment = quick_base_env::global();
    let config = Config::from_env(environment)?;
    let handle = GLOBAL.get_or_init(|| Postgres::new(config));
    ensure_registered(handle)?;
    Ok(handle)
}

/// Returns the process-wide PostgreSQL driver handle installed by [`init`].
///
/// Panics when [`init`] has not been called.
pub fn global() -> &'static Postgres {
    GLOBAL.get().expect(
        "quick-db-postgres: call quick_db_postgres::init() before quick_db_postgres::global()",
    )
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
    use quick_base_env::Environment;
    use quick_db_api::{DatabaseError, Dialect, Pool};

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
        let environment = Environment::builder()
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

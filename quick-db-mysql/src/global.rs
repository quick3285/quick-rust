//! Process-wide MySQL driver initialization and access.

use std::sync::{Mutex, OnceLock};

use quick_db_api::{Driver, register_driver, registered_driver};

use crate::config::Config;
use crate::driver::MySql;
use crate::error::MysqlError;

static GLOBAL: OnceLock<MySql> = OnceLock::new();
static INIT_LOCK: Mutex<()> = Mutex::new(());

/// Parses `[mysql]` from the process-wide environment and registers the driver.
///
/// Call `quick_base_env::init(None)` before calling this function. The first call
/// validates the `[mysql]` configuration, installs the driver handle, and
/// registers it with `quick-db-api` under the name `"mysql"`; later calls
/// return the installed handle without parsing or registering again.
pub fn init() -> Result<&'static MySql, MysqlError> {
    let _guard = INIT_LOCK
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    if let Some(handle) = GLOBAL.get() {
        ensure_registered(handle)?;
        return Ok(handle);
    }
    let environment = quick_base_env::global();
    let config = Config::from_env(environment)?;
    let handle = GLOBAL.get_or_init(|| MySql::new(config));
    ensure_registered(handle)?;
    Ok(handle)
}

/// Returns the process-wide MySQL driver handle installed by [`init`].
///
/// Panics when [`init`] has not been called.
pub fn global() -> &'static MySql {
    GLOBAL
        .get()
        .expect("quick-db-mysql: call quick_db_mysql::init() before quick_db_mysql::global()")
}

fn ensure_registered(handle: &'static MySql) -> Result<(), MysqlError> {
    match registered_driver(handle.name()) {
        Some(existing) => {
            let existing_ptr = existing as *const dyn Driver as *const ();
            let handle_ptr = handle as *const MySql as *const ();
            if std::ptr::eq(existing_ptr, handle_ptr) {
                Ok(())
            } else {
                Err(MysqlError::Register {
                    message: format!(
                        "the `{}` driver name is already registered by another crate",
                        handle.name()
                    ),
                })
            }
        }
        None => register_driver(handle).map_err(|error| MysqlError::Register {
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
[mysql]
host = "127.0.0.1"
port = 3306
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
        ensure_eq(handle.dialect(), Dialect::MySql)?;
        ensure_eq(handle.name(), "mysql")?;

        let registered =
            registered_driver("mysql").ok_or_else(|| "mysql not registered".to_string())?;
        ensure_eq(registered.name(), "mysql")?;
        ensure_eq(registered.dialect(), Dialect::MySql)?;

        let repeated = init().map_err(|error| error.to_string())?;
        if !std::ptr::eq(repeated, handle) {
            return Err("init() returned a different handle".to_string());
        }

        // Selecting an unknown scope fails before any network connection.
        let error = block_on(Pool::connect_driver_with_scope("mysql", Some("missing")))
            .err()
            .ok_or_else(|| "expected connect error".to_string())?;
        if !matches!(
            &error,
            DatabaseError::Backend { source } if source.to_string().contains("unknown MySQL scope `missing`")
        ) {
            return Err(format!(
                "expected UnknownScope backend error, got {error:?}"
            ));
        }
        Ok(())
    }
}

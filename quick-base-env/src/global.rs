//! Process-wide configuration installed by [`init`] and read through [`global`].

use std::sync::OnceLock;

use crate::environment::Environment;
use crate::error::EnvError;

static GLOBAL: OnceLock<Environment> = OnceLock::new();

/// Loads the process-wide configuration and installs it.
///
/// Call this once at the start of `main` before using [`global`]. The first
/// call behaves like [`Environment::load`]: it reads `env.toml` from the
/// executable directory, scans process arguments for `--env:` options, and
/// decrypts `@enc(...)` values with the key configured in `[env]`.
/// Calling `init` again returns the installed configuration without reloading.
///
/// `key` is an optional fallback decryption key text used only when the
/// configuration does not set `[env].keyFile` or `[env].key`; configuration
/// keys always take priority. Pass `None` to use the built-in default key.
pub fn init(key: Option<&str>) -> Result<&'static Environment, EnvError> {
    if let Some(environment) = GLOBAL.get() {
        return Ok(environment);
    }
    let mut builder = Environment::builder();
    if let Some(key) = key {
        builder = builder.key(key);
    }
    let environment = builder.load()?;
    let _ = GLOBAL.set(environment);
    GLOBAL.get().ok_or(EnvError::GlobalAlreadyInitialized)
}

/// Returns the process-wide configuration installed by [`init`] or [`init_with`].
///
/// Panics when no configuration has been installed yet.
pub fn global() -> &'static Environment {
    GLOBAL
        .get()
        .expect("quick-base-env: call quick_base_env::init(None) before quick_base_env::global()")
}

/// Installs an already loaded configuration as the process-wide one.
///
/// Fails with [`EnvError::GlobalAlreadyInitialized`] when the process-wide
/// configuration has already been installed.
pub fn init_with(environment: Environment) -> Result<&'static Environment, EnvError> {
    if GLOBAL.set(environment).is_err() {
        return Err(EnvError::GlobalAlreadyInitialized);
    }
    GLOBAL.get().ok_or(EnvError::GlobalAlreadyInitialized)
}

#[cfg(test)]
mod test {
    use super::*;
    use crate::test_support::{TempDir, ensure_eq};

    fn load(dir: &TempDir) -> Result<Environment, String> {
        Environment::builder()
            .path(dir.path())
            .args(Vec::<String>::new())
            .os_env(Vec::<(String, String)>::new())
            .load()
            .map_err(|error| error.to_string())
    }

    #[test]
    fn global_requires_init_and_is_single_slot() -> Result<(), String> {
        // Calling global() before init() panics with a hint.
        let previous = std::panic::take_hook();
        std::panic::set_hook(Box::new(|_| {}));
        let outcome = std::panic::catch_unwind(global);
        std::panic::set_hook(previous);
        if outcome.is_ok() {
            return Err("expected global() to panic before init()".to_string());
        }

        // No env.toml next to the test binary: init(None) fails and the failure
        // is not cached.
        match init(None) {
            Err(EnvError::FileNotFound { .. }) => {}
            other => return Err(format!("expected FileNotFound, got {other:?}")),
        }

        let dir = TempDir::new()?;
        dir.write(
            "env.toml",
            "[env]\nname = \"global\"\n\n[server]\nport = 8080\n",
        )?;

        let installed = init_with(load(&dir)?).map_err(|error| error.to_string())?;
        ensure_eq(installed.name(), Some("global"))?;
        ensure_eq(
            installed
                .get_i64("server.port")
                .map_err(|error| error.to_string())?,
            8080,
        )?;

        let shared = global();
        if !std::ptr::eq(shared, installed) {
            return Err("global() returned a different instance".to_string());
        }

        let again = init(None).map_err(|error| error.to_string())?;
        if !std::ptr::eq(again, installed) {
            return Err("init(None) reloaded the configuration".to_string());
        }

        match init_with(load(&dir)?) {
            Err(EnvError::GlobalAlreadyInitialized) => {}
            other => return Err(format!("expected GlobalAlreadyInitialized, got {other:?}")),
        }
        Ok(())
    }
}

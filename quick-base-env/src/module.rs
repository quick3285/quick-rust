//! The [`Env`] module: module type, `Module` implementation, and crate-level
//! process-wide entry points.

use std::path::PathBuf;

use quick_base_module::{Module, ModuleInitError, ModuleWithOptions, register};

use crate::error::EnvError;

/// Loaded environment configuration: merged TOML tables with `@enc(...)`
/// values decrypted and placeholders resolved.
#[derive(Debug, Clone)]
pub struct Env {
    pub(crate) config: toml::Table,
    pub(crate) name: Option<String>,
    pub(crate) directory: PathBuf,
}

/// Options for initializing [`Env`] through [`ModuleWithOptions::init_with_options`].
#[derive(Debug, Clone, Default)]
pub struct EnvOptions {
    key: Option<String>,
}

impl EnvOptions {
    /// Options without a fallback decryption key.
    pub fn new() -> Self {
        Self::default()
    }

    /// Sets a fallback decryption key.
    ///
    /// The key is used only when the configuration does not set
    /// `[env].keyFile` or `[env].key`; configuration keys always take priority.
    pub fn key(mut self, key: impl Into<String>) -> Self {
        self.key = Some(key.into());
        self
    }
}

impl Module for Env {
    const NAME: &'static str = "env";
    type Error = EnvError;

    fn bootstrap() -> Result<Self, Self::Error> {
        <Self as ModuleWithOptions>::bootstrap_with(EnvOptions::new())
    }
}

impl ModuleWithOptions for Env {
    type Options = EnvOptions;

    fn bootstrap_with(options: Self::Options) -> Result<Self, Self::Error> {
        match options.key {
            Some(key) => Env::builder().key(key).load(),
            None => Env::load(),
        }
    }
}

/// Loads the process-wide configuration and registers it.
///
/// Call this once at the start of `main` before using [`global`]. The first
/// call behaves like [`Env::load`]: it reads `env.toml` from the
/// executable directory, scans process arguments for `--env:` options, and
/// decrypts `@enc(...)` values with the key configured in `[env]` (or the
/// built-in default key). Calling `init` again returns the registered
/// configuration without reloading.
///
/// Use [`init_with_key`] to pass a fallback decryption key, [`Env::init_with_options`]
/// to pass [`EnvOptions`] directly, or [`init_with`] to register an already
/// loaded configuration. Equivalent to `<Env as Module>::init()`.
pub fn init() -> Result<&'static Env, ModuleInitError<EnvError>> {
    <Env as Module>::init()
}

/// Loads the process-wide configuration with a fallback decryption key and registers it.
///
/// Equivalent to ``<Env as ModuleWithOptions>::init_with_options(EnvOptions::new().key(key))``.
/// `key` is used only when the configuration does not set `[env].keyFile` or
/// `[env].key`; configuration keys always take priority. Idempotent: when the
/// configuration is already registered, the existing instance is returned
/// without reloading.
pub fn init_with_key(key: &str) -> Result<&'static Env, ModuleInitError<EnvError>> {
    <Env as ModuleWithOptions>::init_with_options(EnvOptions::new().key(key))
}

/// Returns the process-wide configuration registered by [`init`],
/// [`init_with_key`], or [`init_with`].
///
/// Panics when no configuration has been registered yet.
pub fn global() -> &'static Env {
    <Env as Module>::global()
}

/// Registers an already loaded configuration as the process-wide one.
///
/// Fails with [`ModuleInitError::Registry`] when the module name is already
/// registered.
pub fn init_with(environment: Env) -> Result<&'static Env, ModuleInitError<EnvError>> {
    register(Env::NAME, environment).map_err(ModuleInitError::Registry)
}

#[cfg(test)]
mod test {
    use quick_base_module::{Module, ModuleInitError, RegistryError};

    use super::*;
    use crate::test_support::{TempDir, ensure_eq};

    fn load(dir: &TempDir) -> Result<Env, String> {
        Env::builder()
            .path(dir.path())
            .args(Vec::<String>::new())
            .os_env(Vec::<(String, String)>::new())
            .load()
            .map_err(|error| error.to_string())
    }

    #[test]
    fn global_requires_init_and_is_registered_once() -> Result<(), String> {
        // Calling global() before init() panics with a hint.
        let previous = std::panic::take_hook();
        std::panic::set_hook(Box::new(|_| {}));
        let outcome = std::panic::catch_unwind(global);
        std::panic::set_hook(previous);
        if outcome.is_ok() {
            return Err("expected global() to panic before init()".to_string());
        }

        // No env.toml next to the test binary: init() fails and the failure
        // is not registered.
        match init() {
            Err(ModuleInitError::Module(EnvError::FileNotFound { .. })) => {}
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
        let registered =
            quick_base_module::get::<Env>(Env::NAME).map_err(|error| error.to_string())?;
        if !std::ptr::eq(registered, installed) {
            return Err("registered configuration differs from init_with value".to_string());
        }

        let shared = global();
        if !std::ptr::eq(shared, installed) {
            return Err("global() returned a different instance".to_string());
        }

        let again = init().map_err(|error| error.to_string())?;
        if !std::ptr::eq(again, installed) {
            return Err("init() reloaded the configuration".to_string());
        }

        match init_with(load(&dir)?) {
            Err(ModuleInitError::Registry(RegistryError::AlreadyRegistered { module })) => {
                ensure_eq(module, Env::NAME)?;
            }
            other => return Err(format!("expected AlreadyRegistered, got {other:?}")),
        }
        Ok(())
    }
}

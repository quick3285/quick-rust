//! The [`Tracing`] module: module type, `Module` implementation, and
//! crate-level process-wide entry points.

use std::sync::Mutex;

use quick_base_module::{Module, ModuleInitError, get_optional, register};

use crate::config::Config;
use crate::error::TracingError;

static INIT_LOCK: Mutex<()> = Mutex::new(());

/// Marker for the installed process-wide tracing subscriber.
#[derive(Debug)]
pub struct Tracing {
    _private: (),
}

impl Module for Tracing {
    const NAME: &'static str = "tracing";
    type Error = TracingError;

    fn bootstrap() -> Result<Self, Self::Error> {
        let environment = quick_base_env::global();
        let config = Config::from_env(environment)?;
        crate::install::install(&config)?;
        Ok(Self { _private: () })
    }

    fn init() -> Result<&'static Self, ModuleInitError<Self::Error>> {
        let _guard = INIT_LOCK
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        if let Some(handle) = get_optional::<Self>(Self::NAME) {
            return Ok(handle);
        }
        register(
            Self::NAME,
            Self::bootstrap().map_err(ModuleInitError::Module)?,
        )
        .map_err(ModuleInitError::Registry)
    }
}

/// Loads `[tracing]` from the process-wide environment and installs the global subscriber.
///
/// Call `quick_base_env::init()` before calling this function. The first call applies
/// all `[tracing]` defaults when the section is missing; later calls return the
/// registered handle without installing another subscriber. Equivalent to
/// `<Tracing as Module>::init()`.
pub fn init() -> Result<&'static Tracing, ModuleInitError<TracingError>> {
    <Tracing as Module>::init()
}

/// Returns the process-wide tracing handle registered by [`init`].
///
/// Panics when [`init`] has not been called.
pub fn global() -> &'static Tracing {
    <Tracing as Module>::global()
}

#[cfg(test)]
mod test {
    use super::*;
    use quick_base_env::Env;

    #[test]
    fn requires_init_and_installs_single_subscriber() -> Result<(), String> {
        let previous = std::panic::take_hook();
        std::panic::set_hook(Box::new(|_| {}));
        let outcome = std::panic::catch_unwind(global);
        std::panic::set_hook(previous);
        if outcome.is_ok() {
            return Err("expected global() to panic before init()".to_string());
        }

        let dir = crate::test_support::TempDir::new()?;
        dir.write(
            "env.toml",
            r#"
[tracing]
level = "info"
output = "file"

[tracing.file]
dir = "logs"
prefix = "app"
suffix = "log"
date_format = "%Y-%m-%d %H:%M:%S"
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
        let again = global();
        if !std::ptr::eq(handle, again) {
            return Err("global() returned a different handle".to_string());
        }

        tracing::info!(target: "quick_base_tracing_test", "hello file log");
        let path = dir.path().join("logs").join("app.log");
        let contents = std::fs::read_to_string(&path).map_err(|error| error.to_string())?;
        if !contents.contains("hello file log") {
            return Err(format!("expected log line in {contents:?}"));
        }

        let repeated = init().map_err(|error| error.to_string())?;
        if !std::ptr::eq(repeated, handle) {
            return Err("init() returned a different handle".to_string());
        }
        Ok(())
    }
}

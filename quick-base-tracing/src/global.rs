//! Process-wide tracing initialization and access.

use std::io::IsTerminal;
use std::sync::{Mutex, OnceLock};

use tracing::Subscriber;
use tracing_subscriber::EnvFilter;
use tracing_subscriber::fmt;
use tracing_subscriber::layer::{Layer, SubscriberExt};
use tracing_subscriber::registry::LookupSpan;

use crate::config::{Ansi, Config, FileConfig, FormatConfig, Output};
use crate::error::{TracingError, config_error};
use crate::format::TimestampTimer;
use crate::rolling::{RollingWriter, SharedWriter};

static GLOBAL: OnceLock<Tracing> = OnceLock::new();
static INIT_LOCK: Mutex<()> = Mutex::new(());

/// Marker for the installed process-wide tracing subscriber.
#[derive(Debug)]
pub struct Tracing {
    _private: (),
}

/// Loads `[tracing]` from the process-wide environment and installs the global subscriber.
///
/// Call `quick_base_env::init(None)` before calling this function. The first call applies
/// all `[tracing]` defaults when the section is missing; later calls return the
/// installed handle without installing another subscriber.
pub fn init() -> Result<&'static Tracing, TracingError> {
    let _guard = INIT_LOCK
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    if let Some(handle) = GLOBAL.get() {
        return Ok(handle);
    }
    let environment = quick_base_env::global();
    let config = Config::from_env(environment)?;
    install(&config)?;
    let _ = GLOBAL.set(Tracing { _private: () });
    GLOBAL.get().ok_or(TracingError::AlreadyInitialized)
}

/// Returns the process-wide tracing handle installed by [`init`].
///
/// Panics when [`init`] has not been called.
pub fn global() -> &'static Tracing {
    GLOBAL.get().expect(
        "quick-base-tracing: call quick_base_tracing::init() before quick_base_tracing::global()",
    )
}

fn install(config: &Config) -> Result<(), TracingError> {
    let filter = build_filter(config)?;
    let registry = tracing_subscriber::registry().with(filter);
    match config.output {
        Output::Console => {
            let subscriber = registry.with(console_layer(&config.console));
            tracing::subscriber::set_global_default(subscriber)
                .map_err(|_| TracingError::AlreadyInitialized)?;
        }
        Output::File => {
            let file = file_layer(&config.file)?;
            let subscriber = registry.with(file);
            tracing::subscriber::set_global_default(subscriber)
                .map_err(|_| TracingError::AlreadyInitialized)?;
        }
        Output::Both => {
            let console = console_layer(&config.console);
            let file = file_layer(&config.file)?;
            let subscriber = registry.with(console).with(file);
            tracing::subscriber::set_global_default(subscriber)
                .map_err(|_| TracingError::AlreadyInitialized)?;
        }
    }
    Ok(())
}

fn build_filter(config: &Config) -> Result<EnvFilter, TracingError> {
    let specification = if config.filter.is_empty() {
        config.level.clone()
    } else {
        let mut directives = config.filter.clone();
        directives.push(config.level.clone());
        directives.join(",")
    };
    EnvFilter::try_new(&specification)
        .map_err(|error| config_error("tracing.filter", error.to_string()))
}

fn console_layer<S>(config: &FormatConfig) -> impl Layer<S> + Send + Sync
where
    S: Subscriber + for<'a> LookupSpan<'a> + Send + Sync,
{
    fmt::layer()
        .with_ansi(ansi_enabled(config.ansi))
        .with_timer(TimestampTimer::new(
            config.date_format.clone(),
            config.timezone,
        ))
        .with_level(config.level)
        .with_target(config.target)
        .with_thread_ids(config.thread)
        .with_thread_names(config.thread)
        .with_file(config.source)
        .with_line_number(config.source)
}

fn file_layer<S>(config: &FileConfig) -> Result<impl Layer<S> + Send + Sync, TracingError>
where
    S: Subscriber + for<'a> LookupSpan<'a> + Send + Sync,
{
    let writer = RollingWriter::new(
        config.dir.clone(),
        config.prefix.clone(),
        config.suffix.clone(),
        config.rolling,
        config.max_size,
        config.max_files,
        config.format.timezone,
    )?;
    let shared = SharedWriter::new(writer);
    Ok(fmt::layer()
        .with_writer(shared)
        .with_ansi(false)
        .with_timer(TimestampTimer::new(
            config.format.date_format.clone(),
            config.format.timezone,
        ))
        .with_level(config.format.level)
        .with_target(config.format.target)
        .with_thread_ids(config.format.thread)
        .with_thread_names(config.format.thread)
        .with_file(config.format.source)
        .with_line_number(config.format.source))
}

fn ansi_enabled(ansi: Ansi) -> bool {
    match ansi {
        Ansi::Always => true,
        Ansi::Never => false,
        Ansi::Auto => std::io::stdout().is_terminal(),
    }
}

#[cfg(test)]
mod test {
    use super::*;
    use quick_base_env::Environment;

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
        let environment = Environment::builder()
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

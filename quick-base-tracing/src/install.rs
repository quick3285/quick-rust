//! Subscriber assembly and layer construction for the tracing module.

use std::io::IsTerminal;

use tracing::Subscriber;
use tracing_subscriber::EnvFilter;
use tracing_subscriber::fmt;
use tracing_subscriber::layer::{Layer, SubscriberExt};
use tracing_subscriber::registry::LookupSpan;

use crate::config::{Ansi, Config, FileConfig, FormatConfig, Output};
use crate::error::{TracingError, config_error};
use crate::format::TimestampTimer;
use crate::rolling::{RollingWriter, SharedWriter};

pub(crate) fn install(config: &Config) -> Result<(), TracingError> {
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

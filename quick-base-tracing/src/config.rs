//! Parsing of the `[tracing]` configuration section from `quick-base-env`.

use std::path::{Path, PathBuf};

use chrono::format::{Item, StrftimeItems};
use quick_base_env::Environment;
use toml::Value;

use crate::error::{TracingError, config_error};

const DEFAULT_CONSOLE_DATE: &str = "%Y-%m-%d %H:%M:%S%.3f";
const DEFAULT_FILE_DATE: &str = "%Y-%m-%dT%H:%M:%S%.3f%:z";
const DEFAULT_MAX_SIZE: u64 = 10 * 1024 * 1024;
const DEFAULT_MAX_FILES: usize = 7;

/// Output destination selected by `[tracing].output`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Output {
    /// Write log lines to standard output.
    Console,
    /// Write log lines to the rolling file writer.
    File,
    /// Write log lines to both console and file.
    Both,
}

/// Timezone used for log timestamps and rolling file names.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Timezone {
    /// System local timezone.
    Local,
    /// UTC.
    Utc,
}

/// ANSI colour mode for console output.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Ansi {
    /// Enable colours when stdout is a terminal.
    Auto,
    /// Always enable colours.
    Always,
    /// Never enable colours.
    Never,
}

/// Time-based rotation granularity.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Rolling {
    /// Do not rotate by time.
    Never,
    /// Rotate when the minute changes.
    Minutely,
    /// Rotate when the hour changes.
    Hourly,
    /// Rotate when the day changes.
    Daily,
}

/// Formatting options shared by console and file output.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct FormatConfig {
    pub(crate) format: String,
    pub(crate) date_format: String,
    pub(crate) timezone: Timezone,
    pub(crate) ansi: Ansi,
    pub(crate) level: bool,
    pub(crate) target: bool,
    pub(crate) thread: bool,
    pub(crate) source: bool,
}

/// File output options from `[tracing.file]`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct FileConfig {
    pub(crate) dir: PathBuf,
    pub(crate) prefix: String,
    pub(crate) suffix: String,
    pub(crate) format: FormatConfig,
    pub(crate) rolling: Rolling,
    pub(crate) max_files: Option<usize>,
    pub(crate) max_size: Option<u64>,
}

/// Parsed `[tracing]` configuration with all defaults applied.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Config {
    pub(crate) level: String,
    pub(crate) output: Output,
    pub(crate) filter: Vec<String>,
    pub(crate) console: FormatConfig,
    pub(crate) file: FileConfig,
}

impl Config {
    /// Reads `[tracing]` from a loaded environment; every field has a default.
    pub(crate) fn from_env(env: &Environment) -> Result<Self, TracingError> {
        ensure_table(env, "tracing")?;
        ensure_table(env, "tracing.console")?;
        ensure_table(env, "tracing.file")?;

        let level = match value(env, "tracing.level") {
            None => "info".to_string(),
            Some(_) => {
                let text = string(env, "tracing.level", "info")?;
                parse_level(&text)
                    .ok_or_else(|| {
                        config_error(
                            "tracing.level",
                            format!("expected trace, debug, info, warn, or error, got `{text}`"),
                        )
                    })?
                    .to_string()
            }
        };

        let output = match value(env, "tracing.output") {
            None => Output::Console,
            Some(_) => {
                let text = string(env, "tracing.output", "console")?;
                let normalized = text.trim().to_ascii_lowercase();
                match normalized.as_str() {
                    "console" => Output::Console,
                    "file" => Output::File,
                    "both" => Output::Both,
                    _ => {
                        return Err(config_error(
                            "tracing.output",
                            format!("expected console, file, or both, got `{text}`"),
                        ));
                    }
                }
            }
        };

        let filter = array_of_strings(env, "tracing.filter")?;

        let console = parse_format(env, "console", DEFAULT_CONSOLE_DATE, "auto")?;
        let file_format = parse_format(env, "file", DEFAULT_FILE_DATE, "never")?;

        let dir_text = string(env, "tracing.file.dir", "logs")?;
        let dir = resolve_dir(env.directory(), &dir_text);
        let prefix = string(env, "tracing.file.prefix", "app")?;
        let suffix = string(env, "tracing.file.suffix", "log")?;
        let rolling = match value(env, "tracing.file.rolling") {
            None => Rolling::Daily,
            Some(_) => {
                let text = string(env, "tracing.file.rolling", "daily")?;
                match text.trim().to_ascii_lowercase().as_str() {
                    "never" => Rolling::Never,
                    "minutely" => Rolling::Minutely,
                    "hourly" => Rolling::Hourly,
                    "daily" => Rolling::Daily,
                    _ => {
                        return Err(config_error(
                            "tracing.file.rolling",
                            format!("expected never, minutely, hourly, or daily, got `{text}`"),
                        ));
                    }
                }
            }
        };
        let max_files = parse_max_files(env)?;
        let max_size = parse_max_size(env)?;

        Ok(Self {
            level,
            output,
            filter,
            console,
            file: FileConfig {
                dir,
                prefix,
                suffix,
                format: file_format,
                rolling,
                max_files,
                max_size,
            },
        })
    }
}

fn value<'a>(env: &'a Environment, key: &str) -> Option<&'a Value> {
    env.get(key)
}

fn ensure_table(env: &Environment, key: &str) -> Result<(), TracingError> {
    match env.get(key) {
        Some(Value::Table(_)) | None => Ok(()),
        Some(_) => Err(config_error(key, "expected table")),
    }
}

fn map_env_error(key: &str, error: quick_base_env::EnvError) -> TracingError {
    config_error(key, error.to_string())
}

fn string(env: &Environment, key: &str, default: &str) -> Result<String, TracingError> {
    if value(env, key).is_none() {
        return Ok(default.to_string());
    }
    env.get_string(key)
        .map(str::to_string)
        .map_err(|error| map_env_error(key, error))
}

fn boolean(env: &Environment, key: &str, default: bool) -> Result<bool, TracingError> {
    if value(env, key).is_none() {
        return Ok(default);
    }
    env.get_bool(key).map_err(|error| map_env_error(key, error))
}

fn array_of_strings(env: &Environment, key: &str) -> Result<Vec<String>, TracingError> {
    let Some(raw) = value(env, key) else {
        return Ok(Vec::new());
    };
    let Value::Array(items) = raw else {
        return Err(config_error(key, "expected an array of strings"));
    };
    let mut result = Vec::with_capacity(items.len());
    for (index, item) in items.iter().enumerate() {
        let Some(text) = item.as_str() else {
            return Err(config_error(
                key,
                format!("element {index} must be a string"),
            ));
        };
        let trimmed = text.trim();
        if !trimmed.is_empty() {
            result.push(trimmed.to_string());
        }
    }
    Ok(result)
}

fn parse_level(value: &str) -> Option<&'static str> {
    match value.trim().to_ascii_lowercase().as_str() {
        "trace" => Some("trace"),
        "debug" => Some("debug"),
        "info" => Some("info"),
        "warn" => Some("warn"),
        "error" => Some("error"),
        _ => None,
    }
}

fn parse_format(
    env: &Environment,
    section: &str,
    default_date: &str,
    default_ansi: &str,
) -> Result<FormatConfig, TracingError> {
    let prefix = format!("tracing.{section}");

    let format_key = format!("{prefix}.format");
    let format = string(env, &format_key, "text")?;
    let format = format.trim().to_ascii_lowercase();
    if format != "text" {
        return Err(config_error(
            &format_key,
            format!("only `text` is supported, got `{format}`"),
        ));
    }

    let date_key = format!("{prefix}.date_format");
    let date_format = string(env, &date_key, default_date)?;
    if !date_format.is_empty() && !valid_strftime(&date_format) {
        return Err(config_error(
            &date_key,
            format!("invalid date format `{date_format}`"),
        ));
    }

    let timezone_key = format!("{prefix}.timezone");
    let timezone = match value(env, &timezone_key) {
        None => Timezone::Local,
        Some(_) => {
            let text = string(env, &timezone_key, "local")?;
            match text.trim().to_ascii_lowercase().as_str() {
                "local" => Timezone::Local,
                "utc" => Timezone::Utc,
                _ => {
                    return Err(config_error(
                        &timezone_key,
                        format!("expected local or utc, got `{text}`"),
                    ));
                }
            }
        }
    };

    let ansi_key = format!("{prefix}.ansi");
    let ansi = match value(env, &ansi_key) {
        None => parse_ansi(default_ansi),
        Some(_) => {
            let text = string(env, &ansi_key, default_ansi)?;
            match text.trim().to_ascii_lowercase().as_str() {
                "auto" => Ansi::Auto,
                "always" => Ansi::Always,
                "never" => Ansi::Never,
                _ => {
                    return Err(config_error(
                        &ansi_key,
                        format!("expected auto, always, or never, got `{text}`"),
                    ));
                }
            }
        }
    };

    let level = boolean(env, &format!("{prefix}.level"), true)?;
    let target = boolean(env, &format!("{prefix}.target"), true)?;
    let thread = boolean(env, &format!("{prefix}.thread"), false)?;
    let source = boolean(env, &format!("{prefix}.source"), false)?;

    Ok(FormatConfig {
        format,
        date_format,
        timezone,
        ansi,
        level,
        target,
        thread,
        source,
    })
}

fn parse_ansi(value: &str) -> Ansi {
    match value {
        "auto" => Ansi::Auto,
        "always" => Ansi::Always,
        _ => Ansi::Never,
    }
}

fn valid_strftime(pattern: &str) -> bool {
    let mut items = StrftimeItems::new(pattern);
    !matches!(items.next(), Some(Item::Error)) && !items.any(|item| matches!(item, Item::Error))
}

fn resolve_dir(base: &Path, configured: &str) -> PathBuf {
    let path = Path::new(configured);
    if path.is_absolute() {
        path.to_path_buf()
    } else {
        base.join(path)
    }
}

fn parse_max_files(env: &Environment) -> Result<Option<usize>, TracingError> {
    let key = "tracing.file.max_files";
    if value(env, key).is_none() {
        return Ok(Some(DEFAULT_MAX_FILES));
    }
    let number = env
        .get_i64(key)
        .map_err(|error| map_env_error(key, error))?;
    if number < 0 {
        return Err(config_error(key, "expected a non-negative integer"));
    }
    if number == 0 {
        Ok(None)
    } else {
        Ok(Some(number as usize))
    }
}

fn parse_max_size(env: &Environment) -> Result<Option<u64>, TracingError> {
    let key = "tracing.file.max_size";
    let Some(raw) = value(env, key) else {
        return Ok(Some(DEFAULT_MAX_SIZE));
    };
    let bytes = match raw {
        Value::Integer(number) => {
            if *number < 0 {
                return Err(config_error(key, "expected a non-negative size"));
            }
            *number as u64
        }
        Value::String(text) => parse_size_text(text)
            .ok_or_else(|| config_error(key, format!("invalid size `{text}`")))?,
        _ => {
            return Err(config_error(
                key,
                "expected a size string such as `10MB` or an integer byte count",
            ));
        }
    };
    if bytes == 0 {
        Ok(None)
    } else {
        Ok(Some(bytes))
    }
}

fn parse_size_text(text: &str) -> Option<u64> {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return Some(0);
    }
    let split = trimmed
        .find(|character: char| !character.is_ascii_digit())
        .unwrap_or(trimmed.len());
    let (digits, unit) = trimmed.split_at(split);
    if digits.is_empty() {
        return None;
    }
    let amount = digits.parse::<u64>().ok()?;
    let multiplier = match unit.trim().to_ascii_lowercase().as_str() {
        "" | "b" => 1,
        "k" | "kb" | "kib" => 1024,
        "m" | "mb" | "mib" => 1024 * 1024,
        "g" | "gb" | "gib" => 1024 * 1024 * 1024,
        _ => return None,
    };
    amount.checked_mul(multiplier)
}

#[cfg(test)]
mod test {
    use super::*;
    use crate::test_support::{TempDir, ensure_eq};

    fn config_from(toml_text: &str) -> Result<Config, String> {
        let dir = TempDir::new()?;
        dir.write("env.toml", toml_text)?;
        let env = Environment::builder()
            .path(dir.path())
            .args(Vec::<String>::new())
            .os_env(Vec::<(String, String)>::new())
            .load()
            .map_err(|error| error.to_string())?;
        Config::from_env(&env).map_err(|error| error.to_string())
    }

    #[test]
    fn applies_defaults_when_section_is_missing() -> Result<(), String> {
        let config = config_from("")?;
        ensure_eq(config.level.as_str(), "info")?;
        ensure_eq(config.output, Output::Console)?;
        ensure_eq(config.filter.len(), 0)?;
        ensure_eq(config.console.format.as_str(), "text")?;
        ensure_eq(config.console.timezone, Timezone::Local)?;
        ensure_eq(config.console.ansi, Ansi::Auto)?;
        ensure_eq(config.file.rolling, Rolling::Daily)?;
        ensure_eq(config.file.max_files, Some(DEFAULT_MAX_FILES))?;
        ensure_eq(config.file.max_size, Some(DEFAULT_MAX_SIZE))?;
        Ok(())
    }

    #[test]
    fn parses_custom_fields_and_filter_array() -> Result<(), String> {
        let config = config_from(
            r#"
[tracing]
level = "DEBUG"
output = "both"
filter = ["quick_web_server::db=debug", "hyper=warn"]

[tracing.console]
format = "text"
date_format = "%H:%M:%S"
timezone = "utc"
ansi = "never"
level = false
target = false
thread = true
source = true

[tracing.file]
dir = "var/log"
prefix = "server"
suffix = "txt"
rolling = "hourly"
max_files = 3
max_size = "2KB"
"#,
        )?;
        ensure_eq(config.level.as_str(), "debug")?;
        ensure_eq(config.output, Output::Both)?;
        ensure_eq(
            config.filter,
            vec![
                "quick_web_server::db=debug".to_string(),
                "hyper=warn".to_string(),
            ],
        )?;
        ensure_eq(config.console.timezone, Timezone::Utc)?;
        ensure_eq(config.console.ansi, Ansi::Never)?;
        ensure_eq(config.console.level, false)?;
        ensure_eq(config.console.target, false)?;
        ensure_eq(config.console.thread, true)?;
        ensure_eq(config.console.source, true)?;
        ensure_eq(config.file.prefix.as_str(), "server")?;
        ensure_eq(config.file.suffix.as_str(), "txt")?;
        ensure_eq(config.file.rolling, Rolling::Hourly)?;
        ensure_eq(config.file.max_files, Some(3))?;
        ensure_eq(config.file.max_size, Some(2048))?;
        if !config.file.dir.ends_with("var/log") {
            return Err(format!("unexpected dir {}", config.file.dir.display()));
        }
        Ok(())
    }

    #[test]
    fn parses_sizes_and_zero_disables() -> Result<(), String> {
        ensure_eq(parse_size_text("10MB"), Some(10 * 1024 * 1024))?;
        ensure_eq(parse_size_text("512kb"), Some(512 * 1024))?;
        ensure_eq(parse_size_text("10485760"), Some(10 * 1024 * 1024))?;
        ensure_eq(parse_size_text("0"), Some(0))?;
        ensure_eq(parse_size_text("bad"), None)?;

        let config = config_from("[tracing.file]\nmax_size = 0\nmax_files = 0\n")?;
        ensure_eq(config.file.max_size, None)?;
        ensure_eq(config.file.max_files, None)?;
        Ok(())
    }

    #[test]
    fn rejects_invalid_values() -> Result<(), String> {
        for text in [
            "[tracing]\nlevel = \"verbose\"\n",
            "[tracing]\noutput = \"syslog\"\n",
            "[tracing]\nfilter = \"quick_web_server=debug\"\n",
            "[tracing.console]\nformat = \"json\"\n",
            "[tracing.console]\ndate_format = \"%Q\"\n",
            "[tracing.console]\ntimezone = \"mars\"\n",
            "[tracing.file]\nrolling = \"weekly\"\n",
            "[tracing.file]\nmax_size = \"10TB\"\n",
            "tracing = \"nope\"\n",
        ] {
            if config_from(text).is_ok() {
                return Err(format!("expected configuration error for: {text}"));
            }
        }
        Ok(())
    }
}

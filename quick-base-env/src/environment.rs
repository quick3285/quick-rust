//! Loaded environment configuration and typed accessors.

use std::path::{Path, PathBuf};

use toml::Value;

use crate::error::EnvError;
use crate::loader::EnvironmentBuilder;

/// Loaded environment configuration: merged TOML tables with `@enc(...)`
/// values decrypted and placeholders resolved.
#[derive(Debug, Clone)]
pub struct Environment {
    config: toml::Table,
    name: Option<String>,
    directory: PathBuf,
}

impl Environment {
    pub(crate) fn new(config: toml::Table, name: Option<String>, directory: PathBuf) -> Self {
        Self {
            config,
            name,
            directory,
        }
    }

    /// Loads `env.toml` from the executable directory, scanning process arguments for `--env:` options.
    /// `@enc(...)` values are decrypted automatically with the key configured in `[env]`
    /// (or the built-in default key). Use [`Environment::builder`] with `.key(...)` to
    /// supply a fallback key; configuration keys take priority.
    pub fn load() -> Result<Self, EnvError> {
        EnvironmentBuilder::new().load()
    }

    /// Starts a builder for explicit configuration sources.
    pub fn builder() -> EnvironmentBuilder {
        EnvironmentBuilder::new()
    }

    /// Directory containing the main `env.toml`, after `--env:path` resolution.
    pub fn directory(&self) -> &Path {
        &self.directory
    }

    /// Environment name from `[env].name`, when it is a string.
    pub fn name(&self) -> Option<&str> {
        self.name.as_deref()
    }

    /// Raw value at a dotted key path such as `server.port`.
    pub fn get(&self, path: &str) -> Option<&Value> {
        let mut segments = path.split('.');
        let first = segments.next()?;
        if first.is_empty() {
            return None;
        }
        let mut current = self.config.get(first)?;
        for segment in segments {
            let Value::Table(table) = current else {
                return None;
            };
            if segment.is_empty() {
                return None;
            }
            current = table.get(segment)?;
        }
        Some(current)
    }

    /// Raw value at `path`; returns [`EnvError::KeyNotFound`] when absent.
    pub fn get_required(&self, path: &str) -> Result<&Value, EnvError> {
        self.get(path).ok_or_else(|| EnvError::KeyNotFound {
            key: path.to_string(),
        })
    }

    /// String value at `path`; strings produced by placeholder substitution qualify.
    pub fn get_string(&self, path: &str) -> Result<&str, EnvError> {
        match self.get_required(path)? {
            Value::String(text) => Ok(text),
            _ => Err(type_mismatch(path, "string")),
        }
    }

    /// Integer value at `path`; accepts TOML integers and decimal strings.
    pub fn get_i64(&self, path: &str) -> Result<i64, EnvError> {
        match self.get_required(path)? {
            Value::Integer(number) => Ok(*number),
            Value::String(text) => text
                .parse::<i64>()
                .map_err(|_| type_mismatch(path, "integer")),
            _ => Err(type_mismatch(path, "integer")),
        }
    }

    /// Floating-point value at `path`; accepts TOML floats, integers, and numeric strings.
    pub fn get_f64(&self, path: &str) -> Result<f64, EnvError> {
        match self.get_required(path)? {
            Value::Float(number) => Ok(*number),
            Value::Integer(number) => Ok(*number as f64),
            Value::String(text) => text
                .parse::<f64>()
                .map_err(|_| type_mismatch(path, "float")),
            _ => Err(type_mismatch(path, "float")),
        }
    }

    /// Boolean value at `path`; accepts TOML booleans and `true`/`false` strings.
    pub fn get_bool(&self, path: &str) -> Result<bool, EnvError> {
        match self.get_required(path)? {
            Value::Boolean(flag) => Ok(*flag),
            Value::String(text) => text
                .parse::<bool>()
                .map_err(|_| type_mismatch(path, "boolean")),
            _ => Err(type_mismatch(path, "boolean")),
        }
    }
}

fn type_mismatch(key: &str, expected: &str) -> EnvError {
    EnvError::TypeMismatch {
        key: key.to_string(),
        expected: expected.to_string(),
    }
}

#[cfg(test)]
mod test {
    use super::*;
    use crate::test_support::{ensure_eq, ok};

    fn sample() -> Result<Environment, String> {
        let config: toml::Table = toml::from_str(
            r#"
[env]
name = "dev"

[server]
port = 8080
ratio = 0.5
debug = true
host = "10.0.0.1"
port_text = "9090"
ratio_text = "2.5"
flag_text = "false"
"#,
        )
        .map_err(|error| error.to_string())?;
        Ok(Environment::new(
            config,
            Some("dev".to_string()),
            PathBuf::from("."),
        ))
    }

    #[test]
    fn reads_typed_values() -> Result<(), String> {
        let env = sample()?;
        ensure_eq(env.name(), Some("dev"))?;
        ensure_eq(ok(env.get_i64("server.port"))?, 8080)?;
        ensure_eq(ok(env.get_i64("server.port_text"))?, 9090)?;
        ensure_eq(ok(env.get_f64("server.ratio"))?, 0.5)?;
        ensure_eq(ok(env.get_f64("server.ratio_text"))?, 2.5)?;
        ensure_eq(ok(env.get_bool("server.debug"))?, true)?;
        ensure_eq(ok(env.get_bool("server.flag_text"))?, false)?;
        ensure_eq(ok(env.get_string("server.host"))?, "10.0.0.1")?;
        if env.get("server.missing").is_some() {
            return Err("expected missing key to be absent".to_string());
        }
        Ok(())
    }

    #[test]
    fn reports_access_errors() -> Result<(), String> {
        let env = sample()?;
        match env.get_string("server.missing") {
            Err(EnvError::KeyNotFound { key }) => ensure_eq(key.as_str(), "server.missing")?,
            other => return Err(format!("expected KeyNotFound, got {other:?}")),
        }
        match env.get_i64("server.host") {
            Err(EnvError::TypeMismatch { key, expected }) => {
                ensure_eq(key.as_str(), "server.host")?;
                ensure_eq(expected.as_str(), "integer")?;
            }
            other => return Err(format!("expected TypeMismatch, got {other:?}")),
        }
        match env.get_string("server.port") {
            Err(EnvError::TypeMismatch { .. }) => {}
            other => return Err(format!("expected TypeMismatch, got {other:?}")),
        }
        Ok(())
    }
}

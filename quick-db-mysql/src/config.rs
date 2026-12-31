//! Parsing of the `[mysql]` configuration section from `quick-base-env`.
//!
//! `[mysql]` itself is the default data source (also selectable as `main` or
//! `default`). Any sub-table `[mysql.<name>]` defines an additional data source
//! whose fields override the ones inherited from `[mysql]`.

use std::collections::BTreeMap;
use std::time::Duration;

use quick_base_env::Environment;
use toml::Value;

use crate::error::{MysqlError, config_error};

const PREFIX: &str = "mysql";
const DEFAULT_SOURCE_NAMES: [&str; 2] = ["main", "default"];
const FIELD_NAMES: [&str; 13] = [
    "host",
    "port",
    "user",
    "password",
    "database",
    "charset",
    "socket",
    "ssl_mode",
    "max_connections",
    "min_connections",
    "acquire_timeout",
    "idle_timeout",
    "max_lifetime",
];

const DEFAULT_HOST: &str = "127.0.0.1";
const DEFAULT_PORT: u16 = 3306;
const DEFAULT_USER: &str = "root";
const DEFAULT_MAX_CONNECTIONS: u32 = 10;
const DEFAULT_ACQUIRE_TIMEOUT: Duration = Duration::from_secs(30);
const DEFAULT_IDLE_TIMEOUT: Duration = Duration::from_secs(600);
const DEFAULT_MAX_LIFETIME: Duration = Duration::from_secs(1800);

/// TLS mode for the MySQL connection.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum SslMode {
    /// Never use TLS.
    Disabled,
    /// Use TLS when the server supports it (default).
    Preferred,
    /// Require TLS.
    Required,
    /// Require TLS and verify the server certificate against the CA.
    VerifyCa,
    /// Require TLS and verify the certificate and host name.
    VerifyIdentity,
}

impl SslMode {
    fn parse(text: &str) -> Option<Self> {
        match text.trim().to_ascii_lowercase().as_str() {
            "disabled" => Some(Self::Disabled),
            "preferred" => Some(Self::Preferred),
            "required" => Some(Self::Required),
            "verify_ca" | "verify-ca" => Some(Self::VerifyCa),
            "verify_identity" | "verify-identity" => Some(Self::VerifyIdentity),
            _ => None,
        }
    }

    pub(crate) fn as_str(self) -> &'static str {
        match self {
            Self::Disabled => "disabled",
            Self::Preferred => "preferred",
            Self::Required => "required",
            Self::VerifyCa => "verify_ca",
            Self::VerifyIdentity => "verify_identity",
        }
    }
}

/// Fully resolved settings for one MySQL data source.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct SourceConfig {
    pub(crate) host: String,
    pub(crate) port: u16,
    pub(crate) user: String,
    pub(crate) password: String,
    pub(crate) database: String,
    pub(crate) charset: Option<String>,
    pub(crate) socket: Option<String>,
    pub(crate) ssl_mode: SslMode,
    pub(crate) max_connections: u32,
    pub(crate) min_connections: u32,
    pub(crate) acquire_timeout: Duration,
    pub(crate) idle_timeout: Option<Duration>,
    pub(crate) max_lifetime: Option<Duration>,
}

impl SourceConfig {
    fn defaults() -> Self {
        Self {
            host: DEFAULT_HOST.to_string(),
            port: DEFAULT_PORT,
            user: DEFAULT_USER.to_string(),
            password: String::new(),
            database: String::new(),
            charset: None,
            socket: None,
            ssl_mode: SslMode::Preferred,
            max_connections: DEFAULT_MAX_CONNECTIONS,
            min_connections: 0,
            acquire_timeout: DEFAULT_ACQUIRE_TIMEOUT,
            idle_timeout: Some(DEFAULT_IDLE_TIMEOUT),
            max_lifetime: Some(DEFAULT_MAX_LIFETIME),
        }
    }
}

/// Parsed `[mysql]` configuration: one default source plus named overrides.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Config {
    default: SourceConfig,
    named: BTreeMap<String, SourceConfig>,
}

impl Config {
    /// Reads `[mysql]` and its `[mysql.<name>]` sub-tables; every field has a default.
    pub(crate) fn from_env(env: &Environment) -> Result<Self, MysqlError> {
        ensure_table(env, PREFIX)?;

        let mut default = SourceConfig::defaults();
        apply_overrides(env, PREFIX, &mut default)?;

        let mut named = BTreeMap::new();
        if let Some(Value::Table(table)) = env.get(PREFIX) {
            for (key, value) in table {
                if !value.is_table() {
                    continue;
                }
                check_source_name(key)?;
                let prefix = format!("{PREFIX}.{key}");
                let mut source = default.clone();
                apply_overrides(env, &prefix, &mut source)?;
                named.insert(key.to_string(), source);
            }
        }

        Ok(Self { default, named })
    }

    /// Resolves a data source name: `main` / `default` select `[mysql]`, other
    /// names select the merged `[mysql.<name>]` sub-table.
    pub(crate) fn source(&self, name: &str) -> Result<&SourceConfig, MysqlError> {
        if DEFAULT_SOURCE_NAMES.contains(&name) {
            return Ok(&self.default);
        }
        self.named
            .get(name)
            .ok_or_else(|| MysqlError::UnknownSource {
                name: name.to_string(),
            })
    }
}

fn ensure_table(env: &Environment, key: &str) -> Result<(), MysqlError> {
    match env.get(key) {
        Some(Value::Table(_)) | None => Ok(()),
        Some(_) => Err(config_error(key, "expected table")),
    }
}

fn check_source_name(name: &str) -> Result<(), MysqlError> {
    let key = format!("{PREFIX}.{name}");
    if name.is_empty() {
        return Err(config_error(key, "expected a non-empty data source name"));
    }
    if DEFAULT_SOURCE_NAMES.contains(&name) {
        return Err(config_error(
            key,
            "data source name is reserved for the `[mysql]` default source",
        ));
    }
    if FIELD_NAMES.contains(&name) {
        return Err(config_error(
            key,
            "data source name collides with a `[mysql]` field name",
        ));
    }
    if !name
        .chars()
        .all(|character| character.is_ascii_alphanumeric() || character == '_' || character == '-')
    {
        return Err(config_error(
            key,
            "data source name may only contain letters, digits, `_`, and `-`",
        ));
    }
    Ok(())
}

fn apply_overrides(
    env: &Environment,
    prefix: &str,
    source: &mut SourceConfig,
) -> Result<(), MysqlError> {
    source.host = string_field(env, prefix, "host", &source.host)?;
    let port_key = field_key(prefix, "port");
    let port = integer_field(env, prefix, "port", i64::from(source.port))?;
    source.port = match u16::try_from(port) {
        Ok(port) if port > 0 => port,
        _ => {
            return Err(config_error(
                &port_key,
                "expected a port between 1 and 65535",
            ));
        }
    };

    source.user = string_field(env, prefix, "user", &source.user)?;
    source.password = string_field(env, prefix, "password", &source.password)?;
    source.database = string_field(env, prefix, "database", &source.database)?;
    if let Some(charset) = optional_string_field(env, prefix, "charset")? {
        source.charset = Some(charset);
    }
    if let Some(socket) = optional_string_field(env, prefix, "socket")? {
        source.socket = Some(socket);
    }

    let ssl_mode_key = field_key(prefix, "ssl_mode");
    if env.get(&ssl_mode_key).is_some() {
        let text = string_field(env, prefix, "ssl_mode", source.ssl_mode.as_str())?;
        source.ssl_mode = SslMode::parse(&text).ok_or_else(|| {
            config_error(
                &ssl_mode_key,
                format!(
                    "expected disabled, preferred, required, verify_ca, or verify_identity, got `{text}`"
                ),
            )
        })?;
    }

    let max_key = field_key(prefix, "max_connections");
    let max_connections = integer_field(
        env,
        prefix,
        "max_connections",
        i64::from(source.max_connections),
    )?;
    source.max_connections = match u32::try_from(max_connections) {
        Ok(max) if max > 0 => max,
        _ => return Err(config_error(&max_key, "expected a positive integer")),
    };

    let min_key = field_key(prefix, "min_connections");
    let min_connections = integer_field(
        env,
        prefix,
        "min_connections",
        i64::from(source.min_connections),
    )?;
    source.min_connections = u32::try_from(min_connections)
        .map_err(|_| config_error(&min_key, "expected a non-negative integer"))?;
    if source.min_connections > source.max_connections {
        return Err(config_error(&min_key, "must not exceed max_connections"));
    }

    let acquire_key = field_key(prefix, "acquire_timeout");
    if let Some(value) = env.get(&acquire_key) {
        let duration = parse_duration(value, &acquire_key)?;
        if duration.is_zero() {
            return Err(config_error(&acquire_key, "expected a positive duration"));
        }
        source.acquire_timeout = duration;
    }
    let idle_key = field_key(prefix, "idle_timeout");
    if let Some(value) = env.get(&idle_key) {
        let duration = parse_duration(value, &idle_key)?;
        source.idle_timeout = (!duration.is_zero()).then_some(duration);
    }
    let lifetime_key = field_key(prefix, "max_lifetime");
    if let Some(value) = env.get(&lifetime_key) {
        let duration = parse_duration(value, &lifetime_key)?;
        source.max_lifetime = (!duration.is_zero()).then_some(duration);
    }

    if source.host.trim().is_empty() {
        return Err(config_error(
            field_key(prefix, "host"),
            "expected a non-empty host",
        ));
    }
    if source.user.trim().is_empty() {
        return Err(config_error(
            field_key(prefix, "user"),
            "expected a non-empty user",
        ));
    }

    Ok(())
}

fn field_key(prefix: &str, field: &str) -> String {
    format!("{prefix}.{field}")
}

fn map_env_error(key: &str, error: quick_base_env::EnvError) -> MysqlError {
    config_error(key, error.to_string())
}

fn string_field(
    env: &Environment,
    prefix: &str,
    field: &str,
    current: &str,
) -> Result<String, MysqlError> {
    let key = field_key(prefix, field);
    if env.get(&key).is_none() {
        return Ok(current.to_string());
    }
    env.get_string(&key)
        .map(str::to_string)
        .map_err(|error| map_env_error(&key, error))
}

fn optional_string_field(
    env: &Environment,
    prefix: &str,
    field: &str,
) -> Result<Option<String>, MysqlError> {
    let key = field_key(prefix, field);
    if env.get(&key).is_none() {
        return Ok(None);
    }
    let text = env
        .get_string(&key)
        .map_err(|error| map_env_error(&key, error))?;
    if text.trim().is_empty() {
        return Err(config_error(&key, "expected a non-empty string"));
    }
    Ok(Some(text.to_string()))
}

fn integer_field(
    env: &Environment,
    prefix: &str,
    field: &str,
    current: i64,
) -> Result<i64, MysqlError> {
    let key = field_key(prefix, field);
    if env.get(&key).is_none() {
        return Ok(current);
    }
    env.get_i64(&key)
        .map_err(|error| map_env_error(&key, error))
}

fn parse_duration(value: &Value, key: &str) -> Result<Duration, MysqlError> {
    let error = || {
        config_error(
            key,
            "expected a duration such as `30s`, `500ms`, `5m`, `1h`, or an integer number of seconds",
        )
    };
    match value {
        Value::Integer(number) => {
            let seconds = u64::try_from(*number).map_err(|_| error())?;
            Ok(Duration::from_secs(seconds))
        }
        Value::String(text) => parse_duration_text(text).ok_or_else(error),
        _ => Err(error()),
    }
}

fn parse_duration_text(text: &str) -> Option<Duration> {
    let trimmed = text.trim();
    let split = trimmed
        .find(|character: char| !character.is_ascii_digit())
        .unwrap_or(trimmed.len());
    let (digits, unit) = trimmed.split_at(split);
    if digits.is_empty() {
        return None;
    }
    let amount: u64 = digits.parse().ok()?;
    match unit.trim().to_ascii_lowercase().as_str() {
        "" | "s" => Some(Duration::from_secs(amount)),
        "ms" => Some(Duration::from_millis(amount)),
        "m" => Some(Duration::from_secs(amount.checked_mul(60)?)),
        "h" => Some(Duration::from_secs(amount.checked_mul(3600)?)),
        _ => None,
    }
}

#[cfg(test)]
mod test {
    use super::*;
    use crate::test_support::{TempDir, ensure_eq, ok};

    fn load(contents: &str) -> Result<Environment, String> {
        let dir = TempDir::new()?;
        dir.write("env.toml", contents)?;
        Environment::builder()
            .path(dir.path())
            .args(Vec::<String>::new())
            .os_env(Vec::<(String, String)>::new())
            .load()
            .map_err(|error| error.to_string())
    }

    fn parse(contents: &str) -> Result<Config, String> {
        let env = load(contents)?;
        Config::from_env(&env).map_err(|error| error.to_string())
    }

    fn config_error_of(contents: &str) -> Result<(String, String), String> {
        let env = load(contents)?;
        match Config::from_env(&env) {
            Ok(_) => Err("expected configuration error".to_string()),
            Err(MysqlError::Config { key, message }) => Ok((key, message)),
            Err(other) => Err(format!("expected Config error, got {other:?}")),
        }
    }

    #[test]
    fn applies_defaults_without_mysql_section() -> Result<(), String> {
        let config = parse("[env]\nname = \"test\"\n")?;
        let source = ok(config.source("main"))?;
        ensure_eq(source.host.as_str(), "127.0.0.1")?;
        ensure_eq(source.port, 3306)?;
        ensure_eq(source.user.as_str(), "root")?;
        ensure_eq(source.password.as_str(), "")?;
        ensure_eq(source.database.as_str(), "")?;
        ensure_eq(source.charset.clone(), None)?;
        ensure_eq(source.socket.clone(), None)?;
        ensure_eq(source.ssl_mode, SslMode::Preferred)?;
        ensure_eq(source.max_connections, 10)?;
        ensure_eq(source.min_connections, 0)?;
        ensure_eq(source.acquire_timeout, Duration::from_secs(30))?;
        ensure_eq(source.idle_timeout, Some(Duration::from_secs(600)))?;
        ensure_eq(source.max_lifetime, Some(Duration::from_secs(1800)))?;
        ensure_eq(config.source("default").map_err(|e| e.to_string())?, source)?;
        if !matches!(
            config.source("missing"),
            Err(MysqlError::UnknownSource { ref name }) if name == "missing"
        ) {
            return Err("expected UnknownSource".to_string());
        }
        Ok(())
    }

    #[test]
    fn parses_all_fields() -> Result<(), String> {
        let config = parse(
            r#"
[mysql]
host = "10.0.0.5"
port = 3307
user = "app"
password = "secret"
database = "news"
charset = "utf8mb4"
socket = "/tmp/mysql.sock"
ssl_mode = "verify_identity"
max_connections = 20
min_connections = 2
acquire_timeout = "5s"
idle_timeout = "2m"
max_lifetime = "1h"
"#,
        )?;
        let source = ok(config.source("main"))?;
        ensure_eq(source.host.as_str(), "10.0.0.5")?;
        ensure_eq(source.port, 3307)?;
        ensure_eq(source.user.as_str(), "app")?;
        ensure_eq(source.password.as_str(), "secret")?;
        ensure_eq(source.database.as_str(), "news")?;
        ensure_eq(source.charset.clone(), Some("utf8mb4".to_string()))?;
        ensure_eq(source.socket.clone(), Some("/tmp/mysql.sock".to_string()))?;
        ensure_eq(source.ssl_mode, SslMode::VerifyIdentity)?;
        ensure_eq(source.max_connections, 20)?;
        ensure_eq(source.min_connections, 2)?;
        ensure_eq(source.acquire_timeout, Duration::from_secs(5))?;
        ensure_eq(source.idle_timeout, Some(Duration::from_secs(120)))?;
        ensure_eq(source.max_lifetime, Some(Duration::from_secs(3600)))?;
        Ok(())
    }

    #[test]
    fn parses_timeout_variants_and_zero_disables_optional_timeouts() -> Result<(), String> {
        let config = parse(
            r#"
[mysql]
port = "3308"
acquire_timeout = 15
idle_timeout = 0
max_lifetime = "0s"
"#,
        )?;
        let source = ok(config.source("main"))?;
        ensure_eq(source.port, 3308)?;
        ensure_eq(source.acquire_timeout, Duration::from_secs(15))?;
        ensure_eq(source.idle_timeout, None)?;
        ensure_eq(source.max_lifetime, None)?;

        let config = parse(
            r#"
[mysql]
acquire_timeout = "750ms"
"#,
        )?;
        let source = ok(config.source("main"))?;
        ensure_eq(source.acquire_timeout, Duration::from_millis(750))?;
        Ok(())
    }

    #[test]
    fn named_sources_inherit_base_and_override_fields() -> Result<(), String> {
        let config = parse(
            r#"
[mysql]
host = "10.0.0.5"
port = 3307
user = "app"
password = "secret"
database = "main_db"
max_connections = 10

[mysql.analytics]
database = "analytics"
max_connections = 4

[mysql.reporting]
user = "reader"
idle_timeout = 0
"#,
        )?;

        let main = ok(config.source("main"))?;
        ensure_eq(main.database.as_str(), "main_db")?;
        ensure_eq(main.max_connections, 10)?;

        let analytics = ok(config.source("analytics"))?;
        ensure_eq(analytics.host.as_str(), "10.0.0.5")?;
        ensure_eq(analytics.port, 3307)?;
        ensure_eq(analytics.user.as_str(), "app")?;
        ensure_eq(analytics.password.as_str(), "secret")?;
        ensure_eq(analytics.database.as_str(), "analytics")?;
        ensure_eq(analytics.max_connections, 4)?;
        ensure_eq(analytics.min_connections, 0)?;

        let reporting = ok(config.source("reporting"))?;
        ensure_eq(reporting.user.as_str(), "reader")?;
        ensure_eq(reporting.database.as_str(), "main_db")?;
        ensure_eq(reporting.idle_timeout, None)?;
        Ok(())
    }

    #[test]
    fn rejects_invalid_values() -> Result<(), String> {
        let cases = [
            ("[mysql]\nport = 0\n", "mysql.port"),
            ("[mysql]\nport = 70000\n", "mysql.port"),
            ("[mysql]\nport = \"abc\"\n", "mysql.port"),
            ("[mysql]\nssl_mode = \"sometimes\"\n", "mysql.ssl_mode"),
            ("[mysql]\nmax_connections = 0\n", "mysql.max_connections"),
            ("[mysql]\nmin_connections = -1\n", "mysql.min_connections"),
            (
                "[mysql]\nmax_connections = 2\nmin_connections = 3\n",
                "mysql.min_connections",
            ),
            ("[mysql]\nacquire_timeout = 0\n", "mysql.acquire_timeout"),
            (
                "[mysql]\nacquire_timeout = \"soon\"\n",
                "mysql.acquire_timeout",
            ),
            ("[mysql]\nidle_timeout = -1\n", "mysql.idle_timeout"),
            ("[mysql]\nhost = \"\"\n", "mysql.host"),
            ("[mysql]\nuser = \"\"\n", "mysql.user"),
            ("[mysql]\ncharset = \"\"\n", "mysql.charset"),
            ("mysql = 5\n", "mysql"),
            ("[mysql.main]\ndatabase = \"x\"\n", "mysql.main"),
            ("[mysql.port]\ndatabase = \"x\"\n", "mysql.port"),
            ("[mysql.\"bad name\"]\ndatabase = \"x\"\n", "mysql.bad name"),
        ];

        for (contents, expected_key) in cases {
            let (key, _) = config_error_of(contents)?;
            ensure_eq(key.as_str(), expected_key)?;
        }

        let (key, _) = config_error_of("[mysql]\n[mysql.analytics]\nport = 99999\n")?;
        ensure_eq(key.as_str(), "mysql.analytics.port")?;
        Ok(())
    }
}

//! Parsing of the `[postgres]` configuration section from `quick-base-env`.
//!
//! `[postgres]` itself is the default scope (`scope = None`). Any sub-table
//! `[postgres.<scope>]` defines a named scope (`scope = Some("<scope>")`) whose
//! fields override the ones inherited from `[postgres]`.

use std::collections::BTreeMap;
use std::time::Duration;

use quick_base_env::Environment;
use toml::Value;

use crate::error::{PostgresError, config_error};

const PREFIX: &str = "postgres";
const FIELD_NAMES: [&str; 16] = [
    "host",
    "port",
    "user",
    "password",
    "database",
    "ssl_mode",
    "ssl_root_cert",
    "ssl_client_cert",
    "ssl_client_key",
    "application_name",
    "socket",
    "max_connections",
    "min_connections",
    "acquire_timeout",
    "idle_timeout",
    "max_lifetime",
];

const DEFAULT_HOST: &str = "127.0.0.1";
const DEFAULT_PORT: u16 = 5432;
const DEFAULT_USER: &str = "postgres";
const DEFAULT_MAX_CONNECTIONS: u32 = 10;
const DEFAULT_ACQUIRE_TIMEOUT: Duration = Duration::from_secs(30);
const DEFAULT_IDLE_TIMEOUT: Duration = Duration::from_secs(600);
const DEFAULT_MAX_LIFETIME: Duration = Duration::from_secs(1800);

/// TLS mode for the PostgreSQL connection.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum SslMode {
    /// Never use TLS.
    Disable,
    /// Try a non-TLS connection first, then TLS.
    Allow,
    /// Try TLS first, then a non-TLS connection (default).
    Prefer,
    /// Require TLS; verify the certificate when a root CA is present.
    Require,
    /// Require TLS and verify the server certificate against the CA.
    VerifyCa,
    /// Require TLS and verify the CA and the server host name.
    VerifyFull,
}

impl SslMode {
    fn parse(text: &str) -> Option<Self> {
        match text.trim().to_ascii_lowercase().as_str() {
            "disable" | "disabled" => Some(Self::Disable),
            "allow" => Some(Self::Allow),
            "prefer" | "preferred" => Some(Self::Prefer),
            "require" | "required" => Some(Self::Require),
            "verify_ca" | "verify-ca" => Some(Self::VerifyCa),
            "verify_full" | "verify-full" | "verify_identity" | "verify-identity" => {
                Some(Self::VerifyFull)
            }
            _ => None,
        }
    }

    pub(crate) fn as_str(self) -> &'static str {
        match self {
            Self::Disable => "disable",
            Self::Allow => "allow",
            Self::Prefer => "prefer",
            Self::Require => "require",
            Self::VerifyCa => "verify_ca",
            Self::VerifyFull => "verify_full",
        }
    }
}

/// Fully resolved settings for one PostgreSQL scope.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ScopeConfig {
    pub(crate) host: String,
    pub(crate) port: u16,
    pub(crate) user: String,
    pub(crate) password: String,
    pub(crate) database: String,
    pub(crate) ssl_mode: SslMode,
    pub(crate) ssl_root_cert: Option<String>,
    pub(crate) ssl_client_cert: Option<String>,
    pub(crate) ssl_client_key: Option<String>,
    pub(crate) application_name: Option<String>,
    pub(crate) socket: Option<String>,
    pub(crate) max_connections: u32,
    pub(crate) min_connections: u32,
    pub(crate) acquire_timeout: Duration,
    pub(crate) idle_timeout: Option<Duration>,
    pub(crate) max_lifetime: Option<Duration>,
}

impl ScopeConfig {
    fn defaults() -> Self {
        Self {
            host: DEFAULT_HOST.to_string(),
            port: DEFAULT_PORT,
            user: DEFAULT_USER.to_string(),
            password: String::new(),
            database: String::new(),
            ssl_mode: SslMode::Prefer,
            ssl_root_cert: None,
            ssl_client_cert: None,
            ssl_client_key: None,
            application_name: None,
            socket: None,
            max_connections: DEFAULT_MAX_CONNECTIONS,
            min_connections: 0,
            acquire_timeout: DEFAULT_ACQUIRE_TIMEOUT,
            idle_timeout: Some(DEFAULT_IDLE_TIMEOUT),
            max_lifetime: Some(DEFAULT_MAX_LIFETIME),
        }
    }
}

/// Parsed `[postgres]` configuration: one default scope plus named scopes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Config {
    default: ScopeConfig,
    named: BTreeMap<String, ScopeConfig>,
}

impl Config {
    /// Reads `[postgres]` and its `[postgres.<scope>]` sub-tables; every field has a default.
    pub(crate) fn from_env(env: &Environment) -> Result<Self, PostgresError> {
        ensure_table(env, PREFIX)?;

        let mut default = ScopeConfig::defaults();
        apply_overrides(env, PREFIX, &mut default)?;

        let mut named = BTreeMap::new();
        if let Some(Value::Table(table)) = env.get(PREFIX) {
            for (key, value) in table {
                if !value.is_table() {
                    continue;
                }
                check_scope_name(key)?;
                let prefix = format!("{PREFIX}.{key}");
                let mut scope = default.clone();
                apply_overrides(env, &prefix, &mut scope)?;
                named.insert(key.to_string(), scope);
            }
        }

        Ok(Self { default, named })
    }

    /// Resolves an optional scope: `None` selects the default `[postgres]`
    /// scope, `Some(scope)` selects the merged `[postgres.<scope>]` sub-table.
    pub(crate) fn scope(&self, scope: Option<&str>) -> Result<&ScopeConfig, PostgresError> {
        let Some(name) = scope else {
            return Ok(&self.default);
        };
        self.named
            .get(name)
            .ok_or_else(|| PostgresError::UnknownScope {
                scope: name.to_string(),
            })
    }
}

fn ensure_table(env: &Environment, key: &str) -> Result<(), PostgresError> {
    match env.get(key) {
        Some(Value::Table(_)) | None => Ok(()),
        Some(_) => Err(config_error(key, "expected table")),
    }
}

fn check_scope_name(name: &str) -> Result<(), PostgresError> {
    let key = format!("{PREFIX}.{name}");
    if name.is_empty() {
        return Err(config_error(key, "expected a non-empty scope name"));
    }
    if FIELD_NAMES.contains(&name) {
        return Err(config_error(
            key,
            "scope name collides with a `[postgres]` field name",
        ));
    }
    if !name
        .chars()
        .all(|character| character.is_ascii_alphanumeric() || character == '_' || character == '-')
    {
        return Err(config_error(
            key,
            "scope name may only contain letters, digits, `_`, and `-`",
        ));
    }
    Ok(())
}

fn apply_overrides(
    env: &Environment,
    prefix: &str,
    scope: &mut ScopeConfig,
) -> Result<(), PostgresError> {
    scope.host = string_field(env, prefix, "host", &scope.host)?;
    let port_key = field_key(prefix, "port");
    let port = integer_field(env, prefix, "port", i64::from(scope.port))?;
    scope.port = match u16::try_from(port) {
        Ok(port) if port > 0 => port,
        _ => {
            return Err(config_error(
                &port_key,
                "expected a port between 1 and 65535",
            ));
        }
    };

    scope.user = string_field(env, prefix, "user", &scope.user)?;
    scope.password = string_field(env, prefix, "password", &scope.password)?;
    scope.database = string_field(env, prefix, "database", &scope.database)?;

    let ssl_mode_key = field_key(prefix, "ssl_mode");
    if env.get(&ssl_mode_key).is_some() {
        let text = string_field(env, prefix, "ssl_mode", scope.ssl_mode.as_str())?;
        scope.ssl_mode = SslMode::parse(&text).ok_or_else(|| {
            config_error(
                &ssl_mode_key,
                format!(
                    "expected disable, allow, prefer, require, verify_ca, or verify_full, got `{text}`"
                ),
            )
        })?;
    }

    if let Some(value) = optional_string_field(env, prefix, "ssl_root_cert")? {
        scope.ssl_root_cert = Some(value);
    }
    if let Some(value) = optional_string_field(env, prefix, "ssl_client_cert")? {
        scope.ssl_client_cert = Some(value);
    }
    if let Some(value) = optional_string_field(env, prefix, "ssl_client_key")? {
        scope.ssl_client_key = Some(value);
    }
    if let Some(value) = optional_string_field(env, prefix, "application_name")? {
        scope.application_name = Some(value);
    }
    if let Some(value) = optional_string_field(env, prefix, "socket")? {
        scope.socket = Some(value);
    }

    let max_key = field_key(prefix, "max_connections");
    let max_connections = integer_field(
        env,
        prefix,
        "max_connections",
        i64::from(scope.max_connections),
    )?;
    scope.max_connections = match u32::try_from(max_connections) {
        Ok(max) if max > 0 => max,
        _ => return Err(config_error(&max_key, "expected a positive integer")),
    };

    let min_key = field_key(prefix, "min_connections");
    let min_connections = integer_field(
        env,
        prefix,
        "min_connections",
        i64::from(scope.min_connections),
    )?;
    scope.min_connections = u32::try_from(min_connections)
        .map_err(|_| config_error(&min_key, "expected a non-negative integer"))?;
    if scope.min_connections > scope.max_connections {
        return Err(config_error(&min_key, "must not exceed max_connections"));
    }

    let acquire_key = field_key(prefix, "acquire_timeout");
    if let Some(value) = env.get(&acquire_key) {
        let duration = parse_duration(value, &acquire_key)?;
        if duration.is_zero() {
            return Err(config_error(&acquire_key, "expected a positive duration"));
        }
        scope.acquire_timeout = duration;
    }
    let idle_key = field_key(prefix, "idle_timeout");
    if let Some(value) = env.get(&idle_key) {
        let duration = parse_duration(value, &idle_key)?;
        scope.idle_timeout = (!duration.is_zero()).then_some(duration);
    }
    let lifetime_key = field_key(prefix, "max_lifetime");
    if let Some(value) = env.get(&lifetime_key) {
        let duration = parse_duration(value, &lifetime_key)?;
        scope.max_lifetime = (!duration.is_zero()).then_some(duration);
    }

    if scope.host.trim().is_empty() {
        return Err(config_error(
            field_key(prefix, "host"),
            "expected a non-empty host",
        ));
    }
    if scope.user.trim().is_empty() {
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

fn map_env_error(key: &str, error: quick_base_env::EnvError) -> PostgresError {
    config_error(key, error.to_string())
}

fn string_field(
    env: &Environment,
    prefix: &str,
    field: &str,
    current: &str,
) -> Result<String, PostgresError> {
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
) -> Result<Option<String>, PostgresError> {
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
) -> Result<i64, PostgresError> {
    let key = field_key(prefix, field);
    if env.get(&key).is_none() {
        return Ok(current);
    }
    env.get_i64(&key)
        .map_err(|error| map_env_error(&key, error))
}

fn parse_duration(value: &Value, key: &str) -> Result<Duration, PostgresError> {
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
            Err(PostgresError::Config { key, message }) => Ok((key, message)),
            Err(other) => Err(format!("expected Config error, got {other:?}")),
        }
    }

    #[test]
    fn applies_defaults_without_postgres_section() -> Result<(), String> {
        let config = parse("[env]\nname = \"test\"\n")?;
        let scope = ok(config.scope(None))?;
        ensure_eq(scope.host.as_str(), "127.0.0.1")?;
        ensure_eq(scope.port, 5432)?;
        ensure_eq(scope.user.as_str(), "postgres")?;
        ensure_eq(scope.password.as_str(), "")?;
        ensure_eq(scope.database.as_str(), "")?;
        ensure_eq(scope.ssl_mode, SslMode::Prefer)?;
        ensure_eq(scope.ssl_root_cert.clone(), None)?;
        ensure_eq(scope.ssl_client_cert.clone(), None)?;
        ensure_eq(scope.ssl_client_key.clone(), None)?;
        ensure_eq(scope.application_name.clone(), None)?;
        ensure_eq(scope.socket.clone(), None)?;
        ensure_eq(scope.max_connections, 10)?;
        ensure_eq(scope.min_connections, 0)?;
        ensure_eq(scope.acquire_timeout, Duration::from_secs(30))?;
        ensure_eq(scope.idle_timeout, Some(Duration::from_secs(600)))?;
        ensure_eq(scope.max_lifetime, Some(Duration::from_secs(1800)))?;
        if !matches!(
            config.scope(Some("missing")),
            Err(PostgresError::UnknownScope { ref scope }) if scope == "missing"
        ) {
            return Err("expected UnknownScope".to_string());
        }
        Ok(())
    }

    #[test]
    fn parses_all_fields() -> Result<(), String> {
        let config = parse(
            r#"
[postgres]
host = "10.0.0.5"
port = 5433
user = "app"
password = "secret"
database = "news"
ssl_mode = "verify_full"
ssl_root_cert = "/etc/ssl/root.crt"
ssl_client_cert = "/etc/ssl/client.crt"
ssl_client_key = "/etc/ssl/client.key"
application_name = "quick-db-postgres"
socket = "/var/run/postgresql"
max_connections = 20
min_connections = 2
acquire_timeout = "5s"
idle_timeout = "2m"
max_lifetime = "1h"
"#,
        )?;
        let scope = ok(config.scope(None))?;
        ensure_eq(scope.host.as_str(), "10.0.0.5")?;
        ensure_eq(scope.port, 5433)?;
        ensure_eq(scope.user.as_str(), "app")?;
        ensure_eq(scope.password.as_str(), "secret")?;
        ensure_eq(scope.database.as_str(), "news")?;
        ensure_eq(scope.ssl_mode, SslMode::VerifyFull)?;
        ensure_eq(
            scope.ssl_root_cert.clone(),
            Some("/etc/ssl/root.crt".to_string()),
        )?;
        ensure_eq(
            scope.ssl_client_cert.clone(),
            Some("/etc/ssl/client.crt".to_string()),
        )?;
        ensure_eq(
            scope.ssl_client_key.clone(),
            Some("/etc/ssl/client.key".to_string()),
        )?;
        ensure_eq(
            scope.application_name.clone(),
            Some("quick-db-postgres".to_string()),
        )?;
        ensure_eq(
            scope.socket.clone(),
            Some("/var/run/postgresql".to_string()),
        )?;
        ensure_eq(scope.max_connections, 20)?;
        ensure_eq(scope.min_connections, 2)?;
        ensure_eq(scope.acquire_timeout, Duration::from_secs(5))?;
        ensure_eq(scope.idle_timeout, Some(Duration::from_secs(120)))?;
        ensure_eq(scope.max_lifetime, Some(Duration::from_secs(3600)))?;
        Ok(())
    }

    #[test]
    fn parses_ssl_mode_aliases() -> Result<(), String> {
        let cases = [
            ("disable", SslMode::Disable),
            ("disabled", SslMode::Disable),
            ("allow", SslMode::Allow),
            ("prefer", SslMode::Prefer),
            ("preferred", SslMode::Prefer),
            ("require", SslMode::Require),
            ("required", SslMode::Require),
            ("verify_ca", SslMode::VerifyCa),
            ("verify-ca", SslMode::VerifyCa),
            ("verify_full", SslMode::VerifyFull),
            ("verify-full", SslMode::VerifyFull),
        ];
        for (text, expected) in cases {
            let config = parse(&format!("[postgres]\nssl_mode = \"{text}\"\n"))?;
            ensure_eq(ok(config.scope(None))?.ssl_mode, expected)?;
        }
        Ok(())
    }

    #[test]
    fn parses_timeout_variants_and_zero_disables_optional_timeouts() -> Result<(), String> {
        let config = parse(
            r#"
[postgres]
port = "5434"
acquire_timeout = 15
idle_timeout = 0
max_lifetime = "0s"
"#,
        )?;
        let scope = ok(config.scope(None))?;
        ensure_eq(scope.port, 5434)?;
        ensure_eq(scope.acquire_timeout, Duration::from_secs(15))?;
        ensure_eq(scope.idle_timeout, None)?;
        ensure_eq(scope.max_lifetime, None)?;

        let config = parse(
            r#"
[postgres]
acquire_timeout = "750ms"
"#,
        )?;
        let scope = ok(config.scope(None))?;
        ensure_eq(scope.acquire_timeout, Duration::from_millis(750))?;
        Ok(())
    }

    #[test]
    fn named_scopes_inherit_base_and_override_fields() -> Result<(), String> {
        let config = parse(
            r#"
[postgres]
host = "10.0.0.5"
port = 5433
user = "app"
password = "secret"
database = "main_db"
ssl_mode = "require"
application_name = "quick-db-postgres"
max_connections = 10

[postgres.analytics]
database = "analytics"
max_connections = 4

[postgres.reporting]
user = "reader"
idle_timeout = 0
"#,
        )?;

        let default_scope = ok(config.scope(None))?;
        ensure_eq(default_scope.database.as_str(), "main_db")?;
        ensure_eq(default_scope.max_connections, 10)?;

        let analytics = ok(config.scope(Some("analytics")))?;
        ensure_eq(analytics.host.as_str(), "10.0.0.5")?;
        ensure_eq(analytics.port, 5433)?;
        ensure_eq(analytics.user.as_str(), "app")?;
        ensure_eq(analytics.password.as_str(), "secret")?;
        ensure_eq(analytics.database.as_str(), "analytics")?;
        ensure_eq(analytics.ssl_mode, SslMode::Require)?;
        ensure_eq(
            analytics.application_name.clone(),
            Some("quick-db-postgres".to_string()),
        )?;
        ensure_eq(analytics.max_connections, 4)?;
        ensure_eq(analytics.min_connections, 0)?;

        let reporting = ok(config.scope(Some("reporting")))?;
        ensure_eq(reporting.user.as_str(), "reader")?;
        ensure_eq(reporting.database.as_str(), "main_db")?;
        ensure_eq(reporting.idle_timeout, None)?;
        Ok(())
    }

    #[test]
    fn rejects_invalid_values() -> Result<(), String> {
        let cases = [
            ("[postgres]\nport = 0\n", "postgres.port"),
            ("[postgres]\nport = 70000\n", "postgres.port"),
            ("[postgres]\nport = \"abc\"\n", "postgres.port"),
            (
                "[postgres]\nssl_mode = \"sometimes\"\n",
                "postgres.ssl_mode",
            ),
            (
                "[postgres]\nmax_connections = 0\n",
                "postgres.max_connections",
            ),
            (
                "[postgres]\nmin_connections = -1\n",
                "postgres.min_connections",
            ),
            (
                "[postgres]\nmax_connections = 2\nmin_connections = 3\n",
                "postgres.min_connections",
            ),
            (
                "[postgres]\nacquire_timeout = 0\n",
                "postgres.acquire_timeout",
            ),
            (
                "[postgres]\nacquire_timeout = \"soon\"\n",
                "postgres.acquire_timeout",
            ),
            ("[postgres]\nidle_timeout = -1\n", "postgres.idle_timeout"),
            ("[postgres]\nhost = \"\"\n", "postgres.host"),
            ("[postgres]\nuser = \"\"\n", "postgres.user"),
            (
                "[postgres]\napplication_name = \"\"\n",
                "postgres.application_name",
            ),
            (
                "[postgres]\nssl_root_cert = \"\"\n",
                "postgres.ssl_root_cert",
            ),
            (
                "[postgres]\nssl_client_cert = \"\"\n",
                "postgres.ssl_client_cert",
            ),
            (
                "[postgres]\nssl_client_key = \"\"\n",
                "postgres.ssl_client_key",
            ),
            ("[postgres]\nsocket = \"\"\n", "postgres.socket"),
            ("postgres = 5\n", "postgres"),
            ("[postgres.port]\ndatabase = \"x\"\n", "postgres.port"),
            (
                "[postgres.\"bad name\"]\ndatabase = \"x\"\n",
                "postgres.bad name",
            ),
        ];

        for (contents, expected_key) in cases {
            let (key, _) = config_error_of(contents)?;
            ensure_eq(key.as_str(), expected_key)?;
        }

        let (key, _) = config_error_of("[postgres]\n[postgres.analytics]\nport = 99999\n")?;
        ensure_eq(key.as_str(), "postgres.analytics.port")?;
        Ok(())
    }
}

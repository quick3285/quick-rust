# Module Index

Crate: `quick-db-mysql`  
Role: MySQL driver for `quick-db`: reads `[mysql]` from `quick-base-env`, registers the `"mysql"` driver at startup, and implements `PoolBackend` / `ConnectionBackend` / `TransactionBackend` over `sqlx::MySqlPool`. `sqlx` is a private dependency and never appears in public signatures.  
Dependencies: `quick-db`, `quick-base-env`, `quick-base-module`, `sqlx` (internal: `runtime-tokio`, `mysql`, `mysql-rsa`, `tls-rustls`, `chrono`, `bigdecimal`), `chrono`, `toml`.

## Source layout

| File | Responsibility |
| --- | --- |
| `src/lib.rs` | Crate entry, module declarations, re-exports (`init`, `global`, `Mysql`, `MysqlError`), value-decoding docs |
| `src/error.rs` | `MysqlError`: `Config`, `UnknownScope`, `Connect`, `Decode`, `Register`, `TransactionClosed` |
| `src/config.rs` | `Config` / `ScopeConfig` / `SslMode`: `[mysql]` and `[mysql.<scope>]` parsing, defaults, validation, duration parsing |
| `src/decode.rs` | `ColumnKind`, `classify(type_name)`, `decode_row(&MySqlRow) -> OwnedRow` |
| `src/backend.rs` | `SqlxPool`, `SqlxConnection`, `SqlxTransaction<'c>` implementing the `quick-db` backend traits; query binding, execute/fetch helpers, `connect_options()` / `connect_pool()` |
| `src/module.rs` | `Mysql` struct, `impl quick_base_module::Module for Mysql`, `init()` / `global()`, driver registration with `quick-db` |
| `src/driver.rs` | `impl Mysql` (`new`, `dialect`) and `impl quick_db::Driver for Mysql` (`name = "mysql"`, `dialect = Dialect::MySql`, `connect(scope)`) |
| `src/test_support.rs` | Test helpers only (`cfg(test)`): `ensure_eq`, `ok`, `block_on`, `TempDir` |

## Configuration (`[mysql]`)

All fields have defaults; a missing `[mysql]` section is valid (defaults point at `127.0.0.1:3306`, user `root`, no database).

Configuration template: [`env.template.toml`](env.template.toml) at the crate root lists every `[mysql]` field with defaults, constraints, duration/TLS formats, and a named scope example, using commented demo values. It is reference only and never loaded at runtime.

| Key | Type | Default | Notes |
| --- | --- | --- | --- |
| `host` | string | `"127.0.0.1"` | must be non-empty |
| `port` | integer | `3306` | `1..=65535` |
| `user` | string | `"root"` | must be non-empty |
| `password` | string | `""` | empty allowed |
| `database` | string | `""` | empty = connect without selecting a database |
| `charset` | string | unset | passed to `MySqlConnectOptions::charset` |
| `socket` | string | unset | Unix socket path; passed to `MySqlConnectOptions::socket` |
| `ssl_mode` | string | `"preferred"` | `disabled`, `preferred`, `required`, `verify_ca`, `verify_identity` (also accepts `verify-ca` / `verify-identity`) |
| `max_connections` | integer | `10` | `>= 1` |
| `min_connections` | integer | `0` | `>= 0`, must not exceed `max_connections` |
| `acquire_timeout` | integer seconds or duration string | `30s` | must be positive |
| `idle_timeout` | integer seconds or duration string | `600s` | `0` disables (maps to `None`) |
| `max_lifetime` | integer seconds or duration string | `1800s` | `0` disables (maps to `None`) |

Duration strings accept `ms`, `s`, `m`, `h` suffixes (`"500ms"`, `"30s"`, `"5m"`, `"1h"`), a bare number in a string (`"30"`) as seconds, or a TOML integer as seconds.

### Scopes

- `[mysql]` is the default scope, selected with `scope = None` (`Pool::connect()`, or `Pool::connect_driver("mysql")` when `"mysql"` is not the default driver).
- A sub-table `[mysql.<scope>]` defines a named scope, selected with `scope = Some("<scope>")` (`Pool::connect_with_scope(Some("<scope>"))` or `Pool::connect_driver_with_scope("mysql", Some("<scope>"))`); its present keys override the values inherited from `[mysql]`, while absent keys keep the base value.
- `<scope>` must contain only letters, digits, `_`, `-`, and must not collide with a field name of `[mysql]`. `main` and `default` are ordinary names, not aliases.
- An unknown scope fails with `MysqlError::UnknownScope` (wrapped as `quick_db::DatabaseError::Backend`).

## Driver startup and registration

- `quick_db_mysql::init() -> Result<&'static Mysql, ModuleInitError<MysqlError>>`: requires `quick_base_env::init()` first; `Mysql` implements `quick_base_module::Module` (`NAME = "mysql"`, `bootstrap()` parses and validates `Config::from_env(quick_base_env::global())`), and `init()` registers the handle in the module registry and with `quick_db::register_driver` under `"mysql"`. Idempotent: repeated calls return the same handle and verify the driver registry entry points at it. A conflicting registration of `"mysql"` by another crate returns `MysqlError::Register`.
- `quick_db_mysql::global() -> &'static Mysql`: returns the registered handle via `Module::global`; panics when `init()` was not called (R-030 pattern).
- `quick_db::Pool::connect()` (when `"mysql"` is the default driver) / `Pool::connect_driver("mysql")` / `Pool::connect_with_scope(Some(scope))` / `Pool::connect_driver_with_scope("mysql", Some(scope))` → `Mysql::connect(scope)` → resolve scope → `MySqlPoolOptions::{max_connections, min_connections, acquire_timeout, idle_timeout, max_lifetime}` + `connect_with(connect_options())` → `SqlxPool`.

## Execution

- `Fragment` is compiled with `Dialect::MySql` (`?` placeholders for `{}` / `{0}` / `{name}`; `@{...}` raw SQL text is spliced) and bound values are encoded into `MySqlArguments` immediately: `Null` → `Option::<&str>::None`, `Bool` → `bool`, `Int` → `i64`, `Uint` → `u64`, `Float` → `f64`, `Text` → `&str`, `Bytes` → `&[u8]`. Compile failures surface as `quick_db::Error::Compile`; `sqlx` execution failures as `quick_db::Error::Database(DatabaseError::Backend { .. })`. Queries are executed as prepared statements via `sqlx::query(AssertSqlSafe(sql))` (`Query<'static, ...>` owns its SQL and arguments).
- `execute` returns `ExecuteResult { affected_rows: result.rows_affected(), last_insert_id: result.last_insert_id() != 0 then Some(..) else None }`.
- `query_raw` maps every `MySqlRow` through `decode_row`; `query_one_raw` / `query` / `query_one` come from the `Executor` default implementations in `quick-db`.
- `PoolBackend::execute` / `query_raw` run on `&MySqlPool`; `acquire` returns a `SqlxConnection` holding `PoolConnection<sqlx::MySql>`; `begin_transaction` returns a `SqlxTransaction<'c>` wrapping `sqlx::Transaction<'c, sqlx::MySql>` in an `Option`.
- `TransactionBackend::commit` / `rollback` take the `sqlx::Transaction` out of the `Option` and consume it; an unfinished transaction is dropped with `Some(...)` so `sqlx::Transaction`'s drop hook rolls it back.

## Value decoding

`classify(MySqlTypeInfo::name())` selects the decoder; `sqlx::Decode::decode` is called directly after the type name is classified.

| MySQL column type name | `Value` | Notes |
| --- | --- | --- |
| `TINYINT`, `SMALLINT`, `MEDIUMINT`, `INT`, `BIGINT`, `BOOLEAN` | `Int(i64)` | `BOOLEAN` is `TINYINT(1)`; reading as `bool` still works through `FromValue` (`0`/`1`) |
| `TINYINT UNSIGNED`, `SMALLINT UNSIGNED`, `MEDIUMINT UNSIGNED`, `INT UNSIGNED`, `BIGINT UNSIGNED`, `YEAR`, `BIT` | `Uint(u64)` | signed reads within range still work through `FromValue` |
| `FLOAT`, `DOUBLE` | `Float(f64)` | |
| `DECIMAL` | `Float(f64)` | decoded as `BigDecimal` then parsed to `f64` (precision beyond `f64` is lost) |
| `CHAR`, `VARCHAR`, `TINYTEXT`, `TEXT`, `MEDIUMTEXT`, `LONGTEXT`, `ENUM`, `SET`, `JSON` | `Text(String)` | |
| `BINARY`, `VARBINARY`, `TINYBLOB`, `BLOB`, `MEDIUMBLOB`, `LONGBLOB`, `GEOMETRY`, `VECTOR` | `Bytes(Vec<u8>)` | |
| `DATE` | `Text` | `YYYY-MM-DD` |
| `TIME` | `Text` | `HH:MM:SS[.ffffff]` (from `MySqlTime`, supports interval ranges/negative signs) |
| `DATETIME`, `TIMESTAMP` | `Text` | `YYYY-MM-DD HH:MM:SS[.ffffff]` |
| any other type name | `Text` or `Bytes` | falls back to raw bytes; UTF-8 valid → `Text`, otherwise `Bytes` |
| SQL `NULL` (or zero dates, per `ValueRef::is_null`) | `Null` | |

Decode failures return `quick_db::DatabaseError::Backend` (inside `Error::Database` during queries) wrapping `MysqlError::Decode { column, message }`.

Time zones: the session `time_zone` is fixed to UTC — `sqlx`'s `MySqlConnectOptions` defaults to `timezone = Some("+00:00")`, and `connect_options()` does not override it (there is no time zone config key). Decoded `DATE` / `TIME` / `DATETIME` / `TIMESTAMP` values are offset-less `Text` (`NaiveDate` / `MySqlTime` / `NaiveDateTime`), never converted to local time. `DATETIME` is a literal unaffected by the session time zone (what the writer wrote is what you read); `TIMESTAMP` is stored as UTC and converted to the session time zone on read, so the text is a UTC literal. Bound values are text as well, so text written into `TIMESTAMP` is interpreted in UTC.

## Public API

| Item | Purpose |
| --- | --- |
| `init() -> Result<&'static Mysql, ModuleInitError<MysqlError>>` | Parse `[mysql]`, register handle in module registry, register `"mysql"` driver |
| `global() -> &'static Mysql` | Registered handle; panics before `init()` |
| `Mysql` | Driver handle; implements `quick_base_module::Module` and `quick_db::Driver`; `dialect() -> Dialect` |
| `MysqlError` | `Config { key, message }`, `UnknownScope { scope }`, `Connect { scope: Option<String>, message }`, `Decode { column, message }`, `Register { message }`, `TransactionClosed` |

## Tests

- `config::test`: defaults without `[mysql]` (`scope(None)`), all fields, timeout variants (`ms`/`s`/`m`/`h`, integer, zero disables), named-scope inheritance/overrides, invalid values with exact key paths.
- `decode::test`: type-name classification map.
- `backend::test`: `connect_options` reflects parsed config (`host`, `port`, `username`, `database`, `charset`, `ssl_mode`); empty database omits the option.
- `global::test`: `global()` panics before `init()`; `init()` installs handle, registers `"mysql"`, repeated `init()` returns the same handle, `Pool::connect_driver_with_scope("mysql", Some("missing"))` returns `DatabaseError::Backend` wrapping `UnknownScope` for the unknown data source without opening a connection.
- No live MySQL server is required for the test suite; row decoding and real query execution need integration against a database.

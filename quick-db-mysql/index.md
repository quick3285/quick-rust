# Module Index

Crate: `quick-db-mysql`  
Role: MySQL driver for `quick-db-api`: reads `[mysql]` from `quick-base-env`, registers the `"mysql"` driver at startup, and implements `PoolBackend` / `ConnectionBackend` / `TransactionBackend` over `sqlx::MySqlPool`. `sqlx` is a private dependency and never appears in public signatures.  
Dependencies: `quick-db-api`, `quick-base-env`, `sqlx` (internal: `runtime-tokio`, `mysql`, `mysql-rsa`, `tls-rustls`, `chrono`, `bigdecimal`), `chrono`, `toml`.

## Source layout

| File | Responsibility |
| --- | --- |
| `src/lib.rs` | Crate entry, module declarations, re-exports (`init`, `global`, `MySql`, `MysqlError`), value-decoding docs |
| `src/error.rs` | `MysqlError`: `Config`, `UnknownSource`, `Connect`, `Decode`, `Register`, `TransactionClosed` |
| `src/config.rs` | `Config` / `SourceConfig` / `SslMode`: `[mysql]` and `[mysql.<name>]` parsing, defaults, validation, duration parsing |
| `src/decode.rs` | `ColumnKind`, `classify(type_name)`, `decode_row(&MySqlRow) -> OwnedRow` |
| `src/backend.rs` | `SqlxPool`, `SqlxConnection`, `SqlxTransaction<'c>` implementing the `quick-db-api` backend traits; query binding, execute/fetch helpers, `connect_options()` / `connect_pool()` |
| `src/driver.rs` | `MySql` handle implementing `quick_db_api::Driver` (`name = "mysql"`, `dialect = MySql`, `connect(name)`) |
| `src/global.rs` | Process-wide `OnceLock<MySql>` + `init()` / `global()`, registration with `quick-db-api` |
| `src/test_support.rs` | Test helpers only (`cfg(test)`): `ensure_eq`, `ok`, `block_on`, `TempDir` |

## Configuration (`[mysql]`)

All fields have defaults; a missing `[mysql]` section is valid (defaults point at `127.0.0.1:3306`, user `root`, no database).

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

### Data sources

- `[mysql]` is the default data source, selectable as `"main"` or `"default"`.
- A sub-table `[mysql.<name>]` defines an extra data source whose present keys override the values inherited from `[mysql]`; absent keys keep the base value. `Pool::connect("mysql", "<name>")` resolves it.
- `<name>` must contain only letters, digits, `_`, `-`, and must not be `main`, `default`, or a field name of `[mysql]`.
- An unknown name fails with `MysqlError::UnknownSource` (wrapped as `quick_db_api::Error::Backend`).

## Driver startup and registration

- `quick_db_mysql::init() -> Result<&'static MySql, MysqlError>`: requires `quick_base_env::init()` first; parses and validates `Config::from_env(quick_base_env::global())`, installs the handle in a `OnceLock<MySql>`, and registers it with `quick_db_api::register_driver` under `"mysql"`. Idempotent: repeated calls return the same handle and verify the registry entry points at it. A conflicting registration of `"mysql"` by another crate returns `MysqlError::Register`.
- `quick_db_mysql::global() -> &'static MySql`: returns the installed handle; panics with a hint when `init()` was not called (R-030 pattern).
- `quick_db_api::Pool::connect("mysql", name)` → `MySql::connect(name)` → resolve source → `MySqlPoolOptions::{max_connections, min_connections, acquire_timeout, idle_timeout, max_lifetime}` + `connect_with(connect_options())` → `SqlxPool`.

## Execution

- `Fragment` is compiled with `Dialect::MySql` (`?` placeholders) and bound values are encoded into `MySqlArguments` immediately: `Null` → `Option::<&str>::None`, `Bool` → `bool`, `Int` → `i64`, `Uint` → `u64`, `Float` → `f64`, `Text` → `&str`, `Bytes` → `&[u8]`. Queries are executed as prepared statements via `sqlx::query(AssertSqlSafe(sql))` (`Query<'static, ...>` owns its SQL and arguments).
- `execute` returns `ExecuteResult { affected_rows: result.rows_affected(), last_insert_id: result.last_insert_id() != 0 then Some(..) else None }`.
- `fetch_all` maps every `MySqlRow` through `decode_row`; `fetch_one` / `fetch_optional` come from the `Executor` default implementations in `quick-db-api`.
- `PoolBackend::execute` / `fetch_all` run on `&MySqlPool`; `acquire` returns a `SqlxConnection` holding `PoolConnection<MySql>`; `begin` returns a `SqlxTransaction<'c>` wrapping `sqlx::Transaction<'c, MySql>` in an `Option`.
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

Decode failures return `quick_db_api::Error::Backend` wrapping `MysqlError::Decode { column, message }`.

## Public API

| Item | Purpose |
| --- | --- |
| `init() -> Result<&'static MySql, MysqlError>` | Parse `[mysql]`, install handle, register `"mysql"` driver |
| `global() -> &'static MySql` | Installed handle; panics before `init()` |
| `MySql` | Driver handle; implements `quick_db_api::Driver`; `dialect() -> Dialect` |
| `MysqlError` | `Config { key, message }`, `UnknownSource { name }`, `Connect { source, message }`, `Decode { column, message }`, `Register { message }`, `TransactionClosed` |

## Tests

- `config::test`: defaults without `[mysql]`, all fields, timeout variants (`ms`/`s`/`m`/`h`, integer, zero disables), named-source inheritance/overrides, invalid values with exact key paths.
- `decode::test`: type-name classification map.
- `backend::test`: `connect_options` reflects parsed config (`host`, `port`, `username`, `database`, `charset`, `ssl_mode`); empty database omits the option.
- `global::test`: `global()` panics before `init()`; `init()` installs handle, registers `"mysql"`, repeated `init()` returns the same handle, `Pool::connect("mysql", "missing")` returns a `Backend` error for the unknown data source without opening a connection.
- No live MySQL server is required for the test suite; row decoding and real query execution need integration against a database.

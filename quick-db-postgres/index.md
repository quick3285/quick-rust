# Module Index

Crate: `quick-db-postgres`  
Role: PostgreSQL driver for `quick-db`: reads `[postgres]` from `quick-base-env`, registers the `"postgres"` driver at startup, and implements `PoolBackend` / `ConnectionBackend` / `TransactionBackend` over `sqlx::PgPool`. `sqlx` is a private dependency and never appears in public signatures.  
Dependencies: `quick-db`, `quick-base-env`, `quick-base-module`, `sqlx` (internal: `runtime-tokio`, `postgres`, `tls-rustls`, `chrono`, `bigdecimal`, `json`, `uuid`), `chrono`, `toml`.

## Source layout

| File | Responsibility |
| --- | --- |
| `src/lib.rs` | Crate entry, module declarations, re-exports (`init`, `global`, `Postgres`, `PostgresError`), value-decoding docs |
| `src/error.rs` | `PostgresError`: `Config`, `UnknownScope`, `Connect`, `Decode`, `Register`, `TransactionClosed` |
| `src/config.rs` | `Config` / `ScopeConfig` / `SslMode`: `[postgres]` and `[postgres.<scope>]` parsing, defaults, validation, duration parsing |
| `src/decode.rs` | `ColumnKind`, `classify(type_name)`, `decode_row(&PgRow) -> OwnedRow` |
| `src/backend.rs` | `SqlxPool`, `SqlxConnection`, `SqlxTransaction<'c>` implementing the `quick-db` backend traits; query binding, execute/fetch helpers, `connect_options()` / `connect_pool()` |
| `src/module.rs` | `Postgres` struct, `impl quick_base_module::Module for Postgres`, `init()` / `global()`, driver registration with `quick-db` |
| `src/driver.rs` | `impl Postgres` (`new`, `dialect`) and `impl quick_db::Driver for Postgres` (`name = "postgres"`, `dialect = Dialect::Postgres`, `connect(scope)`) |
| `src/test_support.rs` | Test helpers only (`cfg(test)`): `ensure_eq`, `ok`, `block_on`, `TempDir` |

## Configuration (`[postgres]`)

All fields have defaults; a missing `[postgres]` section is valid (defaults point at `127.0.0.1:5432`, user `postgres`, database `postgres` via the empty-database rule).

Configuration template: [`env.template.toml`](env.template.toml) at the crate root lists every `[postgres]` field with defaults, constraints, duration/TLS formats, and a named scope example, using commented demo values. It is reference only and never loaded at runtime.

| Key | Type | Default | Notes |
| --- | --- | --- | --- |
| `host` | string | `"127.0.0.1"` | must be non-empty; a value starting with `/` acts as a Unix socket directory (sqlx behavior) |
| `port` | integer | `5432` | `1..=65535` |
| `user` | string | `"postgres"` | must be non-empty |
| `password` | string | `""` | empty allowed |
| `database` | string | `""` | empty = connect to a database named like `user` (deterministic PostgreSQL convention; overrides `PGDATABASE`) |
| `ssl_mode` | string | `"prefer"` | `disable`, `allow`, `prefer`, `require`, `verify_ca`, `verify_full` (also accepts `disabled`, `preferred`, `required`, `verify-ca`, `verify-full`, `verify-identity`) |
| `ssl_root_cert` | string | unset | must be non-empty; passed to `PgConnectOptions::ssl_root_cert` |
| `ssl_client_cert` | string | unset | must be non-empty; passed to `PgConnectOptions::ssl_client_cert` |
| `ssl_client_key` | string | unset | must be non-empty; passed to `PgConnectOptions::ssl_client_key` |
| `application_name` | string | unset | must be non-empty; passed to `PgConnectOptions::application_name` |
| `socket` | string | unset | must be non-empty; Unix socket directory, connects to `<socket>/.s.PGSQL.<port>` |
| `max_connections` | integer | `10` | `>= 1` |
| `min_connections` | integer | `0` | `>= 0`, must not exceed `max_connections` |
| `acquire_timeout` | integer seconds or duration string | `30s` | must be positive |
| `idle_timeout` | integer seconds or duration string | `600s` | `0` disables (maps to `None`) |
| `max_lifetime` | integer seconds or duration string | `1800s` | `0` disables (maps to `None`) |

Duration strings accept `ms`, `s`, `m`, `h` suffixes (`"500ms"`, `"30s"`, `"5m"`, `"1h"`), a bare number in a string (`"30"`) as seconds, or a TOML integer as seconds.

### Scopes

- `[postgres]` is the default scope, selected with `scope = None` (`Pool::connect()`, or `Pool::connect_driver("postgres")` when `"postgres"` is not the default driver).
- A sub-table `[postgres.<scope>]` defines a named scope, selected with `scope = Some("<scope>")` (`Pool::connect_with_scope(Some("<scope>"))` or `Pool::connect_driver_with_scope("postgres", Some("<scope>"))`); its present keys override the values inherited from `[postgres]`, while absent keys keep the base value.
- `<scope>` must contain only letters, digits, `_`, `-`, and must not collide with a field name of `[postgres]`. `main` and `default` are ordinary names, not aliases.
- An unknown scope fails with `PostgresError::UnknownScope` (wrapped as `quick_db::DatabaseError::Backend`).

## Driver startup and registration

- `quick_db_postgres::init() -> Result<&'static Postgres, ModuleInitError<PostgresError>>`: requires `quick_base_env::init()` first; `Postgres` implements `quick_base_module::Module` (`NAME = "postgres"`, `bootstrap()` parses and validates `Config::from_env(quick_base_env::global())`), and `init()` registers the handle in the module registry and with `quick_db::register_driver` under `"postgres"`. Idempotent: repeated calls return the same handle and verify the driver registry entry points at it. A conflicting registration of `"postgres"` by another crate returns `PostgresError::Register`.
- `quick_db_postgres::global() -> &'static Postgres`: returns the registered handle via `Module::global`; panics when `init()` was not called (R-030 pattern).
- `quick_db::Pool::connect()` (when `"postgres"` is the default driver) / `Pool::connect_driver("postgres")` / `Pool::connect_with_scope(Some(scope))` / `Pool::connect_driver_with_scope("postgres", Some(scope))` → `Postgres::connect(scope)` → resolve scope → `PgPoolOptions::{max_connections, min_connections, acquire_timeout, idle_timeout, max_lifetime}` + `connect_with(connect_options())` → `SqlxPool`.

## Execution

- `Fragment` is compiled with `Dialect::Postgres` (`$1`, `$2`, ... placeholders for `{}` / `{0}` / `{name}`; `@{...}` raw SQL text is spliced) and bound values are encoded into `PgArguments` immediately: `Null` → `Option::<&str>::None`, `Bool` → `bool`, `Int` → `i64`, `Uint` → `i64` when it fits, otherwise `BigDecimal` (`NUMERIC`), `Float` → `f64`, `Text` → `&str`, `Bytes` → `&[u8]`. Compile failures surface as `quick_db::Error::Compile`; `sqlx` execution failures as `quick_db::Error::Database(DatabaseError::Backend { .. })`. Queries are executed as prepared statements via `sqlx::query(AssertSqlSafe(sql))` (`Query<'static, ...>` owns its SQL and arguments).
- `execute` returns `ExecuteResult { affected_rows: result.rows_affected(), last_insert_id: None }` (PostgreSQL has no last insert id; use `INSERT ... RETURNING` + `query_one`).
- `query_raw` maps every `PgRow` through `decode_row`; `query_one_raw` / `query` / `query_one` come from the `Executor` default implementations in `quick-db`.
- `PoolBackend::execute` / `query_raw` run on `&PgPool`; `acquire` returns a `SqlxConnection` holding `PoolConnection<Postgres>`; `begin_transaction` returns a `SqlxTransaction<'c>` wrapping `sqlx::Transaction<'c, Postgres>` in an `Option`.
- `TransactionBackend::commit` / `rollback` take the `sqlx::Transaction` out of the `Option` and consume it; an unfinished transaction is dropped with `Some(...)` so `sqlx::Transaction`'s drop hook rolls it back.

## Value decoding

`classify(<PgTypeInfo as TypeInfo>::name())` selects the decoder; `sqlx::Decode::decode` is called directly after the type name is classified. Names are compared case-insensitively (built-in types are upper case, extension types such as `citext` are lower case).

| PostgreSQL column type name | `Value` | Notes |
| --- | --- | --- |
| `BOOL` | `Bool` | |
| `INT2`, `INT4`, `INT8` | `Int(i64)` | `i16` / `i32` widened to `i64` |
| `OID` | `Uint(u64)` | decoded as `sqlx::postgres::types::Oid` |
| `FLOAT4`, `FLOAT8` | `Float(f64)` | `f32` widened to `f64` |
| `NUMERIC` | `Float(f64)` | decoded as `BigDecimal` then parsed to `f64` (precision beyond `f64` is lost) |
| `TEXT`, `VARCHAR`, `BPCHAR`, `NAME`, `UNKNOWN`, `CITEXT`, `XML`, `JSONPATH` | `Text(String)` | |
| `JSON`, `JSONB` | `Text(String)` | decoded as `sqlx::types::Json<JsonValue>`, output via `Value::to_string()` (compact, normalized, keys sorted) |
| `UUID` | `Text(String)` | canonical lowercase hyphenated form |
| `BYTEA` | `Bytes(Vec<u8>)` | |
| `DATE` | `Text` | `YYYY-MM-DD` |
| `TIME` | `Text` | `HH:MM:SS[.ffffff]` (`NaiveTime`) |
| `TIMETZ` | `Text` | `HH:MM:SS[.ffffff]+HH:MM` (from `PgTimeTz<NaiveTime, FixedOffset>`, keeps the stored offset) |
| `TIMESTAMP` | `Text` | `YYYY-MM-DD HH:MM:SS[.ffffff]` (`NaiveDateTime`, no offset) |
| `TIMESTAMPTZ` | `Text` | `YYYY-MM-DD HH:MM:SS[.ffffff]+00:00` (`DateTime<Utc>`, always UTC) |
| any other type name | `Text` or `Bytes` | unsupported types (arrays `_text` / `_int4`, ranges, `INTERVAL`, enums, composites, geometry, ...) fall back to raw bytes; UTF-8 valid → `Text`, otherwise `Bytes` |
| SQL `NULL` (`ValueRef::is_null`) | `Null` | |

Decode failures return `quick_db::DatabaseError::Backend` (inside `Error::Database` during queries) wrapping `PostgresError::Decode { column, message }`.

Time zones: every pooled connection sets the session `TimeZone` to UTC through the startup option `-c TimeZone=UTC` (`connect_options()` calls `PgConnectOptions::options([("TimeZone", "UTC")])`; there is no time zone config key). `TIMESTAMPTZ` is decoded as `DateTime<Utc>` and rendered with an explicit `+00:00` offset regardless of the session time zone; `TIMESTAMP` is decoded as `NaiveDateTime` (literal, no offset, not converted); `DATE` / `TIME` have no zone; `TIMETZ` keeps the offset stored with the value. Bound values are text, so text written into `TIMESTAMPTZ` without an offset is interpreted in the session time zone (UTC), while text with an explicit offset is converted to that instant; text written into `TIMESTAMP` is stored as a literal.

## Public API

| Item | Purpose |
| --- | --- |
| `init() -> Result<&'static Postgres, ModuleInitError<PostgresError>>` | Parse `[postgres]`, register handle in module registry, register `"postgres"` driver |
| `global() -> &'static Postgres` | Registered handle; panics before `init()` |
| `Postgres` | Driver handle; implements `quick_base_module::Module` and `quick_db::Driver`; `dialect() -> Dialect` |
| `PostgresError` | `Config { key, message }`, `UnknownScope { scope }`, `Connect { scope: Option<String>, message }`, `Decode { column, message }`, `Register { message }`, `TransactionClosed` |

## Tests

- `config::test`: defaults without `[postgres]` (`scope(None)`), all fields, SSL mode aliases, timeout variants (`ms`/`s`/`m`/`h`, integer, zero disables), named-scope inheritance/overrides, invalid values with exact key paths.
- `decode::test`: type-name classification map.
- `backend::test`: `connect_options` reflects parsed config (`host`, `port`, `username`, `database`, `application_name`, `socket`, `ssl_mode`, `TimeZone=UTC`); empty database maps to the user name and defaults use the UTC session time zone.
- `global::test`: `global()` panics before `init()`; `init()` installs handle, registers `"postgres"`, repeated `init()` returns the same handle, `Pool::connect_driver_with_scope("postgres", Some("missing"))` returns `DatabaseError::Backend` wrapping `UnknownScope` for the unknown scope without opening a connection.
- No live PostgreSQL server is required for the test suite; row decoding and real query execution need integration against a database.

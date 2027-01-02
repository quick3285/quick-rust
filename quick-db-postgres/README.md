# quick-db-postgres

PostgreSQL driver for [`quick-db`](../quick-db/README.md). It reads the `[postgres]` section of [`quick-base-env`](../quick-base-env/README.md), registers the `"postgres"` driver at startup, and implements the `quick-db` backend traits over `sqlx`. Application code keeps using the driver-agnostic `Pool` / `Connection` / `Transaction` facade; `sqlx` stays private.

## Usage

```toml
[dependencies]
quick-db = { path = "quick-db" }
quick-base-env = { path = "quick-base-env" }
quick-db-postgres = { path = "quick-db-postgres" }
serde = { version = "1", features = ["derive"] }
```

`env.toml`:

```toml
[postgres]
host = "127.0.0.1"
port = 5432
user = "app"
password = "${POSTGRES_PASSWORD}"
database = "news"
max_connections = 10

# Optional named scope; inherits everything above unless overridden.
# Selected with Pool::connect_driver_with_scope("postgres", Some("analytics")).
[postgres.analytics]
database = "analytics"
max_connections = 4
```

```rust
use quick_db::{Executor, Fragment, Pool, args};
use serde::Deserialize;

#[derive(Deserialize)]
struct User {
    id: i64,
    name: String,
    #[serde(rename = "created_at")]
    created_at: String, // `TIMESTAMPTZ` decodes as text ending in `+00:00`
}

async fn list_users() -> Result<Vec<User>, Box<dyn std::error::Error>> {
    quick_base_env::init()?;
    quick_db_postgres::init()?;

    // `Pool::connect()` uses the default driver (the first registered one);
    // use `Pool::connect_driver("postgres")` when several drivers are registered.
    let mut pool = Pool::connect().await?;

    let mut query = Fragment::new("select id, name, created_at from users where 1 = 1");
    query.push(" and is_active = {is_active}", args![is_active = true]);
    query.push(" order by id desc limit {}", args![20]);

    let users = pool.query(&query).await?;
    Ok(users)
}

#[derive(Deserialize)]
struct InsertedUser {
    id: i64,
}

async fn insert_user(pool: &Pool) -> Result<Option<InsertedUser>, quick_db::Error> {
    // PostgreSQL returns generated keys through `RETURNING`, not `last_insert_id`.
    let mut query = Fragment::new("insert into users (name) values ({name}) returning id");
    query.bind(args![name = "hello"]);
    pool.query_one(&query).await
}

async fn write(pool: &Pool) -> Result<(), quick_db::Error> {
    let mut connection = pool.acquire().await?;
    let mut transaction = connection.begin_transaction().await?;
    transaction
        .execute(&Fragment::new("update users set is_active = false where id = 1"))
        .await?;
    transaction.commit().await?;
    Ok(())
}
```

- Call `quick_base_env::init()` before `quick_db_postgres::init()`; `init()` validates `[postgres]` and registers the driver handle in the `quick-base-module` registry and with `quick-db` under the name `"postgres"`. Calling it again returns the same handle.
- `quick_db_postgres::global()` returns the registered handle and panics if `init()` was not called. `Postgres` implements `quick_base_module::Module` with module name `postgres`. Both `quick_db_postgres::init()` / `global()` and `<Postgres as Module>::init()` / `global()` are supported and equivalent.
- Scopes: `scope = None` selects `[postgres]` through `Pool::connect()` (or `Pool::connect_driver("postgres")` when other drivers may be registered first); `Some(scope)` selects `[postgres.<scope>]` merged over `[postgres]` through `Pool::connect_with_scope(Some("analytics"))` or `Pool::connect_driver_with_scope("postgres", Some("analytics"))`. Unknown scopes fail with `PostgresError::UnknownScope` before any connection is attempted.
- `quick-db-postgres` uses `sqlx` with `runtime-tokio`, `postgres`, `tls-rustls`, `chrono`, `bigdecimal`, `json`, and `uuid`.

## Configuration

A commented, copy-ready template with demo values (including TLS files, `application_name`, socket, durations, and a named scope) is [`env.template.toml`](env.template.toml).

All keys are optional; a missing `[postgres]` section falls back to the defaults below.

| Key | Type | Default | Description |
| --- | --- | --- | --- |
| `host` | string | `"127.0.0.1"` | Server host (non-empty); a value starting with `/` is used as a Unix socket directory |
| `port` | integer | `5432` | Server port (`1..=65535`) |
| `user` | string | `"postgres"` | Login user (non-empty) |
| `password` | string | `""` | Login password |
| `database` | string | `""` | Database name; empty connects to a database named like `user` |
| `ssl_mode` | string | `"prefer"` | `disable`, `allow`, `prefer`, `require`, `verify_ca`, `verify_full` (also accepts `disabled`, `preferred`, `required`, `verify-ca`, `verify-full`) |
| `ssl_root_cert` | string | unset | Path to the root CA certificate (used by `verify_ca` / `verify_full`) |
| `ssl_client_cert` | string | unset | Path to the client certificate |
| `ssl_client_key` | string | unset | Path to the client private key |
| `application_name` | string | unset | `application_name` reported to the server |
| `socket` | string | unset | Unix socket directory; connects to `<socket>/.s.PGSQL.<port>` instead of `host` |
| `max_connections` | integer | `10` | Pool size upper bound (`>= 1`) |
| `min_connections` | integer | `0` | Pool size lower bound (`<= max_connections`) |
| `acquire_timeout` | duration | `30s` | Timeout waiting for a pooled connection |
| `idle_timeout` | duration | `600s` | Idle connection timeout; `0` disables |
| `max_lifetime` | duration | `1800s` | Connection lifetime; `0` disables |

Durations accept integer seconds (`30`) or strings with a unit: `"500ms"`, `"30s"`, `"5m"`, `"1h"` (a bare numeric string is also seconds). Invalid values fail `init()` with `PostgresError::Config { key, message }` naming the exact dotted key (for example `postgres.analytics.port`).

Scope names under `[postgres.<scope>]` may contain letters, digits, `_`, and `-`, and must not collide with a field name of `[postgres]`. The default scope has no name (it is `scope = None`); `main` and `default` are ordinary scope names if you define such sub-tables.

## Value decoding

Rows are decoded into `quick_db::Value`; read them with `row.get::<T>(name)` / `row.get_optional::<T>(name)`:

| PostgreSQL type | `Value` | Notes |
| --- | --- | --- |
| `BOOL` | `Bool` | |
| `INT2`, `INT4`, `INT8` | `Int(i64)` | widened from `i16` / `i32` |
| `OID` | `Uint(u64)` | PostgreSQL OID (unsigned 32-bit) |
| `FLOAT4`, `FLOAT8` | `Float(f64)` | `FLOAT4` widened from `f32` |
| `NUMERIC` | `Float(f64)` | converted from `BigDecimal`; precision beyond `f64` is lost |
| `TEXT`, `VARCHAR`, `BPCHAR`, `NAME`, `UNKNOWN`, `CITEXT`, `XML`, `JSONPATH` | `Text(String)` | |
| `JSON`, `JSONB` | `Text(String)` | compact JSON text re-serialized from `serde_json::Value` (whitespace normalized, object keys sorted, numbers follow `serde_json` limits) |
| `UUID` | `Text` | canonical lowercase hyphenated form |
| `BYTEA` | `Bytes(Vec<u8>)` | |
| `DATE` | `Text` | `YYYY-MM-DD` |
| `TIME` | `Text` | `HH:MM:SS[.ffffff]` |
| `TIMETZ` | `Text` | `HH:MM:SS[.ffffff]+HH:MM` (keeps the stored offset) |
| `TIMESTAMP` | `Text` | `YYYY-MM-DD HH:MM:SS[.ffffff]`; timezone-naive (see [Time zones](#time-zones)) |
| `TIMESTAMPTZ` | `Text` | `YYYY-MM-DD HH:MM:SS[.ffffff]+00:00`; always UTC |
| any other type | `Text` or `Bytes` | unsupported types (arrays, ranges, `INTERVAL`, enums, composites, ...) fall back to raw bytes; UTF-8 valid → `Text`, otherwise `Bytes` |
| `NULL` | `Null` | |

`execute` returns `{ affected_rows, last_insert_id }`; on PostgreSQL `last_insert_id` is always `None`. Use `INSERT ... RETURNING` and read the row with `query_one` / `query_one_raw` when you need generated values.

Writing values: `Value::Uint` binds as `INT8` when it fits `i64` and as `NUMERIC` otherwise. All other variants bind as `bool`, `i64`, `f64`, `&str`, or `&[u8]`; temporal and JSON values are written as text.

### Time zones

The database layer runs in **UTC**: every pooled connection sends the startup option `-c TimeZone=UTC`, so the session `TimeZone` is UTC; this crate does not expose a time zone setting (environment variables such as `PGOPTIONS` are not needed).

- `TIMESTAMPTZ` is stored as an absolute instant. It decodes through `chrono::DateTime<Utc>` and is formatted as UTC text with an explicit `+00:00` offset, independent of the session time zone.
- `TIMESTAMP` (without time zone) is a literal: PostgreSQL does not convert it, so the text you read is exactly the text that was stored and its meaning depends on the writer's convention.
- `DATE` / `TIME` carry no time zone; `TIMETZ` keeps the offset that was stored with the value.
- Writes bind text. Text written into a `TIMESTAMPTZ` column with an explicit offset (for example `2027-01-01 10:00:00+08:00`) is converted to that instant; text without an offset is interpreted in the session time zone, which is **UTC**. Text written into a `TIMESTAMP` column is stored as a literal.

chrono types mapped through serde should parse this text (chrono's default format is RFC 3339, so use `#[serde(with = "...")]`).

## Behaviour notes

- Prepared statements are used for every query; `$1`, `$2`, ... placeholders come from `quick_db::Fragment` compilation (`{name}` / `{}` / `{N}` placeholders; `@{...}` raw text is spliced into the SQL).
- Transactions commit / roll back through `sqlx::Transaction`. Dropping a transaction without finishing it starts a rollback through `sqlx`'s drop hook.
- Errors from this crate are wrapped in `quick_db::DatabaseError::Backend { source }` (inside `Error::Database` for `execute` / `query_raw`) when crossing the facade boundary, so `source()` keeps the `PostgresError` (config / unknown scope / connect / decode) or the underlying `sqlx::Error` for query execution. SQL compilation and row-mapping failures stay in their own `Error::Compile` / `Error::Mapping` domains.
- The test suite does not require a PostgreSQL server; it covers configuration parsing, validation, driver registration, and mapping parsed config into `sqlx` connection options. Row decoding and real queries should be verified against a live database.

Full source layout, configuration rules, and API tables: [index.md](index.md)

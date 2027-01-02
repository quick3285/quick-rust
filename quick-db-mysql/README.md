# quick-db-mysql

MySQL driver for [`quick-db`](../quick-db/README.md). It reads the `[mysql]` section of [`quick-base-env`](../quick-base-env/README.md), registers the `"mysql"` driver at startup, and implements the `quick-db` backend traits over `sqlx`. Application code keeps using the driver-agnostic `Pool` / `Connection` / `Transaction` facade; `sqlx` stays private.

## Usage

```toml
[dependencies]
quick-db = { path = "quick-db" }
quick-base-env = { path = "quick-base-env" }
quick-db-mysql = { path = "quick-db-mysql" }
serde = { version = "1", features = ["derive"] }
```

`env.toml`:

```toml
[mysql]
host = "127.0.0.1"
port = 3306
user = "app"
password = "${DB_PASSWORD}"
database = "news"
max_connections = 10

# Optional named scope; inherits everything above unless overridden.
# Selected with Pool::connect_driver_with_scope("mysql", Some("analytics")).
[mysql.analytics]
database = "analytics"
max_connections = 4
```

```rust
use quick_db::{Executor, Fragment, Pool, args};
use serde::Deserialize;

#[derive(Deserialize)]
struct News {
    id: i64,
    title: String,
    #[serde(rename = "update_time")]
    updated_at: String, // `DATETIME` columns decode as text; use `#[serde(with = "...")]` for chrono types
}

async fn list_news() -> Result<Vec<News>, Box<dyn std::error::Error>> {
    quick_base_env::init()?;
    quick_db_mysql::init()?;

    let mut pool = Pool::connect().await?; // default driver = the first registered driver ("mysql" here)

    let mut query = Fragment::new("select id, title from news where 1 = 1");
    query.push(" and is_publish = {is_publish}", args![is_publish = 1]);
    query.push(" order by id desc limit {}", args![20]);

    let news = pool.query(&query).await?;
    Ok(news)
}

async fn write(pool: &Pool) -> Result<(), quick_db::Error> {
    let mut connection = pool.acquire().await?;
    let mut transaction = connection.begin_transaction().await?;
    let mut insert =
        Fragment::new("insert into news (title, is_publish) values ({title}, {is_publish})");
    insert.bind(args![title = "hello", is_publish = 1]);
    transaction.execute(&insert).await?;
    transaction.commit().await?;
    Ok(())
}
```

- Call `quick_base_env::init()` before `quick_db_mysql::init()`; `init()` validates `[mysql]` and registers the driver handle in the `quick-base-module` registry and with `quick-db` under the name `"mysql"`. Calling it again returns the same handle.
- `quick_db_mysql::global()` returns the registered handle and panics if `init()` was not called. `Mysql` implements `quick_base_module::Module` with module name `mysql`. Both `quick_db_mysql::init()` / `global()` and `<Mysql as Module>::init()` / `global()` are supported and equivalent.
- Scopes: `scope = None` selects `[mysql]` through `Pool::connect()` (or `Pool::connect_driver("mysql")` when other drivers may be registered first); `Some(scope)` selects `[mysql.<scope>]` merged over `[mysql]` through `Pool::connect_with_scope(Some("analytics"))` or `Pool::connect_driver_with_scope("mysql", Some("analytics"))`. Unknown scopes fail with `MysqlError::UnknownScope` before any connection is attempted.
- `quick-db-mysql` uses `sqlx` with `runtime-tokio`, `tls-rustls`, `mysql-rsa` (caching_sha2_password over non-TLS), `chrono`, and `bigdecimal`.

## Configuration

A commented, copy-ready template with demo values (including `charset`, `socket`, durations, and a named scope) is [`env.template.toml`](env.template.toml).

All keys are optional; a missing `[mysql]` section falls back to the defaults below.

| Key | Type | Default | Description |
| --- | --- | --- | --- |
| `host` | string | `"127.0.0.1"` | Server host (non-empty) |
| `port` | integer | `3306` | Server port (`1..=65535`) |
| `user` | string | `"root"` | Login user (non-empty) |
| `password` | string | `""` | Login password |
| `database` | string | `""` | Default database; empty connects without selecting one |
| `charset` | string | unset | Connection charset, e.g. `"utf8mb4"` |
| `socket` | string | unset | Unix socket path |
| `ssl_mode` | string | `"preferred"` | `disabled`, `preferred`, `required`, `verify_ca`, `verify_identity` |
| `max_connections` | integer | `10` | Pool size upper bound (`>= 1`) |
| `min_connections` | integer | `0` | Pool size lower bound (`<= max_connections`) |
| `acquire_timeout` | duration | `30s` | Timeout waiting for a pooled connection |
| `idle_timeout` | duration | `600s` | Idle connection timeout; `0` disables |
| `max_lifetime` | duration | `1800s` | Connection lifetime; `0` disables |

Durations accept integer seconds (`30`) or strings with a unit: `"500ms"`, `"30s"`, `"5m"`, `"1h"` (a bare numeric string is also seconds). Invalid values fail `init()` with `MysqlError::Config { key, message }` naming the exact dotted key (for example `mysql.analytics.port`).

Scope names under `[mysql.<scope>]` may contain letters, digits, `_`, and `-`, and must not collide with a field name of `[mysql]`. The default scope has no name (it is `scope = None`); `main` and `default` are ordinary scope names if you define such sub-tables.

## Value decoding

Rows are decoded into `quick_db::Value`; read them with `row.get::<T>(name)` / `row.get_optional::<T>(name)`:

| MySQL type | `Value` | Notes |
| --- | --- | --- |
| `TINYINT` .. `BIGINT`, `BOOLEAN` | `Int(i64)` | `bool` reads still work for `0`/`1`; `BOOLEAN` is `TINYINT(1)` |
| unsigned integers, `YEAR`, `BIT` | `Uint(u64)` | signed reads work within range |
| `FLOAT`, `DOUBLE` | `Float(f64)` | |
| `DECIMAL` | `Float(f64)` | converted from `BigDecimal`; precision beyond `f64` is lost |
| `CHAR`, `VARCHAR`, `*TEXT`, `ENUM`, `SET`, `JSON` | `Text(String)` | |
| `BINARY`, `VARBINARY`, `*BLOB`, `GEOMETRY`, `VECTOR` | `Bytes(Vec<u8>)` | |
| `DATE` | `Text` | `YYYY-MM-DD` |
| `TIME` | `Text` | `HH:MM:SS[.ffffff]` |
| `DATETIME`, `TIMESTAMP` | `Text` | `YYYY-MM-DD HH:MM:SS[.ffffff]`; timezone-naive (see [Time zones](#time-zones)) |
| any other type | `Text` or `Bytes` | UTF-8 valid → `Text`, otherwise `Bytes` |
| `NULL` / zero dates | `Null` | |

`execute` returns `{ affected_rows, last_insert_id }`; `last_insert_id` is `Some(id)` only when MySQL reported a non-zero value (for example after an `INSERT` into a table with `AUTO_INCREMENT`).

### Time zones

The database layer runs in **UTC** (offset `+00:00`). `sqlx`'s `MySqlConnectOptions` defaults to `timezone = Some("+00:00")`, so every pooled connection runs `SET time_zone='+00:00'` after connecting; this crate does not expose a session time zone setting.

Decoded time values are plain text **without an offset** (they come from `NaiveDateTime` / `NaiveDate` / `MySqlTime`), so they are not converted to the local machine time zone:

| Column type | What MySQL stores / returns | What you read |
|---|---|---|
| `DATE` / `TIME` | No time zone | Literal `YYYY-MM-DD` / `HH:MM:SS[.ffffff]` |
| `DATETIME` | Literal value; MySQL neither converts it on write nor on read, and it does not depend on the session time zone | The same literal that was written; its meaning depends on the time zone the writer assumed |
| `TIMESTAMP` | Stored as UTC; converted to the **session time zone** on read | Because the session time zone is UTC, a **UTC** literal (for example `2027-01-01 10:00:00` means 10:00 UTC) |

Writing is affected in the same way: values are bound as text (`Value::Text`), so a string written into a `TIMESTAMP` column is interpreted in the UTC session time zone (writing local `10:00:00` in UTC+8 is stored and read back as `10:00:00` UTC, i.e. 8 hours off). `DATETIME` stores and returns the text unchanged.

If you need another time zone, convert explicitly in application code (parse the UTC text, format in the target zone) or in SQL (`CONVERT_TZ`); chrono types mapped through serde should parse this offset-less text (chrono's default format is RFC 3339, so use `#[serde(with = "...")]`).

## Behaviour notes

- Prepared statements are used for every query; `?` placeholders come from `quick_db::Fragment` compilation (`{name}` / `{}` / `{N}` placeholders; `@{...}` raw text is spliced into the SQL).
- Transactions commit / roll back through `sqlx::Transaction`. Dropping a transaction without finishing it starts a rollback through `sqlx`'s drop hook.
- Errors from this crate are wrapped in `quick_db::DatabaseError::Backend { source }` (inside `Error::Database` for `execute` / `query_raw`) when crossing the facade boundary, so `source()` keeps the `MysqlError` (config / unknown scope / connect / decode) or the underlying `sqlx::Error` for query execution. SQL compilation and row-mapping failures stay in their own `Error::Compile` / `Error::Mapping` domains.
- The test suite does not require a MySQL server; it covers configuration parsing, validation, driver registration, and mapping parsed config into `sqlx` connection options. Row decoding and real queries should be verified against a live database.

Full source layout, configuration rules, and API tables: [index.md](index.md)

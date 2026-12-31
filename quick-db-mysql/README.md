# quick-db-mysql

MySQL driver for [`quick-db-api`](../quick-db-api/README.md). It reads the `[mysql]` section of [`quick-base-env`](../quick-base-env/README.md), registers the `"mysql"` driver at startup, and implements the `quick-db-api` backend traits over `sqlx`. Application code keeps using the driver-agnostic `Pool` / `Connection` / `Transaction` facade; `sqlx` stays private.

## Usage

```toml
[dependencies]
quick-db-api = { path = "quick-db-api" }
quick-base-env = { path = "quick-base-env" }
quick-db-mysql = { path = "quick-db-mysql" }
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

# Optional extra data source; inherits everything above unless overridden.
[mysql.analytics]
database = "analytics"
max_connections = 4
```

```rust
use quick_db_api::{Executor, Fragment, Pool, params};

async fn list_news() -> Result<Vec<(i64, String)>, Box<dyn std::error::Error>> {
    quick_base_env::init()?;
    quick_db_mysql::init()?;

    let mut pool = Pool::connect("mysql", "main").await?;

    let mut query = Fragment::new("select id, title from news where 1 = 1");
    query.push(" and is_publish = :is_publish", params! { is_publish: 1 });
    query.push(" order by id desc limit :limit", params! { limit: 20 });

    let rows = pool.fetch_all(&query).await?;
    rows.iter()
        .map(|row| Ok((row.get("id")?, row.get("title")?)))
        .collect::<Result<Vec<_>, quick_db_api::Error>>()
        .map_err(Into::into)
}

async fn write(pool: &Pool) -> Result<(), quick_db_api::Error> {
    let mut connection = pool.acquire().await?;
    let mut transaction = connection.begin().await?;
    let mut insert = Fragment::new("insert into news (title, is_publish) values (:title, :is_publish)");
    insert.bind(params! { title: "hello", is_publish: 1 });
    transaction.execute(&insert).await?;
    transaction.commit().await?;
    Ok(())
}
```

- Call `quick_base_env::init()` before `quick_db_mysql::init()`; `init()` validates `[mysql]`, installs the driver handle, and registers it with `quick-db-api`. Calling it again returns the same handle.
- `quick_db_mysql::global()` returns the installed handle and panics if `init()` was not called.
- Data sources: `"main"` / `"default"` select `[mysql]`; any other name selects `[mysql.<name>]` merged over `[mysql]`. Unknown names fail with `MysqlError::UnknownSource` before any connection is attempted.
- `quick-db-mysql` uses `sqlx` with `runtime-tokio`, `tls-rustls`, `mysql-rsa` (caching_sha2_password over non-TLS), `chrono`, and `bigdecimal`.

## Configuration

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

Data source names under `[mysql.<name>]` may contain letters, digits, `_`, and `-`, and cannot be `main`, `default`, or a field name of `[mysql]`.

## Value decoding

Rows are decoded into `quick_db_api::Value`; read them with `row.get::<T>(name)` / `row.get_optional::<T>(name)`:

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
| `DATETIME`, `TIMESTAMP` | `Text` | `YYYY-MM-DD HH:MM:SS[.ffffff]` |
| any other type | `Text` or `Bytes` | UTF-8 valid → `Text`, otherwise `Bytes` |
| `NULL` / zero dates | `Null` | |

`execute` returns `{ affected_rows, last_insert_id }`; `last_insert_id` is `Some(id)` only when MySQL reported a non-zero value (for example after an `INSERT` into a table with `AUTO_INCREMENT`).

## Behaviour notes

- Prepared statements are used for every query; `?` placeholders come from `quick_db_api::Fragment` compilation.
- Transactions commit / roll back through `sqlx::Transaction`. Dropping a transaction without finishing it starts a rollback through `sqlx`'s drop hook.
- Errors from this crate are wrapped in `quick_db_api::Error::Backend { source }` when crossing the facade boundary, so `source()` keeps the `MysqlError` (config / unknown source / connect / decode) or the underlying `sqlx::Error` for query execution.
- The test suite does not require a MySQL server; it covers configuration parsing, validation, driver registration, and mapping parsed config into `sqlx` connection options. Row decoding and real queries should be verified against a live database.

Full source layout, configuration rules, and API tables: [index.md](index.md)

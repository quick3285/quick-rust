# quick-db-api

Driver-agnostic database API shared by database driver crates such as `quick-db-mysql` and `quick-db-postgres`. It defines how SQL is built with named parameters, how values and rows are exchanged, and provides the concrete `Pool` / `Connection` / `Transaction` facade that application code uses. Behind the facade, drivers register themselves at startup and implement the backend traits; neither `sqlx` nor any other driver detail appears in application code.

There is no IO, no async runtime, and no third-party dependency; drivers bring their own connection layer (for example `sqlx`) and keep it private.

## Features

- Named placeholders (`:name`) compiled to `?` for MySQL and `$1` for PostgreSQL, leaving quoted text, comments, and `::` casts untouched.
- SQL fragments that pair text with parameters and can be appended to share filters between list and count queries.
- Dynamic `Value` type with conversions into Rust scalars, strings, bytes, and options.
- Concrete `Pool`, `Connection`, and `Transaction` facade types that implement `Executor` and return `OwnedRow`s readable by column name or index.
- Driver registry (`register_driver` / `registered_driver`) and backend traits (`Driver`, `PoolBackend`, `ConnectionBackend`, `TransactionBackend`).
- Shared `Error` and `ExecuteResult` types.

## Usage

```toml
[dependencies]
quick-db-api = { path = "quick-db-api" }
```

### Building SQL

```rust
use quick_db_api::{params, Dialect, Fragment};

fn main() -> Result<(), quick_db_api::Error> {
    let mut filter = Fragment::new("from news where 1 = 1");
    filter.push(" and is_publish = :is_publish", params! { is_publish: true });

    let mut list = Fragment::new("select id, title");
    list.append(&filter);
    list.push(" limit :limit offset :offset", params! { limit: 20, offset: 0 });

    let compiled = list.compile(Dialect::MySql)?;
    // sql:    select id, title from news where 1 = 1 and is_publish = ? limit ? offset ?
    // values: [Bool(true), Int(20), Int(0)]
    println!("{}", compiled.sql);

    let mut count = Fragment::new("select count(*)");
    count.append(&filter);
    let compiled = count.compile(Dialect::Postgres)?;
    // sql:    select count(*) from news where 1 = 1 and is_publish = $1
    println!("{}", compiled.sql);
    Ok(())
}
```

Rules worth knowing:

- Placeholders are `:name`; names start with a letter or `_` and continue with alphanumerics or `_`. The same name may appear several times and is bound repeatedly in occurrence order.
- Binding the same name again replaces the earlier value. A missing binding returns `Error::MissingParam`, and a binding not referenced by the SQL returns `Error::UnusedParam`.
- Strings, double-quoted regions, backtick identifiers, `--` / `#` (MySQL) / `/* ... */` comments, and PostgreSQL `::` casts are never treated as placeholders.
- `Fragment::push_sql` joins adjacent text with a single space when neither side has whitespace; `Fragment::push` adds SQL and parameters together; `Fragment::bind` adds only parameters.
- `Dialect::quote_identifier` quotes `.`-separated identifier segments (`` `name` `` for MySQL, `"name"` for PostgreSQL; `*` stays unquoted).

### Connecting and executing

A driver crate registers itself at startup (for example `quick_db_mysql::init()`); after that, application code only needs this crate:

```rust
use quick_db_api::{Error, Executor, Fragment, Pool, params};

async fn list_news(pool: &Pool) -> Result<Vec<(i64, String)>, Error> {
    let mut pool = pool.clone(); // cheap; each task gets its own clone
    let mut query = Fragment::new("select id, title from news where 1 = 1");
    query.push(" and is_publish = :is_publish", params! { is_publish: true });

    let rows = pool.fetch_all(&query).await?;
    rows.iter()
        .map(|row| Ok((row.get("id")?, row.get("title")?)))
        .collect()
}

async fn run() -> Result<(), Error> {
    let pool = Pool::connect("mysql", "main").await?;

    let mut connection = pool.acquire().await?;
    let mut transaction = connection.begin().await?;
    transaction.execute(&Fragment::new("delete from news where expired = 1")).await?;
    transaction.commit().await?;

    let mut pool_tx = pool.begin().await?;
    pool_tx.rollback().await?;
    Ok(())
}
```

- `Pool::connect(driver, name)` dispatches to the registered driver named `driver` (for example `"mysql"`); `name` is a driver-defined data source name. Unknown driver → `Error::DriverNotFound`.
- `Pool` is `Clone + Send + Sync`; `Connection` and `Transaction<'_>` are `Send`. All three implement `Executor` (`execute`, `fetch_all`, `fetch_one`, `fetch_optional`).
- `fetch_one` returns `Error::RowNotFound` for an empty result; `fetch_optional` returns `None`.
- A transaction that is dropped without `commit()` or `rollback()` is rolled back through the backend's drop hook.
- Rows returned by the facade are `OwnedRow`s; `get::<T>("name")` and `get_optional::<T>("name")` convert through `FromValue`. A missing column yields `Error::ColumnNotFound`, an incompatible value yields `Error::TypeMismatch { expected, actual }`. `bool` accepts `true`/`false` and integer `0`/`1`; integers accept signed or unsigned values within range; `Option<T>` maps SQL `Null` to `None`.

### Writing a driver

A driver crate implements `Driver` on a `'static` value and registers it from its startup function:

```rust
use quick_db_api::{
    BoxFuture, Dialect, Driver, Error, PoolBackend, register_driver,
};

struct MySqlDriver;

impl Driver for MySqlDriver {
    fn name(&self) -> &'static str {
        "mysql"
    }

    fn dialect(&self) -> Dialect {
        Dialect::MySql
    }

    fn connect<'a>(
        &'a self,
        name: &'a str,
    ) -> BoxFuture<'a, Result<Box<dyn PoolBackend>, Error>> {
        Box::pin(async move {
            // Read the `[mysql]` config domain from quick-base-env, build the
            // private sqlx pool, and wrap it in a `PoolBackend` implementation.
            let _ = name;
            Err(Error::backend(std::io::Error::other("example driver")))
        })
    }
}

static MY_SQL: MySqlDriver = MySqlDriver;

pub fn init() -> Result<(), Error> {
    register_driver(&MY_SQL)
}
```

The driver also implements the backend traits behind the facade:

- `PoolBackend: Send + Sync` — `dialect()`, `execute(&self, &Fragment)`, `fetch_all(&self, &Fragment)`, `acquire(&self)`, `begin(&self)`. Methods return `BoxFuture<'_, Result<_, Error>>`; the pool compiles each fragment with its own dialect and returns `OwnedRow`s.
- `ConnectionBackend: Send` — `dialect()`, `execute(&mut self, &Fragment)`, `fetch_all(&mut self, &Fragment)`, `begin(&mut self)`.
- `TransactionBackend: Send` — `dialect()`, `execute(&mut self, &Fragment)`, `fetch_all(&mut self, &Fragment)`, `commit(self: Box<Self>)`, `rollback(self: Box<Self>)`; dropping without commit/rollback must roll back.

Keep backend-specific types (such as `sqlx`) out of public signatures: convert driver failures with `Error::backend(...)`, build `OwnedRow::new(columns, values)` from decoded cells, and note that `register_driver` is process-wide and permanent — registering the same driver name twice returns `Error::DriverAlreadyRegistered` (use `registered_driver(name)` for idempotent startup).

## API summary

- `Dialect`: `MySql`, `Postgres`; `placeholder(index)`, `quote_identifier(identifier)`.
- `Value`: `Null`, `Bool`, `Int(i64)`, `Uint(u64)`, `Float(f64)`, `Text(String)`, `Bytes(Vec<u8>)`; `FromValue` for typed reads.
- `Params` / `params! { name: value }`.
- `Fragment`: `new`, `push_sql`, `push`, `bind`, `append`, `sql`, `params`, `is_empty`, `compile`, `compile_for`.
- `CompiledQuery { sql, values }`.
- `Row` / `Column`: `columns`, `value`, `index_of`, `value_by_name`, `get`, `get_at`, `get_optional`; `OwnedRow::new(columns, values)`.
- `Pool`: `connect(driver, name)`, `dialect`, `acquire`, `begin`; `Connection`: `dialect`, `begin`; `Transaction`: `dialect`, `commit`, `rollback`; all implement `Executor`.
- `Driver`: `name`, `dialect`, `connect`; `register_driver`, `registered_driver`; `BoxFuture`; `PoolBackend`, `ConnectionBackend`, `TransactionBackend`.
- `Database::{NAME, DIALECT}`, `Executor::{execute, fetch_all, fetch_one, fetch_optional}`, `ExecuteResult { affected_rows, last_insert_id }`.
- `Error`: `MissingParam`, `UnusedParam`, `ColumnNotFound`, `ColumnOutOfRange`, `TypeMismatch`, `RowNotFound`, `DriverNotFound`, `DriverAlreadyRegistered`, `Backend`.

Full source layout and API tables: [index.md](index.md)

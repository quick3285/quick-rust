# quick-db-api

Driver-agnostic database API shared by database driver crates such as `quick-db-mysql` and `quick-db-postgres`. It defines how SQL is built with bound and raw placeholders, how values and rows are exchanged, and provides the concrete `Pool` / `Connection` / `Transaction` facade that application code uses. Behind the facade, drivers register themselves at startup and implement the backend traits; neither `sqlx` nor any other driver detail appears in application code.

There is no IO and no async runtime. Struct mapping is built on `serde`: queries present each row as a map from column name to cell value, so application structs simply derive `serde::Deserialize` and use standard serde attributes (`rename`, `alias`, `default`, `with`, and so on). Drivers bring their own connection layer (for example `sqlx`) and keep it private.

## Features

- Placeholder syntax in SQL text:
  - `{name}` binds a named parameter, `{0}` / `{1}` index positional parameters (zero-based), and `{}` consumes the next unused positional argument.
  - `@{name}` / `@{0}` / `@{}` splice raw SQL text (column names, `order by` clauses, keywords) instead of binding a value; the argument must be text.
  - `{{` / `}}` produce literal braces, `@{{` a literal `@{`. Quoted strings, quoted identifiers, and comments are never scanned, and `?` stays plain SQL.
- Bound placeholders compile to `?` for MySQL and `$1`, `$2`, ... for PostgreSQL with values in occurrence order; raw placeholders are spliced as text.
- `args!` collects named bindings (`name = value`), positional arguments, and `fields!(struct)?` expansions; `fields!` serializes a `serde::Serialize` struct into named parameters.
- SQL can be written first and bound later: named placeholders allow forward references, and every mismatch (missing, unused, conflicting, non-text raw, anonymous/indexed mixing) is reported at compile time.
- Automatic struct mapping through serde: fields of a `serde::Deserialize` struct map to result columns by name (`#[serde(rename = "column")]`, `default`, `with`, and other serde attributes apply).
- SQL fragments that pair text with bindings and can be appended to share filters between list and count queries.
- Dynamic `Value` type with conversions into Rust scalars, strings, bytes, and options.
- Concrete `Pool`, `Connection`, and `Transaction` facade types that implement `Executor`: `query_raw` returns `OwnedRow`s readable by column name or index, and `query` / `query_one` map rows into `serde::Deserialize` types (an empty result yields an empty `Vec` / `None`, not an error).
- Errors split into three domains: `CompileError` (SQL and parameter binding), `DatabaseError` (drivers, connections, backend execution), and `MappingError` (row reading, conversion, serde mapping), all wrapped by `Error`.
- Driver registry (`register_driver` / `registered_driver` / `default_driver`) and backend traits (`Driver`, `PoolBackend`, `ConnectionBackend`, `TransactionBackend`).
- Default-driver and two-level pool selection: `Pool::connect()` uses the default driver (the first driver registered in the process) with its default scope (`scope = None`), `Pool::connect_with_scope(scope)` adds an optional scope on the default driver, `Pool::connect_driver(driver)` picks a driver by name with the default scope, and `Pool::connect_driver_with_scope(driver, scope)` combines both (`None` = default `[<driver>]`, `Some(scope)` = named `[<driver>.<scope>]`).

Configuration: this crate reads no configuration itself; each driver crate owns its section (`[mysql]`, `[postgres]`, ...). [`env.template.toml`](env.template.toml) documents the cross-driver conventions (section = driver, `[<driver>.<scope>]` = named scope, shared pool keys) with commented example values; copy the driver's own template for concrete keys.

## Usage

```toml
[dependencies]
quick-db-api = { path = "quick-db-api" }
serde = { version = "1", features = ["derive"] }
```

### Building SQL

```rust
use quick_db_api::{args, fields, Dialect, Fragment};
use serde::Serialize;

#[derive(Serialize)]
struct Filter {
    is_publish: bool,
}

fn main() -> Result<(), quick_db_api::Error> {
    let filter = Filter { is_publish: true };
    let mut filter_fragment = Fragment::new("from news where 1 = 1");
    filter_fragment.push(" and is_publish = {is_publish}", fields!(filter)?);

    let mut list = Fragment::new("select id, title");
    list.append(&filter_fragment);
    list.push(
        " order by @{} limit {} offset {}",
        args!["id desc", 20, 0],
    );

    let compiled = list.compile(Dialect::MySql)?;
    // sql:    select id, title from news where 1 = 1 and is_publish = ?
    //         order by id desc limit ? offset ?
    // values: [Bool(true), Int(20), Int(0)]
    println!("{}", compiled.sql);

    let mut count = Fragment::new("select count(*)");
    count.append(&filter_fragment);
    let compiled = count.compile(Dialect::Postgres)?;
    // sql:    select count(*) from news where 1 = 1 and is_publish = $1
    println!("{}", compiled.sql);
    Ok(())
}
```

Rules worth knowing:

- Bound placeholders: `{name}` (name starts with a letter or `_`, continues with alphanumerics or `_`), `{0}` / `{1}` (zero-based positional index), `{}` (next positional slot not yet claimed by another placeholder). The same name may appear several times and is bound repeatedly in occurrence order.
- Raw placeholders: `@{name}`, `@{0}`, `@{}` splice the referenced value as SQL text without quoting or escaping. The value must be `Value::Text` (`&str` / `String`); the caller is responsible for its safety (for example whitelisting sort columns). Raw placeholders never add a `?` / `$n` or a value.
- The same argument cannot be used both as a bound value and as raw SQL (`CompileError::ConflictingUse`). `{}` may not be mixed with `{N}` in one fragment, and `@{}` may not be mixed with `@{N}` (`CompileError::MixedPlaceholders`); anonymous and explicit placeholders of different roles can be mixed.
- Missing named parameter → `CompileError::MissingParam { name }`; missing positional argument → `CompileError::MissingArg { index }`; unused binding → `CompileError::UnusedParam { name }` / `CompileError::UnusedArg { index }`; non-text raw argument → `CompileError::RawNotText { target, actual }`.
- Binding the same named parameter again replaces the earlier value; positional arguments are appended in `bind` / `push` order.
- Quotes (`'...'`, `"..."`, backtick identifiers), comments (`--`, `#` in MySQL, `/* ... */`) are copied untouched, so braces inside them are never placeholders. `?`, `:name`, and `${name}` are ordinary SQL text.
- `Fragment::push_sql` joins adjacent text with a single space when neither side has whitespace; `Fragment::push` adds SQL and bindings together; `Fragment::bind` adds only bindings and may be called after all SQL text is written.
- `Dialect::quote_identifier` quotes `.`-separated identifier segments (`` `name` `` for MySQL, `"name"` for PostgreSQL; `*` stays unquoted).
- `args!` accepts `name = value` (named binding), `fields!(x)?` (struct expanded into named bindings), and any other expression (positional argument, in order). `fields!` serializes top-level scalar / `Option` / newtype fields; nested structs, sequences, maps, enums, and out-of-range integers fail with `CompileError::SerializeParams` and return `Result`, hence the `?`.

### Connecting and executing

A driver crate registers itself at startup (for example `quick_db_mysql::init()`); after that, application code only needs this crate. The first registered driver becomes the default driver, so `Pool::connect()` connects to it without naming it:

```rust
use quick_db_api::{Error, Executor, Fragment, Pool, args};
use serde::Deserialize;

#[derive(Deserialize)]
struct News {
    id: i64,
    title: String,
    #[serde(rename = "is_publish")]
    published: bool,
}

async fn list_news(pool: &Pool) -> Result<Vec<News>, Error> {
    let mut pool = pool.clone(); // cheap; each task gets its own clone
    let mut query = Fragment::new("select id, title, is_publish from news where 1 = 1");
    query.push(" and is_publish = {is_publish}", args![is_publish = true]);

    pool.query(&query).await // maps each row through serde
}

async fn run() -> Result<(), Error> {
    let pool = Pool::connect().await?;

    let mut connection = pool.acquire().await?;
    let mut transaction = connection.begin_transaction().await?;
    transaction.execute(&Fragment::new("delete from news where expired = 1")).await?;
    transaction.commit().await?;

    let mut pool_tx = pool.begin_transaction().await?;
    pool_tx.rollback().await?;
    Ok(())
}
```

- `Pool::connect()` connects through the default driver (the first driver registered in the process) with the default scope (`scope = None`); no driver registered yet → `DatabaseError::NoDriverRegistered`.
- `Pool::connect_with_scope(scope)` does the same with an optional driver-defined scope (`None` = default, `Some(scope)` = named scope).
- `Pool::connect_driver(driver)` dispatches to the registered driver named `driver` (for example `"mysql"`) with the default scope (`None`); unknown driver → `DatabaseError::DriverNotFound`. `Pool::connect_driver_with_scope(driver, scope)` accepts an optional scope.
- `Pool` is `Clone + Send + Sync`; `Connection` and `Transaction<'_>` are `Send`. All three implement `Executor`: `query_raw` returns `Vec<OwnedRow>`, `query_one_raw` returns `Option<OwnedRow>`, while `query::<T>` and `query_one::<T>` map rows into `T: serde::de::DeserializeOwned` types.
- A row is presented to serde as a map from column name to cell value: extra columns are ignored, a missing column yields `MappingError::ColumnNotFound`, and an incompatible cell yields `MappingError::TypeMismatch` (or `MappingError::Deserialize` for serde-level failures). Use `#[serde(rename = "column")]`, `#[serde(default)]`, or `#[serde(with = "...")]` for custom field names and formats (including date/time types such as `chrono`). This crate has no time zone logic: drivers decode date/time columns, and their time zone semantics are defined by each driver (for example `quick-db-mysql` runs connections in UTC and returns offset-less text).
- An empty result is not an error: `query` returns an empty `Vec`, `query_one` / `query_one_raw` return `None`.
- A transaction that is dropped without `commit()` or `rollback()` is rolled back through the backend's drop hook.
- Raw rows returned by the facade are `OwnedRow`s; `get::<T>("name")` and `get_optional::<T>("name")` convert through `FromValue`. A missing column yields `MappingError::ColumnNotFound`, an incompatible value yields `MappingError::TypeMismatch { expected, actual }`. `bool` accepts `true`/`false` and integer `0`/`1`; integers accept signed or unsigned values within range; `Option<T>` maps SQL `Null` to `None`.

### Error domains

`Error` wraps one of three independent domains so callers can branch on the domain first:

| Domain | Type | Produced when |
|---|---|---|
| SQL compile | `CompileError` | Scanning placeholders and validating bindings in `Fragment::compile` / `compile_for` (`MissingParam`, `UnusedParam`, `MissingArg`, `UnusedArg`, `RawNotText`, `ConflictingUse`, `MixedPlaceholders`, `SerializeParams`) |
| Database | `DatabaseError` | Driver lookup/registration (`NoDriverRegistered`, `DriverNotFound`, `DriverAlreadyRegistered`), connections, transactions, backend execution (`Backend { source }`, wrapping `sqlx` or driver errors) |
| Mapping | `MappingError` | Reading result rows (`ColumnNotFound`, `ColumnOutOfRange`, `TypeMismatch`) and serde deserialization (`Deserialize`) |

Methods that can only fail in one domain return that domain error directly (`Fragment::compile` → `CompileError`, `Row::get` → `MappingError`, `Pool::connect*` / `acquire` / `begin_transaction` and transaction `commit` / `rollback` → `DatabaseError`); `Executor` methods return the top-level `Error` because they combine all three. `Error::source()` and the inner types keep the underlying driver error, so no cause is lost.

### Writing a driver

A driver crate implements `Driver` on a `'static` value and registers it from its startup function:

```rust
use quick_db_api::{
    BoxFuture, DatabaseError, Dialect, Driver, PoolBackend, register_driver,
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
        scope: Option<&'a str>,
    ) -> BoxFuture<'a, Result<Box<dyn PoolBackend>, DatabaseError>> {
        Box::pin(async move {
            // Read the `[mysql]` config domain from quick-base-env, resolve
            // `scope` (`None` = default `[mysql]`, `Some(name)` = `[mysql.<name>]`),
            // build the private sqlx pool, and wrap it in a `PoolBackend`.
            let _ = scope;
            Err(DatabaseError::backend(std::io::Error::other("example driver")))
        })
    }
}

static MY_SQL: MySqlDriver = MySqlDriver;

pub fn init() -> Result<(), DatabaseError> {
    register_driver(&MY_SQL)
}
```

The driver also implements the backend traits behind the facade:

- `PoolBackend: Send + Sync` — `dialect()`, `execute(&self, &Fragment)`, `query_raw(&self, &Fragment)` return `BoxFuture<'_, Result<_, Error>>` (compile or database errors); `acquire(&self)`, `begin_transaction(&self)` return `BoxFuture<'_, Result<_, DatabaseError>>`. The pool compiles each fragment with its own dialect and returns `OwnedRow`s.
- `ConnectionBackend: Send` — `dialect()`, `execute(&mut self, &Fragment)`, `query_raw(&mut self, &Fragment)`, `begin_transaction(&mut self)`.
- `TransactionBackend: Send` — `dialect()`, `execute(&mut self, &Fragment)`, `query_raw(&mut self, &Fragment)`, `commit(self: Box<Self>)`, `rollback(self: Box<Self>)`; dropping without commit/rollback must roll back.

Keep backend-specific types (such as `sqlx`) out of public signatures: convert driver failures with `DatabaseError::backend(...)` (or `Error::backend(...)` inside `execute` / `query_raw`), build `OwnedRow::new(columns, values)` from decoded cells, and note that `register_driver` is process-wide and permanent — registering the same driver name twice returns `DatabaseError::DriverAlreadyRegistered` (use `registered_driver(name)` for idempotent startup). The first driver registered in the process becomes the default driver used by `Pool::connect()`.

## API summary

- `Dialect`: `MySql`, `Postgres`; `placeholder(index)`, `quote_identifier(identifier)`.
- `Value`: `Null`, `Bool`, `Int(i64)`, `Uint(u64)`, `Float(f64)`, `Text(String)`, `Bytes(Vec<u8>)`; `FromValue` for typed reads.
- `Bindings`: `new`, `is_empty`, `bind(name, value)`, `push(value)`, `merge(other)`, `get(name)`, `get_at(index)`, `from_serialize(&value)`.
- `args!`: collects `name = value`, positional expressions, and `fields!(x)?` items. `fields!(x)`: serializes a `serde::Serialize` struct into named bindings (`Result<Bindings, CompileError>`).
- Placeholders: `{name}`, `{0}`, `{}` bound; `@{name}`, `@{0}`, `@{}` raw SQL; escapes `{{`, `}}`, `@{{`.
- `Fragment`: `new`, `push_sql`, `push`, `bind`, `append`, `sql`, `bindings`, `is_empty`, `compile`, `compile_for`.
- `CompiledQuery { sql, values }`.
- `Row` / `Column`: `columns`, `value`, `index_of`, `value_by_name`, `get`, `get_at`, `get_optional`, `into_owned_row`; `OwnedRow::new(columns, values)`.
- Struct mapping: any `serde::de::DeserializeOwned` type (normally a struct with `#[derive(serde::Deserialize)]`) maps columns by field name. serde attributes `rename`, `alias`, `default`, `with`, and `deserialize_with` handle differing column names and custom formats; `query` and `query_one` use serde for every row.
- `Pool`: `connect()`, `connect_with_scope(scope)`, `connect_driver(driver)`, `connect_driver_with_scope(driver, scope)`, `dialect`, `acquire`, `begin_transaction`; `Connection`: `dialect`, `begin_transaction`; `Transaction`: `dialect`, `commit`, `rollback`; all implement `Executor`.
- `Driver`: `name`, `dialect`, `connect`; `register_driver`, `registered_driver`, `default_driver`; `BoxFuture`; `PoolBackend`, `ConnectionBackend`, `TransactionBackend`.
- `Database::{NAME, DIALECT}`, `Executor::{execute, query_raw, query, query_one_raw, query_one}`, `ExecuteResult { affected_rows, last_insert_id }`.
- Errors: `Error` wrapping `CompileError`, `DatabaseError`, `MappingError`; `PlaceholderKey { Named(name), Position(index) }`.

Full source layout and API tables: [index.md](index.md)

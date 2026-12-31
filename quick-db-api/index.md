# Module Index

Crate: `quick-db-api`  
Role: driver-agnostic database API shared by database drivers such as `quick-db-mysql` and `quick-db-postgres`: SQL fragments with named placeholders, dialect compilation, dynamic values, row reading, a concrete facade (`Pool` / `Connection` / `Transaction`) over registered drivers, the driver registry and backend traits, error and execution result types. No IO, no async runtime, no third-party dependencies.  
Dependencies: none (Rust standard library only).

## Source layout

| File | Responsibility |
| --- | --- |
| `src/lib.rs` | Crate entry, module declarations, root re-exports, overview docs |
| `src/dialect.rs` | `Dialect` (`MySql`, `Postgres`): placeholder formatting and identifier quoting |
| `src/value.rs` | `Value` enum, `From` conversions, `FromValue` trait and scalar implementations |
| `src/params.rs` | `Params` named binding set and the `params!` macro |
| `src/fragment.rs` | `Fragment`, `CompiledQuery`, SQL scanner and compiler |
| `src/row.rs` | `Column`, `Row` trait with typed getters, `OwnedRow` facade row |
| `src/result.rs` | `ExecuteResult` |
| `src/database.rs` | `Database` and `Executor` traits |
| `src/backend.rs` | `BoxFuture`, `PoolBackend`, `ConnectionBackend`, `TransactionBackend` driver traits |
| `src/registry.rs` | `Driver` trait, process-wide driver registry, `register_driver`, `registered_driver` |
| `src/pool.rs` | Facade types `Pool`, `Connection`, `Transaction<'a>` and their `Executor` impls |
| `src/error.rs` | `Error` definition |
| `src/test_support.rs` | Test helpers only (`cfg(test)`) |

## Compilation model

- Placeholders are written `:name` (`name` starts with a letter or `_`, continues with alphanumerics or `_`). `Fragment::compile(dialect)` replaces them with `?` (MySQL) or `$1`, `$2`, ... (PostgreSQL) and collects values in placeholder occurrence order.
- The scanner leaves quoted text and comments untouched: single-quoted strings (doubled quote and, for MySQL, backslash escapes), double-quoted regions, backtick-quoted identifiers, `--` line comments (MySQL requires whitespace after `--`), `#` line comments (MySQL only), and `/* ... */` block comments. `::` (PostgreSQL cast) is copied verbatim.
- A placeholder name that appears several times repeats its value at each occurrence. Rebinding the same parameter name replaces the previous value.
- `MissingParam { name }` is returned for a placeholder without a binding; `UnusedParam { name }` is returned for a binding never referenced by the SQL text.
- `Fragment::push_sql` inserts a single space between adjacent text when neither side supplies whitespace; `push(sql, params)` appends SQL and binds parameters; `bind(params)` binds without adding SQL; `append(&fragment)` appends another fragment's SQL and parameters (used to share a filter between list and count queries).
- `Dialect::quote_identifier` quotes each `.`-separated segment (`` ` `` for MySQL, `"` for PostgreSQL; quote characters doubled; `*` segments left unquoted).

## Row and value model

- `Value`: `Null`, `Bool`, `Int(i64)`, `Uint(u64)`, `Float(f64)`, `Text(String)`, `Bytes(Vec<u8>)`; `From` conversions exist for common scalars, `&str`, `String`, `&[u8]`, `Vec<u8>`, and `Option<T>`.
- `FromValue` converts `Value` into a concrete Rust type: integers accept signed/unsigned values within range, `bool` accepts booleans and `0`/`1` integers, `f32`/`f64` accept numeric values, `String` requires text, `Vec<u8>` requires bytes, `Option<T>` maps `Null` to `None`. Failures return `Error::TypeMismatch { expected, actual }`.
- `Row` trait: `columns` and `value(index)` are required; defaults provide `index_of`, `value_by_name`, `get::<T>(name)`, `get_at::<T>(index)`, and `get_optional::<T>(name)`.
- `OwnedRow` is the concrete row returned by the facade (`Pool`, `Connection`, `Transaction`). Drivers build it with `OwnedRow::new(columns, values)` from decoded `Value` cells.

## Driver contract

- `Database` is a marker trait with `NAME: &'static str` and `DIALECT: Dialect`; `Fragment::compile_for::<D>()` compiles for a driver's dialect.
- `Executor: Send` is the shared async execution trait. Implementors provide `type Row: Row` plus `execute` and `fetch_all` (`&mut self`, `&Fragment`, `Send` futures); `fetch_one` and `fetch_optional` have default bodies (`fetch_one` returns `Error::RowNotFound` for empty results). `Pool`, `Connection`, and `Transaction` implement it with `Row = OwnedRow`; pools are cheap to clone, give each task its own clone.
- **Facade**: `Pool` wraps `Arc<dyn PoolBackend>` (cloneable, `Send + Sync`); `Pool::connect(driver, name)` looks up a registered driver and asks it to open a pool; `dialect()`, `acquire() -> Connection`, `begin() -> Transaction<'_>`. `Connection` wraps `Box<dyn ConnectionBackend>`; `dialect()`, `begin() -> Transaction<'_>`. `Transaction<'a>` wraps `Box<dyn TransactionBackend + 'a>`; `dialect()`, `commit()`, `rollback()`. Dropping a transaction without finishing it relies on the backend's drop hook to roll back.
- **Registration**: a driver crate implements `Driver` (`name() -> &'static str`, `dialect() -> Dialect`, `connect(name) -> BoxFuture<Result<Box<dyn PoolBackend>, Error>>`) on a `'static` value and calls `register_driver` from its startup function (for example `quick_db_mysql::init()`). The registry is a process-wide `OnceLock<Mutex<Vec<&'static dyn Driver>>>`; registering a duplicate name returns `Error::DriverAlreadyRegistered`, connecting with an unknown name returns `Error::DriverNotFound`. `registered_driver(name)` returns the registered driver for idempotent startup checks.
- **Backend traits** (driver side, boxed futures because async trait methods are not dyn-compatible):
  - `PoolBackend: Send + Sync`: `dialect`, `execute`, `fetch_all`, `acquire`, `begin`. Query methods take `&self`; the pool compiles each `Fragment` with its own dialect.
  - `ConnectionBackend: Send`: `dialect`, `execute`, `fetch_all`, `begin` (takes `&mut self`).
  - `TransactionBackend: Send`: `dialect`, `execute`, `fetch_all`, `commit(self: Box<Self>)`, `rollback(self: Box<Self>)`. Dropping without commit/rollback must roll back.
  - `BoxFuture<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>` is the return type used by `Driver` and the backend traits.
- Drivers keep `sqlx` and other backend details private: convert failures with `Error::backend(...)`, decode rows into `OwnedRow`, and only mention this crate's types, `std`, and the driver itself in public signatures.

## Public API

### dialect

| Item | Purpose |
| --- | --- |
| `Dialect::MySql` / `Dialect::Postgres` | Supported SQL dialects |
| `Dialect::placeholder(index) -> String` | Placeholder text for a one-based value position |
| `Dialect::quote_identifier(identifier) -> String` | Quote a possibly qualified identifier with dialect escaping |

### value

| Item | Purpose |
| --- | --- |
| `Value` | Dynamic SQL value enum (`Null`, `Bool`, `Int`, `Uint`, `Float`, `Text`, `Bytes`) |
| `Value::is_null() -> bool` | Whether the value is `Null` |
| `Value::kind() -> &'static str` | Kind name used in mismatch errors |
| `FromValue::from_value(Value) -> Result<Self, Error>` | Typed conversion trait implemented for scalars, `String`, `Vec<u8>`, `Value`, `Option<T>` |
| `From<T> for Value` | Conversions from booleans, integers, floats, strings, bytes, and `Option<T>` |

### params

| Item | Purpose |
| --- | --- |
| `Params` | Named `name -> Value` bindings |
| `Params::new()` / `Default` | Empty parameter set |
| `Params::bind(name, value) -> Self` | Builder binding; same name replaces previous value |
| `Params::get(name) -> Option<&Value>` | Look up a binding |
| `Params::is_empty()` / `len()` | Binding count |
| `params! { name: value, ... }` | Macro building `Params`; supports empty `params! {}` |

### fragment

| Item | Purpose |
| --- | --- |
| `Fragment::new(sql) -> Fragment` / `From<&str>` / `From<String>` | Create a fragment from raw SQL |
| `Fragment::push_sql(sql) -> &mut Self` | Append SQL text with automatic single-space joining |
| `Fragment::push(sql, params) -> &mut Self` | Append SQL text and bind named parameters |
| `Fragment::bind(params) -> &mut Self` | Bind parameters for existing SQL text |
| `Fragment::append(&fragment) -> &mut Self` | Append another fragment's SQL and parameters |
| `Fragment::sql() -> &str` / `params() -> &Params` / `is_empty() -> bool` | Inspect the fragment |
| `Fragment::compile(dialect) -> Result<CompiledQuery, Error>` | Resolve placeholders and order values |
| `Fragment::compile_for::<D>() -> Result<CompiledQuery, Error>` | Compile using `D::DIALECT` |
| `CompiledQuery { sql, values }` | Compiled SQL text and positional values |

### row

| Item | Purpose |
| --- | --- |
| `Column { name }` / `Column::new(name)` | Column metadata |
| `Row::columns() -> &[Column]` | Column metadata in select order |
| `Row::value(index) -> Result<Value, Error>` | Cell access |
| `Row::index_of(name) -> Option<usize>` | Column index lookup |
| `Row::value_by_name(name) -> Result<Value, Error>` | Cell value by column name |
| `Row::get::<T>(name) -> Result<T, Error>` | Typed read by column name |
| `Row::get_at::<T>(index) -> Result<T, Error>` | Typed read by column index |
| `Row::get_optional::<T>(name) -> Result<Option<T>, Error>` | Typed read with `Null` mapped to `None` |
| `OwnedRow::new(columns, values)` | Concrete row returned by the facade |

### facade (pool)

| Item | Purpose |
| --- | --- |
| `Pool::connect(driver, name) -> Result<Pool, Error>` | Async; connect through a registered driver (`DriverNotFound` when missing) |
| `Pool::dialect() -> Dialect` | Pool dialect |
| `Pool::acquire() -> Result<Connection, Error>` | Async; dedicated connection |
| `Pool::begin() -> Result<Transaction<'_>, Error>` | Async; transaction borrowing the pool |
| `Executor for Pool` | `execute`, `fetch_all`, `fetch_one`, `fetch_optional` |
| `Connection::dialect()` / `Connection::begin()` | Connection dialect and transaction |
| `Executor for Connection` | Same execution methods |
| `Transaction::dialect()`, `Transaction::commit(self)`, `Transaction::rollback(self)` | Transaction inspection and completion |
| `Executor for Transaction<'_>` | Same execution methods |

### registry / backend

| Item | Purpose |
| --- | --- |
| `Driver::{name, dialect, connect}` | Trait implemented by driver crates |
| `register_driver(&'static dyn Driver) -> Result<(), Error>` | Process-wide registration; duplicate name fails |
| `registered_driver(name) -> Option<&'static dyn Driver>` | Look up a registered driver |
| `BoxFuture<'a, T>` | Boxed `Send` future alias for driver traits |
| `PoolBackend::{dialect, execute, fetch_all, acquire, begin}` | Pool implementation trait |
| `ConnectionBackend::{dialect, execute, fetch_all, begin}` | Connection implementation trait |
| `TransactionBackend::{dialect, execute, fetch_all, commit, rollback}` | Transaction implementation trait (drop rolls back) |

### database / result / error

| Item | Purpose |
| --- | --- |
| `Database::{NAME, DIALECT}` | Driver marker constants |
| `Executor::{execute, fetch_all, fetch_one, fetch_optional}` | Shared async execution methods over `&Fragment`; `type Row: Row`; `fetch_one` / `fetch_optional` default from `fetch_all` |
| `ExecuteResult { affected_rows, last_insert_id }` | Statement execution outcome |
| `Error` | `MissingParam`, `UnusedParam`, `ColumnNotFound`, `ColumnOutOfRange`, `TypeMismatch`, `RowNotFound`, `DriverNotFound { name }`, `DriverAlreadyRegistered { name }`, `Backend { source }`; implements `Display` and `std::error::Error` |
| `Error::backend(source)` | Wrap a driver error as `Error::Backend` |

# Module Index

Crate: `quick-db-api`  
Role: driver-agnostic database API shared by database drivers such as `quick-db-mysql` and `quick-db-postgres`: SQL fragments with bound and raw placeholders, dialect compilation, dynamic values, row reading, serde-based struct mapping, a concrete facade (`Pool` / `Connection` / `Transaction`) over registered drivers, the driver registry and backend traits, domain-separated error types, and execution result types. No IO, no async runtime.  
Dependencies: `serde` (row mapping and `fields!` serialization; derive available to tests/examples via the `derive` feature).

Configuration: none — `quick-db-api` never reads configuration; sections are owned by driver crates. [`env.template.toml`](env.template.toml) at the crate root documents the shared conventions (section = driver, `[<driver>.<scope>]` = named scope, shared pool keys) with commented example values; it is reference only.

## Source layout

| File | Responsibility |
| --- | --- |
| `src/lib.rs` | Crate entry, module declarations, root re-exports, overview docs |
| `src/dialect.rs` | `Dialect` (`MySql`, `Postgres`): placeholder formatting and identifier quoting |
| `src/value.rs` | `Value` enum, `From` conversions, `FromValue` trait and scalar implementations (mapping errors) |
| `src/bindings.rs` | `Bindings` (named + positional) and the `args!` macro |
| `src/fields.rs` | serde serializer turning a `Serialize` struct into named bindings and the `fields!` macro |
| `src/fragment.rs` | `Fragment`, `CompiledQuery`, placeholder scanner and compiler |
| `src/row.rs` | `Column`, `Row` trait with typed getters, `OwnedRow` facade row |
| `src/de.rs` | serde deserializers (`RowDeserializer`, `ValueDeserializer`) mapping rows into `serde::de::DeserializeOwned` types |
| `src/result.rs` | `ExecuteResult` |
| `src/database.rs` | `Database` and `Executor` traits |
| `src/backend.rs` | `BoxFuture`, `PoolBackend`, `ConnectionBackend`, `TransactionBackend` driver traits |
| `src/registry.rs` | `Driver` trait, process-wide driver registry, `register_driver`, `registered_driver`, `default_driver` (first registered) |
| `src/pool.rs` | Facade types `Pool`, `Connection`, `Transaction<'a>` and their `Executor` impls |
| `src/error.rs` | `Error` and the `CompileError`, `DatabaseError`, `MappingError` domains plus `PlaceholderKey` |
| `src/test_support.rs` | Test helpers only (`cfg(test)`) |

## Placeholder and binding model

- Placeholder forms:
  - `{name}` named bound value; `{0}`, `{1}`, ... zero-based indexed bound value; `{}` anonymous bound value.
  - `@{name}`, `@{0}`, `@{}` raw SQL text spliced into the statement; the referenced value must be `Value::Text`.
- Escapes: `{{` → `{`, `}}` → `}`, `@{{` → `@{`. A `{...}` or `@{...}` body that is empty, all ASCII digits (in `usize` range), or a valid identifier (letter/`_` start, alphanumerics/`_` continue) is a placeholder; any other body (for example `{fn now()}` or `{a b}`) is copied verbatim.
- The scanner leaves quoted text and comments untouched: single-quoted strings (doubled quote and, for MySQL, backslash escapes), double-quoted regions, backtick-quoted identifiers, `--` line comments (MySQL requires whitespace after `--`), `#` line comments (MySQL only), and `/* ... */` block comments. `?`, `:name`, `${name}`, and PostgreSQL `::` casts are ordinary text.
- `Fragment::compile(dialect)` emits `?` (MySQL) or `$1`, `$2`, ... (PostgreSQL) for bound placeholders in occurrence order and appends the referenced value to `values`; raw placeholders output their text directly and append nothing.
- Anonymous placeholders take the lowest positional index not yet claimed by any placeholder, in occurrence order; explicit indexes are zero-based. `{}` may not be mixed with `{N}` and `@{}` may not be mixed with `@{N}` in one fragment.
- Same named/indexed argument repeated: allowed when used in the same role (value is emitted again for each bound occurrence); using one argument both as bound value and as raw SQL returns `ConflictingUse`.
- Validation at compile time: `MissingParam { name }`, `UnusedParam { name }`, `MissingArg { index }`, `UnusedArg { index }`, `RawNotText { target, actual }`, `ConflictingUse { target }`, `MixedPlaceholders { raw }`.
- Rebinding the same named parameter replaces the earlier value; positional arguments are appended across `bind` calls. Named placeholders may be referenced before their binding is added.
- `Fragment::push_sql` inserts a single space between adjacent text when neither side supplies whitespace; `push(sql, bindings)` appends SQL and bindings; `bind(bindings)` merges bindings without adding SQL (named replace, positional append); `append(&fragment)` appends another fragment's SQL and bindings (used to share a filter between list and count queries).
- `Dialect::quote_identifier` quotes each `.`-separated segment (`` ` `` for MySQL, `"` for PostgreSQL; quote characters doubled; `*` segments left unquoted).

## Binding builders

- `Bindings`: `named: Vec<(String, Value)>` (insertion order, unique names) plus `positional: Vec<Value>`. Methods: `new`, `is_empty`, `bind(name, value)`, `push(value)`, `merge(other)`, `get(name)`, `get_at(index)`, `from_serialize(&value)`.
- `args!` (TT muncher macro) accepts: `name = value` → named binding; `fields!(x)?` → merges named bindings produced by serde serialization; any other expression → positional argument appended in order. Empty `args![]` is a no-op.
- `fields!(x)` expands to `Bindings::from_serialize(&x) -> Result<Bindings, CompileError>`. It serializes a `Serialize` struct via `FieldsSerializer`/`StructSerializer`: each field key (after serde `rename`, `skip_serializing_if`, etc.) becomes a named binding; field values accept bool, integers, floats, `char`, `str`/`String`, bytes, `Option`, unit, and newtype wrappers; nested structs, sequences, maps, enums, and out-of-range `i128`/`u128` fail with `CompileError::SerializeParams { message }` (nested field failures are prefixed with ``field `name` ``).

## Row and value model

- `Value`: `Null`, `Bool`, `Int(i64)`, `Uint(u64)`, `Float(f64)`, `Text(String)`, `Bytes(Vec<u8>)`; `From` conversions exist for common scalars, `&str`, `String`, `&[u8]`, `Vec<u8>`, and `Option<T>`.
- `FromValue` converts `Value` into a concrete Rust type: integers accept signed/unsigned values within range, `bool` accepts booleans and `0`/`1` integers, `f32`/`f64` accept numeric values, `String` requires text, `Vec<u8>` requires bytes, `Option<T>` maps `Null` to `None`. Failures return `MappingError::TypeMismatch { expected, actual }`.
- `Row` trait: `columns`, `value(index)`, and `into_owned_row(self)` are required/defaulted; defaults provide `index_of`, `value_by_name`, `get::<T>(name)`, `get_at::<T>(index)`, and `get_optional::<T>(name)`. All row errors are `MappingError`.
- `OwnedRow` is the concrete row returned by raw facade queries (`query_raw`, `query_one_raw`). Drivers build it with `OwnedRow::new(columns, values)` from decoded `Value` cells.
- Struct mapping uses serde (`src/de.rs`): the row is fed to `T::deserialize` as a map from column name to `Value::Text` key and cell value, so `T` is any `serde::de::DeserializeOwned` type (typically `#[derive(serde::Deserialize)]`). serde attributes `rename`, `alias`, `default`, `with`, and `deserialize_with` apply. Extra columns are ignored, a field with no matching column returns `MappingError::ColumnNotFound` (via `serde::de::Error::missing_field`) unless it has a serde default, and an incompatible cell returns `MappingError::TypeMismatch { expected, actual }` for primitive/string/bytes fields or `MappingError::Deserialize { message }` for serde-level failures. Cell conversion: `bool` accepts bool and integer `0`/`1`; integers accept signed/unsigned within range; floats accept numeric values; `String` requires `Text`; `Vec<u8>` accepts `Bytes` (through sequence access); unit enums map from `Text` variant names; `Option<T>` maps `Null` to `None`. The `Executor` methods `query` and `query_one` call serde for every row.

## Error domains

- `Error` wraps exactly one domain: `Compile(CompileError)`, `Database(DatabaseError)`, `Mapping(MappingError)`; implements `Display` with domain prefix, `std::error::Error` with `source()`, and `From` for each domain error. `Error::backend(source)` builds `Database(DatabaseError::Backend { source })`.
- `CompileError`: `MissingParam { name }`, `UnusedParam { name }`, `MissingArg { index }`, `UnusedArg { index }`, `RawNotText { target, actual }`, `ConflictingUse { target }`, `MixedPlaceholders { raw }`, `SerializeParams { message }`; `Clone + PartialEq + Eq`. `PlaceholderKey` is `Named(String)` or `Position(usize)`.
- `DatabaseError`: `NoDriverRegistered`, `DriverNotFound { name }`, `DriverAlreadyRegistered { name }`, `Backend { source: Box<dyn Error + Send + Sync> }`; `DatabaseError::backend(...)` wraps a driver error and `source()` returns it. Empty query results are not errors.
- `MappingError`: `ColumnNotFound { name }`, `ColumnOutOfRange { index, count }`, `TypeMismatch { expected, actual }`, `Deserialize { message }`; implements `serde::de::Error`; `Clone + PartialEq + Eq`.
- Return types by operation: `Fragment::compile` → `CompileError`; `Row` getters / `FromValue` → `MappingError`; `Pool::{connect, connect_with_scope, connect_driver, connect_driver_with_scope, acquire, begin_transaction}`, `Connection::begin_transaction`, `Transaction::{commit, rollback}`, `register_driver`, `Driver::connect`, and backend `acquire` / `begin_transaction` / `commit` / `rollback` → `DatabaseError`; `Executor` methods and backend `execute` / `query_raw` → `Error` (they combine compile + database, and mapping for `query` / `query_one`).

## Driver contract

- `Database` is a marker trait with `NAME: &'static str` and `DIALECT: Dialect`; `Fragment::compile_for::<D>()` compiles for a driver's dialect.
- `Executor: Send` is the shared async execution trait. Implementors provide `type Row: Row` plus `execute` and `query_raw` (`&mut self`, `&Fragment`, `Send` futures returning `Result<_, Error>`). Default methods build on `query_raw`: `query_one_raw` (first raw row or `None` when empty), `query` (map every row through serde; `T: DeserializeOwned`; empty result → empty `Vec`), and `query_one` (map the first row or `None` when empty). `Pool`, `Connection`, and `Transaction` implement it with `Row = OwnedRow`; pools are cheap to clone, give each task its own clone.
- **Facade**: `Pool` wraps `Arc<dyn PoolBackend>` (cloneable, `Send + Sync`); `Pool::connect()` opens a pool on the default driver (the first driver registered in the process) with the default scope (`None`) and returns `DatabaseError::NoDriverRegistered` when no driver is registered; `Pool::connect_with_scope(scope: Option<&str>)` does the same with a scope; `Pool::connect_driver(driver)` finds a registered driver by name with the default scope; `Pool::connect_driver_with_scope(driver, scope: Option<&str>) -> Result<Pool, DatabaseError>` looks up a registered driver and asks it to open a pool for `scope` (`None` = default scope, `Some(scope)` = named scope), returning `DriverNotFound` for an unknown driver; `dialect()`, `acquire() -> Result<Connection, DatabaseError>`, `begin_transaction() -> Result<Transaction<'_>, DatabaseError>`. `Connection` wraps `Box<dyn ConnectionBackend>`; `dialect()`, `begin_transaction() -> Result<Transaction<'_>, DatabaseError>`. `Transaction<'a>` wraps `Box<dyn TransactionBackend + 'a>`; `dialect()`, `commit()`, `rollback()`. Dropping a transaction without finishing it relies on the backend's drop hook to roll back.
- **Registration**: a driver crate implements `Driver` (`name() -> &'static str`, `dialect() -> Dialect`, `connect(scope: Option<&str>) -> BoxFuture<Result<Box<dyn PoolBackend>, DatabaseError>>`) on a `'static` value and calls `register_driver` (`-> Result<(), DatabaseError>`) from its startup function (for example `quick_db_mysql::init()`). The registry is a process-wide `OnceLock<Mutex<Vec<&'static dyn Driver>>>`; the first registered driver is the default driver used by `Pool::connect`; registering a duplicate name returns `DatabaseError::DriverAlreadyRegistered`, connecting with an unknown name returns `DatabaseError::DriverNotFound`. `registered_driver(name)` returns the driver registered under a name for idempotent startup checks, and `default_driver()` returns the first registered driver.
- **Backend traits** (driver side, boxed futures because async trait methods are not dyn-compatible):
  - `PoolBackend: Send + Sync`: `dialect`, `execute`, `query_raw`, `acquire`, `begin_transaction`. Query methods take `&self` and return `Result<_, Error>`; `acquire` / `begin_transaction` return `Result<_, DatabaseError>`; the pool compiles each `Fragment` with its own dialect.
  - `ConnectionBackend: Send`: `dialect`, `execute`, `query_raw`, `begin_transaction` (takes `&mut self`; `begin_transaction` returns `DatabaseError`).
  - `TransactionBackend: Send`: `dialect`, `execute`, `query_raw`, `commit(self: Box<Self>)`, `rollback(self: Box<Self>)`; commit/rollback return `DatabaseError`. Dropping without commit/rollback must roll back.
  - `BoxFuture<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>` is the return type used by `Driver` and the backend traits.
- Drivers keep `sqlx` and other backend details private: convert failures with `DatabaseError::backend(...)` / `Error::backend(...)`, decode rows into `OwnedRow`, and only mention this crate's types, `std`, and the driver itself in public signatures.

## Public API

### dialect

| Item | Purpose |
| --- | --- |
| `Dialect::MySql` / `Dialect::Postgres` | Supported SQL dialects |
| `Dialect::placeholder(index) -> String` | Placeholder text for a one-based bound value position |
| `Dialect::quote_identifier(identifier) -> String` | Quote a possibly qualified identifier with dialect escaping |

### value

| Item | Purpose |
| --- | --- |
| `Value` | Dynamic SQL value enum (`Null`, `Bool`, `Int`, `Uint`, `Float`, `Text`, `Bytes`) |
| `Value::is_null() -> bool` | Whether the value is `Null` |
| `Value::kind() -> &'static str` | Kind name used in mismatch errors |
| `FromValue::from_value(Value) -> Result<Self, MappingError>` | Typed conversion trait implemented for scalars, `String`, `Vec<u8>`, `Value`, `Option<T>` |
| `From<T> for Value` | Conversions from booleans, integers, floats, strings, bytes, and `Option<T>` |

### bindings / fields

| Item | Purpose |
| --- | --- |
| `Bindings` | Named and positional parameter collection |
| `Bindings::new()` / `Default` / `is_empty()` / `get(name)` / `get_at(index)` | Inspection helpers |
| `Bindings::bind(name, value) -> Self` | Add/replace a named binding |
| `Bindings::push(value) -> Self` | Append a positional argument |
| `Bindings::merge(other) -> Self` | Merge (named replace, positional append) |
| `Bindings::from_serialize(&value) -> Result<Bindings, CompileError>` | Serialize a `serde::Serialize` value into named bindings |
| `args![]` / `args![name = value, ..., expr, ..., fields!(x)?]` | Collect bindings into `Bindings` |
| `fields!(x)` | Serialize a struct into named bindings; returns `Result<Bindings, CompileError>` |

### fragment

| Item | Purpose |
| --- | --- |
| `Fragment::new(sql) -> Fragment` / `From<&str>` / `From<String>` | Create a fragment from raw SQL |
| `Fragment::push_sql(sql) -> &mut Self` | Append SQL text with automatic single-space joining |
| `Fragment::push(sql, bindings) -> &mut Self` | Append SQL text and merge bindings |
| `Fragment::bind(bindings) -> &mut Self` | Merge bindings without adding SQL (callable after all SQL is written) |
| `Fragment::append(&fragment) -> &mut Self` | Append another fragment's SQL and bindings |
| `Fragment::sql() -> &str` / `bindings() -> &Bindings` / `is_empty() -> bool` | Inspect the fragment |
| `Fragment::compile(dialect) -> Result<CompiledQuery, CompileError>` | Resolve placeholders, validate bindings, order values, splice raw SQL |
| `Fragment::compile_for::<D>() -> Result<CompiledQuery, CompileError>` | Compile using `D::DIALECT` |
| `CompiledQuery { sql, values }` | Compiled SQL text and positional values |

### row

| Item | Purpose |
| --- | --- |
| `Column { name }` / `Column::new(name)` | Column metadata |
| `Row::columns() -> &[Column]` | Column metadata in select order |
| `Row::value(index) -> Result<Value, MappingError>` | Cell access |
| `Row::index_of(name) -> Option<usize>` | Column index lookup |
| `Row::value_by_name(name) -> Result<Value, MappingError>` | Cell value by column name |
| `Row::get::<T>(name) -> Result<T, MappingError>` | Typed read by column name |
| `Row::get_at::<T>(index) -> Result<T, MappingError>` | Typed read by column index |
| `Row::get_optional::<T>(name) -> Result<Option<T>, MappingError>` | Typed read with `Null` mapped to `None` |
| `Row::into_owned_row(self) -> Result<OwnedRow, MappingError>` | Consume the row, moving cells when already owned (used by serde mapping) |
| `OwnedRow::new(columns, values)` | Concrete row returned by raw facade queries |

### facade (pool)

| Item | Purpose |
| --- | --- |
| `Pool::connect() -> Result<Pool, DatabaseError>` | Async; connect via the default driver (first registered) using the default scope (`scope = None`); `NoDriverRegistered` when the registry is empty |
| `Pool::connect_with_scope(scope: Option<&str>) -> Result<Pool, DatabaseError>` | Async; default driver with an optional scope (`None` = default `[<driver>]`, `Some(scope)` = `[<driver>.<scope>]`) |
| `Pool::connect_driver(driver: &str) -> Result<Pool, DatabaseError>` | Async; connect through a registered driver by name using the default scope (`None`); `DriverNotFound` when missing |
| `Pool::connect_driver_with_scope(driver: &str, scope: Option<&str>) -> Result<Pool, DatabaseError>` | Async; registered driver by name with an optional scope |
| `Pool::dialect() -> Dialect` | Pool dialect |
| `Pool::acquire() -> Result<Connection, DatabaseError>` | Async; dedicated connection |
| `Pool::begin_transaction() -> Result<Transaction<'_>, DatabaseError>` | Async; transaction borrowing the pool |
| `Executor for Pool` | `execute`, `query_raw`; default `query`, `query_one_raw`, `query_one` |
| `Connection::dialect()` / `Connection::begin_transaction()` | Connection dialect and transaction (`begin_transaction` returns `DatabaseError`) |
| `Transaction::dialect()`, `Transaction::commit(self)`, `Transaction::rollback(self)` | Transaction inspection and completion (`DatabaseError`) |
| `Executor for Transaction<'_>` | Same execution methods |

### registry / backend

| Item | Purpose |
| --- | --- |
| `Driver::{name, dialect, connect}` | Trait implemented by driver crates (`connect(scope: Option<&str>)` returns `DatabaseError`) |
| `register_driver(&'static dyn Driver) -> Result<(), DatabaseError>` | Process-wide registration; first driver becomes the default; duplicate name fails |
| `registered_driver(name) -> Option<&'static dyn Driver>` | Look up a registered driver by name |
| `default_driver() -> Option<&'static dyn Driver>` | The first driver registered in the process (used by `Pool::connect`) |
| `BoxFuture<'a, T>` | Boxed `Send` future alias for driver traits |
| `PoolBackend::{dialect, execute, query_raw, acquire, begin_transaction}` | Pool implementation trait (`execute`/`query_raw` → `Error`, `acquire`/`begin_transaction` → `DatabaseError`) |
| `ConnectionBackend::{dialect, execute, query_raw, begin_transaction}` | Connection implementation trait (`begin_transaction` → `DatabaseError`) |
| `TransactionBackend::{dialect, execute, query_raw, commit, rollback}` | Transaction implementation trait (commit/rollback → `DatabaseError`; drop rolls back) |

### database / result / error

| Item | Purpose |
| --- | --- |
| `Database::{NAME, DIALECT}` | Driver marker constants |
| `Executor::{execute, query_raw, query, query_one_raw, query_one}` | Shared async execution methods over `&Fragment` returning `Result<_, Error>`; `type Row: Row`; only `execute` and `query_raw` are required; `query` / `query_one` map raw rows into `serde::de::DeserializeOwned` types; empty results give an empty `Vec` / `None` |
| `ExecuteResult { affected_rows, last_insert_id }` | Statement execution outcome |
| `Error` | `Compile(CompileError)`, `Database(DatabaseError)`, `Mapping(MappingError)`; `Display` includes the domain; `source()` exposes the inner domain error; `Error::backend(source)` wraps a driver error |
| `CompileError` | `MissingParam`, `UnusedParam`, `MissingArg`, `UnusedArg`, `RawNotText`, `ConflictingUse`, `MixedPlaceholders { raw }`, `SerializeParams` |
| `DatabaseError` | `NoDriverRegistered`, `DriverNotFound`, `DriverAlreadyRegistered`, `Backend { source }`; `DatabaseError::backend(source)` |
| `MappingError` | `ColumnNotFound`, `ColumnOutOfRange`, `TypeMismatch`, `Deserialize { message }`; implements `serde::de::Error` |
| `PlaceholderKey` | `Named(String)` or `Position(usize)` target used in compile errors |

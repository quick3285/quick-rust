//! Shared, driver-agnostic database API with a concrete facade.
//!
//! This crate is the contract implemented by database drivers such as
//! `quick-db-mysql` and `quick-db-postgres`. It has no IO and no async runtime.
//! SQL text is written with named and positional placeholders:
//!
//! | Form | Meaning |
//! |---|---|
//! | `{name}` | named bound value |
//! | `{0}`, `{1}`, ... | positional bound value at the zero-based index |
//! | `{}` | anonymous bound value, consuming the next positional argument |
//! | `@{name}`, `@{0}`, `@{}` | raw SQL text spliced into the statement |
//!
//! `{{` / `}}` produce literal braces and `@{{` a literal `@{`; quoted strings,
//! quoted identifiers, and SQL comments are not scanned, and `?` is ordinary
//! SQL text. [`Fragment::compile`] turns bound placeholders into `?` (MySQL)
//! or `$1`, `$2`, ... (PostgreSQL) with values in placeholder order, and
//! splices raw placeholders as text.
//!
//! Parameters are collected with [`args!`] (`name = value`, positional
//! expressions) and [`fields!`] (a `serde::Serialize` struct expanded into
//! named parameters). SQL can be written first and bound later with
//! [`Fragment::bind`]; missing, unused, conflicting, or non-text raw
//! placeholders are reported when the fragment is compiled.
//!
//! Application code talks to [`Pool`], [`Connection`], and [`Transaction`]
//! directly; all three implement [`Executor`]. Queries return either raw
//! [`OwnedRow`] values through [`Executor::query_raw`] / [`Executor::query_one_raw`],
//! or concrete types through [`Executor::query`] / [`Executor::query_one`].
//! Empty results are not errors: `query` returns an empty `Vec` and the
//! `query_one` methods return `None`.
//! Struct mapping uses serde: a row is presented to serde as a map from column
//! name to cell value, so any `serde::Deserialize` type works and serde
//! attributes such as `rename`, `default`, and `with` control the mapping.
//! Raw rows are read through the [`Row`] trait into [`Value`] and converted to
//! concrete Rust types with [`FromValue`].
//!
//! Errors are split into three domains wrapped by [`Error`]:
//! [`CompileError`] (SQL and parameter binding, before the database is
//! touched), [`DatabaseError`] (driver registration, connections, backend
//! execution), and [`MappingError`] (row column
//! lookup, value conversion, serde deserialization).
//!
//! Drivers stay hidden behind the facade: a driver crate implements [`Driver`]
//! plus the backend traits ([`PoolBackend`], [`ConnectionBackend`],
//! [`TransactionBackend`]) and calls [`register_driver`] from its startup
//! function (for example `quick_db_mysql::init()`). After that,
//! [`Pool::connect`] connects through the default driver (the first driver
//! registered in the process) using the default scope (`None`), while
//! [`Pool::connect_driver`] selects a driver by name (for example `"mysql"`).
//! [`Pool::connect_with_scope`] and [`Pool::connect_driver_with_scope`] accept
//! an optional second-level scope (`None` = default `[<driver>]`,
//! `Some(scope)` = `[<driver>.<scope>]`).
//!
//! # Example
//!
//! ```
//! use quick_db_api::{Dialect, Fragment, Value, args, fields};
//! use serde::Serialize;
//!
//! #[derive(Serialize)]
//! struct Filter {
//!     is_publish: bool,
//! }
//!
//! let filter = Filter { is_publish: true };
//! let mut query = Fragment::new("select id, title from news where 1 = 1");
//! query.bind(fields!(filter).map_err(|error| error.to_string())?);
//! query.push_sql(" and is_publish = {is_publish} order by @{0} limit {1}");
//! query.bind(args!["id desc", 20]);
//!
//! let compiled = query.compile(Dialect::MySql).map_err(|error| error.to_string())?;
//! if compiled.sql
//!     != "select id, title from news where 1 = 1 and is_publish = ? order by id desc limit ?"
//! {
//!     return Err(compiled.sql);
//! }
//! if compiled.values != vec![Value::Bool(true), Value::Int(20)] {
//!     return Err(format!("unexpected values: {:?}", compiled.values));
//! }
//! Ok::<(), String>(())
//! ```

#![forbid(unsafe_code)]
#![deny(missing_docs)]

mod backend;
mod bindings;
mod database;
mod de;
mod dialect;
mod error;
mod fields;
mod fragment;
mod pool;
mod registry;
mod result;
mod row;
mod value;

#[cfg(test)]
mod test_support;

pub use backend::{BoxFuture, ConnectionBackend, PoolBackend, TransactionBackend};
pub use bindings::Bindings;
pub use database::{Database, Executor};
pub use dialect::Dialect;
pub use error::{CompileError, DatabaseError, Error, MappingError, PlaceholderKey};
pub use fragment::{CompiledQuery, Fragment};
pub use pool::{Connection, Pool, Transaction};
pub use registry::{Driver, default_driver, register_driver, registered_driver};
pub use result::ExecuteResult;
pub use row::{Column, OwnedRow, Row};
pub use value::{FromValue, Value};

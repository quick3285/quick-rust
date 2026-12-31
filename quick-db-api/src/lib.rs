//! Shared, driver-agnostic database API with a concrete facade.
//!
//! This crate is the contract implemented by database drivers such as
//! `quick-db-mysql` and `quick-db-postgres`. It has no IO and no third-party
//! dependencies. SQL text is authored with named placeholders (`:name`), paired
//! with typed parameters through [`params!`], and compiled into
//! dialect-specific placeholders (`?` for MySQL, `$1` for PostgreSQL) by
//! [`Fragment::compile`].
//!
//! Application code talks to [`Pool`], [`Connection`], and [`Transaction`]
//! directly; all three implement [`Executor`] and return [`OwnedRow`] values
//! that are read through the [`Row`] trait into [`Value`] and converted to
//! concrete Rust types with [`FromValue`]. Drivers stay hidden behind the
//! facade: a driver crate implements [`Driver`] plus the backend traits
//! ([`PoolBackend`], [`ConnectionBackend`], [`TransactionBackend`]) and calls
//! [`register_driver`] from its startup function (for example
//! `quick_db_mysql::init()`). After that, [`Pool::connect`] dispatches by driver
//! name.
//!
//! # Example
//!
//! ```
//! use quick_db_api::{params, Dialect, Fragment, Value};
//!
//! let mut query = Fragment::new("select id, title from news where 1 = 1");
//! query.push(" and is_publish = :is_publish", params! { is_publish: true });
//! query.push(" limit :limit", params! { limit: 20 });
//!
//! let compiled = query.compile(Dialect::MySql).map_err(|error| error.to_string())?;
//! if compiled.sql != "select id, title from news where 1 = 1 and is_publish = ? limit ?" {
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
mod database;
mod dialect;
mod error;
mod fragment;
mod params;
mod pool;
mod registry;
mod result;
mod row;
mod value;

#[cfg(test)]
mod test_support;

pub use backend::{BoxFuture, ConnectionBackend, PoolBackend, TransactionBackend};
pub use database::{Database, Executor};
pub use dialect::Dialect;
pub use error::Error;
pub use fragment::{CompiledQuery, Fragment};
pub use params::Params;
pub use pool::{Connection, Pool, Transaction};
pub use registry::{Driver, register_driver, registered_driver};
pub use result::ExecuteResult;
pub use row::{Column, OwnedRow, Row};
pub use value::{FromValue, Value};

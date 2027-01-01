//! PostgreSQL database driver for [`quick_db_api`].
//!
//! [`init`] reads the `[postgres]` section of `quick-base-env`, validates it,
//! and registers a [`Driver`](quick_db_api::Driver) named `"postgres"` with
//! `quick-db-api`. Application code keeps using the driver-agnostic facade:
//!
//! ```no_run
//! async fn run() -> Result<(), Box<dyn std::error::Error>> {
//!     quick_base_env::init(None)?;
//!     quick_db_postgres::init()?;
//!
//!     let pool = quick_db_api::Pool::connect().await?;
//!     let mut connection = pool.acquire().await?;
//!     let mut transaction = connection.begin_transaction().await?;
//!     transaction.commit().await?;
//!     Ok(())
//! }
//! ```
//!
//! `sqlx` is used internally and is not part of the public API. Rows are
//! decoded into `quick_db_api::Value` as follows:
//!
//! - `BOOL` → `Bool`
//! - `INT2`, `INT4`, `INT8` → `Int`; `OID` → `Uint`
//! - `FLOAT4`, `FLOAT8` → `Float`; `NUMERIC` → `Float` (converted through
//!   `BigDecimal` text, so precision beyond `f64` is lost)
//! - `TEXT`, `VARCHAR`, `BPCHAR`, `NAME`, `UNKNOWN`, `CITEXT`, `XML`,
//!   `JSONPATH` → `Text`; `JSON` / `JSONB` → `Text` (compact JSON text);
//!   `UUID` → `Text` (canonical hyphenated form)
//! - `BYTEA` → `Bytes`
//! - `DATE` → `Text` (`YYYY-MM-DD`), `TIME` → `Text` (`HH:MM:SS[.ffffff]`),
//!   `TIMETZ` → `Text` (`HH:MM:SS[.ffffff]+HH:MM`), `TIMESTAMP` → `Text`
//!   (`YYYY-MM-DD HH:MM:SS[.ffffff]`, no offset), `TIMESTAMPTZ` → `Text`
//!   (`YYYY-MM-DD HH:MM:SS[.ffffff]+00:00`, UTC)
//! - SQL `NULL` → `Null`
//!
//! Every connection runs with the session `TimeZone` set to `UTC`
//! (`-c TimeZone=UTC`); there is no time zone configuration key. `TIMESTAMPTZ`
//! values decode as `chrono::DateTime<Utc>` and always format as UTC, while
//! `TIMESTAMP` values are literals that carry no offset.
//!
//! The `[postgres]` section is the default scope (`scope = None`, selected with
//! `Pool::connect()` or `Pool::connect_driver("postgres")` once `"postgres"` is
//! the default driver); a `[postgres.<scope>]` sub-table defines a named scope
//! whose fields override the ones inherited from `[postgres]`, selected with
//! `Pool::connect_with_scope(Some("<scope>"))` or
//! `Pool::connect_driver_with_scope("postgres", Some("<scope>"))`.

#![forbid(unsafe_code)]
#![deny(missing_docs)]

mod backend;
mod config;
mod decode;
mod driver;
mod error;
mod global;

#[cfg(test)]
mod test_support;

pub use driver::Postgres;
pub use error::PostgresError;
pub use global::{global, init};

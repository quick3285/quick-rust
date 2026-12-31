//! MySQL database driver for [`quick_db_api`].
//!
//! [`init`] reads the `[mysql]` section of `quick-base-env`, validates it, and
//! registers a [`Driver`](quick_db_api::Driver) named `"mysql"` with
//! `quick-db-api`. Application code keeps using the driver-agnostic facade:
//!
//! ```no_run
//! async fn run() -> Result<(), Box<dyn std::error::Error>> {
//!     quick_base_env::init()?;
//!     quick_db_mysql::init()?;
//!
//!     let pool = quick_db_api::Pool::connect("mysql", "main").await?;
//!     let mut connection = pool.acquire().await?;
//!     let mut transaction = connection.begin().await?;
//!     transaction.commit().await?;
//!     Ok(())
//! }
//! ```
//!
//! `sqlx` is used internally and is not part of the public API. Rows are
//! decoded into `quick_db_api::Value` as follows:
//!
//! - integer columns → `Int` / `Uint` (unsigned and `BOOLEAN`/`TINYINT(1)` are
//!   read as signed integers; unsigned columns as `Uint`)
//! - `FLOAT` / `DOUBLE` → `Float`; `DECIMAL` → `Float` (converted through
//!   `BigDecimal` text, so precision beyond `f64` is lost)
//! - string, `ENUM`, `SET`, `JSON` → `Text`
//! - `BINARY`, `VARBINARY`, `BLOB`, `GEOMETRY`, `VECTOR` → `Bytes`
//! - `DATE` → `Text` (`YYYY-MM-DD`), `TIME` → `Text` (`HH:MM:SS[.ffffff]`),
//!   `DATETIME` / `TIMESTAMP` → `Text` (`YYYY-MM-DD HH:MM:SS[.ffffff]`)
//! - SQL `NULL` → `Null`
//!
//! The `[mysql]` section is the default data source (also named `main` or
//! `default`); a `[mysql.<name>]` sub-table defines another data source whose
//! fields override the ones inherited from `[mysql]`.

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

pub use driver::MySql;
pub use error::MysqlError;
pub use global::{global, init};

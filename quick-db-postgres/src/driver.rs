//! The `Postgres` driver handle registered with `quick-db-api`.

use quick_db_api::{BoxFuture, DatabaseError, Dialect, Driver, PoolBackend};

use crate::backend::{SqlxPool, connect_pool};
use crate::config::Config;

/// PostgreSQL driver handle returned by [`init`](crate::init) and
/// [`global`](crate::global).
///
/// It owns the parsed `[postgres]` configuration and implements
/// [`quick_db_api::Driver`], so `quick_db_api::Pool::connect()` (default
/// driver, scope `None`), `Pool::connect_driver("postgres")`, or
/// `Pool::connect_with_scope(Some(scope))` /
/// `Pool::connect_driver_with_scope("postgres", Some(scope))` opens a pool
/// using the resolved scope from that configuration.
#[derive(Debug)]
pub struct Postgres {
    config: Config,
}

impl Postgres {
    pub(crate) fn new(config: Config) -> Self {
        Self { config }
    }

    /// SQL dialect of the driver, [`Dialect::Postgres`].
    pub fn dialect(&self) -> Dialect {
        Dialect::Postgres
    }
}

impl Driver for Postgres {
    fn name(&self) -> &'static str {
        "postgres"
    }

    fn dialect(&self) -> Dialect {
        Dialect::Postgres
    }

    fn connect<'a>(
        &'a self,
        scope: Option<&'a str>,
    ) -> BoxFuture<'a, Result<Box<dyn PoolBackend>, DatabaseError>> {
        Box::pin(async move {
            let config = self.config.scope(scope).map_err(DatabaseError::backend)?;
            let pool = connect_pool(config, scope).await?;
            Ok(Box::new(SqlxPool::new(pool)) as Box<dyn PoolBackend>)
        })
    }
}

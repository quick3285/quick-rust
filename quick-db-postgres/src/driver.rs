//! The `Postgres` driver handle implementation (`quick_db::Driver`).

use quick_db::{BoxFuture, DatabaseError, Dialect, Driver, PoolBackend};

use crate::backend::{SqlxPool, connect_pool};
use crate::config::Config;
use crate::module::Postgres;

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

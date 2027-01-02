//! The `Mysql` driver handle implementation (`quick_db::Driver`).

use quick_db::{BoxFuture, DatabaseError, Dialect, Driver, PoolBackend};

use crate::backend::{SqlxPool, connect_pool};
use crate::config::Config;
use crate::module::Mysql;

impl Mysql {
    pub(crate) fn new(config: Config) -> Self {
        Self { config }
    }

    /// SQL dialect of the driver, [`Dialect::MySql`].
    pub fn dialect(&self) -> Dialect {
        Dialect::MySql
    }
}

impl Driver for Mysql {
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
            let config = self.config.scope(scope).map_err(DatabaseError::backend)?;
            let pool = connect_pool(config, scope).await?;
            Ok(Box::new(SqlxPool::new(pool)) as Box<dyn PoolBackend>)
        })
    }
}

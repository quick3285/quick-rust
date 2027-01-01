//! `sqlx`-backed implementations of the `quick-db-api` backend traits.

use quick_db_api::{
    BoxFuture, ConnectionBackend, DatabaseError, Dialect, Error, ExecuteResult, Fragment, OwnedRow,
    PoolBackend, TransactionBackend, Value,
};
use sqlx::pool::PoolConnection;
use sqlx::postgres::{
    PgArguments, PgConnectOptions, PgConnection, PgPool, PgPoolOptions, PgRow, PgSslMode,
    PgTransaction,
};
use sqlx::types::BigDecimal;
use sqlx::{Connection as _, Postgres};

use crate::config::{ScopeConfig, SslMode};
use crate::decode::decode_row;
use crate::error::PostgresError;

impl ScopeConfig {
    /// Builds `sqlx` connection options from this scope's settings.
    ///
    /// Every connection runs with the session `TimeZone` set to `UTC` through
    /// the startup option `-c TimeZone=UTC`. An empty `database` connects to a
    /// database named like `user` (the PostgreSQL convention) instead of
    /// falling back to environment variables.
    pub(crate) fn connect_options(&self) -> PgConnectOptions {
        let ssl_mode = match self.ssl_mode {
            SslMode::Disable => PgSslMode::Disable,
            SslMode::Allow => PgSslMode::Allow,
            SslMode::Prefer => PgSslMode::Prefer,
            SslMode::Require => PgSslMode::Require,
            SslMode::VerifyCa => PgSslMode::VerifyCa,
            SslMode::VerifyFull => PgSslMode::VerifyFull,
        };
        let database = if self.database.is_empty() {
            &self.user
        } else {
            &self.database
        };
        let mut options = PgConnectOptions::new_without_pgpass()
            .host(&self.host)
            .port(self.port)
            .username(&self.user)
            .password(&self.password)
            .database(database)
            .ssl_mode(ssl_mode)
            .options([("TimeZone", "UTC")]);
        if let Some(socket) = &self.socket {
            options = options.socket(socket);
        }
        if let Some(name) = &self.application_name {
            options = options.application_name(name);
        }
        if let Some(path) = &self.ssl_root_cert {
            options = options.ssl_root_cert(path);
        }
        if let Some(path) = &self.ssl_client_cert {
            options = options.ssl_client_cert(path);
        }
        if let Some(path) = &self.ssl_client_key {
            options = options.ssl_client_key(path);
        }
        options
    }
}

/// Opens an `sqlx` PostgreSQL pool for a resolved scope.
pub(crate) async fn connect_pool(
    config: &ScopeConfig,
    scope: Option<&str>,
) -> Result<PgPool, DatabaseError> {
    PgPoolOptions::new()
        .max_connections(config.max_connections)
        .min_connections(config.min_connections)
        .acquire_timeout(config.acquire_timeout)
        .idle_timeout(config.idle_timeout)
        .max_lifetime(config.max_lifetime)
        .connect_with(config.connect_options())
        .await
        .map_err(|error| {
            DatabaseError::backend(PostgresError::Connect {
                scope: scope.map(str::to_string),
                message: error.to_string(),
            })
        })
}

/// Builds a prepared `sqlx` query from compiled SQL and API values.
///
/// Bound values are encoded into the argument buffer immediately, so the query
/// owns everything it needs and can outlive the `Fragment` values slice.
/// PostgreSQL has no unsigned integer type: `Int` binds as `INT8`, and `Uint`
/// binds as `INT8` when it fits `i64` or as `NUMERIC` otherwise.
fn bind_query(sql: String, values: &[Value]) -> sqlx::query::Query<'static, Postgres, PgArguments> {
    let mut query: sqlx::query::Query<'static, Postgres, PgArguments> =
        sqlx::query::<Postgres>(sqlx::AssertSqlSafe(sql));
    for value in values {
        query = match value {
            Value::Null => query.bind(Option::<&str>::None),
            Value::Bool(flag) => query.bind(*flag),
            Value::Int(number) => query.bind(*number),
            Value::Uint(number) => match i64::try_from(*number) {
                Ok(number) => query.bind(number),
                Err(_) => query.bind(BigDecimal::from(*number)),
            },
            Value::Float(number) => query.bind(*number),
            Value::Text(text) => query.bind(text.as_str()),
            Value::Bytes(bytes) => query.bind(bytes.as_slice()),
        };
    }
    query
}

async fn execute_sql<'e, E>(executor: E, query: &Fragment) -> Result<ExecuteResult, Error>
where
    E: sqlx::Executor<'e, Database = Postgres>,
{
    let compiled = query.compile(Dialect::Postgres)?;
    let sqlx_query = bind_query(compiled.sql, &compiled.values);
    let result = sqlx_query.execute(executor).await.map_err(Error::backend)?;
    Ok(ExecuteResult {
        affected_rows: result.rows_affected(),
        // PostgreSQL reports generated keys through `INSERT ... RETURNING`,
        // not through a per-connection last insert id.
        last_insert_id: None,
    })
}

async fn query_raw_sql<'e, E>(executor: E, query: &Fragment) -> Result<Vec<OwnedRow>, Error>
where
    E: sqlx::Executor<'e, Database = Postgres>,
{
    let compiled = query.compile(Dialect::Postgres)?;
    let sqlx_query = bind_query(compiled.sql, &compiled.values);
    let rows: Vec<PgRow> = sqlx_query
        .fetch_all(executor)
        .await
        .map_err(Error::backend)?;
    rows.iter()
        .map(decode_row)
        .collect::<Result<Vec<OwnedRow>, DatabaseError>>()
        .map_err(Error::from)
}

/// `PoolBackend` backed by an `sqlx::PgPool`.
pub(crate) struct SqlxPool {
    pool: PgPool,
}

impl SqlxPool {
    pub(crate) fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

impl PoolBackend for SqlxPool {
    fn dialect(&self) -> Dialect {
        Dialect::Postgres
    }

    fn execute<'a>(&'a self, query: &'a Fragment) -> BoxFuture<'a, Result<ExecuteResult, Error>> {
        Box::pin(async move { execute_sql(&self.pool, query).await })
    }

    fn query_raw<'a>(&'a self, query: &'a Fragment) -> BoxFuture<'a, Result<Vec<OwnedRow>, Error>> {
        Box::pin(async move { query_raw_sql(&self.pool, query).await })
    }

    fn acquire<'a>(&'a self) -> BoxFuture<'a, Result<Box<dyn ConnectionBackend>, DatabaseError>> {
        Box::pin(async move {
            let connection = self.pool.acquire().await.map_err(DatabaseError::backend)?;
            Ok(Box::new(SqlxConnection { connection }) as Box<dyn ConnectionBackend>)
        })
    }

    fn begin_transaction<'a>(
        &'a self,
    ) -> BoxFuture<'a, Result<Box<dyn TransactionBackend + 'a>, DatabaseError>> {
        Box::pin(async move {
            let transaction = self.pool.begin().await.map_err(DatabaseError::backend)?;
            Ok(Box::new(SqlxTransaction::new(transaction)) as Box<dyn TransactionBackend + 'a>)
        })
    }
}

/// `ConnectionBackend` backed by a pooled `sqlx` connection.
pub(crate) struct SqlxConnection {
    connection: PoolConnection<Postgres>,
}

impl ConnectionBackend for SqlxConnection {
    fn dialect(&self) -> Dialect {
        Dialect::Postgres
    }

    fn execute<'a>(
        &'a mut self,
        query: &'a Fragment,
    ) -> BoxFuture<'a, Result<ExecuteResult, Error>> {
        Box::pin(async move { execute_sql(&mut *self.connection, query).await })
    }

    fn query_raw<'a>(
        &'a mut self,
        query: &'a Fragment,
    ) -> BoxFuture<'a, Result<Vec<OwnedRow>, Error>> {
        Box::pin(async move { query_raw_sql(&mut *self.connection, query).await })
    }

    fn begin_transaction<'a>(
        &'a mut self,
    ) -> BoxFuture<'a, Result<Box<dyn TransactionBackend + 'a>, DatabaseError>> {
        Box::pin(async move {
            let transaction = self
                .connection
                .begin()
                .await
                .map_err(DatabaseError::backend)?;
            Ok(Box::new(SqlxTransaction::new(transaction)) as Box<dyn TransactionBackend + 'a>)
        })
    }
}

/// `TransactionBackend` backed by an `sqlx` transaction.
///
/// `sqlx::Transaction` starts a rollback when dropped while still open, so an
/// API transaction dropped without `commit` / `rollback` rolls back through it.
pub(crate) struct SqlxTransaction<'c> {
    inner: Option<PgTransaction<'c>>,
}

impl<'c> SqlxTransaction<'c> {
    fn new(inner: PgTransaction<'c>) -> Self {
        Self { inner: Some(inner) }
    }

    fn connection(&mut self) -> Result<&mut PgConnection, DatabaseError> {
        self.inner
            .as_deref_mut()
            .ok_or_else(|| DatabaseError::backend(PostgresError::TransactionClosed))
    }
}

impl TransactionBackend for SqlxTransaction<'_> {
    fn dialect(&self) -> Dialect {
        Dialect::Postgres
    }

    fn execute<'a>(
        &'a mut self,
        query: &'a Fragment,
    ) -> BoxFuture<'a, Result<ExecuteResult, Error>> {
        Box::pin(async move {
            let connection = self.connection()?;
            execute_sql(connection, query).await
        })
    }

    fn query_raw<'a>(
        &'a mut self,
        query: &'a Fragment,
    ) -> BoxFuture<'a, Result<Vec<OwnedRow>, Error>> {
        Box::pin(async move {
            let connection = self.connection()?;
            query_raw_sql(connection, query).await
        })
    }

    fn commit<'a>(self: Box<Self>) -> BoxFuture<'a, Result<(), DatabaseError>>
    where
        Self: 'a,
    {
        Box::pin(async move {
            let mut this = *self;
            let transaction = this
                .inner
                .take()
                .ok_or_else(|| DatabaseError::backend(PostgresError::TransactionClosed))?;
            transaction.commit().await.map_err(DatabaseError::backend)
        })
    }

    fn rollback<'a>(self: Box<Self>) -> BoxFuture<'a, Result<(), DatabaseError>>
    where
        Self: 'a,
    {
        Box::pin(async move {
            let mut this = *self;
            let transaction = this
                .inner
                .take()
                .ok_or_else(|| DatabaseError::backend(PostgresError::TransactionClosed))?;
            transaction.rollback().await.map_err(DatabaseError::backend)
        })
    }
}

#[cfg(test)]
mod test {
    use std::path::PathBuf;

    use quick_base_env::Environment;

    use super::*;
    use crate::config::Config;
    use crate::test_support::{TempDir, ensure_eq};

    fn scope(contents: &str) -> Result<ScopeConfig, String> {
        let dir = TempDir::new()?;
        dir.write("env.toml", contents)?;
        let env = Environment::builder()
            .path(dir.path())
            .args(Vec::<String>::new())
            .os_env(Vec::<(String, String)>::new())
            .load()
            .map_err(|error| error.to_string())?;
        let config = Config::from_env(&env).map_err(|error| error.to_string())?;
        let scope = config.scope(None).map_err(|error| error.to_string())?;
        Ok(scope.clone())
    }

    #[test]
    fn connect_options_reflect_scope_config() -> Result<(), String> {
        let scope = scope(
            r#"
[postgres]
host = "10.0.0.5"
port = 5433
user = "app"
password = "secret"
database = "news"
ssl_mode = "verify_full"
application_name = "quick-db-postgres"
socket = "/var/run/postgresql"
"#,
        )?;
        let options = scope.connect_options();
        ensure_eq(options.get_host(), "10.0.0.5")?;
        ensure_eq(options.get_port(), 5433)?;
        ensure_eq(options.get_username(), "app")?;
        ensure_eq(options.get_database(), Some("news"))?;
        ensure_eq(options.get_application_name(), Some("quick-db-postgres"))?;
        ensure_eq(
            options.get_socket(),
            Some(&PathBuf::from("/var/run/postgresql")),
        )?;
        ensure_eq(format!("{:?}", options.get_ssl_mode()), "VerifyFull")?;
        if !options
            .get_options()
            .is_some_and(|text| text.contains("TimeZone=UTC"))
        {
            return Err(format!(
                "expected session TimeZone=UTC option, got {:?}",
                options.get_options()
            ));
        }
        Ok(())
    }

    #[test]
    fn connect_options_default_to_user_database_and_utc() -> Result<(), String> {
        let scope = scope("[postgres]\nuser = \"app\"\n")?;
        let options = scope.connect_options();
        ensure_eq(options.get_host(), "127.0.0.1")?;
        ensure_eq(options.get_port(), 5432)?;
        ensure_eq(options.get_database(), Some("app"))?;
        ensure_eq(options.get_socket(), None)?;
        ensure_eq(format!("{:?}", options.get_ssl_mode()), "Prefer")?;
        if !options
            .get_options()
            .is_some_and(|text| text.contains("TimeZone=UTC"))
        {
            return Err(format!(
                "expected session TimeZone=UTC option, got {:?}",
                options.get_options()
            ));
        }
        Ok(())
    }
}

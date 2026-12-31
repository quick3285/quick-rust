//! `sqlx`-backed implementations of the `quick-db-api` backend traits.

use quick_db_api::{
    BoxFuture, ConnectionBackend, Dialect, Error, ExecuteResult, Fragment, OwnedRow, PoolBackend,
    TransactionBackend, Value,
};
use sqlx::mysql::{
    MySqlArguments, MySqlConnectOptions, MySqlConnection, MySqlPool, MySqlPoolOptions, MySqlRow,
    MySqlSslMode, MySqlTransaction,
};
use sqlx::pool::PoolConnection;
use sqlx::{Connection as _, MySql};

use crate::config::{SourceConfig, SslMode};
use crate::decode::decode_row;
use crate::error::MysqlError;

impl SourceConfig {
    /// Builds `sqlx` connection options from this source's settings.
    pub(crate) fn connect_options(&self) -> MySqlConnectOptions {
        let ssl_mode = match self.ssl_mode {
            SslMode::Disabled => MySqlSslMode::Disabled,
            SslMode::Preferred => MySqlSslMode::Preferred,
            SslMode::Required => MySqlSslMode::Required,
            SslMode::VerifyCa => MySqlSslMode::VerifyCa,
            SslMode::VerifyIdentity => MySqlSslMode::VerifyIdentity,
        };
        let mut options = MySqlConnectOptions::new()
            .host(&self.host)
            .port(self.port)
            .username(&self.user)
            .password(&self.password)
            .ssl_mode(ssl_mode);
        if !self.database.is_empty() {
            options = options.database(&self.database);
        }
        if let Some(charset) = &self.charset {
            options = options.charset(charset);
        }
        if let Some(socket) = &self.socket {
            options = options.socket(socket);
        }
        options
    }
}

/// Opens an `sqlx` MySQL pool for a resolved data source.
pub(crate) async fn connect_pool(source: &SourceConfig, name: &str) -> Result<MySqlPool, Error> {
    MySqlPoolOptions::new()
        .max_connections(source.max_connections)
        .min_connections(source.min_connections)
        .acquire_timeout(source.acquire_timeout)
        .idle_timeout(source.idle_timeout)
        .max_lifetime(source.max_lifetime)
        .connect_with(source.connect_options())
        .await
        .map_err(|error| {
            Error::backend(MysqlError::Connect {
                source: name.to_string(),
                message: error.to_string(),
            })
        })
}

/// Builds a prepared `sqlx` query from compiled SQL and API values.
///
/// Bound values are encoded into the argument buffer immediately, so the query
/// owns everything it needs and can outlive the `Fragment` values slice.
fn bind_query(sql: String, values: &[Value]) -> sqlx::query::Query<'static, MySql, MySqlArguments> {
    let mut query: sqlx::query::Query<'static, MySql, MySqlArguments> =
        sqlx::query::<MySql>(sqlx::AssertSqlSafe(sql));
    for value in values {
        query = match value {
            Value::Null => query.bind(Option::<&str>::None),
            Value::Bool(flag) => query.bind(*flag),
            Value::Int(number) => query.bind(*number),
            Value::Uint(number) => query.bind(*number),
            Value::Float(number) => query.bind(*number),
            Value::Text(text) => query.bind(text.as_str()),
            Value::Bytes(bytes) => query.bind(bytes.as_slice()),
        };
    }
    query
}

async fn execute_sql<'e, E>(executor: E, query: &Fragment) -> Result<ExecuteResult, Error>
where
    E: sqlx::Executor<'e, Database = MySql>,
{
    let compiled = query.compile(Dialect::MySql)?;
    let sqlx_query = bind_query(compiled.sql, &compiled.values);
    let result = sqlx_query.execute(executor).await.map_err(Error::backend)?;
    let last_insert_id = result.last_insert_id();
    Ok(ExecuteResult {
        affected_rows: result.rows_affected(),
        last_insert_id: (last_insert_id != 0).then_some(last_insert_id),
    })
}

async fn fetch_sql<'e, E>(executor: E, query: &Fragment) -> Result<Vec<OwnedRow>, Error>
where
    E: sqlx::Executor<'e, Database = MySql>,
{
    let compiled = query.compile(Dialect::MySql)?;
    let sqlx_query = bind_query(compiled.sql, &compiled.values);
    let rows: Vec<MySqlRow> = sqlx_query
        .fetch_all(executor)
        .await
        .map_err(Error::backend)?;
    rows.iter().map(decode_row).collect()
}

/// `PoolBackend` backed by an `sqlx::MySqlPool`.
pub(crate) struct SqlxPool {
    pool: MySqlPool,
}

impl SqlxPool {
    pub(crate) fn new(pool: MySqlPool) -> Self {
        Self { pool }
    }
}

impl PoolBackend for SqlxPool {
    fn dialect(&self) -> Dialect {
        Dialect::MySql
    }

    fn execute<'a>(&'a self, query: &'a Fragment) -> BoxFuture<'a, Result<ExecuteResult, Error>> {
        Box::pin(async move { execute_sql(&self.pool, query).await })
    }

    fn fetch_all<'a>(&'a self, query: &'a Fragment) -> BoxFuture<'a, Result<Vec<OwnedRow>, Error>> {
        Box::pin(async move { fetch_sql(&self.pool, query).await })
    }

    fn acquire<'a>(&'a self) -> BoxFuture<'a, Result<Box<dyn ConnectionBackend>, Error>> {
        Box::pin(async move {
            let connection = self.pool.acquire().await.map_err(Error::backend)?;
            Ok(Box::new(SqlxConnection { connection }) as Box<dyn ConnectionBackend>)
        })
    }

    fn begin<'a>(&'a self) -> BoxFuture<'a, Result<Box<dyn TransactionBackend + 'a>, Error>> {
        Box::pin(async move {
            let transaction = self.pool.begin().await.map_err(Error::backend)?;
            Ok(Box::new(SqlxTransaction::new(transaction)) as Box<dyn TransactionBackend + 'a>)
        })
    }
}

/// `ConnectionBackend` backed by a pooled `sqlx` connection.
pub(crate) struct SqlxConnection {
    connection: PoolConnection<MySql>,
}

impl ConnectionBackend for SqlxConnection {
    fn dialect(&self) -> Dialect {
        Dialect::MySql
    }

    fn execute<'a>(
        &'a mut self,
        query: &'a Fragment,
    ) -> BoxFuture<'a, Result<ExecuteResult, Error>> {
        Box::pin(async move { execute_sql(&mut *self.connection, query).await })
    }

    fn fetch_all<'a>(
        &'a mut self,
        query: &'a Fragment,
    ) -> BoxFuture<'a, Result<Vec<OwnedRow>, Error>> {
        Box::pin(async move { fetch_sql(&mut *self.connection, query).await })
    }

    fn begin<'a>(&'a mut self) -> BoxFuture<'a, Result<Box<dyn TransactionBackend + 'a>, Error>> {
        Box::pin(async move {
            let transaction = self.connection.begin().await.map_err(Error::backend)?;
            Ok(Box::new(SqlxTransaction::new(transaction)) as Box<dyn TransactionBackend + 'a>)
        })
    }
}

/// `TransactionBackend` backed by an `sqlx` transaction.
///
/// `sqlx::Transaction` starts a rollback when dropped while still open, so an
/// API transaction dropped without `commit` / `rollback` rolls back through it.
pub(crate) struct SqlxTransaction<'c> {
    inner: Option<MySqlTransaction<'c>>,
}

impl<'c> SqlxTransaction<'c> {
    fn new(inner: MySqlTransaction<'c>) -> Self {
        Self { inner: Some(inner) }
    }

    fn connection(&mut self) -> Result<&mut MySqlConnection, Error> {
        self.inner
            .as_deref_mut()
            .ok_or_else(|| Error::backend(MysqlError::TransactionClosed))
    }
}

impl TransactionBackend for SqlxTransaction<'_> {
    fn dialect(&self) -> Dialect {
        Dialect::MySql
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

    fn fetch_all<'a>(
        &'a mut self,
        query: &'a Fragment,
    ) -> BoxFuture<'a, Result<Vec<OwnedRow>, Error>> {
        Box::pin(async move {
            let connection = self.connection()?;
            fetch_sql(connection, query).await
        })
    }

    fn commit<'a>(self: Box<Self>) -> BoxFuture<'a, Result<(), Error>>
    where
        Self: 'a,
    {
        Box::pin(async move {
            let mut this = *self;
            let transaction = this
                .inner
                .take()
                .ok_or_else(|| Error::backend(MysqlError::TransactionClosed))?;
            transaction.commit().await.map_err(Error::backend)
        })
    }

    fn rollback<'a>(self: Box<Self>) -> BoxFuture<'a, Result<(), Error>>
    where
        Self: 'a,
    {
        Box::pin(async move {
            let mut this = *self;
            let transaction = this
                .inner
                .take()
                .ok_or_else(|| Error::backend(MysqlError::TransactionClosed))?;
            transaction.rollback().await.map_err(Error::backend)
        })
    }
}

#[cfg(test)]
mod test {
    use quick_base_env::Environment;

    use super::*;
    use crate::config::Config;
    use crate::test_support::{TempDir, ensure_eq};

    fn source(contents: &str) -> Result<SourceConfig, String> {
        let dir = TempDir::new()?;
        dir.write("env.toml", contents)?;
        let env = Environment::builder()
            .path(dir.path())
            .args(Vec::<String>::new())
            .os_env(Vec::<(String, String)>::new())
            .load()
            .map_err(|error| error.to_string())?;
        let config = Config::from_env(&env).map_err(|error| error.to_string())?;
        let source = config.source("main").map_err(|error| error.to_string())?;
        Ok(source.clone())
    }

    #[test]
    fn connect_options_reflect_source_config() -> Result<(), String> {
        let source = source(
            r#"
[mysql]
host = "10.0.0.5"
port = 3307
user = "app"
password = "secret"
database = "news"
charset = "utf8mb4"
ssl_mode = "verify_identity"
"#,
        )?;
        let options = source.connect_options();
        ensure_eq(options.get_host(), "10.0.0.5")?;
        ensure_eq(options.get_port(), 3307)?;
        ensure_eq(options.get_username(), "app")?;
        ensure_eq(options.get_database(), Some("news"))?;
        ensure_eq(options.get_charset(), "utf8mb4")?;
        ensure_eq(format!("{:?}", options.get_ssl_mode()), "VerifyIdentity")?;
        Ok(())
    }

    #[test]
    fn connect_options_omit_empty_database() -> Result<(), String> {
        let source = source("[mysql]\nhost = \"127.0.0.1\"\n")?;
        let options = source.connect_options();
        ensure_eq(options.get_database(), None)?;
        ensure_eq(options.get_socket(), None)?;
        ensure_eq(format!("{:?}", options.get_ssl_mode()), "Preferred")?;
        Ok(())
    }
}

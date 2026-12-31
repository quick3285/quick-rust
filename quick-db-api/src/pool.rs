//! API facade: concrete [`Pool`], [`Connection`], and [`Transaction`] types
//! whose driver logic is type-erased behind the backend traits.

use std::sync::Arc;

use crate::backend::{ConnectionBackend, PoolBackend, TransactionBackend};
use crate::database::Executor;
use crate::dialect::Dialect;
use crate::error::Error;
use crate::fragment::Fragment;
use crate::registry::registered_driver;
use crate::result::ExecuteResult;
use crate::row::OwnedRow;

/// Cheaply cloneable handle to a driver connection pool.
///
/// A pool is obtained with [`Pool::connect`], shares one backend across its
/// clones, and implements [`Executor`] for one-off statements and queries.
/// Give each task its own clone.
#[derive(Clone)]
pub struct Pool {
    inner: Arc<dyn PoolBackend>,
}

impl Pool {
    /// Connects through a driver previously registered with
    /// [`register_driver`](crate::register_driver).
    ///
    /// `driver` is the registered driver name such as `"mysql"` or
    /// `"postgres"`; `name` is a driver-defined data source name passed through
    /// to [`Driver::connect`](crate::Driver::connect).
    ///
    /// Returns [`Error::DriverNotFound`] when no driver is registered under
    /// `driver`.
    pub async fn connect(driver: &str, name: &str) -> Result<Self, Error> {
        let driver = registered_driver(driver).ok_or_else(|| Error::DriverNotFound {
            name: driver.to_string(),
        })?;
        let inner = driver.connect(name).await?;
        Ok(Self {
            inner: Arc::from(inner),
        })
    }

    /// SQL dialect used to compile queries executed by the pool.
    pub fn dialect(&self) -> Dialect {
        self.inner.dialect()
    }

    /// Acquires a dedicated connection from the pool.
    pub async fn acquire(&self) -> Result<Connection, Error> {
        Ok(Connection {
            inner: self.inner.acquire().await?,
        })
    }

    /// Starts a transaction backed by a pooled connection.
    pub async fn begin(&self) -> Result<Transaction<'_>, Error> {
        Ok(Transaction {
            inner: self.inner.begin().await?,
        })
    }
}

impl Executor for Pool {
    type Row = OwnedRow;

    async fn execute(&mut self, query: &Fragment) -> Result<ExecuteResult, Error> {
        self.inner.execute(query).await
    }

    async fn fetch_all(&mut self, query: &Fragment) -> Result<Vec<OwnedRow>, Error> {
        self.inner.fetch_all(query).await
    }
}

/// Dedicated connection acquired from a [`Pool`].
pub struct Connection {
    inner: Box<dyn ConnectionBackend>,
}

impl Connection {
    /// SQL dialect used to compile queries executed on the connection.
    pub fn dialect(&self) -> Dialect {
        self.inner.dialect()
    }

    /// Starts a transaction that borrows this connection.
    pub async fn begin(&mut self) -> Result<Transaction<'_>, Error> {
        Ok(Transaction {
            inner: self.inner.begin().await?,
        })
    }
}

impl Executor for Connection {
    type Row = OwnedRow;

    async fn execute(&mut self, query: &Fragment) -> Result<ExecuteResult, Error> {
        self.inner.execute(query).await
    }

    async fn fetch_all(&mut self, query: &Fragment) -> Result<Vec<OwnedRow>, Error> {
        self.inner.fetch_all(query).await
    }
}

/// Open transaction started from a [`Pool`] or a [`Connection`].
///
/// Call [`commit`](Transaction::commit) or [`rollback`](Transaction::rollback)
/// to finish it. Dropping a transaction without doing so rolls it back through
/// the driver backend's drop hook.
pub struct Transaction<'a> {
    inner: Box<dyn TransactionBackend + 'a>,
}

impl Transaction<'_> {
    /// SQL dialect used to compile queries executed in the transaction.
    pub fn dialect(&self) -> Dialect {
        self.inner.dialect()
    }

    /// Commits the transaction.
    pub async fn commit(self) -> Result<(), Error> {
        self.inner.commit().await
    }

    /// Rolls back the transaction.
    pub async fn rollback(self) -> Result<(), Error> {
        self.inner.rollback().await
    }
}

impl Executor for Transaction<'_> {
    type Row = OwnedRow;

    async fn execute(&mut self, query: &Fragment) -> Result<ExecuteResult, Error> {
        self.inner.execute(query).await
    }

    async fn fetch_all(&mut self, query: &Fragment) -> Result<Vec<OwnedRow>, Error> {
        self.inner.fetch_all(query).await
    }
}

#[cfg(test)]
mod test {
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::{Arc, Mutex};

    use super::*;
    use crate::backend::{BoxFuture, ConnectionBackend, PoolBackend, TransactionBackend};
    use crate::fragment::CompiledQuery;
    use crate::params;
    use crate::registry::{Driver, register_driver, registered_driver};
    use crate::row::{Column, Row};
    use crate::test_support::{block_on, ensure_eq};
    use crate::value::Value;

    #[derive(Default)]
    struct MockState {
        rows: Vec<OwnedRow>,
        compiled: Mutex<Vec<CompiledQuery>>,
        commits: AtomicUsize,
        rollbacks: AtomicUsize,
    }

    impl MockState {
        fn record(&self, dialect: Dialect, query: &Fragment) -> Result<CompiledQuery, Error> {
            let compiled = query.compile(dialect)?;
            self.compiled
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner())
                .push(compiled.clone());
            Ok(compiled)
        }

        fn compiled(&self) -> Vec<CompiledQuery> {
            self.compiled
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner())
                .clone()
        }
    }

    struct MockDriver {
        name: &'static str,
        dialect: Dialect,
        state: Arc<MockState>,
    }

    impl Driver for MockDriver {
        fn name(&self) -> &'static str {
            self.name
        }

        fn dialect(&self) -> Dialect {
            self.dialect
        }

        fn connect<'a>(
            &'a self,
            name: &'a str,
        ) -> BoxFuture<'a, Result<Box<dyn PoolBackend>, Error>> {
            Box::pin(async move {
                if name == "missing" {
                    return Err(Error::backend(std::io::Error::other("unknown data source")));
                }
                Ok(Box::new(MockPool {
                    dialect: self.dialect,
                    state: self.state.clone(),
                }) as Box<dyn PoolBackend>)
            })
        }
    }

    struct MockPool {
        dialect: Dialect,
        state: Arc<MockState>,
    }

    impl PoolBackend for MockPool {
        fn dialect(&self) -> Dialect {
            self.dialect
        }

        fn execute<'a>(
            &'a self,
            query: &'a Fragment,
        ) -> BoxFuture<'a, Result<ExecuteResult, Error>> {
            Box::pin(async move {
                self.state.record(self.dialect, query)?;
                Ok(ExecuteResult {
                    affected_rows: 2,
                    last_insert_id: Some(9),
                })
            })
        }

        fn fetch_all<'a>(
            &'a self,
            query: &'a Fragment,
        ) -> BoxFuture<'a, Result<Vec<OwnedRow>, Error>> {
            Box::pin(async move {
                self.state.record(self.dialect, query)?;
                Ok(self.state.rows.clone())
            })
        }

        fn acquire<'a>(&'a self) -> BoxFuture<'a, Result<Box<dyn ConnectionBackend>, Error>> {
            Box::pin(async move {
                Ok(Box::new(MockConnection {
                    dialect: self.dialect,
                    state: self.state.clone(),
                }) as Box<dyn ConnectionBackend>)
            })
        }

        fn begin<'a>(&'a self) -> BoxFuture<'a, Result<Box<dyn TransactionBackend + 'a>, Error>> {
            Box::pin(async move {
                Ok(
                    Box::new(MockTransaction::new(self.dialect, self.state.clone()))
                        as Box<dyn TransactionBackend + 'a>,
                )
            })
        }
    }

    struct MockConnection {
        dialect: Dialect,
        state: Arc<MockState>,
    }

    impl ConnectionBackend for MockConnection {
        fn dialect(&self) -> Dialect {
            self.dialect
        }

        fn execute<'a>(
            &'a mut self,
            query: &'a Fragment,
        ) -> BoxFuture<'a, Result<ExecuteResult, Error>> {
            Box::pin(async move {
                self.state.record(self.dialect, query)?;
                Ok(ExecuteResult {
                    affected_rows: 1,
                    last_insert_id: None,
                })
            })
        }

        fn fetch_all<'a>(
            &'a mut self,
            query: &'a Fragment,
        ) -> BoxFuture<'a, Result<Vec<OwnedRow>, Error>> {
            Box::pin(async move {
                self.state.record(self.dialect, query)?;
                Ok(self.state.rows.clone())
            })
        }

        fn begin<'a>(
            &'a mut self,
        ) -> BoxFuture<'a, Result<Box<dyn TransactionBackend + 'a>, Error>> {
            Box::pin(async move {
                Ok(
                    Box::new(MockTransaction::new(self.dialect, self.state.clone()))
                        as Box<dyn TransactionBackend + 'a>,
                )
            })
        }
    }

    struct MockTransaction {
        dialect: Dialect,
        state: Arc<MockState>,
        finished: bool,
    }

    impl MockTransaction {
        fn new(dialect: Dialect, state: Arc<MockState>) -> Self {
            Self {
                dialect,
                state,
                finished: false,
            }
        }
    }

    impl TransactionBackend for MockTransaction {
        fn dialect(&self) -> Dialect {
            self.dialect
        }

        fn execute<'a>(
            &'a mut self,
            query: &'a Fragment,
        ) -> BoxFuture<'a, Result<ExecuteResult, Error>> {
            Box::pin(async move {
                self.state.record(self.dialect, query)?;
                Ok(ExecuteResult {
                    affected_rows: 3,
                    last_insert_id: Some(5),
                })
            })
        }

        fn fetch_all<'a>(
            &'a mut self,
            query: &'a Fragment,
        ) -> BoxFuture<'a, Result<Vec<OwnedRow>, Error>> {
            Box::pin(async move {
                self.state.record(self.dialect, query)?;
                Ok(self.state.rows.clone())
            })
        }

        fn commit<'a>(self: Box<Self>) -> BoxFuture<'a, Result<(), Error>>
        where
            Self: 'a,
        {
            let mut this = *self;
            this.finished = true;
            this.state.commits.fetch_add(1, Ordering::SeqCst);
            Box::pin(async { Ok(()) })
        }

        fn rollback<'a>(self: Box<Self>) -> BoxFuture<'a, Result<(), Error>>
        where
            Self: 'a,
        {
            let mut this = *self;
            this.finished = true;
            this.state.rollbacks.fetch_add(1, Ordering::SeqCst);
            Box::pin(async { Ok(()) })
        }
    }

    impl Drop for MockTransaction {
        fn drop(&mut self) {
            if !self.finished {
                self.state.rollbacks.fetch_add(1, Ordering::SeqCst);
            }
        }
    }

    fn register_mock(
        name: &'static str,
        dialect: Dialect,
        state: Arc<MockState>,
    ) -> Result<(), String> {
        let driver: &'static MockDriver = Box::leak(Box::new(MockDriver {
            name,
            dialect,
            state,
        }));
        register_driver(driver).map_err(|error| error.to_string())
    }

    fn mock_rows() -> Vec<OwnedRow> {
        vec![OwnedRow::new(
            vec![Column::new("id"), Column::new("title")],
            vec![Value::Int(7), Value::Text("hello".to_string())],
        )]
    }

    fn assert_send<T: Send>(value: &T) -> &T {
        value
    }

    fn assert_send_type<T: Send>() {}

    #[test]
    fn connect_reports_unregistered_driver() -> Result<(), String> {
        let error = block_on(Pool::connect("test-facade-unregistered", "main"))
            .err()
            .ok_or_else(|| "expected DriverNotFound".to_string())?;
        if !matches!(
            error,
            Error::DriverNotFound { ref name } if name == "test-facade-unregistered"
        ) {
            return Err(format!("expected DriverNotFound, got {error:?}"));
        }
        ensure_eq(
            registered_driver("test-facade-unregistered").is_none(),
            true,
        )?;
        Ok(())
    }

    #[test]
    fn rejects_duplicate_driver_registration() -> Result<(), String> {
        let state = Arc::new(MockState::default());
        register_mock("test-facade-dup", Dialect::MySql, state.clone())?;

        let duplicate: &'static MockDriver = Box::leak(Box::new(MockDriver {
            name: "test-facade-dup",
            dialect: Dialect::MySql,
            state,
        }));
        if !matches!(
            register_driver(duplicate),
            Err(Error::DriverAlreadyRegistered { ref name }) if name == "test-facade-dup"
        ) {
            return Err("expected DriverAlreadyRegistered".to_string());
        }
        ensure_eq(
            registered_driver("test-facade-dup").map(|driver| driver.name()),
            Some("test-facade-dup"),
        )?;
        Ok(())
    }

    #[test]
    fn propagates_driver_connect_errors() -> Result<(), String> {
        let state = Arc::new(MockState::default());
        register_mock("test-facade-error", Dialect::MySql, state)?;

        let error = block_on(Pool::connect("test-facade-error", "missing"))
            .err()
            .ok_or_else(|| "expected backend error".to_string())?;
        if !matches!(
            &error,
            Error::Backend { source } if source.to_string() == "unknown data source"
        ) {
            return Err(format!("expected backend error, got {error:?}"));
        }
        Ok(())
    }

    #[test]
    fn executes_queries_through_facade_pool() -> Result<(), String> {
        let state = Arc::new(MockState {
            rows: mock_rows(),
            ..Default::default()
        });
        register_mock("test-facade-pool", Dialect::MySql, state.clone())?;

        let mut pool =
            block_on(Pool::connect("test-facade-pool", "main")).map_err(|e| e.to_string())?;
        let mut cloned = pool.clone();
        ensure_eq(pool.dialect(), Dialect::MySql)?;

        let mut query = Fragment::new("select id, title from news where is_publish = :publish");
        query.bind(params! { publish: true });

        let result = block_on(pool.execute(&query)).map_err(|e| e.to_string())?;
        ensure_eq(
            result,
            ExecuteResult {
                affected_rows: 2,
                last_insert_id: Some(9),
            },
        )?;

        let future = pool.fetch_all(&query);
        assert_send(&future);
        let rows = block_on(future).map_err(|e| e.to_string())?;
        ensure_eq(rows.len(), 1)?;
        ensure_eq(rows[0].get::<i64>("id").ok(), Some(7))?;
        ensure_eq(
            rows[0].get::<String>("title").ok(),
            Some("hello".to_string()),
        )?;

        let row = block_on(pool.fetch_one(&query)).map_err(|e| e.to_string())?;
        ensure_eq(row.get::<i64>("id").ok(), Some(7))?;
        let optional = block_on(pool.fetch_optional(&query)).map_err(|e| e.to_string())?;
        ensure_eq(optional.is_some(), true)?;

        // A clone shares the same backend state.
        block_on(cloned.execute(&query)).map_err(|e| e.to_string())?;

        let recorded = state.compiled();
        ensure_eq(recorded.len(), 5)?;
        ensure_eq(
            recorded[0].sql.as_str(),
            "select id, title from news where is_publish = ?",
        )?;
        ensure_eq(recorded[0].values.clone(), vec![Value::Bool(true)])?;
        Ok(())
    }

    #[test]
    fn reports_row_not_found_for_empty_results() -> Result<(), String> {
        let state = Arc::new(MockState::default());
        register_mock("test-facade-empty", Dialect::MySql, state)?;

        block_on(async {
            let mut pool = Pool::connect("test-facade-empty", "main")
                .await
                .map_err(|error| error.to_string())?;
            let query = Fragment::new("select id from news");

            let optional = pool
                .fetch_optional(&query)
                .await
                .map_err(|error| error.to_string())?;
            if optional.is_some() {
                return Err("expected None for empty result".to_string());
            }
            if !matches!(pool.fetch_one(&query).await, Err(Error::RowNotFound)) {
                return Err("expected RowNotFound".to_string());
            }
            Ok::<(), String>(())
        })
    }

    #[test]
    fn acquires_connections_and_runs_transactions() -> Result<(), String> {
        let state = Arc::new(MockState {
            rows: mock_rows(),
            ..Default::default()
        });
        register_mock("test-facade-flow", Dialect::Postgres, state.clone())?;

        block_on(async {
            let pool = Pool::connect("test-facade-flow", "main")
                .await
                .map_err(|error| error.to_string())?;
            ensure_eq(pool.dialect(), Dialect::Postgres)?;

            let mut connection = pool.acquire().await.map_err(|error| error.to_string())?;
            ensure_eq(connection.dialect(), Dialect::Postgres)?;

            let mut query = Fragment::new("insert into news (title) values (:title)");
            query.bind(params! { title: "hello" });

            let result = connection
                .execute(&query)
                .await
                .map_err(|error| error.to_string())?;
            ensure_eq(result.affected_rows, 1)?;

            let rows = connection
                .fetch_all(&query)
                .await
                .map_err(|error| error.to_string())?;
            ensure_eq(rows.len(), 1)?;

            let mut transaction = connection
                .begin()
                .await
                .map_err(|error| error.to_string())?;
            ensure_eq(transaction.dialect(), Dialect::Postgres)?;
            let result = transaction
                .execute(&query)
                .await
                .map_err(|error| error.to_string())?;
            ensure_eq(result.affected_rows, 3)?;
            transaction
                .commit()
                .await
                .map_err(|error| error.to_string())?;
            ensure_eq(state.commits.load(Ordering::SeqCst), 1)?;
            ensure_eq(state.rollbacks.load(Ordering::SeqCst), 0)?;

            let transaction = connection
                .begin()
                .await
                .map_err(|error| error.to_string())?;
            transaction
                .rollback()
                .await
                .map_err(|error| error.to_string())?;
            ensure_eq(state.rollbacks.load(Ordering::SeqCst), 1)?;

            {
                let mut transaction = connection
                    .begin()
                    .await
                    .map_err(|error| error.to_string())?;
                let rows = transaction
                    .fetch_all(&query)
                    .await
                    .map_err(|error| error.to_string())?;
                ensure_eq(rows.len(), 1)?;
            }
            ensure_eq(state.rollbacks.load(Ordering::SeqCst), 2)?;

            let mut transaction = pool.begin().await.map_err(|error| error.to_string())?;
            let row = transaction
                .fetch_one(&query)
                .await
                .map_err(|error| error.to_string())?;
            ensure_eq(row.get::<i64>("id").ok(), Some(7))?;
            transaction
                .commit()
                .await
                .map_err(|error| error.to_string())?;
            ensure_eq(state.commits.load(Ordering::SeqCst), 2)?;

            ensure_eq(
                state.compiled()[0].sql.as_str(),
                "insert into news (title) values ($1)",
            )?;
            Ok::<(), String>(())
        })
    }

    #[test]
    fn facade_types_are_send() {
        assert_send_type::<Pool>();
        assert_send_type::<Connection>();
        assert_send_type::<Transaction<'static>>();
    }
}

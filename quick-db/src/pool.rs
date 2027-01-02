//! API facade: concrete [`Pool`], [`Connection`], and [`Transaction`] types
//! whose driver logic is type-erased behind the backend traits.

use std::sync::Arc;

use crate::backend::{ConnectionBackend, PoolBackend, TransactionBackend};
use crate::database::Executor;
use crate::dialect::Dialect;
use crate::error::{DatabaseError, Error};
use crate::fragment::Fragment;
use crate::registry::{Driver, default_driver, registered_driver};
use crate::result::ExecuteResult;
use crate::row::OwnedRow;

/// Cheaply cloneable handle to a driver connection pool.
///
/// A pool is obtained with [`Pool::connect`] (default driver) or
/// [`Pool::connect_driver`] (driver by name), shares one backend across its
/// clones, and implements [`Executor`] for one-off statements and queries.
/// Give each task its own clone.
#[derive(Clone)]
pub struct Pool {
    inner: Arc<dyn PoolBackend>,
}

impl Pool {
    /// Connects using the default driver and its default scope (`None`).
    ///
    /// The default driver is the first driver registered with
    /// [`register_driver`](crate::register_driver) in the process; driver
    /// crates register from their startup function (for example
    /// `quick_db_mysql::init()`). Shorthand for
    /// [`connect_with_scope(None)`](Self::connect_with_scope).
    ///
    /// Returns [`DatabaseError::NoDriverRegistered`] when no driver has been
    /// registered yet.
    pub async fn connect() -> Result<Self, DatabaseError> {
        Self::connect_with_scope(None).await
    }

    /// Connects using the default driver and an optional scope.
    ///
    /// `scope` is optional and defaults to `None`: `None` selects the
    /// driver's default scope (`[<driver>]`), `Some(scope)` selects the named
    /// scope `[<driver>.<scope>]`; it is passed through to
    /// [`Driver::connect`](crate::Driver::connect).
    ///
    /// Returns [`DatabaseError::NoDriverRegistered`] when no driver has been
    /// registered yet.
    pub async fn connect_with_scope(scope: Option<&str>) -> Result<Self, DatabaseError> {
        let driver = default_driver().ok_or(DatabaseError::NoDriverRegistered)?;
        Self::open(driver, scope).await
    }

    /// Connects through the driver registered under `driver` using its default
    /// scope (`None`).
    ///
    /// Shorthand for
    /// [`connect_driver_with_scope(driver, None)`](Self::connect_driver_with_scope).
    /// Returns [`DatabaseError::DriverNotFound`] when no driver is registered
    /// under `driver`.
    pub async fn connect_driver(driver: &str) -> Result<Self, DatabaseError> {
        Self::connect_driver_with_scope(driver, None).await
    }

    /// Connects through the driver registered under `driver` using an optional
    /// scope.
    ///
    /// `driver` is the registered driver name such as `"mysql"` or
    /// `"postgres"`. `scope` is optional and defaults to `None`: `None` selects
    /// the driver's default scope (`[<driver>]`), `Some(scope)` selects the
    /// named scope `[<driver>.<scope>]`; it is passed through to
    /// [`Driver::connect`](crate::Driver::connect).
    ///
    /// Returns [`DatabaseError::DriverNotFound`] when no driver is registered
    /// under `driver`.
    pub async fn connect_driver_with_scope(
        driver: &str,
        scope: Option<&str>,
    ) -> Result<Self, DatabaseError> {
        let driver = registered_driver(driver).ok_or_else(|| DatabaseError::DriverNotFound {
            name: driver.to_string(),
        })?;
        Self::open(driver, scope).await
    }

    async fn open(driver: &'static dyn Driver, scope: Option<&str>) -> Result<Self, DatabaseError> {
        let inner = driver.connect(scope).await?;
        Ok(Self {
            inner: Arc::from(inner),
        })
    }

    /// SQL dialect used to compile queries executed by the pool.
    pub fn dialect(&self) -> Dialect {
        self.inner.dialect()
    }

    /// Acquires a dedicated connection from the pool.
    pub async fn acquire(&self) -> Result<Connection, DatabaseError> {
        Ok(Connection {
            inner: self.inner.acquire().await?,
        })
    }

    /// Starts a transaction backed by a pooled connection.
    pub async fn begin_transaction(&self) -> Result<Transaction<'_>, DatabaseError> {
        Ok(Transaction {
            inner: self.inner.begin_transaction().await?,
        })
    }
}

impl Executor for Pool {
    type Row = OwnedRow;

    async fn execute(&mut self, query: &Fragment) -> Result<ExecuteResult, Error> {
        self.inner.execute(query).await
    }

    async fn query_raw(&mut self, query: &Fragment) -> Result<Vec<OwnedRow>, Error> {
        self.inner.query_raw(query).await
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
    pub async fn begin_transaction(&mut self) -> Result<Transaction<'_>, DatabaseError> {
        Ok(Transaction {
            inner: self.inner.begin_transaction().await?,
        })
    }
}

impl Executor for Connection {
    type Row = OwnedRow;

    async fn execute(&mut self, query: &Fragment) -> Result<ExecuteResult, Error> {
        self.inner.execute(query).await
    }

    async fn query_raw(&mut self, query: &Fragment) -> Result<Vec<OwnedRow>, Error> {
        self.inner.query_raw(query).await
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
    pub async fn commit(self) -> Result<(), DatabaseError> {
        self.inner.commit().await
    }

    /// Rolls back the transaction.
    pub async fn rollback(self) -> Result<(), DatabaseError> {
        self.inner.rollback().await
    }
}

impl Executor for Transaction<'_> {
    type Row = OwnedRow;

    async fn execute(&mut self, query: &Fragment) -> Result<ExecuteResult, Error> {
        self.inner.execute(query).await
    }

    async fn query_raw(&mut self, query: &Fragment) -> Result<Vec<OwnedRow>, Error> {
        self.inner.query_raw(query).await
    }
}

#[cfg(test)]
mod test {
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::{Arc, Mutex};

    use super::*;
    use crate::args;
    use crate::backend::{BoxFuture, ConnectionBackend, PoolBackend, TransactionBackend};
    use crate::fragment::CompiledQuery;
    use crate::registry::{Driver, default_driver, register_driver, registered_driver};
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
            scope: Option<&'a str>,
        ) -> BoxFuture<'a, Result<Box<dyn PoolBackend>, DatabaseError>> {
            Box::pin(async move {
                if scope == Some("missing") {
                    return Err(DatabaseError::backend(std::io::Error::other(
                        "unknown scope",
                    )));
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

        fn query_raw<'a>(
            &'a self,
            query: &'a Fragment,
        ) -> BoxFuture<'a, Result<Vec<OwnedRow>, Error>> {
            Box::pin(async move {
                self.state.record(self.dialect, query)?;
                Ok(self.state.rows.clone())
            })
        }

        fn acquire<'a>(
            &'a self,
        ) -> BoxFuture<'a, Result<Box<dyn ConnectionBackend>, DatabaseError>> {
            Box::pin(async move {
                Ok(Box::new(MockConnection {
                    dialect: self.dialect,
                    state: self.state.clone(),
                }) as Box<dyn ConnectionBackend>)
            })
        }

        fn begin_transaction<'a>(
            &'a self,
        ) -> BoxFuture<'a, Result<Box<dyn TransactionBackend + 'a>, DatabaseError>> {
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

        fn query_raw<'a>(
            &'a mut self,
            query: &'a Fragment,
        ) -> BoxFuture<'a, Result<Vec<OwnedRow>, Error>> {
            Box::pin(async move {
                self.state.record(self.dialect, query)?;
                Ok(self.state.rows.clone())
            })
        }

        fn begin_transaction<'a>(
            &'a mut self,
        ) -> BoxFuture<'a, Result<Box<dyn TransactionBackend + 'a>, DatabaseError>> {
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

        fn query_raw<'a>(
            &'a mut self,
            query: &'a Fragment,
        ) -> BoxFuture<'a, Result<Vec<OwnedRow>, Error>> {
            Box::pin(async move {
                self.state.record(self.dialect, query)?;
                Ok(self.state.rows.clone())
            })
        }

        fn commit<'a>(self: Box<Self>) -> BoxFuture<'a, Result<(), DatabaseError>>
        where
            Self: 'a,
        {
            let mut this = *self;
            this.finished = true;
            this.state.commits.fetch_add(1, Ordering::SeqCst);
            Box::pin(async { Ok(()) })
        }

        fn rollback<'a>(self: Box<Self>) -> BoxFuture<'a, Result<(), DatabaseError>>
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

    #[test]
    fn connect_uses_the_default_driver() -> Result<(), String> {
        let state = Arc::new(MockState::default());
        register_mock("test-facade-default", Dialect::MySql, state)?;
        let default = default_driver().ok_or_else(|| "expected a default driver".to_string())?;

        block_on(async {
            let pool = Pool::connect().await.map_err(|error| error.to_string())?;
            ensure_eq(pool.dialect(), default.dialect())?;

            let error = Pool::connect_with_scope(Some("missing"))
                .await
                .err()
                .ok_or_else(|| "expected backend error".to_string())?;
            if !matches!(
                &error,
                DatabaseError::Backend { source } if source.to_string() == "unknown scope"
            ) {
                return Err(format!("expected backend error, got {error:?}"));
            }
            Ok::<(), String>(())
        })
    }

    #[derive(serde::Deserialize)]
    struct MockItem {
        id: i64,
        title: String,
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
        let error = block_on(Pool::connect_driver("test-facade-unregistered"))
            .err()
            .ok_or_else(|| "expected DriverNotFound".to_string())?;
        if !matches!(
            error,
            DatabaseError::DriverNotFound { ref name } if name == "test-facade-unregistered"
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
            Err(DatabaseError::DriverAlreadyRegistered { ref name }) if name == "test-facade-dup"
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

        let error = block_on(Pool::connect_driver_with_scope(
            "test-facade-error",
            Some("missing"),
        ))
        .err()
        .ok_or_else(|| "expected backend error".to_string())?;
        if !matches!(
            &error,
            DatabaseError::Backend { source } if source.to_string() == "unknown scope"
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
            block_on(Pool::connect_driver("test-facade-pool")).map_err(|e| e.to_string())?;
        let mut cloned = pool.clone();
        ensure_eq(pool.dialect(), Dialect::MySql)?;

        let mut query = Fragment::new("select id, title from news where is_publish = {publish}");
        query.bind(args![publish = true]);

        let result = block_on(pool.execute(&query)).map_err(|e| e.to_string())?;
        ensure_eq(
            result,
            ExecuteResult {
                affected_rows: 2,
                last_insert_id: Some(9),
            },
        )?;

        let future = pool.query_raw(&query);
        assert_send(&future);
        let rows = block_on(future).map_err(|e| e.to_string())?;
        ensure_eq(rows.len(), 1)?;
        ensure_eq(rows[0].get::<i64>("id").ok(), Some(7))?;
        ensure_eq(
            rows[0].get::<String>("title").ok(),
            Some("hello".to_string()),
        )?;

        let row = block_on(pool.query_one_raw(&query))
            .map_err(|e| e.to_string())?
            .ok_or_else(|| "expected one raw row".to_string())?;
        ensure_eq(row.get::<i64>("id").ok(), Some(7))?;

        let items = block_on(pool.query::<MockItem>(&query)).map_err(|e| e.to_string())?;
        ensure_eq(items.len(), 1)?;
        ensure_eq(items[0].id, 7)?;
        ensure_eq(items[0].title.as_str(), "hello")?;

        let item = block_on(pool.query_one::<MockItem>(&query))
            .map_err(|e| e.to_string())?
            .ok_or_else(|| "expected one mapped row".to_string())?;
        ensure_eq(item.id, 7)?;

        // A clone shares the same backend state.
        block_on(cloned.execute(&query)).map_err(|e| e.to_string())?;

        let recorded = state.compiled();
        ensure_eq(recorded.len(), 6)?;
        ensure_eq(
            recorded[0].sql.as_str(),
            "select id, title from news where is_publish = ?",
        )?;
        ensure_eq(recorded[0].values.clone(), vec![Value::Bool(true)])?;
        Ok(())
    }

    #[test]
    fn returns_none_and_empty_rows_for_empty_results() -> Result<(), String> {
        let state = Arc::new(MockState::default());
        register_mock("test-facade-empty", Dialect::MySql, state)?;

        block_on(async {
            let mut pool = Pool::connect_driver("test-facade-empty")
                .await
                .map_err(|error| error.to_string())?;
            let query = Fragment::new("select id from news");

            let row = pool
                .query_one_raw(&query)
                .await
                .map_err(|error| error.to_string())?;
            if row.is_some() {
                return Err("expected None for empty raw result".to_string());
            }
            let item = pool
                .query_one::<MockItem>(&query)
                .await
                .map_err(|error| error.to_string())?;
            if item.is_some() {
                return Err("expected None for empty mapped result".to_string());
            }
            let items = pool
                .query::<MockItem>(&query)
                .await
                .map_err(|error| error.to_string())?;
            if !items.is_empty() {
                return Err("expected empty Vec for empty result".to_string());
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
            let pool = Pool::connect_driver("test-facade-flow")
                .await
                .map_err(|error| error.to_string())?;
            ensure_eq(pool.dialect(), Dialect::Postgres)?;

            let mut connection = pool.acquire().await.map_err(|error| error.to_string())?;
            ensure_eq(connection.dialect(), Dialect::Postgres)?;

            let mut query = Fragment::new("insert into news (title) values ({title})");
            query.bind(args![title = "hello"]);

            let result = connection
                .execute(&query)
                .await
                .map_err(|error| error.to_string())?;
            ensure_eq(result.affected_rows, 1)?;

            let rows = connection
                .query_raw(&query)
                .await
                .map_err(|error| error.to_string())?;
            ensure_eq(rows.len(), 1)?;

            let mut transaction = connection
                .begin_transaction()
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
                .begin_transaction()
                .await
                .map_err(|error| error.to_string())?;
            transaction
                .rollback()
                .await
                .map_err(|error| error.to_string())?;
            ensure_eq(state.rollbacks.load(Ordering::SeqCst), 1)?;

            {
                let mut transaction = connection
                    .begin_transaction()
                    .await
                    .map_err(|error| error.to_string())?;
                let rows = transaction
                    .query_raw(&query)
                    .await
                    .map_err(|error| error.to_string())?;
                ensure_eq(rows.len(), 1)?;
            }
            ensure_eq(state.rollbacks.load(Ordering::SeqCst), 2)?;

            let mut transaction = pool
                .begin_transaction()
                .await
                .map_err(|error| error.to_string())?;
            let row = transaction
                .query_one_raw(&query)
                .await
                .map_err(|error| error.to_string())?
                .ok_or_else(|| "expected one raw row".to_string())?;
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

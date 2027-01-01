//! Driver-facing backend traits behind the [`Pool`](crate::Pool),
//! [`Connection`](crate::Connection), and [`Transaction`](crate::Transaction)
//! facade.

use std::future::Future;
use std::pin::Pin;

use crate::dialect::Dialect;
use crate::error::{DatabaseError, Error};
use crate::fragment::Fragment;
use crate::result::ExecuteResult;
use crate::row::OwnedRow;

/// Boxed `Send` future used by [`Driver`](crate::Driver) and the backend traits.
pub type BoxFuture<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;

/// Driver implementation behind [`Pool`](crate::Pool).
///
/// A pool compiles each [`Fragment`] with its own [`dialect`](PoolBackend::dialect)
/// and executes the compiled query; it is shared across tasks through `Arc`.
pub trait PoolBackend: Send + Sync {
    /// SQL dialect used to compile queries executed by the pool.
    fn dialect(&self) -> Dialect;

    /// Executes a statement that does not return rows.
    ///
    /// Errors may be compile-domain (the fragment does not compile) or
    /// database-domain (the backend failed).
    fn execute<'a>(&'a self, query: &'a Fragment) -> BoxFuture<'a, Result<ExecuteResult, Error>>;

    /// Executes a query and returns all rows.
    fn query_raw<'a>(&'a self, query: &'a Fragment) -> BoxFuture<'a, Result<Vec<OwnedRow>, Error>>;

    /// Acquires a dedicated connection from the pool.
    fn acquire<'a>(&'a self) -> BoxFuture<'a, Result<Box<dyn ConnectionBackend>, DatabaseError>>;

    /// Starts a transaction, borrowing the pool for `'a`.
    fn begin_transaction<'a>(
        &'a self,
    ) -> BoxFuture<'a, Result<Box<dyn TransactionBackend + 'a>, DatabaseError>>;
}

/// Driver implementation behind [`Connection`](crate::Connection).
pub trait ConnectionBackend: Send {
    /// SQL dialect used to compile queries executed on the connection.
    fn dialect(&self) -> Dialect;

    /// Executes a statement that does not return rows.
    fn execute<'a>(
        &'a mut self,
        query: &'a Fragment,
    ) -> BoxFuture<'a, Result<ExecuteResult, Error>>;

    /// Executes a query and returns all rows.
    fn query_raw<'a>(
        &'a mut self,
        query: &'a Fragment,
    ) -> BoxFuture<'a, Result<Vec<OwnedRow>, Error>>;

    /// Starts a transaction on this connection, borrowing it for `'a`.
    fn begin_transaction<'a>(
        &'a mut self,
    ) -> BoxFuture<'a, Result<Box<dyn TransactionBackend + 'a>, DatabaseError>>;
}

/// Driver implementation behind [`Transaction`](crate::Transaction).
///
/// Dropping a transaction backend without calling
/// [`commit`](TransactionBackend::commit) or
/// [`rollback`](TransactionBackend::rollback) must roll back the open
/// transaction, because [`Transaction`](crate::Transaction) has no drop hook of
/// its own.
pub trait TransactionBackend: Send {
    /// SQL dialect used to compile queries executed in the transaction.
    fn dialect(&self) -> Dialect;

    /// Executes a statement that does not return rows.
    fn execute<'a>(
        &'a mut self,
        query: &'a Fragment,
    ) -> BoxFuture<'a, Result<ExecuteResult, Error>>;

    /// Executes a query and returns all rows.
    fn query_raw<'a>(
        &'a mut self,
        query: &'a Fragment,
    ) -> BoxFuture<'a, Result<Vec<OwnedRow>, Error>>;

    /// Commits the transaction and consumes the backend.
    fn commit<'a>(self: Box<Self>) -> BoxFuture<'a, Result<(), DatabaseError>>
    where
        Self: 'a;

    /// Rolls back the transaction and consumes the backend.
    fn rollback<'a>(self: Box<Self>) -> BoxFuture<'a, Result<(), DatabaseError>>
    where
        Self: 'a;
}

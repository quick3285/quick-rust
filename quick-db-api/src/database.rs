use std::future::Future;

use crate::dialect::Dialect;
use crate::error::Error;
use crate::fragment::Fragment;
use crate::result::ExecuteResult;
use crate::row::Row;

/// Database driver marker describing its name and SQL dialect.
pub trait Database {
    /// Driver name, such as `"mysql"` or `"postgres"`.
    const NAME: &'static str;
    /// SQL dialect used to compile [`Fragment`] text.
    const DIALECT: Dialect;
}

/// Asynchronous query execution shared by pools, connections, and transactions.
///
/// Methods take `&mut self` so connections and transactions can own their
/// session exclusively. Pools are cheap to clone; give each task its own clone.
/// Implementors only need to provide [`execute`](Executor::execute) and
/// [`fetch_all`](Executor::fetch_all); the single-row helpers have defaults.
pub trait Executor: Send {
    /// Row type returned by queries.
    type Row: Row;

    /// Executes a statement that does not return rows.
    fn execute<'a>(
        &'a mut self,
        query: &'a Fragment,
    ) -> impl Future<Output = Result<ExecuteResult, Error>> + Send + 'a;

    /// Executes a query and returns all rows.
    fn fetch_all<'a>(
        &'a mut self,
        query: &'a Fragment,
    ) -> impl Future<Output = Result<Vec<Self::Row>, Error>> + Send + 'a;

    /// Executes a query and returns the first row, or [`Error::RowNotFound`]
    /// when the result is empty.
    fn fetch_one<'a>(
        &'a mut self,
        query: &'a Fragment,
    ) -> impl Future<Output = Result<Self::Row, Error>> + Send + 'a {
        async move {
            self.fetch_all(query)
                .await?
                .into_iter()
                .next()
                .ok_or(Error::RowNotFound)
        }
    }

    /// Executes a query and returns the first row, or `None` when the result is
    /// empty.
    fn fetch_optional<'a>(
        &'a mut self,
        query: &'a Fragment,
    ) -> impl Future<Output = Result<Option<Self::Row>, Error>> + Send + 'a {
        async move { Ok(self.fetch_all(query).await?.into_iter().next()) }
    }
}

#[cfg(test)]
mod test {
    use super::*;
    use crate::fragment::CompiledQuery;
    use crate::params;
    use crate::test_support::{block_on, ensure_eq};
    use crate::value::Value;
    use crate::{Column, Dialect, Fragment};

    struct MockDatabase;

    impl Database for MockDatabase {
        const NAME: &'static str = "mock";
        const DIALECT: Dialect = Dialect::MySql;
    }

    #[derive(Clone, Debug)]
    struct MockRow {
        columns: Vec<Column>,
        values: Vec<Value>,
    }

    impl Row for MockRow {
        fn columns(&self) -> &[Column] {
            &self.columns
        }

        fn value(&self, index: usize) -> Result<Value, Error> {
            self.values
                .get(index)
                .cloned()
                .ok_or(Error::ColumnOutOfRange {
                    index,
                    count: self.values.len(),
                })
        }
    }

    struct MockExecutor {
        rows: Vec<MockRow>,
        last_query: Option<CompiledQuery>,
    }

    impl Executor for MockExecutor {
        type Row = MockRow;

        async fn execute(&mut self, query: &Fragment) -> Result<ExecuteResult, Error> {
            self.last_query = Some(query.compile_for::<MockDatabase>()?);
            Ok(ExecuteResult {
                affected_rows: 1,
                last_insert_id: Some(42),
            })
        }

        async fn fetch_all(&mut self, query: &Fragment) -> Result<Vec<Self::Row>, Error> {
            self.last_query = Some(query.compile_for::<MockDatabase>()?);
            Ok(self.rows.clone())
        }
    }

    fn mock_row() -> MockRow {
        MockRow {
            columns: vec![Column::new("id")],
            values: vec![Value::Int(3)],
        }
    }

    fn assert_send<T: Send>(value: &T) -> &T {
        value
    }

    #[test]
    fn exposes_database_metadata() -> Result<(), String> {
        ensure_eq(MockDatabase::NAME, "mock")?;
        ensure_eq(MockDatabase::DIALECT, Dialect::MySql)?;
        let compiled = Fragment::new("select 1")
            .compile_for::<MockDatabase>()
            .map_err(|error| error.to_string())?;
        ensure_eq(compiled.sql, "select 1".to_string())?;
        Ok(())
    }

    #[test]
    fn executes_and_fetches_through_executor() -> Result<(), String> {
        let mut executor = MockExecutor {
            rows: vec![mock_row()],
            last_query: None,
        };
        let mut query = Fragment::new("select id from news where id = :id");
        query.bind(params! { id: 3 });

        let result = block_on(executor.execute(&query)).map_err(|error| error.to_string())?;
        ensure_eq(result.affected_rows, 1)?;
        ensure_eq(result.last_insert_id, Some(42))?;
        ensure_eq(
            executor.last_query.as_ref().map(|query| query.sql.as_str()),
            Some("select id from news where id = ?"),
        )?;

        let future = executor.fetch_all(&query);
        assert_send(&future);
        let rows = block_on(future).map_err(|error| error.to_string())?;
        ensure_eq(rows.len(), 1)?;
        ensure_eq(rows[0].get::<i64>("id").ok(), Some(3))?;

        let row = block_on(executor.fetch_one(&query)).map_err(|error| error.to_string())?;
        ensure_eq(row.get::<i64>("id").ok(), Some(3))?;

        let optional =
            block_on(executor.fetch_optional(&query)).map_err(|error| error.to_string())?;
        ensure_eq(optional.is_some(), true)?;

        executor.rows.clear();
        if !matches!(
            block_on(executor.fetch_one(&query)),
            Err(Error::RowNotFound)
        ) {
            return Err("expected RowNotFound".to_string());
        }
        let optional =
            block_on(executor.fetch_optional(&query)).map_err(|error| error.to_string())?;
        if optional.is_some() {
            return Err("expected None for empty result".to_string());
        }
        Ok(())
    }
}

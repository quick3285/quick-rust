use std::future::Future;

use serde::de::DeserializeOwned;

use crate::dialect::Dialect;
use crate::error::{Error, MappingError};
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
///
/// Implementors only need to provide [`execute`](Executor::execute) and
/// [`query_raw`](Executor::query_raw); the struct-mapping methods build on
/// [`query_raw`](Executor::query_raw) and serde.
///
/// Returned errors are in the three [`Error`] domains: [`Error::Compile`] when
/// the fragment cannot be compiled, [`Error::Database`] when the backend fails,
/// and [`Error::Mapping`] when a row cannot be mapped into `T`.
///
/// An empty result is not an error: [`query_one`](Executor::query_one) and
/// [`query_one_raw`](Executor::query_one_raw) return `None`, and
/// [`query`](Executor::query) returns an empty `Vec`.
pub trait Executor: Send {
    /// Row type returned by raw queries.
    type Row: Row;

    /// Executes a statement that does not return rows.
    fn execute<'a>(
        &'a mut self,
        query: &'a Fragment,
    ) -> impl Future<Output = Result<ExecuteResult, Error>> + Send + 'a;

    /// Executes a query and returns every raw row.
    fn query_raw<'a>(
        &'a mut self,
        query: &'a Fragment,
    ) -> impl Future<Output = Result<Vec<Self::Row>, Error>> + Send + 'a;

    /// Executes a query and maps every row into `T` with serde.
    ///
    /// The row is presented as a map from column name to value, so `T` is
    /// usually a struct deriving `serde::Deserialize` whose fields match result
    /// columns by name (`#[serde(rename = "column")]`, `default`, `with`, and
    /// other serde attributes apply). Extra columns are ignored, a missing
    /// column yields [`MappingError::ColumnNotFound`], and an incompatible cell
    /// yields [`MappingError::TypeMismatch`] or [`MappingError::Deserialize`].
    /// An empty result yields an empty `Vec`.
    fn query<'a, T>(
        &'a mut self,
        query: &'a Fragment,
    ) -> impl Future<Output = Result<Vec<T>, Error>> + Send + 'a
    where
        T: DeserializeOwned,
    {
        async move {
            let rows = self.query_raw(query).await?;
            let mapped = rows
                .into_iter()
                .map(|row| {
                    let row = row.into_owned_row()?;
                    crate::de::from_row(row)
                })
                .collect::<Result<Vec<T>, MappingError>>()?;
            Ok(mapped)
        }
    }

    /// Executes a query and returns the first raw row, or `None` when the
    /// result is empty.
    fn query_one_raw<'a>(
        &'a mut self,
        query: &'a Fragment,
    ) -> impl Future<Output = Result<Option<Self::Row>, Error>> + Send + 'a {
        async move { Ok(self.query_raw(query).await?.into_iter().next()) }
    }

    /// Executes a query and maps the first row into `T`, or returns `None` when
    /// the result is empty.
    fn query_one<'a, T>(
        &'a mut self,
        query: &'a Fragment,
    ) -> impl Future<Output = Result<Option<T>, Error>> + Send + 'a
    where
        T: DeserializeOwned,
    {
        async move {
            let mapped = self
                .query_raw(query)
                .await?
                .into_iter()
                .next()
                .map(|row| {
                    let row = row.into_owned_row()?;
                    crate::de::from_row(row)
                })
                .transpose()?;
            Ok(mapped)
        }
    }
}

#[cfg(test)]
mod test {
    use super::*;
    use crate::bindings::Bindings;
    use crate::error::CompileError;
    use crate::fragment::CompiledQuery;
    use crate::test_support::{block_on, ensure_eq};
    use crate::value::Value;
    use crate::{Column, Dialect, Fragment, args};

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

        fn value(&self, index: usize) -> Result<Value, MappingError> {
            self.values
                .get(index)
                .cloned()
                .ok_or(MappingError::ColumnOutOfRange {
                    index,
                    count: self.values.len(),
                })
        }
    }

    #[derive(serde::Deserialize)]
    struct MockUser {
        id: i64,
    }

    #[derive(serde::Deserialize)]
    struct RenamedUser {
        #[serde(rename = "id")]
        user_id: i64,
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

        async fn query_raw(&mut self, query: &Fragment) -> Result<Vec<Self::Row>, Error> {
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
    fn compiles_fragments_through_executor() -> Result<(), String> {
        let mut executor = MockExecutor {
            rows: vec![mock_row()],
            last_query: None,
        };
        let mut query = Fragment::new("select id from news where id = {id}");
        query.bind(args![id = 3]);
        block_on(executor.execute(&query)).map_err(|error| error.to_string())?;
        ensure_eq(
            executor.last_query.as_ref().map(|query| query.sql.as_str()),
            Some("select id from news where id = ?"),
        )?;

        let broken = Fragment::new("select id from news where id = {id}");
        if !matches!(
            block_on(executor.execute(&broken)),
            Err(Error::Compile(CompileError::MissingParam { ref name })) if name == "id"
        ) {
            return Err("expected compile-domain error from execute".to_string());
        }
        if !matches!(
            block_on(executor.query_raw(&broken)),
            Err(Error::Compile(CompileError::MissingParam { ref name })) if name == "id"
        ) {
            return Err("expected compile-domain error from query_raw".to_string());
        }
        Ok(())
    }

    #[test]
    fn executes_and_queries_through_executor() -> Result<(), String> {
        let mut executor = MockExecutor {
            rows: vec![mock_row()],
            last_query: None,
        };
        let mut query: Fragment = Fragment::new("select id from news where id = {id}");
        query.bind(Bindings::new().bind("id", 3));

        let result = block_on(executor.execute(&query)).map_err(|error| error.to_string())?;
        ensure_eq(result.affected_rows, 1)?;
        ensure_eq(result.last_insert_id, Some(42))?;

        let future = executor.query_raw(&query);
        assert_send(&future);
        let rows = block_on(future).map_err(|error| error.to_string())?;
        ensure_eq(rows.len(), 1)?;
        ensure_eq(rows[0].get::<i64>("id").ok(), Some(3))?;

        let row = block_on(executor.query_one_raw(&query))
            .map_err(|error| error.to_string())?
            .ok_or_else(|| "expected one raw row".to_string())?;
        ensure_eq(row.get::<i64>("id").ok(), Some(3))?;

        executor.rows.clear();
        let row = block_on(executor.query_one_raw(&query)).map_err(|error| error.to_string())?;
        if row.is_some() {
            return Err("expected None for empty raw result".to_string());
        }
        Ok(())
    }

    #[test]
    fn maps_rows_into_structs_through_serde() -> Result<(), String> {
        let mut executor = MockExecutor {
            rows: vec![mock_row(), mock_row()],
            last_query: None,
        };
        let query = Fragment::new("select id from news");

        let users =
            block_on(executor.query::<MockUser>(&query)).map_err(|error| error.to_string())?;
        ensure_eq(users.len(), 2)?;
        ensure_eq(users[0].id, 3)?;
        ensure_eq(users[1].id, 3)?;

        let one = block_on(executor.query_one::<MockUser>(&query))
            .map_err(|error| error.to_string())?
            .ok_or_else(|| "expected one mapped row".to_string())?;
        ensure_eq(one.id, 3)?;

        executor.rows.clear();
        let one =
            block_on(executor.query_one::<MockUser>(&query)).map_err(|error| error.to_string())?;
        if one.is_some() {
            return Err("expected None for empty mapped result".to_string());
        }
        ensure_eq(
            block_on(executor.query::<MockUser>(&query))
                .map_err(|error| error.to_string())?
                .len(),
            0,
        )?;
        Ok(())
    }

    #[test]
    fn propagates_row_mapping_errors() -> Result<(), String> {
        let mut executor = MockExecutor {
            rows: vec![MockRow {
                columns: vec![Column::new("id")],
                values: vec![Value::Text("not an integer".to_string())],
            }],
            last_query: None,
        };
        let query = Fragment::new("select id from news");
        if !matches!(
            block_on(executor.query::<MockUser>(&query)),
            Err(Error::Mapping(MappingError::TypeMismatch {
                expected: "i64",
                actual: "text"
            }))
        ) {
            return Err("expected Mapping(TypeMismatch) from query".to_string());
        }
        if !matches!(
            block_on(executor.query_one::<MockUser>(&query)),
            Err(Error::Mapping(MappingError::TypeMismatch {
                expected: "i64",
                actual: "text"
            }))
        ) {
            return Err("expected Mapping(TypeMismatch) from query_one".to_string());
        }
        Ok(())
    }

    #[test]
    fn deserializes_rows_through_serde() -> Result<(), String> {
        let user: MockUser = crate::de::from_row(
            mock_row()
                .into_owned_row()
                .map_err(|error| error.to_string())?,
        )
        .map_err(|error| error.to_string())?;
        ensure_eq(user.id, 3)?;

        let renamed: RenamedUser = crate::de::from_row(
            mock_row()
                .into_owned_row()
                .map_err(|error| error.to_string())?,
        )
        .map_err(|error| error.to_string())?;
        ensure_eq(renamed.user_id, 3)?;
        Ok(())
    }
}

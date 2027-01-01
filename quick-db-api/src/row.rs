use crate::error::MappingError;
use crate::value::{FromValue, Value};

/// Column metadata of a result row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Column {
    /// Column name as returned by the database.
    pub name: String,
}

impl Column {
    /// Creates column metadata with the given name.
    pub fn new(name: impl Into<String>) -> Self {
        Self { name: name.into() }
    }
}

/// Read-only access to one query result row.
///
/// Drivers implement [`columns`](Row::columns) and [`value`](Row::value); the
/// remaining methods are provided defaults that convert [`Value`] into concrete
/// Rust types through [`FromValue`].
pub trait Row {
    /// Column metadata in select order.
    fn columns(&self) -> &[Column];

    /// Returns the cell value at zero-based `index`.
    fn value(&self, index: usize) -> Result<Value, MappingError>;

    /// Returns the zero-based index of a column name.
    fn index_of(&self, name: &str) -> Option<usize> {
        self.columns().iter().position(|column| column.name == name)
    }

    /// Returns the cell value of a named column.
    fn value_by_name(&self, name: &str) -> Result<Value, MappingError> {
        let index = self
            .index_of(name)
            .ok_or_else(|| MappingError::ColumnNotFound {
                name: name.to_string(),
            })?;
        self.value(index)
    }

    /// Reads a named column and converts it to `T`.
    fn get<T: FromValue>(&self, name: &str) -> Result<T, MappingError> {
        T::from_value(self.value_by_name(name)?)
    }

    /// Reads a column by index and converts it to `T`.
    fn get_at<T: FromValue>(&self, index: usize) -> Result<T, MappingError> {
        T::from_value(self.value(index)?)
    }

    /// Reads a named column; SQL NULL becomes `None`.
    fn get_optional<T: FromValue>(&self, name: &str) -> Result<Option<T>, MappingError> {
        Option::<T>::from_value(self.value_by_name(name)?)
    }

    /// Consumes the row into an [`OwnedRow`], cloning cells when the row is not
    /// already owned. Used by struct-mapping queries to move values out.
    fn into_owned_row(self) -> Result<OwnedRow, MappingError>
    where
        Self: Sized,
    {
        let columns = self.columns().to_vec();
        let mut values = Vec::with_capacity(columns.len());
        for index in 0..columns.len() {
            values.push(self.value(index)?);
        }
        Ok(OwnedRow::new(columns, values))
    }
}

/// Owned row returned by the API facade ([`Pool`](crate::Pool),
/// [`Connection`](crate::Connection), [`Transaction`](crate::Transaction)).
///
/// Drivers build it from column metadata and decoded [`Value`] cells; callers
/// read it through the [`Row`] trait.
#[derive(Debug, Clone, PartialEq)]
pub struct OwnedRow {
    columns: Vec<Column>,
    values: Vec<Value>,
}

impl OwnedRow {
    /// Builds a row from column metadata and cell values in select order.
    pub fn new(columns: Vec<Column>, values: Vec<Value>) -> Self {
        Self { columns, values }
    }

    /// Splits the row into its column metadata and cell values.
    pub(crate) fn into_parts(self) -> (Vec<Column>, Vec<Value>) {
        (self.columns, self.values)
    }
}

impl Row for OwnedRow {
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

    fn into_owned_row(self) -> Result<OwnedRow, MappingError> {
        Ok(self)
    }
}

#[cfg(test)]
mod test {
    use super::*;
    use crate::test_support::ensure_eq;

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

    fn row() -> MockRow {
        MockRow {
            columns: vec![Column::new("id"), Column::new("title"), Column::new("pic")],
            values: vec![Value::Int(7), Value::Text("hello".to_string()), Value::Null],
        }
    }

    #[test]
    fn reads_columns_by_name_and_index() -> Result<(), String> {
        let row = row();
        ensure_eq(row.columns().len(), 3)?;
        ensure_eq(row.index_of("title"), Some(1))?;
        ensure_eq(row.index_of("missing"), None)?;
        ensure_eq(row.get::<i64>("id").ok(), Some(7))?;
        ensure_eq(row.get::<String>("title").ok(), Some("hello".to_string()))?;
        ensure_eq(row.get_at::<i64>(0).ok(), Some(7))?;
        ensure_eq(row.value_by_name("pic").ok(), Some(Value::Null))?;
        Ok(())
    }

    #[test]
    fn reads_optional_columns() -> Result<(), String> {
        let row = row();
        ensure_eq(row.get_optional::<String>("pic").ok(), Some(None))?;
        ensure_eq(
            row.get_optional::<String>("title").ok(),
            Some(Some("hello".to_string())),
        )?;
        Ok(())
    }

    #[test]
    fn reports_column_and_type_errors() -> Result<(), String> {
        let row = row();
        if !matches!(
            row.value_by_name("missing"),
            Err(MappingError::ColumnNotFound { ref name }) if name == "missing"
        ) {
            return Err("expected ColumnNotFound".to_string());
        }
        if !matches!(
            row.value(9),
            Err(MappingError::ColumnOutOfRange { index: 9, count: 3 })
        ) {
            return Err("expected ColumnOutOfRange".to_string());
        }
        if !matches!(
            row.get::<i64>("title"),
            Err(MappingError::TypeMismatch {
                expected: "i64",
                actual: "text"
            })
        ) {
            return Err("expected TypeMismatch".to_string());
        }
        Ok(())
    }
}

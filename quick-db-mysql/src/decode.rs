//! Decoding of `sqlx` MySQL rows into `quick-db-api` values.

use chrono::{NaiveDate, NaiveDateTime};
use quick_db_api::{Column, Error, OwnedRow, Value};
use sqlx::mysql::types::MySqlTime;
use sqlx::mysql::{MySql, MySqlRow, MySqlValueRef};
use sqlx::types::BigDecimal;
use sqlx::{Column as _, Decode, Row as _, TypeInfo, ValueRef as _};

use crate::error::MysqlError;

/// Broad value class inferred from a MySQL column type name.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ColumnKind {
    Int,
    Uint,
    Float,
    Decimal,
    Date,
    Time,
    DateTime,
    Text,
    Bytes,
    Unknown,
}

/// Maps a `MySqlTypeInfo::name()` string to the [`Value`] kind used to decode it.
pub(crate) fn classify(type_name: &str) -> ColumnKind {
    match type_name {
        "TINYINT" | "SMALLINT" | "MEDIUMINT" | "INT" | "BIGINT" | "BOOLEAN" => ColumnKind::Int,
        "TINYINT UNSIGNED" | "SMALLINT UNSIGNED" | "MEDIUMINT UNSIGNED" | "INT UNSIGNED"
        | "BIGINT UNSIGNED" | "YEAR" | "BIT" => ColumnKind::Uint,
        "FLOAT" | "DOUBLE" => ColumnKind::Float,
        "DECIMAL" => ColumnKind::Decimal,
        "DATE" => ColumnKind::Date,
        "TIME" => ColumnKind::Time,
        "DATETIME" | "TIMESTAMP" => ColumnKind::DateTime,
        "CHAR" | "VARCHAR" | "TINYTEXT" | "TEXT" | "MEDIUMTEXT" | "LONGTEXT" | "ENUM" | "SET"
        | "JSON" => ColumnKind::Text,
        "BINARY" | "VARBINARY" | "TINYBLOB" | "BLOB" | "MEDIUMBLOB" | "LONGBLOB" | "GEOMETRY"
        | "VECTOR" => ColumnKind::Bytes,
        _ => ColumnKind::Unknown,
    }
}

/// Converts one `sqlx` row into an [`OwnedRow`].
pub(crate) fn decode_row(row: &MySqlRow) -> Result<OwnedRow, Error> {
    let source_columns = row.columns();
    let mut columns = Vec::with_capacity(source_columns.len());
    let mut values = Vec::with_capacity(source_columns.len());

    for (index, column) in source_columns.iter().enumerate() {
        let name = column.name();
        columns.push(Column::new(name));
        values.push(decode_cell(
            row,
            index,
            name,
            classify(column.type_info().name()),
        )?);
    }

    Ok(OwnedRow::new(columns, values))
}

fn decode_cell(row: &MySqlRow, index: usize, name: &str, kind: ColumnKind) -> Result<Value, Error> {
    // `Decode` is called directly instead of `try_get` because the kind was
    // already selected from the column type; this also keeps JSON, DECIMAL,
    // and temporal text values decodable without sqlx's type compatibility
    // checks getting in the way.
    let raw = row.try_get_raw(index).map_err(Error::backend)?;
    if raw.is_null() {
        return Ok(Value::Null);
    }

    let decoded = match kind {
        ColumnKind::Int => decode_into::<i64>(raw).map(Value::Int),
        ColumnKind::Uint => decode_into::<u64>(raw).map(Value::Uint),
        ColumnKind::Float => decode_into::<f64>(raw).map(Value::Float),
        ColumnKind::Decimal => decode_into::<BigDecimal>(raw).and_then(|decimal| {
            decimal
                .to_string()
                .parse::<f64>()
                .map(Value::Float)
                .map_err(|error| error.to_string())
        }),
        ColumnKind::Date => decode_into::<NaiveDate>(raw)
            .map(|date| Value::Text(date.format("%Y-%m-%d").to_string())),
        ColumnKind::Time => decode_into::<MySqlTime>(raw).map(|time| Value::Text(time.to_string())),
        ColumnKind::DateTime => decode_into::<NaiveDateTime>(raw)
            .map(|value| Value::Text(value.format("%Y-%m-%d %H:%M:%S%.f").to_string())),
        ColumnKind::Text => decode_into::<String>(raw).map(Value::Text),
        ColumnKind::Bytes => decode_into::<Vec<u8>>(raw).map(Value::Bytes),
        ColumnKind::Unknown => decode_unknown(raw),
    };

    decoded.map_err(|message| {
        Error::backend(MysqlError::Decode {
            column: name.to_string(),
            message,
        })
    })
}

fn decode_into<'r, T>(raw: MySqlValueRef<'r>) -> Result<T, String>
where
    T: Decode<'r, MySql>,
{
    T::decode(raw).map_err(|error| error.to_string())
}

fn decode_unknown(raw: MySqlValueRef<'_>) -> Result<Value, String> {
    let bytes = decode_into::<Vec<u8>>(raw)?;
    Ok(match String::from_utf8(bytes) {
        Ok(text) => Value::Text(text),
        Err(error) => Value::Bytes(error.into_bytes()),
    })
}

#[cfg(test)]
mod test {
    use super::*;
    use crate::test_support::ensure_eq;

    #[test]
    fn classifies_mysql_type_names() -> Result<(), String> {
        let cases = [
            ("TINYINT", ColumnKind::Int),
            ("BOOLEAN", ColumnKind::Int),
            ("BIGINT", ColumnKind::Int),
            ("INT UNSIGNED", ColumnKind::Uint),
            ("BIGINT UNSIGNED", ColumnKind::Uint),
            ("YEAR", ColumnKind::Uint),
            ("BIT", ColumnKind::Uint),
            ("FLOAT", ColumnKind::Float),
            ("DOUBLE", ColumnKind::Float),
            ("DECIMAL", ColumnKind::Decimal),
            ("DATE", ColumnKind::Date),
            ("TIME", ColumnKind::Time),
            ("DATETIME", ColumnKind::DateTime),
            ("TIMESTAMP", ColumnKind::DateTime),
            ("VARCHAR", ColumnKind::Text),
            ("LONGTEXT", ColumnKind::Text),
            ("JSON", ColumnKind::Text),
            ("VARBINARY", ColumnKind::Bytes),
            ("BLOB", ColumnKind::Bytes),
            ("GEOMETRY", ColumnKind::Bytes),
            ("SOMETHING_NEW", ColumnKind::Unknown),
        ];
        for (name, expected) in cases {
            ensure_eq(classify(name), expected)?;
        }
        Ok(())
    }
}

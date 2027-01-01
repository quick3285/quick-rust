//! Decoding of `sqlx` MySQL rows into `quick-db-api` values.

use chrono::{NaiveDate, NaiveDateTime};
use quick_db_api::{Column, DatabaseError, OwnedRow, Value};
use sqlx::mysql::types::MySqlTime;
use sqlx::mysql::{MySql, MySqlRow, MySqlTypeInfo, MySqlValueRef};
use sqlx::types::BigDecimal;
use sqlx::{Column as _, Decode, Row as _, Type, TypeInfo, ValueRef as _};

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
///
/// `string_compatible` tells whether the column can be decoded as UTF-8 text.
/// sqlx derives type names from the `BINARY` flag, which MySQL also sets for
/// string columns using a `_bin` collation, so such columns are named
/// `BINARY` / `VARBINARY` / `BLOB` even though they hold text; checking
/// string compatibility distinguishes them from true binary columns.
pub(crate) fn classify(type_name: &str, string_compatible: bool) -> ColumnKind {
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
        "BINARY" | "VARBINARY" | "TINYBLOB" | "BLOB" | "MEDIUMBLOB" | "LONGBLOB"
            if string_compatible =>
        {
            ColumnKind::Text
        }
        "BINARY" | "VARBINARY" | "TINYBLOB" | "BLOB" | "MEDIUMBLOB" | "LONGBLOB" | "GEOMETRY"
        | "VECTOR" => ColumnKind::Bytes,
        _ => ColumnKind::Unknown,
    }
}

/// Whether `sqlx` considers this column's bytes decodable as UTF-8 text.
fn is_string_column(type_info: &MySqlTypeInfo) -> bool {
    <str as Type<MySql>>::compatible(type_info)
}

/// Converts one `sqlx` row into an [`OwnedRow`].
pub(crate) fn decode_row(row: &MySqlRow) -> Result<OwnedRow, DatabaseError> {
    let source_columns = row.columns();
    let mut columns = Vec::with_capacity(source_columns.len());
    let mut values = Vec::with_capacity(source_columns.len());

    for (index, column) in source_columns.iter().enumerate() {
        let name = column.name();
        let type_info = column.type_info();
        columns.push(Column::new(name));
        values.push(decode_cell(
            row,
            index,
            name,
            classify(type_info.name(), is_string_column(type_info)),
        )?);
    }

    Ok(OwnedRow::new(columns, values))
}

fn decode_cell(
    row: &MySqlRow,
    index: usize,
    name: &str,
    kind: ColumnKind,
) -> Result<Value, DatabaseError> {
    // `Decode` is called directly instead of `try_get` because the kind was
    // already selected from the column type; this also keeps JSON, DECIMAL,
    // and temporal text values decodable without sqlx's type compatibility
    // checks getting in the way.
    let raw = row.try_get_raw(index).map_err(DatabaseError::backend)?;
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
        DatabaseError::backend(MysqlError::Decode {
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
            ("TINYINT", false, ColumnKind::Int),
            ("BOOLEAN", false, ColumnKind::Int),
            ("BIGINT", false, ColumnKind::Int),
            ("INT UNSIGNED", false, ColumnKind::Uint),
            ("BIGINT UNSIGNED", false, ColumnKind::Uint),
            ("YEAR", false, ColumnKind::Uint),
            ("BIT", false, ColumnKind::Uint),
            ("FLOAT", false, ColumnKind::Float),
            ("DOUBLE", false, ColumnKind::Float),
            ("DECIMAL", false, ColumnKind::Decimal),
            ("DATE", false, ColumnKind::Date),
            ("TIME", false, ColumnKind::Time),
            ("DATETIME", false, ColumnKind::DateTime),
            ("TIMESTAMP", false, ColumnKind::DateTime),
            ("VARCHAR", true, ColumnKind::Text),
            ("LONGTEXT", true, ColumnKind::Text),
            ("JSON", false, ColumnKind::Text),
            // `_bin` collations: MySQL sets the binary flag, so sqlx names the
            // column like a binary type while its bytes remain text.
            ("BINARY", true, ColumnKind::Text),
            ("VARBINARY", true, ColumnKind::Text),
            ("BLOB", true, ColumnKind::Text),
            // True binary data.
            ("BINARY", false, ColumnKind::Bytes),
            ("VARBINARY", false, ColumnKind::Bytes),
            ("BLOB", false, ColumnKind::Bytes),
            ("GEOMETRY", false, ColumnKind::Bytes),
            ("SOMETHING_NEW", false, ColumnKind::Unknown),
        ];
        for (name, string_compatible, expected) in cases {
            ensure_eq(classify(name, string_compatible), expected)?;
        }
        Ok(())
    }
}

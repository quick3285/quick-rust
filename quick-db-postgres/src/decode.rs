//! Decoding of `sqlx` PostgreSQL rows into `quick-db-api` values.

use chrono::{DateTime, FixedOffset, NaiveDate, NaiveDateTime, NaiveTime, Utc};
use quick_db_api::{Column, DatabaseError, OwnedRow, Value};
use sqlx::postgres::types::{Oid, PgTimeTz};
use sqlx::postgres::{PgRow, PgValueRef, Postgres};
use sqlx::types::{BigDecimal, Json, JsonValue, Uuid};
use sqlx::{Column as _, Decode, Row as _, TypeInfo as _, ValueRef as _};

use crate::error::PostgresError;

/// Broad value class inferred from a PostgreSQL column type name.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ColumnKind {
    Bool,
    Int2,
    Int4,
    Int8,
    Uint,
    Float4,
    Float8,
    Decimal,
    Date,
    Time,
    TimeTz,
    DateTime,
    DateTimeTz,
    Text,
    Bytes,
    Json,
    Uuid,
    Unknown,
}

/// Maps a `PgTypeInfo::name()` string to the [`Value`] kind used to decode it.
///
/// `sqlx` reports built-in types in upper case (`INT4`, `TEXT`, ...) and
/// extension types by their catalog name (`citext`, lower case), so names are
/// compared case-insensitively.
pub(crate) fn classify(type_name: &str) -> ColumnKind {
    match type_name.to_ascii_uppercase().as_str() {
        "BOOL" => ColumnKind::Bool,
        "INT2" => ColumnKind::Int2,
        "INT4" => ColumnKind::Int4,
        "INT8" => ColumnKind::Int8,
        "OID" => ColumnKind::Uint,
        "FLOAT4" => ColumnKind::Float4,
        "FLOAT8" => ColumnKind::Float8,
        "NUMERIC" => ColumnKind::Decimal,
        "DATE" => ColumnKind::Date,
        "TIME" => ColumnKind::Time,
        "TIMETZ" => ColumnKind::TimeTz,
        "TIMESTAMP" => ColumnKind::DateTime,
        "TIMESTAMPTZ" => ColumnKind::DateTimeTz,
        "JSON" | "JSONB" => ColumnKind::Json,
        "UUID" => ColumnKind::Uuid,
        "TEXT" | "VARCHAR" | "BPCHAR" | "NAME" | "UNKNOWN" | "CITEXT" | "XML" | "JSONPATH" => {
            ColumnKind::Text
        }
        "BYTEA" => ColumnKind::Bytes,
        _ => ColumnKind::Unknown,
    }
}

/// Converts one `sqlx` row into an [`OwnedRow`].
pub(crate) fn decode_row(row: &PgRow) -> Result<OwnedRow, DatabaseError> {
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

fn decode_cell(
    row: &PgRow,
    index: usize,
    name: &str,
    kind: ColumnKind,
) -> Result<Value, DatabaseError> {
    // `Decode` is called directly instead of `try_get` because the kind was
    // already selected from the column type; this keeps NUMERIC, JSON, UUID,
    // and temporal values decodable without sqlx's type compatibility checks
    // getting in the way.
    let raw = row.try_get_raw(index).map_err(DatabaseError::backend)?;
    if raw.is_null() {
        return Ok(Value::Null);
    }

    let decoded = match kind {
        ColumnKind::Bool => decode_into::<bool>(raw).map(Value::Bool),
        ColumnKind::Int2 => decode_into::<i16>(raw).map(|value| Value::Int(i64::from(value))),
        ColumnKind::Int4 => decode_into::<i32>(raw).map(|value| Value::Int(i64::from(value))),
        ColumnKind::Int8 => decode_into::<i64>(raw).map(Value::Int),
        ColumnKind::Uint => decode_into::<Oid>(raw).map(|oid| Value::Uint(u64::from(oid.0))),
        ColumnKind::Float4 => decode_into::<f32>(raw).map(|value| Value::Float(f64::from(value))),
        ColumnKind::Float8 => decode_into::<f64>(raw).map(Value::Float),
        ColumnKind::Decimal => decode_into::<BigDecimal>(raw).and_then(|decimal| {
            decimal
                .to_string()
                .parse::<f64>()
                .map(Value::Float)
                .map_err(|error| error.to_string())
        }),
        ColumnKind::Date => decode_into::<NaiveDate>(raw)
            .map(|date| Value::Text(date.format("%Y-%m-%d").to_string())),
        ColumnKind::Time => decode_into::<NaiveTime>(raw)
            .map(|time| Value::Text(time.format("%H:%M:%S%.f").to_string())),
        ColumnKind::TimeTz => decode_into::<PgTimeTz<NaiveTime, FixedOffset>>(raw).map(|time_tz| {
            Value::Text(format!(
                "{}{}",
                time_tz.time.format("%H:%M:%S%.f"),
                time_tz.offset
            ))
        }),
        ColumnKind::DateTime => decode_into::<NaiveDateTime>(raw)
            .map(|value| Value::Text(value.format("%Y-%m-%d %H:%M:%S%.f").to_string())),
        ColumnKind::DateTimeTz => decode_into::<DateTime<Utc>>(raw)
            .map(|value| Value::Text(value.format("%Y-%m-%d %H:%M:%S%.f%:z").to_string())),
        ColumnKind::Text => decode_into::<String>(raw).map(Value::Text),
        ColumnKind::Bytes => decode_into::<Vec<u8>>(raw).map(Value::Bytes),
        ColumnKind::Json => {
            decode_into::<Json<JsonValue>>(raw).map(|json| Value::Text(json.0.to_string()))
        }
        ColumnKind::Uuid => decode_into::<Uuid>(raw).map(|uuid| Value::Text(uuid.to_string())),
        ColumnKind::Unknown => decode_unknown(raw),
    };

    decoded.map_err(|message| {
        DatabaseError::backend(PostgresError::Decode {
            column: name.to_string(),
            message,
        })
    })
}

fn decode_into<'r, T>(raw: PgValueRef<'r>) -> Result<T, String>
where
    T: Decode<'r, Postgres>,
{
    T::decode(raw).map_err(|error| error.to_string())
}

fn decode_unknown(raw: PgValueRef<'_>) -> Result<Value, String> {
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
    fn classifies_postgres_type_names() -> Result<(), String> {
        let cases = [
            ("BOOL", ColumnKind::Bool),
            ("INT2", ColumnKind::Int2),
            ("INT4", ColumnKind::Int4),
            ("INT8", ColumnKind::Int8),
            ("OID", ColumnKind::Uint),
            ("FLOAT4", ColumnKind::Float4),
            ("FLOAT8", ColumnKind::Float8),
            ("NUMERIC", ColumnKind::Decimal),
            ("DATE", ColumnKind::Date),
            ("TIME", ColumnKind::Time),
            ("TIMETZ", ColumnKind::TimeTz),
            ("TIMESTAMP", ColumnKind::DateTime),
            ("TIMESTAMPTZ", ColumnKind::DateTimeTz),
            ("JSON", ColumnKind::Json),
            ("JSONB", ColumnKind::Json),
            ("UUID", ColumnKind::Uuid),
            ("TEXT", ColumnKind::Text),
            ("VARCHAR", ColumnKind::Text),
            ("BPCHAR", ColumnKind::Text),
            ("NAME", ColumnKind::Text),
            ("UNKNOWN", ColumnKind::Text),
            ("BYTEA", ColumnKind::Bytes),
            // Extension types are reported by their catalog name, in lower case.
            ("citext", ColumnKind::Text),
            // Arrays, ranges, intervals, and other unsupported types fall back.
            ("_TEXT", ColumnKind::Unknown),
            ("INTERVAL", ColumnKind::Unknown),
            ("INT4RANGE", ColumnKind::Unknown),
        ];
        for (name, expected) in cases {
            ensure_eq(classify(name), expected)?;
        }
        Ok(())
    }
}

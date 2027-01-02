//! serde-based mapping from query rows into application types.
//!
//! A row is presented to serde as a map from column name to cell value, so a
//! struct that derives `serde::Deserialize` maps its fields by column name and
//! supports serde attributes such as `rename`, `alias`, `default`, and `with`.

use std::fmt;

use serde::Deserializer;
use serde::de::Error as _;
use serde::de::{
    self, DeserializeOwned, DeserializeSeed, IntoDeserializer, MapAccess, SeqAccess, Visitor,
};

use crate::error::MappingError;
use crate::row::OwnedRow;
use crate::value::Value;

/// Maps an owned row into `T` by presenting the row as a serde map.
pub(crate) fn from_row<T>(row: OwnedRow) -> Result<T, MappingError>
where
    T: DeserializeOwned,
{
    T::deserialize(RowDeserializer::from(row))
}

impl de::Error for MappingError {
    fn custom<T: fmt::Display>(message: T) -> Self {
        Self::Deserialize {
            message: message.to_string(),
        }
    }

    fn missing_field(field: &'static str) -> Self {
        Self::ColumnNotFound {
            name: field.to_string(),
        }
    }
}

fn type_mismatch(expected: &'static str, value: &Value) -> MappingError {
    MappingError::TypeMismatch {
        expected,
        actual: value.kind(),
    }
}

/// Deserializer for a whole row; every struct or map field reads a column.
struct RowDeserializer {
    columns: Vec<String>,
    values: Vec<Value>,
}

impl From<OwnedRow> for RowDeserializer {
    fn from(row: OwnedRow) -> Self {
        let (columns, values) = row.into_parts();
        Self {
            columns: columns.into_iter().map(|column| column.name).collect(),
            values,
        }
    }
}

impl<'de> Deserializer<'de> for RowDeserializer {
    type Error = MappingError;

    fn deserialize_any<V>(self, visitor: V) -> Result<V::Value, MappingError>
    where
        V: Visitor<'de>,
    {
        visitor.visit_map(RowMapAccess::new(self.columns, self.values))
    }

    fn deserialize_option<V>(self, visitor: V) -> Result<V::Value, MappingError>
    where
        V: Visitor<'de>,
    {
        visitor.visit_some(self)
    }

    fn deserialize_newtype_struct<V>(
        self,
        _name: &'static str,
        visitor: V,
    ) -> Result<V::Value, MappingError>
    where
        V: Visitor<'de>,
    {
        visitor.visit_newtype_struct(self)
    }

    fn deserialize_struct<V>(
        self,
        _name: &'static str,
        _fields: &'static [&'static str],
        visitor: V,
    ) -> Result<V::Value, MappingError>
    where
        V: Visitor<'de>,
    {
        visitor.visit_map(RowMapAccess::new(self.columns, self.values))
    }

    fn deserialize_map<V>(self, visitor: V) -> Result<V::Value, MappingError>
    where
        V: Visitor<'de>,
    {
        visitor.visit_map(RowMapAccess::new(self.columns, self.values))
    }

    serde::forward_to_deserialize_any! {
        bool i8 i16 i32 i64 i128 u8 u16 u32 u64 u128 f32 f64 char str string
        bytes byte_buf unit unit_struct seq tuple tuple_struct enum identifier
        ignored_any
    }
}

/// Map access over the columns of one row; each value is moved out once.
struct RowMapAccess {
    columns: Vec<String>,
    values: Vec<Option<Value>>,
    index: usize,
}

impl RowMapAccess {
    fn new(columns: Vec<String>, values: Vec<Value>) -> Self {
        Self {
            columns,
            values: values.into_iter().map(Some).collect(),
            index: 0,
        }
    }
}

impl<'de> MapAccess<'de> for RowMapAccess {
    type Error = MappingError;

    fn next_key_seed<K>(&mut self, seed: K) -> Result<Option<K::Value>, MappingError>
    where
        K: DeserializeSeed<'de>,
    {
        if self.index >= self.columns.len() {
            return Ok(None);
        }
        let name = std::mem::take(&mut self.columns[self.index]);
        seed.deserialize(ValueDeserializer::new(Value::Text(name)))
            .map(Some)
    }

    fn next_value_seed<V>(&mut self, seed: V) -> Result<V::Value, MappingError>
    where
        V: DeserializeSeed<'de>,
    {
        let value = self
            .values
            .get_mut(self.index)
            .and_then(Option::take)
            .ok_or_else(|| MappingError::custom("row value consumed more than once"))?;
        self.index += 1;
        seed.deserialize(ValueDeserializer::new(value))
    }

    fn size_hint(&self) -> Option<usize> {
        Some(self.columns.len().saturating_sub(self.index))
    }
}

/// Deserializer for a single cell value.
struct ValueDeserializer {
    value: Value,
}

impl ValueDeserializer {
    fn new(value: Value) -> Self {
        Self { value }
    }
}

macro_rules! deserialize_signed {
    ($method:ident, $visit:ident, $ty:ty, $name:literal) => {
        fn $method<V>(self, visitor: V) -> Result<V::Value, MappingError>
        where
            V: Visitor<'de>,
        {
            let value = self.value;
            let number = match &value {
                Value::Int(number) => i128::from(*number),
                Value::Uint(number) => i128::from(*number),
                _ => return Err(type_mismatch($name, &value)),
            };
            let number = <$ty>::try_from(number).map_err(|_| type_mismatch($name, &value))?;
            visitor.$visit(number)
        }
    };
}

macro_rules! deserialize_unsigned {
    ($method:ident, $visit:ident, $ty:ty, $name:literal) => {
        fn $method<V>(self, visitor: V) -> Result<V::Value, MappingError>
        where
            V: Visitor<'de>,
        {
            let value = self.value;
            let number = match &value {
                Value::Uint(number) => u128::from(*number),
                Value::Int(number) => {
                    u128::try_from(*number).map_err(|_| type_mismatch($name, &value))?
                }
                _ => return Err(type_mismatch($name, &value)),
            };
            let number = <$ty>::try_from(number).map_err(|_| type_mismatch($name, &value))?;
            visitor.$visit(number)
        }
    };
}

impl<'de> Deserializer<'de> for ValueDeserializer {
    type Error = MappingError;

    fn deserialize_any<V>(self, visitor: V) -> Result<V::Value, MappingError>
    where
        V: Visitor<'de>,
    {
        match self.value {
            Value::Null => visitor.visit_unit(),
            Value::Bool(value) => visitor.visit_bool(value),
            Value::Int(value) => visitor.visit_i64(value),
            Value::Uint(value) => visitor.visit_u64(value),
            Value::Float(value) => visitor.visit_f64(value),
            Value::Text(value) => visitor.visit_string(value),
            Value::Bytes(value) => visitor.visit_byte_buf(value),
        }
    }

    fn deserialize_bool<V>(self, visitor: V) -> Result<V::Value, MappingError>
    where
        V: Visitor<'de>,
    {
        match self.value {
            Value::Bool(value) => visitor.visit_bool(value),
            Value::Int(0) | Value::Uint(0) => visitor.visit_bool(false),
            Value::Int(1) | Value::Uint(1) => visitor.visit_bool(true),
            other => Err(type_mismatch("bool", &other)),
        }
    }

    deserialize_signed!(deserialize_i8, visit_i8, i8, "i8");
    deserialize_signed!(deserialize_i16, visit_i16, i16, "i16");
    deserialize_signed!(deserialize_i32, visit_i32, i32, "i32");
    deserialize_signed!(deserialize_i64, visit_i64, i64, "i64");
    deserialize_signed!(deserialize_i128, visit_i128, i128, "i128");
    deserialize_unsigned!(deserialize_u8, visit_u8, u8, "u8");
    deserialize_unsigned!(deserialize_u16, visit_u16, u16, "u16");
    deserialize_unsigned!(deserialize_u32, visit_u32, u32, "u32");
    deserialize_unsigned!(deserialize_u64, visit_u64, u64, "u64");
    deserialize_unsigned!(deserialize_u128, visit_u128, u128, "u128");

    fn deserialize_f32<V>(self, visitor: V) -> Result<V::Value, MappingError>
    where
        V: Visitor<'de>,
    {
        match self.value {
            Value::Float(value) => visitor.visit_f32(value as f32),
            Value::Int(value) => visitor.visit_f32(value as f32),
            Value::Uint(value) => visitor.visit_f32(value as f32),
            other => Err(type_mismatch("f32", &other)),
        }
    }

    fn deserialize_f64<V>(self, visitor: V) -> Result<V::Value, MappingError>
    where
        V: Visitor<'de>,
    {
        match self.value {
            Value::Float(value) => visitor.visit_f64(value),
            Value::Int(value) => visitor.visit_f64(value as f64),
            Value::Uint(value) => visitor.visit_f64(value as f64),
            other => Err(type_mismatch("f64", &other)),
        }
    }

    fn deserialize_str<V>(self, visitor: V) -> Result<V::Value, MappingError>
    where
        V: Visitor<'de>,
    {
        match self.value {
            Value::Text(value) => visitor.visit_string(value),
            other => Err(type_mismatch("str", &other)),
        }
    }

    fn deserialize_string<V>(self, visitor: V) -> Result<V::Value, MappingError>
    where
        V: Visitor<'de>,
    {
        match self.value {
            Value::Text(value) => visitor.visit_string(value),
            other => Err(type_mismatch("string", &other)),
        }
    }

    fn deserialize_bytes<V>(self, visitor: V) -> Result<V::Value, MappingError>
    where
        V: Visitor<'de>,
    {
        match self.value {
            Value::Bytes(value) => visitor.visit_byte_buf(value),
            other => Err(type_mismatch("bytes", &other)),
        }
    }

    fn deserialize_byte_buf<V>(self, visitor: V) -> Result<V::Value, MappingError>
    where
        V: Visitor<'de>,
    {
        match self.value {
            Value::Bytes(value) => visitor.visit_byte_buf(value),
            other => Err(type_mismatch("bytes", &other)),
        }
    }

    fn deserialize_option<V>(self, visitor: V) -> Result<V::Value, MappingError>
    where
        V: Visitor<'de>,
    {
        match self.value {
            Value::Null => visitor.visit_none(),
            value => visitor.visit_some(Self::new(value)),
        }
    }

    fn deserialize_unit<V>(self, visitor: V) -> Result<V::Value, MappingError>
    where
        V: Visitor<'de>,
    {
        match self.value {
            Value::Null => visitor.visit_unit(),
            other => Err(type_mismatch("unit", &other)),
        }
    }

    fn deserialize_unit_struct<V>(
        self,
        _name: &'static str,
        visitor: V,
    ) -> Result<V::Value, MappingError>
    where
        V: Visitor<'de>,
    {
        self.deserialize_unit(visitor)
    }

    fn deserialize_newtype_struct<V>(
        self,
        _name: &'static str,
        visitor: V,
    ) -> Result<V::Value, MappingError>
    where
        V: Visitor<'de>,
    {
        visitor.visit_newtype_struct(self)
    }

    fn deserialize_seq<V>(self, visitor: V) -> Result<V::Value, MappingError>
    where
        V: Visitor<'de>,
    {
        match self.value {
            Value::Bytes(bytes) => visitor.visit_seq(BytesSeqAccess::new(bytes)),
            other => Err(type_mismatch("sequence", &other)),
        }
    }

    fn deserialize_enum<V>(
        self,
        name: &'static str,
        variants: &'static [&'static str],
        visitor: V,
    ) -> Result<V::Value, MappingError>
    where
        V: Visitor<'de>,
    {
        match self.value {
            Value::Text(text) => {
                let deserializer: de::value::StringDeserializer<MappingError> =
                    text.into_deserializer();
                Deserializer::deserialize_enum(deserializer, name, variants, visitor)
            }
            other => Err(type_mismatch("enum", &other)),
        }
    }

    serde::forward_to_deserialize_any! {
        char map struct tuple tuple_struct identifier ignored_any
    }
}

/// Sequence access over a `Bytes` cell, used by `Vec<u8>` fields.
struct BytesSeqAccess {
    bytes: std::vec::IntoIter<u8>,
}

impl BytesSeqAccess {
    fn new(bytes: Vec<u8>) -> Self {
        Self {
            bytes: bytes.into_iter(),
        }
    }
}

impl<'de> SeqAccess<'de> for BytesSeqAccess {
    type Error = MappingError;

    fn next_element_seed<T>(&mut self, seed: T) -> Result<Option<T::Value>, MappingError>
    where
        T: DeserializeSeed<'de>,
    {
        match self.bytes.next() {
            Some(byte) => seed
                .deserialize(ValueDeserializer::new(Value::Uint(u64::from(byte))))
                .map(Some),
            None => Ok(None),
        }
    }

    fn size_hint(&self) -> Option<usize> {
        Some(self.bytes.len())
    }
}

#[cfg(test)]
mod test {
    use super::*;
    use crate::row::Column;
    use crate::test_support::ensure_eq;
    use serde::Deserialize;

    fn row(columns: &[&str], values: Vec<Value>) -> OwnedRow {
        OwnedRow::new(
            columns.iter().map(|name| Column::new(*name)).collect(),
            values,
        )
    }

    #[derive(Deserialize)]
    struct User {
        id: i64,
        phone: String,
        nickname: Option<String>,
        #[serde(rename = "default_role")]
        role: i64,
        #[serde(default)]
        absent: bool,
    }

    #[test]
    fn maps_rows_into_serde_structs() -> Result<(), String> {
        let row = row(
            &["id", "phone", "nickname", "default_role", "extra"],
            vec![
                Value::Int(7),
                Value::Text("13800000000".to_string()),
                Value::Null,
                Value::Uint(1),
                Value::Text("ignored".to_string()),
            ],
        );
        let user: User = from_row(row).map_err(|error| error.to_string())?;
        ensure_eq(user.id, 7)?;
        ensure_eq(user.phone, "13800000000".to_string())?;
        ensure_eq(user.nickname.is_none(), true)?;
        ensure_eq(user.role, 1)?;
        ensure_eq(user.absent, false)?;
        Ok(())
    }

    #[derive(Deserialize)]
    #[allow(dead_code)]
    struct OnlyId {
        id: i64,
        missing: i64,
    }

    #[test]
    fn reports_missing_columns_and_type_mismatches() -> Result<(), String> {
        let missing = row(&["id"], vec![Value::Int(7)]);
        if !matches!(
            from_row::<OnlyId>(missing),
            Err(MappingError::ColumnNotFound { ref name }) if name == "missing"
        ) {
            return Err("expected ColumnNotFound".to_string());
        }

        let mismatched = row(&["id"], vec![Value::Text("not a number".to_string())]);
        if !matches!(
            from_row::<OnlyId>(mismatched),
            Err(MappingError::TypeMismatch {
                expected: "i64",
                actual: "text"
            })
        ) {
            return Err("expected TypeMismatch".to_string());
        }
        Ok(())
    }

    #[derive(Deserialize)]
    struct Flag {
        flag: bool,
    }

    #[derive(Deserialize)]
    struct Blob {
        data: Vec<u8>,
    }

    #[derive(Deserialize, Debug, PartialEq)]
    enum Status {
        Active,
        Disabled,
    }

    #[derive(Deserialize)]
    struct Account {
        status: Status,
    }

    #[test]
    fn converts_bool_bytes_and_enums() -> Result<(), String> {
        let flag: Flag =
            from_row(row(&["flag"], vec![Value::Int(1)])).map_err(|error| error.to_string())?;
        ensure_eq(flag.flag, true)?;

        let blob: Blob = from_row(row(&["data"], vec![Value::Bytes(vec![1, 2, 3])]))
            .map_err(|error| error.to_string())?;
        ensure_eq(blob.data, vec![1, 2, 3])?;

        let account: Account = from_row(row(&["status"], vec![Value::Text("Active".to_string())]))
            .map_err(|error| error.to_string())?;
        ensure_eq(account.status, Status::Active)?;
        Ok(())
    }

    mod date_format {
        use serde::{Deserialize, Deserializer};

        pub fn deserialize<'de, D>(deserializer: D) -> Result<String, D::Error>
        where
            D: Deserializer<'de>,
        {
            let text = String::deserialize(deserializer)?;
            Ok(text.replace('-', "/"))
        }
    }

    #[derive(Deserialize)]
    struct Dated {
        #[serde(deserialize_with = "date_format::deserialize")]
        created_at: String,
    }

    #[test]
    fn applies_serde_field_attributes() -> Result<(), String> {
        let dated: Dated = from_row(row(
            &["created_at"],
            vec![Value::Text("2026-01-01".to_string())],
        ))
        .map_err(|error| error.to_string())?;
        ensure_eq(dated.created_at, "2026/01/01".to_string())?;
        Ok(())
    }
}

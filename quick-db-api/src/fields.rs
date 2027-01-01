//! Serializing structs into named bindings for the [`fields!`] macro.

use std::fmt;

use serde::Serialize;
use serde::ser::{self, Impossible, SerializeStruct, Serializer};

use crate::bindings::Bindings;
use crate::error::CompileError;
use crate::value::Value;

/// Serializes `value` into named bindings.
pub(crate) fn serialize_fields<T>(value: &T) -> Result<Bindings, CompileError>
where
    T: Serialize + ?Sized,
{
    value.serialize(FieldsSerializer)
}

impl ser::Error for CompileError {
    fn custom<T: fmt::Display>(message: T) -> Self {
        Self::SerializeParams {
            message: message.to_string(),
        }
    }
}

fn unsupported(what: &str) -> CompileError {
    CompileError::SerializeParams {
        message: format!("serializing {what} into parameters is not supported"),
    }
}

/// Top-level serializer for `fields!`: only structs are accepted.
struct FieldsSerializer;

macro_rules! unsupported_fields_methods {
    ($($method:ident($($arg:ident: $ty:ty),*) -> $ret:ty;)+) => {
        $(
            fn $method(self $(, $arg: $ty)*) -> Result<$ret, CompileError> {
                let _ = ($($arg,)*);
                Err(unsupported(stringify!($method)))
            }
        )+
    };
}

impl Serializer for FieldsSerializer {
    type Ok = Bindings;
    type Error = CompileError;
    type SerializeSeq = Impossible<Bindings, CompileError>;
    type SerializeTuple = Impossible<Bindings, CompileError>;
    type SerializeTupleStruct = Impossible<Bindings, CompileError>;
    type SerializeTupleVariant = Impossible<Bindings, CompileError>;
    type SerializeMap = Impossible<Bindings, CompileError>;
    type SerializeStruct = StructSerializer;
    type SerializeStructVariant = Impossible<Bindings, CompileError>;

    fn serialize_struct(
        self,
        _name: &'static str,
        _len: usize,
    ) -> Result<Self::SerializeStruct, CompileError> {
        Ok(StructSerializer {
            bindings: Bindings::new(),
        })
    }

    unsupported_fields_methods! {
        serialize_bool(value: bool) -> Bindings;
        serialize_i8(value: i8) -> Bindings;
        serialize_i16(value: i16) -> Bindings;
        serialize_i32(value: i32) -> Bindings;
        serialize_i64(value: i64) -> Bindings;
        serialize_i128(value: i128) -> Bindings;
        serialize_u8(value: u8) -> Bindings;
        serialize_u16(value: u16) -> Bindings;
        serialize_u32(value: u32) -> Bindings;
        serialize_u64(value: u64) -> Bindings;
        serialize_u128(value: u128) -> Bindings;
        serialize_f32(value: f32) -> Bindings;
        serialize_f64(value: f64) -> Bindings;
        serialize_char(value: char) -> Bindings;
        serialize_str(value: &str) -> Bindings;
        serialize_bytes(value: &[u8]) -> Bindings;
        serialize_none() -> Bindings;
        serialize_unit() -> Bindings;
        serialize_unit_struct(name: &'static str) -> Bindings;
        serialize_unit_variant(name: &'static str, variant_index: u32, variant: &'static str) -> Bindings;
        serialize_seq(len: Option<usize>) -> Self::SerializeSeq;
        serialize_tuple(len: usize) -> Self::SerializeTuple;
        serialize_tuple_struct(name: &'static str, len: usize) -> Self::SerializeTupleStruct;
        serialize_tuple_variant(name: &'static str, variant_index: u32, variant: &'static str, len: usize) -> Self::SerializeTupleVariant;
        serialize_map(len: Option<usize>) -> Self::SerializeMap;
        serialize_struct_variant(name: &'static str, variant_index: u32, variant: &'static str, len: usize) -> Self::SerializeStructVariant;
    }

    fn serialize_some<T>(self, _value: &T) -> Result<Bindings, CompileError>
    where
        T: Serialize + ?Sized,
    {
        Err(unsupported("serialize_some"))
    }

    fn serialize_newtype_struct<T>(
        self,
        _name: &'static str,
        _value: &T,
    ) -> Result<Bindings, CompileError>
    where
        T: Serialize + ?Sized,
    {
        Err(unsupported("serialize_newtype_struct"))
    }

    fn serialize_newtype_variant<T>(
        self,
        _name: &'static str,
        _variant_index: u32,
        _variant: &'static str,
        _value: &T,
    ) -> Result<Bindings, CompileError>
    where
        T: Serialize + ?Sized,
    {
        Err(unsupported("serialize_newtype_variant"))
    }
}

/// Collects struct fields into named bindings.
struct StructSerializer {
    bindings: Bindings,
}

impl SerializeStruct for StructSerializer {
    type Ok = Bindings;
    type Error = CompileError;

    fn serialize_field<T>(&mut self, key: &'static str, value: &T) -> Result<(), CompileError>
    where
        T: Serialize + ?Sized,
    {
        let value = value
            .serialize(ValueSerializer)
            .map_err(|error| match error {
                CompileError::SerializeParams { message } => CompileError::SerializeParams {
                    message: format!("field `{key}`: {message}"),
                },
                other => other,
            })?;
        self.bindings.set_named(key.to_string(), value);
        Ok(())
    }

    fn end(self) -> Result<Bindings, CompileError> {
        Ok(self.bindings)
    }
}

/// Serializer for a single parameter value; only scalars and `Option` are
/// supported.
struct ValueSerializer;

macro_rules! unsupported_value_methods {
    ($($method:ident($($arg:ident: $ty:ty),*) -> $ret:ty;)+) => {
        $(
            fn $method(self $(, $arg: $ty)*) -> Result<$ret, CompileError> {
                let _ = ($($arg,)*);
                Err(unsupported(stringify!($method)))
            }
        )+
    };
}

impl Serializer for ValueSerializer {
    type Ok = Value;
    type Error = CompileError;
    type SerializeSeq = Impossible<Value, CompileError>;
    type SerializeTuple = Impossible<Value, CompileError>;
    type SerializeTupleStruct = Impossible<Value, CompileError>;
    type SerializeTupleVariant = Impossible<Value, CompileError>;
    type SerializeMap = Impossible<Value, CompileError>;
    type SerializeStruct = Impossible<Value, CompileError>;
    type SerializeStructVariant = Impossible<Value, CompileError>;

    fn serialize_bool(self, value: bool) -> Result<Value, CompileError> {
        Ok(Value::Bool(value))
    }

    fn serialize_i8(self, value: i8) -> Result<Value, CompileError> {
        Ok(Value::Int(i64::from(value)))
    }

    fn serialize_i16(self, value: i16) -> Result<Value, CompileError> {
        Ok(Value::Int(i64::from(value)))
    }

    fn serialize_i32(self, value: i32) -> Result<Value, CompileError> {
        Ok(Value::Int(i64::from(value)))
    }

    fn serialize_i64(self, value: i64) -> Result<Value, CompileError> {
        Ok(Value::Int(value))
    }

    fn serialize_i128(self, value: i128) -> Result<Value, CompileError> {
        i64::try_from(value)
            .map(Value::Int)
            .map_err(|_| unsupported("i128 outside the i64 range"))
    }

    fn serialize_u8(self, value: u8) -> Result<Value, CompileError> {
        Ok(Value::Uint(u64::from(value)))
    }

    fn serialize_u16(self, value: u16) -> Result<Value, CompileError> {
        Ok(Value::Uint(u64::from(value)))
    }

    fn serialize_u32(self, value: u32) -> Result<Value, CompileError> {
        Ok(Value::Uint(u64::from(value)))
    }

    fn serialize_u64(self, value: u64) -> Result<Value, CompileError> {
        Ok(Value::Uint(value))
    }

    fn serialize_u128(self, value: u128) -> Result<Value, CompileError> {
        u64::try_from(value)
            .map(Value::Uint)
            .map_err(|_| unsupported("u128 outside the u64 range"))
    }

    fn serialize_f32(self, value: f32) -> Result<Value, CompileError> {
        Ok(Value::Float(f64::from(value)))
    }

    fn serialize_f64(self, value: f64) -> Result<Value, CompileError> {
        Ok(Value::Float(value))
    }

    fn serialize_char(self, value: char) -> Result<Value, CompileError> {
        Ok(Value::Text(value.to_string()))
    }

    fn serialize_str(self, value: &str) -> Result<Value, CompileError> {
        Ok(Value::Text(value.to_string()))
    }

    fn serialize_bytes(self, value: &[u8]) -> Result<Value, CompileError> {
        Ok(Value::Bytes(value.to_vec()))
    }

    fn serialize_none(self) -> Result<Value, CompileError> {
        Ok(Value::Null)
    }

    fn serialize_some<T>(self, value: &T) -> Result<Value, CompileError>
    where
        T: Serialize + ?Sized,
    {
        value.serialize(ValueSerializer)
    }

    fn serialize_unit(self) -> Result<Value, CompileError> {
        Ok(Value::Null)
    }

    fn serialize_unit_struct(self, _name: &'static str) -> Result<Value, CompileError> {
        Ok(Value::Null)
    }

    fn serialize_newtype_struct<T>(
        self,
        _name: &'static str,
        value: &T,
    ) -> Result<Value, CompileError>
    where
        T: Serialize + ?Sized,
    {
        value.serialize(ValueSerializer)
    }

    unsupported_value_methods! {
        serialize_unit_variant(_name: &'static str, _variant_index: u32, _variant: &'static str) -> Value;
        serialize_seq(_len: Option<usize>) -> Self::SerializeSeq;
        serialize_tuple(_len: usize) -> Self::SerializeTuple;
        serialize_tuple_struct(_name: &'static str, _len: usize) -> Self::SerializeTupleStruct;
        serialize_tuple_variant(_name: &'static str, _variant_index: u32, _variant: &'static str, _len: usize) -> Self::SerializeTupleVariant;
        serialize_map(_len: Option<usize>) -> Self::SerializeMap;
        serialize_struct(_name: &'static str, _len: usize) -> Self::SerializeStruct;
        serialize_struct_variant(_name: &'static str, _variant_index: u32, _variant: &'static str, _len: usize) -> Self::SerializeStructVariant;
    }

    fn serialize_newtype_variant<T>(
        self,
        _name: &'static str,
        _variant_index: u32,
        _variant: &'static str,
        _value: &T,
    ) -> Result<Value, CompileError>
    where
        T: Serialize + ?Sized,
    {
        Err(unsupported("serialize_newtype_variant"))
    }
}

/// Expands a `serde::Serialize` struct into named [`Bindings`](crate::Bindings).
///
/// Fields become named parameters (`#[serde(rename = "...")]`,
/// `skip_serializing_if`, and other serde attributes apply), so placeholders
/// are written as `{field}` or `@{field}`. Field values must be scalars,
/// `Option` of scalars, or newtypes of them; nested structs, sequences, maps,
/// enums, and out-of-range integers fail with
/// [`CompileError::SerializeParams`]. Returns `Result`, so call it with `?`:
///
/// ```
/// use quick_db_api::{Fragment, args, fields};
/// use serde::Serialize;
///
/// #[derive(Serialize)]
/// struct Filter {
///     is_publish: bool,
///     #[serde(rename = "author_name")]
///     author: String,
/// }
///
/// # fn demo() -> Result<(), Box<dyn std::error::Error>> {
/// let filter = Filter {
///     is_publish: true,
///     author: "alice".to_string(),
/// };
/// let mut query = Fragment::new(
///     "select id from news where is_publish = {is_publish} and author = {author_name}",
/// );
/// query.bind(fields!(filter)?);
///
/// // `fields!` can also be merged with positional arguments inside `args!`.
/// let mut page = Fragment::new("select id from news order by id limit {}");
/// page.bind(args![fields!(filter)?, 20]);
/// # let _ = page;
/// # Ok(())
/// # }
/// ```
#[macro_export]
macro_rules! fields {
    ($value:expr $(,)?) => {
        $crate::Bindings::from_serialize(&$value)
    };
}

#[cfg(test)]
mod test {
    use super::*;
    use crate::args;
    use crate::test_support::ensure_eq;

    #[derive(Serialize)]
    struct Filter {
        role_washer: i64,
        #[serde(rename = "sort_by")]
        sort: Option<String>,
        #[serde(skip_serializing_if = "std::ops::Not::not")]
        hidden: bool,
        enabled: bool,
        ratio: f64,
    }

    #[test]
    fn serializes_struct_fields_into_named_bindings() -> Result<(), String> {
        let filter = Filter {
            role_washer: 1,
            sort: Some("id desc".to_string()),
            hidden: false,
            enabled: false,
            ratio: 1.5,
        };
        let bindings = fields!(filter).map_err(|error| error.to_string())?;
        ensure_eq(bindings.get("role_washer"), Some(&Value::Int(1)))?;
        ensure_eq(
            bindings.get("sort_by"),
            Some(&Value::Text("id desc".to_string())),
        )?;
        ensure_eq(bindings.get("hidden"), None)?;
        ensure_eq(bindings.get("enabled"), Some(&Value::Bool(false)))?;
        ensure_eq(bindings.get("ratio"), Some(&Value::Float(1.5)))?;
        ensure_eq(bindings.get_at(0), None)?;
        Ok(())
    }

    #[derive(Serialize)]
    struct NoneFilter {
        sort: Option<String>,
    }

    #[derive(Serialize)]
    struct Inner {
        x: i64,
    }

    #[derive(Serialize)]
    struct Nested {
        inner: Inner,
    }

    #[derive(Serialize)]
    struct WithList {
        ids: Vec<i64>,
    }

    #[test]
    fn maps_none_to_null_and_rejects_nested_values() -> Result<(), String> {
        let bindings = fields!(NoneFilter { sort: None }).map_err(|error| error.to_string())?;
        ensure_eq(bindings.get("sort"), Some(&Value::Null))?;

        let nested = fields!(Nested {
            inner: Inner { x: 1 }
        })
        .err()
        .ok_or_else(|| "expected nested struct to fail".to_string())?;
        let message = nested.to_string();
        if !message.contains("field `inner`") {
            return Err(format!("expected field context in `{message}`"));
        }

        if fields!(WithList { ids: vec![1, 2] }).is_ok() {
            return Err("expected sequence field to fail".to_string());
        }
        Ok(())
    }

    #[test]
    fn merges_with_args_macro() -> Result<(), Box<dyn std::error::Error>> {
        let filter = Filter {
            role_washer: 1,
            sort: None,
            hidden: false,
            enabled: true,
            ratio: 0.5,
        };
        let bindings = args![fields!(filter)?, 20, "id desc"];
        ensure_eq(bindings.get("role_washer"), Some(&Value::Int(1)))?;
        ensure_eq(bindings.get_at(0), Some(&Value::Int(20)))?;
        ensure_eq(
            bindings.get_at(1),
            Some(&Value::Text("id desc".to_string())),
        )?;
        Ok(())
    }
}

use crate::error::MappingError;

/// A dynamically typed SQL value used for bound parameters and row cells.
#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    /// SQL NULL.
    Null,
    /// Boolean value.
    Bool(bool),
    /// Signed 64-bit integer.
    Int(i64),
    /// Unsigned 64-bit integer.
    Uint(u64),
    /// Floating-point value.
    Float(f64),
    /// UTF-8 text.
    Text(String),
    /// Raw bytes.
    Bytes(Vec<u8>),
}

impl Value {
    /// Returns whether the value is [`Value::Null`].
    pub fn is_null(&self) -> bool {
        matches!(self, Self::Null)
    }

    /// Short name of the value kind, used in type mismatch errors.
    pub fn kind(&self) -> &'static str {
        match self {
            Self::Null => "null",
            Self::Bool(_) => "bool",
            Self::Int(_) => "int",
            Self::Uint(_) => "uint",
            Self::Float(_) => "float",
            Self::Text(_) => "text",
            Self::Bytes(_) => "bytes",
        }
    }
}

impl From<bool> for Value {
    fn from(value: bool) -> Self {
        Self::Bool(value)
    }
}

macro_rules! impl_from_signed {
    ($($type:ty),+ $(,)?) => {
        $(
            impl From<$type> for Value {
                fn from(value: $type) -> Self {
                    Self::Int(value as i64)
                }
            }
        )+
    };
}

macro_rules! impl_from_unsigned {
    ($($type:ty),+ $(,)?) => {
        $(
            impl From<$type> for Value {
                fn from(value: $type) -> Self {
                    Self::Uint(value as u64)
                }
            }
        )+
    };
}

impl_from_signed!(i8, i16, i32, i64, isize);
impl_from_unsigned!(u8, u16, u32, u64, usize);

impl From<f32> for Value {
    fn from(value: f32) -> Self {
        Self::Float(f64::from(value))
    }
}

impl From<f64> for Value {
    fn from(value: f64) -> Self {
        Self::Float(value)
    }
}

impl From<&str> for Value {
    fn from(value: &str) -> Self {
        Self::Text(value.to_string())
    }
}

impl From<String> for Value {
    fn from(value: String) -> Self {
        Self::Text(value)
    }
}

impl From<&String> for Value {
    fn from(value: &String) -> Self {
        Self::Text(value.clone())
    }
}

impl From<&[u8]> for Value {
    fn from(value: &[u8]) -> Self {
        Self::Bytes(value.to_vec())
    }
}

impl From<Vec<u8>> for Value {
    fn from(value: Vec<u8>) -> Self {
        Self::Bytes(value)
    }
}

impl<T: Into<Value>> From<Option<T>> for Value {
    fn from(value: Option<T>) -> Self {
        match value {
            Some(value) => value.into(),
            None => Self::Null,
        }
    }
}

/// Converts a [`Value`] into a concrete Rust type.
pub trait FromValue: Sized {
    /// Performs the conversion, returning [`MappingError::TypeMismatch`] when the value
    /// does not represent this type.
    fn from_value(value: Value) -> Result<Self, MappingError>;
}

fn type_mismatch(expected: &'static str, value: &Value) -> MappingError {
    MappingError::TypeMismatch {
        expected,
        actual: value.kind(),
    }
}

impl FromValue for Value {
    fn from_value(value: Value) -> Result<Self, MappingError> {
        Ok(value)
    }
}

impl FromValue for bool {
    fn from_value(value: Value) -> Result<Self, MappingError> {
        match value {
            Value::Bool(flag) => Ok(flag),
            Value::Int(0) | Value::Uint(0) => Ok(false),
            Value::Int(1) | Value::Uint(1) => Ok(true),
            other => Err(type_mismatch("bool", &other)),
        }
    }
}

macro_rules! impl_from_value_signed {
    ($($type:ty => $name:literal),+ $(,)?) => {
        $(
            impl FromValue for $type {
                fn from_value(value: Value) -> Result<Self, MappingError> {
                    let number: i64 = match &value {
                        Value::Int(number) => *number,
                        Value::Uint(number) => match i64::try_from(*number) {
                            Ok(number) => number,
                            Err(_) => return Err(type_mismatch($name, &value)),
                        },
                        _ => return Err(type_mismatch($name, &value)),
                    };
                    <$type>::try_from(number).map_err(|_| type_mismatch($name, &value))
                }
            }
        )+
    };
}

macro_rules! impl_from_value_unsigned {
    ($($type:ty => $name:literal),+ $(,)?) => {
        $(
            impl FromValue for $type {
                fn from_value(value: Value) -> Result<Self, MappingError> {
                    let number: u64 = match &value {
                        Value::Uint(number) => *number,
                        Value::Int(number) => match u64::try_from(*number) {
                            Ok(number) => number,
                            Err(_) => return Err(type_mismatch($name, &value)),
                        },
                        _ => return Err(type_mismatch($name, &value)),
                    };
                    <$type>::try_from(number).map_err(|_| type_mismatch($name, &value))
                }
            }
        )+
    };
}

impl_from_value_signed!(i8 => "i8", i16 => "i16", i32 => "i32", i64 => "i64");
impl_from_value_unsigned!(u8 => "u8", u16 => "u16", u32 => "u32", u64 => "u64");

impl FromValue for f64 {
    fn from_value(value: Value) -> Result<Self, MappingError> {
        match &value {
            Value::Float(number) => Ok(*number),
            Value::Int(number) => Ok(*number as f64),
            Value::Uint(number) => Ok(*number as f64),
            _ => Err(type_mismatch("f64", &value)),
        }
    }
}

impl FromValue for f32 {
    fn from_value(value: Value) -> Result<Self, MappingError> {
        match &value {
            Value::Float(number) => Ok(*number as f32),
            Value::Int(number) => Ok(*number as f32),
            Value::Uint(number) => Ok(*number as f32),
            _ => Err(type_mismatch("f32", &value)),
        }
    }
}

impl FromValue for String {
    fn from_value(value: Value) -> Result<Self, MappingError> {
        match value {
            Value::Text(text) => Ok(text),
            other => Err(type_mismatch("string", &other)),
        }
    }
}

impl FromValue for Vec<u8> {
    fn from_value(value: Value) -> Result<Self, MappingError> {
        match value {
            Value::Bytes(bytes) => Ok(bytes),
            other => Err(type_mismatch("bytes", &other)),
        }
    }
}

impl<T: FromValue> FromValue for Option<T> {
    fn from_value(value: Value) -> Result<Self, MappingError> {
        match value {
            Value::Null => Ok(None),
            other => T::from_value(other).map(Some),
        }
    }
}

#[cfg(test)]
mod test {
    use super::*;
    use crate::test_support::ensure_eq;

    #[test]
    fn converts_scalars_into_values() -> Result<(), String> {
        ensure_eq(Value::from(true), Value::Bool(true))?;
        ensure_eq(Value::from(12i8), Value::Int(12))?;
        ensure_eq(Value::from(12i64), Value::Int(12))?;
        ensure_eq(Value::from(12u32), Value::Uint(12))?;
        ensure_eq(Value::from(1.5f32), Value::Float(1.5))?;
        ensure_eq(Value::from(1.5f64), Value::Float(1.5))?;
        ensure_eq(Value::from("text"), Value::Text("text".to_string()))?;
        ensure_eq(
            Value::from(String::from("text")),
            Value::Text("text".to_string()),
        )?;
        ensure_eq(Value::from(&b"bytes"[..]), Value::Bytes(b"bytes".to_vec()))?;
        ensure_eq(
            Value::from(b"bytes".to_vec()),
            Value::Bytes(b"bytes".to_vec()),
        )?;
        Ok(())
    }

    #[test]
    fn converts_options_into_null_or_value() -> Result<(), String> {
        ensure_eq(Value::from(Option::<i64>::None), Value::Null)?;
        ensure_eq(Value::from(Some(3i64)), Value::Int(3))?;
        ensure_eq(Value::from(Some("x")), Value::Text("x".to_string()))?;
        Ok(())
    }

    #[test]
    fn reports_value_kind() -> Result<(), String> {
        ensure_eq(Value::Null.is_null(), true)?;
        ensure_eq(Value::Int(1).is_null(), false)?;
        ensure_eq(Value::Null.kind(), "null")?;
        ensure_eq(Value::Bool(true).kind(), "bool")?;
        ensure_eq(Value::Int(1).kind(), "int")?;
        ensure_eq(Value::Uint(1).kind(), "uint")?;
        ensure_eq(Value::Float(1.0).kind(), "float")?;
        ensure_eq(Value::Text(String::new()).kind(), "text")?;
        ensure_eq(Value::Bytes(Vec::new()).kind(), "bytes")?;
        Ok(())
    }

    #[test]
    fn converts_values_into_rust_types() -> Result<(), String> {
        ensure_eq(bool::from_value(Value::Bool(true)).ok(), Some(true))?;
        ensure_eq(bool::from_value(Value::Int(1)).ok(), Some(true))?;
        ensure_eq(bool::from_value(Value::Uint(0)).ok(), Some(false))?;
        ensure_eq(i64::from_value(Value::Int(-5)).ok(), Some(-5))?;
        ensure_eq(i32::from_value(Value::Uint(5)).ok(), Some(5))?;
        ensure_eq(u64::from_value(Value::Int(5)).ok(), Some(5))?;
        ensure_eq(u8::from_value(Value::Uint(255)).ok(), Some(255))?;
        ensure_eq(f64::from_value(Value::Int(2)).ok(), Some(2.0))?;
        ensure_eq(f32::from_value(Value::Float(1.5)).ok(), Some(1.5))?;
        ensure_eq(
            String::from_value(Value::Text("a".to_string())).ok(),
            Some("a".to_string()),
        )?;
        ensure_eq(
            Vec::<u8>::from_value(Value::Bytes(vec![1, 2])).ok(),
            Some(vec![1, 2]),
        )?;
        ensure_eq(Option::<i64>::from_value(Value::Null).ok(), Some(None))?;
        ensure_eq(Option::<i64>::from_value(Value::Int(4)).ok(), Some(Some(4)))?;
        ensure_eq(Value::from_value(Value::Null).ok(), Some(Value::Null))?;
        Ok(())
    }

    #[test]
    fn rejects_out_of_range_and_mismatched_values() -> Result<(), String> {
        if !matches!(
            i8::from_value(Value::Int(200)),
            Err(MappingError::TypeMismatch {
                expected: "i8",
                actual: "int"
            })
        ) {
            return Err("expected i8 type mismatch".to_string());
        }
        if !matches!(
            u8::from_value(Value::Int(-1)),
            Err(MappingError::TypeMismatch {
                expected: "u8",
                actual: "int"
            })
        ) {
            return Err("expected u8 type mismatch".to_string());
        }
        if !matches!(
            i64::from_value(Value::Uint(u64::MAX)),
            Err(MappingError::TypeMismatch {
                expected: "i64",
                actual: "uint"
            })
        ) {
            return Err("expected i64 type mismatch".to_string());
        }
        if !matches!(
            String::from_value(Value::Int(1)),
            Err(MappingError::TypeMismatch {
                expected: "string",
                actual: "int"
            })
        ) {
            return Err("expected string type mismatch".to_string());
        }
        if !matches!(
            bool::from_value(Value::Int(2)),
            Err(MappingError::TypeMismatch {
                expected: "bool",
                actual: "int"
            })
        ) {
            return Err("expected bool type mismatch".to_string());
        }
        Ok(())
    }
}

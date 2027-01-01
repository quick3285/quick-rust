//! Parameter bindings and the [`args!`] macro.

use crate::error::CompileError;
use crate::value::Value;

/// Named and positional parameters bound to a [`Fragment`](crate::Fragment).
///
/// Build bindings with [`args!`](crate::args) or with [`fields!`](crate::fields) (which
/// serializes a struct into named parameters); [`Fragment::push`](crate::Fragment::push)
/// and [`Fragment::bind`](crate::Fragment::bind) accept `Bindings` directly.
///
/// Named bindings are referenced by `{name}` / `@{name}` placeholders and may
/// be bound in any order, including after the SQL text is written. Positional
/// arguments are referenced by zero-based `{0}` / `@{0}` indexes or consumed in
/// order by anonymous `{}` / `@{}` placeholders.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Bindings {
    named: Vec<(String, Value)>,
    positional: Vec<Value>,
}

impl Bindings {
    /// Creates an empty binding list.
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns whether no named or positional parameters are bound.
    pub fn is_empty(&self) -> bool {
        self.named.is_empty() && self.positional.is_empty()
    }

    /// Binds `value` to the named parameter `name`, replacing any previous
    /// binding of the same name.
    pub fn bind(mut self, name: impl Into<String>, value: impl Into<Value>) -> Self {
        self.set_named(name.into(), value.into());
        self
    }

    /// Appends a positional argument.
    pub fn push(mut self, value: impl Into<Value>) -> Self {
        self.positional.push(value.into());
        self
    }

    /// Merges `other` into `self`: named bindings replace earlier ones with the
    /// same name, positional arguments are appended in order.
    pub fn merge(mut self, other: Bindings) -> Self {
        for (name, value) in other.named {
            self.set_named(name, value);
        }
        self.positional.extend(other.positional);
        self
    }

    /// Returns the value bound to the named parameter `name`.
    pub fn get(&self, name: &str) -> Option<&Value> {
        self.named
            .iter()
            .find(|(existing, _)| existing == name)
            .map(|(_, value)| value)
    }

    /// Returns the positional argument at zero-based `index`.
    pub fn get_at(&self, index: usize) -> Option<&Value> {
        self.positional.get(index)
    }

    /// Serializes `value` (usually a struct deriving `serde::Serialize`) into
    /// named bindings. This is what [`fields!`](crate::fields) expands to.
    pub fn from_serialize<T>(value: &T) -> Result<Self, CompileError>
    where
        T: serde::Serialize + ?Sized,
    {
        crate::fields::serialize_fields(value)
    }

    pub(crate) fn set_named(&mut self, name: String, value: Value) {
        self.named.retain(|(existing, _)| existing != &name);
        self.named.push((name, value));
    }

    pub(crate) fn named(&self) -> &[(String, Value)] {
        &self.named
    }

    pub(crate) fn positional(&self) -> &[Value] {
        &self.positional
    }
}

/// Collects named and positional parameters into [`Bindings`].
///
/// Items are separated by commas and come in three forms:
///
/// - `name = value` binds a named parameter;
/// - `fields!(value)?` expands a `serde::Serialize` struct into named
///   parameters;
/// - any other expression is appended as a positional argument, in order.
///
/// Named items may appear anywhere; positional arguments are numbered only
/// among themselves, in the order they are written.
///
/// # Examples
///
/// ```
/// use quick_db_api::{Fragment, args};
///
/// let mut query = Fragment::new(
///     "select id from news where is_publish = {is_publish} limit {} offset {1}",
/// );
/// query.bind(args![is_publish = true, 20, 40]);
/// ```
#[macro_export]
macro_rules! args {
    (@collect $bindings:ident;) => {};
    (@collect $bindings:ident; fields ! ( $value:expr ) ? , $($rest:tt)*) => {
        $bindings = $bindings.merge($crate::fields!($value)?);
        $crate::args!(@collect $bindings; $($rest)*);
    };
    (@collect $bindings:ident; fields ! ( $value:expr ) ?) => {
        $bindings = $bindings.merge($crate::fields!($value)?);
    };
    (@collect $bindings:ident; $name:ident = $value:expr , $($rest:tt)*) => {
        $bindings = $bindings.bind(stringify!($name), $value);
        $crate::args!(@collect $bindings; $($rest)*);
    };
    (@collect $bindings:ident; $name:ident = $value:expr) => {
        $bindings = $bindings.bind(stringify!($name), $value);
    };
    (@collect $bindings:ident; $value:expr , $($rest:tt)*) => {
        $bindings = $bindings.push($value);
        $crate::args!(@collect $bindings; $($rest)*);
    };
    (@collect $bindings:ident; $value:expr) => {
        $bindings = $bindings.push($value);
    };
    () => {
        $crate::Bindings::new()
    };
    ($($item:tt)+) => {{
        let mut bindings = $crate::Bindings::new();
        $crate::args!(@collect bindings; $($item)+);
        bindings
    }};
}

#[cfg(test)]
mod test {
    use super::*;
    use crate::test_support::ensure_eq;

    #[test]
    fn args_collects_named_and_positional_values() -> Result<(), String> {
        let bindings = args![published = true, "news", 20, offset = 40,];
        ensure_eq(bindings.get("published"), Some(&Value::Bool(true)))?;
        ensure_eq(bindings.get("offset"), Some(&Value::Int(40)))?;
        ensure_eq(bindings.get("missing"), None)?;
        ensure_eq(bindings.get_at(0), Some(&Value::Text("news".to_string())))?;
        ensure_eq(bindings.get_at(1), Some(&Value::Int(20)))?;
        ensure_eq(bindings.get_at(2), None)?;
        ensure_eq(args![].is_empty(), true)?;
        ensure_eq(args![1].get_at(0), Some(&Value::Int(1)))?;
        Ok(())
    }

    #[test]
    fn merge_replaces_named_and_appends_positional() -> Result<(), String> {
        let named = Bindings::new().bind("id", 1).push("a");
        let merged = named
            .merge(Bindings::new().bind("id", 2).push("b"))
            .merge(Bindings::new().bind("extra", 3));
        ensure_eq(merged.get("id"), Some(&Value::Int(2)))?;
        ensure_eq(merged.get("extra"), Some(&Value::Int(3)))?;
        ensure_eq(merged.get_at(0), Some(&Value::Text("a".to_string())))?;
        ensure_eq(merged.get_at(1), Some(&Value::Text("b".to_string())))?;
        ensure_eq(merged.get_at(2), None)?;
        Ok(())
    }

    #[test]
    fn bind_same_name_replaces_previous_value() -> Result<(), String> {
        let bindings = Bindings::new().bind("id", 1).bind("id", 2);
        ensure_eq(bindings.get("id"), Some(&Value::Int(2)))?;
        Ok(())
    }
}

use crate::value::Value;

/// Ordered `name -> value` bindings for named SQL placeholders.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Params {
    entries: Vec<(String, Value)>,
}

impl Params {
    /// Creates an empty parameter list.
    pub fn new() -> Self {
        Self::default()
    }

    /// Binds `value` to `name`, replacing any previous binding of the same name.
    pub fn bind(mut self, name: impl Into<String>, value: impl Into<Value>) -> Self {
        self.set(name.into(), value.into());
        self
    }

    /// Returns whether no parameters are bound.
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Returns the number of bound parameters.
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Returns the value bound to `name`.
    pub fn get(&self, name: &str) -> Option<&Value> {
        self.entries
            .iter()
            .find(|(existing, _)| existing == name)
            .map(|(_, value)| value)
    }

    pub(crate) fn set(&mut self, name: String, value: Value) {
        self.entries.retain(|(existing, _)| existing != &name);
        self.entries.push((name, value));
    }

    pub(crate) fn merge(&mut self, other: Params) {
        for (name, value) in other.entries {
            self.set(name, value);
        }
    }

    pub(crate) fn entries(&self) -> &[(String, Value)] {
        &self.entries
    }
}

/// Builds [`Params`] from `name: value` pairs.
///
/// # Examples
///
/// ```
/// use quick_db_api::{params, Fragment};
///
/// let mut query = Fragment::new("select id from news");
/// query.push(" and is_publish = :is_publish", params! { is_publish: true });
/// ```
#[macro_export]
macro_rules! params {
    () => {
        $crate::Params::new()
    };
    ($($name:ident : $value:expr),+ $(,)?) => {{
        let mut params = $crate::Params::new();
        $(params = params.bind(stringify!($name), $value);)+
        params
    }};
}

#[cfg(test)]
mod test {
    use super::*;
    use crate::test_support::ensure_eq;

    #[test]
    fn builds_params_with_macro() -> Result<(), String> {
        let empty = params! {};
        ensure_eq(empty.is_empty(), true)?;
        ensure_eq(empty.len(), 0)?;

        let bound = params! {
            limit: 20,
            title: "news",
            published: true,
        };
        ensure_eq(bound.len(), 3)?;
        ensure_eq(bound.get("limit"), Some(&Value::Int(20)))?;
        ensure_eq(bound.get("title"), Some(&Value::Text("news".to_string())))?;
        ensure_eq(bound.get("published"), Some(&Value::Bool(true)))?;
        ensure_eq(bound.get("missing"), None)?;
        Ok(())
    }

    #[test]
    fn binding_same_name_replaces_previous_value() -> Result<(), String> {
        let bound = Params::new().bind("id", 1).bind("id", 2);
        ensure_eq(bound.len(), 1)?;
        ensure_eq(bound.get("id"), Some(&Value::Int(2)))?;
        Ok(())
    }
}

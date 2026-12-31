//! Joining, prefix/suffix helpers, and ASCII case-insensitive checks.
//!
//! The case-insensitive helpers fold only ASCII letters; non-ASCII
//! characters must match exactly.

/// Joins all parts with `separator`.
pub fn join<I, S>(parts: I, separator: &str) -> String
where
    I: IntoIterator<Item = S>,
    S: AsRef<str>,
{
    let mut parts = parts.into_iter();
    let mut out = String::new();
    if let Some(first) = parts.next() {
        out.push_str(first.as_ref());
        for part in parts {
            out.push_str(separator);
            out.push_str(part.as_ref());
        }
    }
    out
}

/// Joins non-empty parts with `separator`.
pub fn join_non_empty<I, S>(parts: I, separator: &str) -> String
where
    I: IntoIterator<Item = S>,
    S: AsRef<str>,
{
    let mut out = String::new();
    let mut first = true;
    for part in parts {
        let part = part.as_ref();
        if part.is_empty() {
            continue;
        }
        if !first {
            out.push_str(separator);
        }
        out.push_str(part);
        first = false;
    }
    out
}

/// Prepends `prefix` unless `value` already starts with it.
pub fn ensure_prefix(value: &str, prefix: &str) -> String {
    if value.starts_with(prefix) {
        value.to_string()
    } else {
        let mut out = String::with_capacity(prefix.len() + value.len());
        out.push_str(prefix);
        out.push_str(value);
        out
    }
}

/// Appends `suffix` unless `value` already ends with it.
pub fn ensure_suffix(value: &str, suffix: &str) -> String {
    if value.ends_with(suffix) {
        value.to_string()
    } else {
        let mut out = String::with_capacity(value.len() + suffix.len());
        out.push_str(value);
        out.push_str(suffix);
        out
    }
}

/// `starts_with` with ASCII letters compared case-insensitively.
pub fn starts_with_ignore_case(value: &str, prefix: &str) -> bool {
    value
        .as_bytes()
        .get(..prefix.len())
        .is_some_and(|head| head.eq_ignore_ascii_case(prefix.as_bytes()))
}

/// `ends_with` with ASCII letters compared case-insensitively.
pub fn ends_with_ignore_case(value: &str, suffix: &str) -> bool {
    if suffix.len() > value.len() {
        return false;
    }
    let start = value.len() - suffix.len();
    value.as_bytes()[start..].eq_ignore_ascii_case(suffix.as_bytes())
}

/// `strip_prefix` with ASCII letters compared case-insensitively.
pub fn strip_prefix_ignore_case<'a>(value: &'a str, prefix: &str) -> Option<&'a str> {
    if starts_with_ignore_case(value, prefix) {
        value.get(prefix.len()..)
    } else {
        None
    }
}

/// `strip_suffix` with ASCII letters compared case-insensitively.
pub fn strip_suffix_ignore_case<'a>(value: &'a str, suffix: &str) -> Option<&'a str> {
    if ends_with_ignore_case(value, suffix) {
        value.get(..value.len() - suffix.len())
    } else {
        None
    }
}

#[cfg(test)]
mod test {
    use super::*;
    use crate::test_support::ensure_eq;

    #[test]
    fn join_keeps_empty_parts() -> Result<(), String> {
        ensure_eq(join(["a", "", "b"], ","), "a,,b")?;
        ensure_eq(join(Vec::<&str>::new(), ","), "")?;
        ensure_eq(join(["only"], ","), "only")?;
        ensure_eq(join(["a", "b"].into_iter().map(String::from), "-"), "a-b")?;
        Ok(())
    }

    #[test]
    fn join_skips_empty_parts() -> Result<(), String> {
        ensure_eq(join_non_empty(["a", "", "b"], ","), "a,b")?;
        ensure_eq(join_non_empty(["", ""], ","), "")?;
        ensure_eq(join_non_empty(["only"], ","), "only")?;
        ensure_eq(join_non_empty(Vec::<&str>::new(), ","), "")?;
        Ok(())
    }

    #[test]
    fn prefix_and_suffix_are_idempotent() -> Result<(), String> {
        ensure_eq(ensure_prefix("world", "hello "), "hello world")?;
        ensure_eq(ensure_prefix("hello world", "hello "), "hello world")?;
        ensure_eq(ensure_prefix("x", ""), "x")?;
        ensure_eq(ensure_suffix("file", ".txt"), "file.txt")?;
        ensure_eq(ensure_suffix("file.txt", ".txt"), "file.txt")?;
        Ok(())
    }

    #[test]
    fn ascii_case_insensitive_checks() -> Result<(), String> {
        ensure_eq(starts_with_ignore_case("Hello", "he"), true)?;
        ensure_eq(starts_with_ignore_case("hello", "ELLO"), false)?;
        ensure_eq(ends_with_ignore_case("file.TXT", "txt"), true)?;
        ensure_eq(ends_with_ignore_case("txt", "file.TXT"), false)?;
        ensure_eq(
            strip_prefix_ignore_case("HelloWorld", "hello"),
            Some("World"),
        )?;
        ensure_eq(strip_prefix_ignore_case("HelloWorld", "xyz"), None)?;
        ensure_eq(strip_suffix_ignore_case("hello.TXT", "txt"), Some("hello."))?;
        ensure_eq(strip_suffix_ignore_case("hello.TXT", "md"), None)?;
        Ok(())
    }
}

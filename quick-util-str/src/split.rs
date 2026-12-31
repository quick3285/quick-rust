//! String splitting helpers.
//!
//! Separators are plain string slices. An empty separator never splits:
//! [`split`] returns the input as a single element and [`split_once`] /
//! [`rsplit_once`] return `None`.

/// Splits `value` on every occurrence of `separator`.
pub fn split<'a>(value: &'a str, separator: &str) -> Vec<&'a str> {
    if separator.is_empty() {
        return vec![value];
    }
    value.split(separator).collect()
}

/// Splits `value` at the first occurrence of `separator`.
pub fn split_once<'a>(value: &'a str, separator: &str) -> Option<(&'a str, &'a str)> {
    if separator.is_empty() {
        return None;
    }
    value.split_once(separator)
}

/// Splits `value` at the last occurrence of `separator`.
pub fn rsplit_once<'a>(value: &'a str, separator: &str) -> Option<(&'a str, &'a str)> {
    if separator.is_empty() {
        return None;
    }
    value.rsplit_once(separator)
}

/// Splits `value` on `separator` and drops empty pieces.
///
/// Useful for input such as `"a,,b,"`, which yields `["a", "b"]`.
pub fn split_non_empty<'a>(value: &'a str, separator: &str) -> Vec<&'a str> {
    if value.is_empty() {
        return Vec::new();
    }
    if separator.is_empty() {
        return vec![value];
    }
    value
        .split(separator)
        .filter(|part| !part.is_empty())
        .collect()
}

/// Splits `value` on runs of whitespace.
pub fn split_whitespace(value: &str) -> Vec<&str> {
    value.split_whitespace().collect()
}

#[cfg(test)]
mod test {
    use super::*;
    use crate::test_support::ensure_eq;

    #[test]
    fn split_handles_separators() -> Result<(), String> {
        ensure_eq(split("a,b,c", ","), vec!["a", "b", "c"])?;
        ensure_eq(split("a,,b", ","), vec!["a", "", "b"])?;
        ensure_eq(split("abc", ","), vec!["abc"])?;
        ensure_eq(split("", ","), vec![""])?;
        ensure_eq(split("abc", ""), vec!["abc"])?;
        Ok(())
    }

    #[test]
    fn split_once_returns_both_halves() -> Result<(), String> {
        ensure_eq(split_once("a=b=c", "="), Some(("a", "b=c")))?;
        ensure_eq(rsplit_once("a=b=c", "="), Some(("a=b", "c")))?;
        ensure_eq(split_once("abc", "="), None)?;
        ensure_eq(split_once("abc", ""), None)?;
        ensure_eq(rsplit_once("abc", ""), None)?;
        Ok(())
    }

    #[test]
    fn non_empty_split_skips_empty_pieces() -> Result<(), String> {
        ensure_eq(split_non_empty("a,,b,", ","), vec!["a", "b"])?;
        ensure_eq(split_non_empty("", ","), Vec::<&str>::new())?;
        ensure_eq(split_non_empty("abc", ""), vec!["abc"])?;
        Ok(())
    }

    #[test]
    fn whitespace_split_ignores_runs() -> Result<(), String> {
        ensure_eq(split_whitespace("  a \t b\nc "), vec!["a", "b", "c"])?;
        ensure_eq(split_whitespace("   "), Vec::<&str>::new())?;
        Ok(())
    }
}

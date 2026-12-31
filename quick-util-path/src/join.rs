//! Joining and trailing-slash helpers.

use crate::normalize::normalize;

/// Joins `base` with `parts` and normalizes the result.
///
/// Parts are always treated as relative: a leading `/` is stripped instead of
/// replacing `base`, unlike `std::path::Path::join`. Empty parts are skipped.
/// Whether the result is absolute is decided by `base` alone.
pub fn join(base: &str, parts: &[&str]) -> String {
    let mut combined = String::from(base);
    for part in parts {
        let relative = part.trim_start_matches('/');
        if relative.is_empty() {
            continue;
        }
        if !combined.is_empty() && !combined.ends_with('/') {
            combined.push('/');
        }
        combined.push_str(relative);
    }
    normalize(&combined)
}

/// Removes trailing `/` from a path string.
///
/// A value made only of slashes becomes `/`; an empty input stays empty.
pub fn strip_trailing_slash(value: &str) -> &str {
    let trimmed = value.trim_end_matches('/');
    if trimmed.is_empty() && value.starts_with('/') {
        "/"
    } else {
        trimmed
    }
}

/// Appends `/` unless the path already ends with one.
///
/// An empty input stays empty.
pub fn ensure_trailing_slash(value: &str) -> String {
    if value.is_empty() || value.ends_with('/') {
        value.to_string()
    } else {
        format!("{value}/")
    }
}

#[cfg(test)]
mod test {
    use super::*;
    use crate::test_support::ensure_eq;

    #[test]
    fn joins_parts_under_base() -> Result<(), String> {
        ensure_eq(join("/srv/app", &["/etc", "..", "conf"]), "/srv/app/conf")?;
        ensure_eq(join("a", &["b", "", "c"]), "a/b/c")?;
        ensure_eq(join("/", &["a", "b"]), "/a/b")?;
        ensure_eq(join("/srv/app", &["..", "secret"]), "/srv/secret")?;
        ensure_eq(join("", &["a", "b"]), "a/b")?;
        ensure_eq(join("a/", &["b"]), "a/b")?;
        ensure_eq(join("/a", &[]), "/a")?;
        ensure_eq(join("", &["/etc"]), "etc")?;
        Ok(())
    }

    #[test]
    fn handles_trailing_slashes() -> Result<(), String> {
        ensure_eq(strip_trailing_slash("/a/b///"), "/a/b")?;
        ensure_eq(strip_trailing_slash("/"), "/")?;
        ensure_eq(strip_trailing_slash("///"), "/")?;
        ensure_eq(strip_trailing_slash(""), "")?;
        ensure_eq(ensure_trailing_slash("/a/b"), "/a/b/")?;
        ensure_eq(ensure_trailing_slash("/"), "/")?;
        ensure_eq(ensure_trailing_slash("a/"), "a/")?;
        ensure_eq(ensure_trailing_slash(""), "")?;
        Ok(())
    }
}

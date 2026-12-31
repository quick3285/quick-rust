//! Path classification and containment checks.

use crate::normalize::normalize;

/// Returns `true` when the path starts with `/` under POSIX semantics.
pub fn is_absolute(value: &str) -> bool {
    value.starts_with('/')
}

/// Returns `true` when the normalized path stays inside its starting
/// directory.
///
/// An empty input, an absolute path, and any normalized path whose leading
/// segment is `..` are rejected. A normalized `.` is accepted.
pub fn is_safe_relative(value: &str) -> bool {
    if value.is_empty() {
        return false;
    }
    let normalized = normalize(value);
    !normalized.starts_with('/') && normalized != ".." && !normalized.starts_with("../")
}

/// Returns the path of `target` relative to `base` when `target` equals or
/// lies under `base`.
///
/// Both inputs are normalized first. Equal paths yield `.`. Comparison works
/// on whole segments, so `/a/b` does not contain `/a/bc`. `base` as `.`
/// accepts any normalized relative target that does not climb with `..`.
/// Empty inputs yield `None`.
pub fn relative_to(base: &str, target: &str) -> Option<String> {
    if base.is_empty() || target.is_empty() {
        return None;
    }
    let base = normalize(base);
    let target = normalize(target);
    if base == "." {
        if target == "." {
            return Some(String::from("."));
        }
        if target.starts_with('/') || target == ".." || target.starts_with("../") {
            return None;
        }
        return Some(target);
    }
    if target == base {
        return Some(String::from("."));
    }
    let prefix = if base == "/" {
        String::from("/")
    } else {
        format!("{base}/")
    };
    let relative = target.strip_prefix(&prefix)?;
    if relative == ".." || relative.starts_with("../") {
        None
    } else {
        Some(relative.to_string())
    }
}

/// Returns `true` when `target` equals or lies under `base`.
///
/// Equivalent to [`relative_to`] returning `Some`.
pub fn is_within(base: &str, target: &str) -> bool {
    relative_to(base, target).is_some()
}

#[cfg(test)]
mod test {
    use super::*;
    use crate::test_support::{ensure, ensure_eq};

    #[test]
    fn detects_absolute_paths() -> Result<(), String> {
        ensure(is_absolute("/a"), "\"/a\" is absolute")?;
        ensure(is_absolute("/"), "\"/\" is absolute")?;
        ensure(!is_absolute("a"), "\"a\" is relative")?;
        ensure(!is_absolute(r"\a"), "\"\\a\" is relative")?;
        ensure(!is_absolute(""), "empty string is relative")?;
        Ok(())
    }

    #[test]
    fn rejects_parent_escapes() -> Result<(), String> {
        ensure(is_safe_relative("a/../b"), "a/../b stays inside")?;
        ensure(is_safe_relative("."), ". is safe")?;
        ensure(is_safe_relative("..foo"), "..foo is a normal name")?;
        ensure(!is_safe_relative("../etc"), "../etc escapes")?;
        ensure(!is_safe_relative("a/../../b"), "a/../../b escapes")?;
        ensure(!is_safe_relative("/a"), "/a is absolute")?;
        ensure(!is_safe_relative(".."), ".. escapes")?;
        ensure(!is_safe_relative(""), "empty path is unsafe")?;
        Ok(())
    }

    #[test]
    fn checks_containment_by_segment() -> Result<(), String> {
        ensure(is_within("/a/b", "/a/b"), "same path is within")?;
        ensure(is_within("/a/b", "/a/b/c"), "child is within")?;
        ensure(!is_within("/a/b", "/a/bc"), "sibling prefix is not within")?;
        ensure(!is_within("/a/b", "/a/c"), "unrelated path is not within")?;
        ensure(is_within("/", "/a"), "root contains absolute paths")?;
        ensure(is_within("a", "a/b"), "relative base contains child")?;
        ensure(is_within(".", "a"), "dot contains relative path")?;
        ensure(!is_within(".", "../a"), "dot does not contain parent path")?;
        ensure(
            !is_within("..", "../../a"),
            "parent base does not contain grandparent",
        )?;
        ensure(!is_within("", "a"), "empty base contains nothing")?;
        Ok(())
    }

    #[test]
    fn computes_relative_paths() -> Result<(), String> {
        ensure_eq(relative_to("/a/b", "/a/b/c"), Some(String::from("c")))?;
        ensure_eq(relative_to("/a/b", "/a/b"), Some(String::from(".")))?;
        ensure_eq(relative_to("/a/b", "/a/bc"), None::<String>)?;
        ensure_eq(relative_to("/", "/a"), Some(String::from("a")))?;
        ensure_eq(relative_to("/a", "/a/b/c"), Some(String::from("b/c")))?;
        ensure_eq(relative_to(".", "a"), Some(String::from("a")))?;
        ensure_eq(relative_to(".", "."), Some(String::from(".")))?;
        ensure_eq(relative_to("..", "../a"), Some(String::from("a")))?;
        ensure_eq(relative_to("", "a"), None::<String>)?;
        ensure_eq(relative_to("/a", ""), None::<String>)?;
        Ok(())
    }
}

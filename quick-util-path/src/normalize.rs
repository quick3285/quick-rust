//! Normalization of path strings under POSIX semantics.
//!
//! Only `/` is treated as a separator. Backslashes and drive letters are
//! ordinary characters here; [`normalize_from_windows`] is the single entry
//! point for converting Windows-style input.

/// Normalizes a path string under POSIX semantics.
///
/// Collapses repeated `/`, removes `.` segments, resolves `..` lexically, and
/// drops a trailing `/`. Absolute paths never climb above the root; for
/// relative paths, unresolved leading `..` segments are preserved. An empty
/// input returns an empty string, and a path that reduces to nothing returns
/// `.`.
///
/// This is a pure string operation: it never touches the file system and
/// treats `\` and `C:` as ordinary characters.
pub fn normalize(value: &str) -> String {
    if value.is_empty() {
        return String::new();
    }
    let absolute = value.starts_with('/');
    let mut segments: Vec<&str> = Vec::new();
    for segment in value.split('/') {
        match segment {
            "" | "." => continue,
            ".." => {
                let can_pop = matches!(segments.last(), Some(last) if *last != "..");
                if can_pop {
                    segments.pop();
                } else if !absolute {
                    segments.push("..");
                }
            }
            _ => segments.push(segment),
        }
    }
    if absolute {
        if segments.is_empty() {
            String::from("/")
        } else {
            format!("/{}", segments.join("/"))
        }
    } else if segments.is_empty() {
        String::from(".")
    } else {
        segments.join("/")
    }
}

/// Collapses repeated `/` without resolving `.`, `..`, or trailing slashes.
///
/// Returns the input unchanged except for runs of consecutive `/` being
/// reduced to a single `/`.
pub fn normalize_separator(value: &str) -> String {
    let mut normalized = String::with_capacity(value.len());
    let mut previous_was_slash = false;
    for ch in value.chars() {
        if ch == '/' {
            if !previous_was_slash {
                normalized.push('/');
            }
            previous_was_slash = true;
        } else {
            normalized.push(ch);
            previous_was_slash = false;
        }
    }
    normalized
}

/// Converts a Windows-style path to the POSIX form and normalizes it.
///
/// Each `\` becomes `/`, then [`normalize`] runs. Drive letters such as `C:`
/// stay ordinary leading segments and UNC prefixes are not preserved: the
/// leading `\\` collapses to a single `/`.
pub fn normalize_from_windows(value: &str) -> String {
    let replaced = value.replace('\\', "/");
    normalize(&replaced)
}

#[cfg(test)]
mod test {
    use super::*;
    use crate::test_support::ensure_eq;

    #[test]
    fn normalizes_posix_paths() -> Result<(), String> {
        ensure_eq(normalize(""), "")?;
        ensure_eq(normalize("/"), "/")?;
        ensure_eq(normalize("/a//b/./c/../d/"), "/a/b/d")?;
        ensure_eq(normalize("a//b/"), "a/b")?;
        ensure_eq(normalize("./a"), "a")?;
        ensure_eq(normalize("."), ".")?;
        ensure_eq(normalize("a/.."), ".")?;
        ensure_eq(normalize("a/../../b"), "../b")?;
        ensure_eq(normalize("../a"), "../a")?;
        ensure_eq(normalize("/../a"), "/a")?;
        ensure_eq(normalize("///"), "/")?;
        Ok(())
    }

    #[test]
    fn leaves_backslashes_and_drive_letters_alone() -> Result<(), String> {
        ensure_eq(normalize(r"a\b"), r"a\b")?;
        ensure_eq(normalize(r"C:\Users\alice"), r"C:\Users\alice")?;
        Ok(())
    }

    #[test]
    fn collapses_slashes_only() -> Result<(), String> {
        ensure_eq(normalize_separator(""), "")?;
        ensure_eq(normalize_separator("//a///b/"), "/a/b/")?;
        ensure_eq(normalize_separator("///"), "/")?;
        ensure_eq(normalize_separator("./a/../b"), "./a/../b")?;
        Ok(())
    }

    #[test]
    fn converts_windows_paths() -> Result<(), String> {
        ensure_eq(normalize_from_windows(r"C:\Users\alice"), "C:/Users/alice")?;
        ensure_eq(normalize_from_windows(r"C:\Users\..\alice"), "C:/alice")?;
        ensure_eq(normalize_from_windows(r"C:\Users\alice\"), "C:/Users/alice")?;
        ensure_eq(
            normalize_from_windows(r"\\server\share\dir"),
            "/server/share/dir",
        )?;
        ensure_eq(normalize_from_windows(r"..\a\..\b"), "../b")?;
        ensure_eq(normalize_from_windows(r"C:\"), "C:")?;
        ensure_eq(normalize_from_windows(""), "")?;
        Ok(())
    }
}

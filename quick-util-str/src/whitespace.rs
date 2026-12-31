//! Whitespace cleanup and text normalization.

/// Trims leading and trailing whitespace and collapses every internal run
/// of whitespace into a single space.
pub fn collapse_whitespace(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    let mut pending_space = false;
    let mut started = false;
    for ch in value.chars() {
        if ch.is_whitespace() {
            if started {
                pending_space = true;
            }
            continue;
        }
        if pending_space {
            out.push(' ');
            pending_space = false;
        }
        out.push(ch);
        started = true;
    }
    out
}

/// Converts `\r\n` and lone `\r` into `\n`.
pub fn normalize_newlines(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    let mut chars = value.chars().peekable();
    while let Some(ch) = chars.next() {
        if ch == '\r' {
            if chars.peek() == Some(&'\n') {
                chars.next();
            }
            out.push('\n');
        } else {
            out.push(ch);
        }
    }
    out
}

/// Removes lines that are empty or contain only whitespace, joining the
/// rest with `\n`.
pub fn remove_blank_lines(value: &str) -> String {
    value
        .lines()
        .filter(|line| !line.trim().is_empty())
        .collect::<Vec<_>>()
        .join("\n")
}

/// Collapses runs of blank lines into a single blank line, joining lines
/// with `\n`.
pub fn collapse_blank_lines(value: &str) -> String {
    let mut kept: Vec<&str> = Vec::new();
    let mut previous_blank = false;
    for line in value.lines() {
        let blank = line.trim().is_empty();
        if blank && previous_blank {
            continue;
        }
        kept.push(line);
        previous_blank = blank;
    }
    kept.join("\n")
}

pub(crate) fn is_invisible(ch: char) -> bool {
    if matches!(ch, '\n' | '\r' | '\t') {
        return false;
    }
    ch.is_control()
        || matches!(
            ch,
            '\u{200B}'..='\u{200D}'
                | '\u{FEFF}'
                | '\u{202A}'..='\u{202E}'
                | '\u{2066}'..='\u{2069}'
        )
}

fn is_trim_char(ch: char) -> bool {
    ch.is_whitespace() || is_invisible(ch)
}

/// Removes leading and trailing whitespace and invisible characters.
///
/// In addition to Unicode whitespace, this trims control characters,
/// zero-width characters, the byte-order mark, and bidirectional control
/// characters. Characters inside the string are left untouched.
pub fn trim(value: &str) -> &str {
    value.trim_matches(is_trim_char)
}

/// Removes leading whitespace and invisible characters.
pub fn trim_start(value: &str) -> &str {
    value.trim_start_matches(is_trim_char)
}

/// Returns `true` when `value` is empty or contains only whitespace and
/// invisible characters.
pub fn is_blank(value: &str) -> bool {
    trim(value).is_empty()
}

/// Removes trailing whitespace and invisible characters.
pub fn trim_end(value: &str) -> &str {
    value.trim_end_matches(is_trim_char)
}

/// Removes control characters (except `\n`, `\r`, `\t`), zero-width
/// characters, the byte-order mark, and bidirectional control characters.
pub fn strip_invisible(value: &str) -> String {
    value.chars().filter(|&ch| !is_invisible(ch)).collect()
}

#[cfg(test)]
mod test {
    use super::*;
    use crate::test_support::ensure_eq;

    #[test]
    fn collapse_whitespace_trims_and_joins() -> Result<(), String> {
        ensure_eq(
            collapse_whitespace("  hello   world\n\tfoo "),
            "hello world foo",
        )?;
        ensure_eq(collapse_whitespace("   \n\t "), "")?;
        ensure_eq(collapse_whitespace(""), "")?;
        Ok(())
    }

    #[test]
    fn newlines_are_normalized() -> Result<(), String> {
        ensure_eq(normalize_newlines("a\r\nb\rc\n"), "a\nb\nc\n")?;
        ensure_eq(normalize_newlines("plain"), "plain")?;
        Ok(())
    }

    #[test]
    fn blank_lines_are_removed_or_collapsed() -> Result<(), String> {
        ensure_eq(remove_blank_lines("a\n\n b \n\t\nc\n"), "a\n b \nc")?;
        ensure_eq(collapse_blank_lines("a\n\n\nb"), "a\n\nb")?;
        ensure_eq(collapse_blank_lines("a\nb"), "a\nb")?;
        Ok(())
    }

    #[test]
    fn invisible_characters_are_stripped() -> Result<(), String> {
        ensure_eq(strip_invisible("a\u{200B}b\u{0007}c\n"), "abc\n")?;
        ensure_eq(strip_invisible("a\tb"), "a\tb")?;
        Ok(())
    }

    #[test]
    fn trim_removes_whitespace_and_invisible_characters() -> Result<(), String> {
        ensure_eq(trim(" \u{200B} hello \u{FEFF}\n"), "hello")?;
        ensure_eq(trim("\u{0007}hello\u{0007}"), "hello")?;
        ensure_eq(trim(" \t "), "")?;
        ensure_eq(trim("a b"), "a b")?;
        ensure_eq(trim_start("\u{200B}  hello "), "hello ")?;
        ensure_eq(trim_end(" hello \u{200B}\t"), " hello")?;
        Ok(())
    }

    #[test]
    fn blank_detection_matches_trim_semantics() -> Result<(), String> {
        ensure_eq(is_blank(""), true)?;
        ensure_eq(is_blank(" \t\n\u{200B}\u{FEFF}"), true)?;
        ensure_eq(is_blank(" a "), false)?;
        ensure_eq(is_blank("\u{0007}"), true)?;
        Ok(())
    }
}

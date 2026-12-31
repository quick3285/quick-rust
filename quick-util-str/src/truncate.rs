//! Truncation by character count, display width, and line count.

use std::borrow::Cow;

use unicode_width::UnicodeWidthChar;

use crate::width::display_width;

/// Returns the first `char_count` characters of `value`.
pub fn take_prefix(value: &str, char_count: usize) -> &str {
    match value.char_indices().nth(char_count) {
        Some((index, _)) => &value[..index],
        None => value,
    }
}

/// Returns the last `char_count` characters of `value`.
pub fn take_suffix(value: &str, char_count: usize) -> &str {
    if char_count == 0 {
        return "";
    }
    let total = value.chars().count();
    if char_count >= total {
        return value;
    }
    let start = value
        .char_indices()
        .nth(total - char_count)
        .map(|(index, _)| index)
        .unwrap_or(0);
    &value[start..]
}

/// Truncates to at most `max_chars` characters, appending `ellipsis` when
/// cut. The ellipsis counts toward the limit; if it does not fit, it is
/// itself truncated.
pub fn truncate_with_ellipsis<'a>(
    value: &'a str,
    max_chars: usize,
    ellipsis: &str,
) -> Cow<'a, str> {
    let total = value.chars().count();
    if total <= max_chars {
        return Cow::Borrowed(value);
    }
    if max_chars == 0 {
        return Cow::Borrowed("");
    }
    let ellipsis_count = ellipsis.chars().count();
    if ellipsis_count >= max_chars {
        return Cow::Owned(take_prefix(ellipsis, max_chars).to_string());
    }
    let prefix = take_prefix(value, max_chars - ellipsis_count);
    let mut out = String::with_capacity(prefix.len() + ellipsis.len());
    out.push_str(prefix);
    out.push_str(ellipsis);
    Cow::Owned(out)
}

/// Keeps the head and tail of `value` and puts `ellipsis` in the middle,
/// staying within `max_chars` characters. The extra character, if any,
/// goes to the head.
pub fn truncate_middle<'a>(value: &'a str, max_chars: usize, ellipsis: &str) -> Cow<'a, str> {
    let total = value.chars().count();
    if total <= max_chars {
        return Cow::Borrowed(value);
    }
    if max_chars == 0 {
        return Cow::Borrowed("");
    }
    let ellipsis_count = ellipsis.chars().count();
    if ellipsis_count >= max_chars {
        return Cow::Owned(take_prefix(ellipsis, max_chars).to_string());
    }
    let remaining = max_chars - ellipsis_count;
    let head = remaining.div_ceil(2);
    let tail = remaining - head;
    let mut out = String::with_capacity(value.len().min(ellipsis.len() + max_chars * 4));
    out.push_str(take_prefix(value, head));
    out.push_str(ellipsis);
    out.push_str(take_suffix(value, tail));
    Cow::Owned(out)
}

/// Returns the first `max_lines` lines, keeping the trailing line break of
/// the last returned line.
pub fn take_lines(value: &str, max_lines: usize) -> &str {
    if max_lines == 0 {
        return "";
    }
    let mut count = 0;
    for (index, ch) in value.char_indices() {
        if ch == '\n' {
            count += 1;
            if count == max_lines {
                return &value[..=index];
            }
        }
    }
    value
}

/// Returns the last `max_lines` lines, keeping a trailing line break if the
/// input had one.
pub fn take_last_lines(value: &str, max_lines: usize) -> &str {
    if max_lines == 0 {
        return "";
    }
    let body = value.strip_suffix('\n').unwrap_or(value);
    let mut count = 0;
    for (index, ch) in body.char_indices().rev() {
        if ch == '\n' {
            count += 1;
            if count == max_lines {
                return &value[index + 1..];
            }
        }
    }
    value
}

/// Returns the longest prefix of `value` whose display width fits in
/// `max_width`. Wide characters that would overflow are dropped whole.
pub fn truncate_to_width(value: &str, max_width: usize) -> &str {
    let mut width = 0;
    for (index, ch) in value.char_indices() {
        let char_width = UnicodeWidthChar::width(ch).unwrap_or(0);
        if width + char_width > max_width {
            return &value[..index];
        }
        width += char_width;
    }
    value
}

/// Truncates to at most `max_width` display columns, appending `ellipsis`
/// when cut. The ellipsis width counts toward the limit; if it does not
/// fit, it is itself truncated.
pub fn truncate_to_width_with_ellipsis<'a>(
    value: &'a str,
    max_width: usize,
    ellipsis: &str,
) -> Cow<'a, str> {
    if display_width(value) <= max_width {
        return Cow::Borrowed(value);
    }
    let ellipsis_width = display_width(ellipsis);
    if ellipsis_width >= max_width {
        return Cow::Owned(truncate_to_width(ellipsis, max_width).to_string());
    }
    let prefix = truncate_to_width(value, max_width - ellipsis_width);
    let mut out = String::with_capacity(prefix.len() + ellipsis.len());
    out.push_str(prefix);
    out.push_str(ellipsis);
    Cow::Owned(out)
}

#[cfg(test)]
mod test {
    use super::*;
    use crate::test_support::{ensure, ensure_eq};

    #[test]
    fn prefix_and_suffix_are_character_safe() -> Result<(), String> {
        ensure_eq(take_prefix("hello", 3), "hel")?;
        ensure_eq(take_prefix("hello", 0), "")?;
        ensure_eq(take_prefix("hello", 10), "hello")?;
        ensure_eq(take_prefix("中文世界", 2), "中文")?;
        ensure_eq(take_suffix("hello", 2), "lo")?;
        ensure_eq(take_suffix("hello", 0), "")?;
        ensure_eq(take_suffix("hello", 10), "hello")?;
        ensure_eq(take_suffix("中文世界", 2), "世界")?;
        Ok(())
    }

    #[test]
    fn ellipsis_truncation_respects_limit() -> Result<(), String> {
        ensure_eq(truncate_with_ellipsis("hello world", 8, "…"), "hello w…")?;
        ensure_eq(truncate_with_ellipsis("hello", 10, "…").as_ref(), "hello")?;
        ensure_eq(truncate_with_ellipsis("hello", 0, "…").as_ref(), "")?;
        ensure_eq(truncate_with_ellipsis("hello", 2, "...").as_ref(), "..")?;
        let kept = truncate_with_ellipsis("hello", 10, "…");
        ensure(
            matches!(kept, Cow::Borrowed(_)),
            "short input stays borrowed",
        )?;
        Ok(())
    }

    #[test]
    fn middle_truncation_keeps_both_ends() -> Result<(), String> {
        ensure_eq(truncate_middle("0123456789", 5, "…").as_ref(), "01…89")?;
        ensure_eq(truncate_middle("0123456789", 6, "…").as_ref(), "012…89")?;
        ensure_eq(truncate_middle("short", 10, "…").as_ref(), "short")?;
        ensure_eq(truncate_middle("short", 0, "…").as_ref(), "")?;
        Ok(())
    }

    #[test]
    fn line_truncation_keeps_line_breaks() -> Result<(), String> {
        ensure_eq(take_lines("a\nb\nc", 2), "a\nb\n")?;
        ensure_eq(take_lines("a\nb\nc", 10), "a\nb\nc")?;
        ensure_eq(take_lines("a\nb\nc\n", 2), "a\nb\n")?;
        ensure_eq(take_lines("a\nb\nc", 0), "")?;
        ensure_eq(take_last_lines("a\nb\nc", 2), "b\nc")?;
        ensure_eq(take_last_lines("a\nb\nc\n", 2), "b\nc\n")?;
        ensure_eq(take_last_lines("a\nb\nc", 10), "a\nb\nc")?;
        ensure_eq(take_last_lines("a\nb\nc", 0), "")?;
        Ok(())
    }

    #[test]
    fn width_truncation_does_not_split_wide_chars() -> Result<(), String> {
        ensure_eq(truncate_to_width("中文abc", 4), "中文")?;
        ensure_eq(truncate_to_width("中文abc", 3), "中")?;
        ensure_eq(truncate_to_width("中文abc", 0), "")?;
        ensure_eq(truncate_to_width("中文abc", 20), "中文abc")?;
        ensure_eq(
            truncate_to_width_with_ellipsis("中文abc", 5, "…").as_ref(),
            "中文…",
        )?;
        ensure_eq(
            truncate_to_width_with_ellipsis("abcdef", 2, "...").as_ref(),
            "..",
        )?;
        Ok(())
    }
}

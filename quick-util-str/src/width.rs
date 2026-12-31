//! Display width measurement and padding.

use unicode_width::{UnicodeWidthChar, UnicodeWidthStr};

/// Returns the terminal display width of `value`.
///
/// Wide characters (such as CJK) count as 2, control characters as 0.
pub fn display_width(value: &str) -> usize {
    UnicodeWidthStr::width(value)
}

fn char_width(ch: char) -> usize {
    UnicodeWidthChar::width(ch).unwrap_or(0)
}

/// Pads `value` on the left with `fill` up to `target_width` columns.
///
/// A wide `fill` char may leave the result narrower than `target_width`;
/// a zero-width or negative-width fill leaves `value` unchanged.
pub fn pad_start(value: &str, target_width: usize, fill: char) -> String {
    let current = display_width(value);
    if current >= target_width {
        return value.to_string();
    }
    let fill_width = char_width(fill);
    if fill_width == 0 {
        return value.to_string();
    }
    let count = (target_width - current) / fill_width;
    let mut out = String::with_capacity(value.len() + count * fill.len_utf8());
    for _ in 0..count {
        out.push(fill);
    }
    out.push_str(value);
    out
}

/// Pads `value` on the right with `fill` up to `target_width` columns.
///
/// A wide `fill` char may leave the result narrower than `target_width`;
/// a zero-width or negative-width fill leaves `value` unchanged.
pub fn pad_end(value: &str, target_width: usize, fill: char) -> String {
    let current = display_width(value);
    if current >= target_width {
        return value.to_string();
    }
    let fill_width = char_width(fill);
    if fill_width == 0 {
        return value.to_string();
    }
    let count = (target_width - current) / fill_width;
    let mut out = String::with_capacity(value.len() + count * fill.len_utf8());
    out.push_str(value);
    for _ in 0..count {
        out.push(fill);
    }
    out
}

#[cfg(test)]
mod test {
    use super::*;
    use crate::test_support::ensure_eq;

    #[test]
    fn width_counts_wide_characters_as_two() -> Result<(), String> {
        ensure_eq(display_width(""), 0)?;
        ensure_eq(display_width("abc"), 3)?;
        ensure_eq(display_width("中文"), 4)?;
        ensure_eq(display_width("a中b"), 4)?;
        Ok(())
    }

    #[test]
    fn pad_start_adds_fill_before_value() -> Result<(), String> {
        ensure_eq(pad_start("42", 5, '0'), "00042")?;
        ensure_eq(pad_start("abc", 2, ' '), "abc")?;
        ensure_eq(pad_start("", 3, ' '), "   ")?;
        Ok(())
    }

    #[test]
    fn pad_end_adds_fill_after_value() -> Result<(), String> {
        ensure_eq(pad_end("a", 3, '.'), "a..")?;
        ensure_eq(pad_end("abc", 3, '.'), "abc")?;
        Ok(())
    }

    #[test]
    fn pad_with_wide_or_zero_width_fill() -> Result<(), String> {
        let wide = pad_start("a", 4, '中');
        ensure_eq(wide, "中a")?;
        ensure_eq(pad_end("a", 4, '中'), "a中")?;
        ensure_eq(pad_start("abc", 5, '\u{200B}'), "abc")?;
        Ok(())
    }
}

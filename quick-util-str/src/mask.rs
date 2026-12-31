//! Masking for sensitive values such as tokens, phone numbers, and keys.

use unicode_width::UnicodeWidthChar;

use crate::truncate::{take_prefix, take_suffix};
use crate::width::display_width;

/// Masks the middle characters of `value` with `mask_char`, keeping
/// `keep_start` leading and `keep_end` trailing characters.
///
/// Returns `value` unchanged when the kept parts cover it.
pub fn mask_with(value: &str, keep_start: usize, keep_end: usize, mask_char: char) -> String {
    let total = value.chars().count();
    if keep_start.saturating_add(keep_end) >= total {
        return value.to_string();
    }
    let hidden = total - keep_start - keep_end;
    let prefix = take_prefix(value, keep_start);
    let suffix = take_suffix(value, keep_end);
    let mut out =
        String::with_capacity(prefix.len() + suffix.len() + hidden * mask_char.len_utf8());
    out.push_str(prefix);
    for _ in 0..hidden {
        out.push(mask_char);
    }
    out.push_str(suffix);
    out
}

/// Masks the middle characters of `value` with `*`.
pub fn mask(value: &str, keep_start: usize, keep_end: usize) -> String {
    mask_with(value, keep_start, keep_end, '*')
}

/// Replaces every character of `value` with `mask_char`.
pub fn mask_all_with(value: &str, mask_char: char) -> String {
    value.chars().map(|_| mask_char).collect()
}

/// Replaces every character of `value` with `*`.
pub fn mask_all(value: &str) -> String {
    mask_all_with(value, '*')
}

/// Masks `value` by display width, keeping `keep_start_width` leading and
/// `keep_end_width` trailing columns.
///
/// Masked columns are filled with `*` so the display width is preserved.
/// Returns `value` unchanged when the kept widths cover it.
pub fn mask_by_width(value: &str, keep_start_width: usize, keep_end_width: usize) -> String {
    let total_width = display_width(value);
    if keep_start_width.saturating_add(keep_end_width) >= total_width {
        return value.to_string();
    }

    let mut prefix_end = 0;
    let mut prefix_width = 0;
    for (index, ch) in value.char_indices() {
        let width = UnicodeWidthChar::width(ch).unwrap_or(0);
        if prefix_width + width > keep_start_width {
            break;
        }
        prefix_width += width;
        prefix_end = index + ch.len_utf8();
    }

    let mut suffix_start = value.len();
    let mut suffix_width = 0;
    for (index, ch) in value.char_indices().rev() {
        let width = UnicodeWidthChar::width(ch).unwrap_or(0);
        if suffix_width + width > keep_end_width {
            break;
        }
        suffix_width += width;
        suffix_start = index;
    }

    if prefix_end > suffix_start {
        return value.to_string();
    }

    let hidden_width = display_width(&value[prefix_end..suffix_start]);
    let mut out = String::with_capacity(value.len() + hidden_width);
    out.push_str(&value[..prefix_end]);
    for _ in 0..hidden_width {
        out.push('*');
    }
    out.push_str(&value[suffix_start..]);
    out
}

#[cfg(test)]
mod test {
    use super::*;
    use crate::test_support::ensure_eq;

    #[test]
    fn mask_keeps_edges_and_hides_middle() -> Result<(), String> {
        ensure_eq(mask("13800138000", 3, 4), "138****8000")?;
        ensure_eq(mask("abc", 2, 2), "abc")?;
        ensure_eq(mask("", 1, 1), "")?;
        ensure_eq(mask("张三丰", 1, 1), "张*丰")?;
        Ok(())
    }

    #[test]
    fn mask_all_hides_everything() -> Result<(), String> {
        ensure_eq(mask_all("secret"), "******")?;
        ensure_eq(mask_all(""), "")?;
        ensure_eq(mask_all_with("abc", '#'), "###")?;
        ensure_eq(mask_with("secret", 0, 0, '#'), "######")?;
        Ok(())
    }

    #[test]
    fn width_mask_preserves_display_width() -> Result<(), String> {
        ensure_eq(mask_by_width("abcdef", 2, 2), "ab**ef")?;
        ensure_eq(mask_by_width("张三丰", 2, 2), "张**丰")?;
        ensure_eq(mask_by_width("abc", 5, 5), "abc")?;
        ensure_eq(display_width(&mask_by_width("张三丰", 2, 2)), 6)?;
        Ok(())
    }
}

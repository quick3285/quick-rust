//! Lightweight formatting helpers: placeholder filling, digit grouping,
//! and byte-size display.

/// Replaces `{name}` placeholders with the matching value in a single pass.
///
/// Keys are bare names without braces. Unknown placeholders are left as-is,
/// and replacement text is not scanned again. If a key repeats, the first
/// matching entry wins.
pub fn replace_placeholders(value: &str, placeholders: &[(&str, &str)]) -> String {
    let mut out = String::with_capacity(value.len());
    let mut rest = value;
    while let Some(open) = rest.find('{') {
        let Some(close_offset) = rest[open + 1..].find('}') else {
            out.push_str(rest);
            return out;
        };
        let close = open + 1 + close_offset;
        let key = &rest[open + 1..close];
        if let Some((_, replacement)) = placeholders.iter().find(|(name, _)| *name == key) {
            out.push_str(&rest[..open]);
            out.push_str(replacement);
            rest = &rest[close + 1..];
        } else {
            out.push_str(&rest[..=open]);
            rest = &rest[open + 1..];
        }
    }
    out.push_str(rest);
    out
}

/// Formats an integer with `separator` every three digits, e.g.
/// `1234567` becomes `1,234,567`.
pub fn format_thousands_with(value: i64, separator: char) -> String {
    let digits = value.unsigned_abs().to_string();
    let mut out = String::new();
    if value < 0 {
        out.push('-');
    }
    let first_group = digits.len() % 3;
    let mut index = 0;
    if first_group > 0 {
        out.push_str(&digits[..first_group]);
        index = first_group;
    }
    while index < digits.len() {
        if index > 0 {
            out.push(separator);
        }
        out.push_str(&digits[index..index + 3]);
        index += 3;
    }
    out
}

/// Formats an integer with `,` every three digits.
pub fn format_thousands(value: i64) -> String {
    format_thousands_with(value, ',')
}

const BYTE_UNIT: [&str; 7] = ["B", "KB", "MB", "GB", "TB", "PB", "EB"];

/// Formats a byte count using 1024-based units and one decimal place
/// (`512 B`, `1.5 KB`).
pub fn format_byte_size(value: u64) -> String {
    if value < 1024 {
        return format!("{value} B");
    }
    let mut scaled = value as f64;
    let mut unit = 0;
    while scaled >= 1024.0 && unit < BYTE_UNIT.len() - 1 {
        scaled /= 1024.0;
        unit += 1;
    }
    format!("{scaled:.1} {}", BYTE_UNIT[unit])
}

#[cfg(test)]
mod test {
    use super::*;
    use crate::test_support::ensure_eq;

    #[test]
    fn placeholders_are_replaced_once() -> Result<(), String> {
        ensure_eq(
            replace_placeholders("hello {name}, {missing}", &[("name", "world")]),
            "hello world, {missing}",
        )?;
        ensure_eq(
            replace_placeholders("{a}", &[("a", "{b}"), ("b", "x")]),
            "{b}",
        )?;
        ensure_eq(replace_placeholders("x{y", &[("y", "z")]), "x{y")?;
        ensure_eq(replace_placeholders("plain", &[]), "plain")?;
        Ok(())
    }

    #[test]
    fn thousands_are_grouped() -> Result<(), String> {
        ensure_eq(format_thousands(1_234_567), "1,234,567")?;
        ensure_eq(format_thousands(-1_234), "-1,234")?;
        ensure_eq(format_thousands(0), "0")?;
        ensure_eq(format_thousands(100), "100")?;
        ensure_eq(format_thousands(i64::MIN), "-9,223,372,036,854,775,808")?;
        ensure_eq(format_thousands_with(1_234, '.'), "1.234")?;
        Ok(())
    }

    #[test]
    fn byte_sizes_use_binary_units() -> Result<(), String> {
        ensure_eq(format_byte_size(512), "512 B")?;
        ensure_eq(format_byte_size(1024), "1.0 KB")?;
        ensure_eq(format_byte_size(1536), "1.5 KB")?;
        ensure_eq(format_byte_size(1_048_576), "1.0 MB")?;
        Ok(())
    }
}

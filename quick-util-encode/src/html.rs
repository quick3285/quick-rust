//! HTML escaping and lenient unescaping.

fn named_entity(name: &str) -> Option<char> {
    let ch = match name {
        "amp" => '&',
        "lt" => '<',
        "gt" => '>',
        "quot" => '"',
        "apos" => '\'',
        "nbsp" => '\u{00A0}',
        "copy" => '\u{00A9}',
        "reg" => '\u{00AE}',
        "hellip" => '\u{2026}',
        "mdash" => '\u{2014}',
        "ndash" => '\u{2013}',
        "lsquo" => '\u{2018}',
        "rsquo" => '\u{2019}',
        "ldquo" => '\u{201C}',
        "rdquo" => '\u{201D}',
        "bull" => '\u{2022}',
        "middot" => '\u{00B7}',
        "times" => '\u{00D7}',
        "deg" => '\u{00B0}',
        _ => return None,
    };
    Some(ch)
}

fn numeric_entity(number: &str) -> Option<char> {
    let (digits, radix) = if let Some(hex) = number
        .strip_prefix('x')
        .or_else(|| number.strip_prefix('X'))
    {
        (hex, 16)
    } else {
        (number, 10)
    };
    if digits.is_empty() {
        return None;
    }
    let code = u32::from_str_radix(digits, radix).ok()?;
    if code == 0 {
        return None;
    }
    char::from_u32(code)
}

fn decode_entity(entity: &str) -> Option<char> {
    if let Some(number) = entity.strip_prefix('#') {
        return numeric_entity(number);
    }
    named_entity(entity)
}

/// Escapes `&`, `<`, `>`, `"`, and `'` for HTML text or attribute values.
pub fn html_escape(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    for ch in value.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            _ => out.push(ch),
        }
    }
    out
}

/// Decodes HTML entities in a single pass.
///
/// Recognizes a small set of common named entities and decimal or
/// hexadecimal numeric entities. Unknown or malformed entities are kept
/// unchanged instead of causing an error.
pub fn html_unescape(value: &str) -> String {
    let bytes = value.as_bytes();
    let mut out = String::with_capacity(value.len());
    let mut index = 0;
    while index < value.len() {
        if bytes[index] == b'&'
            && let Some(offset) = bytes[index + 1..].iter().position(|&byte| byte == b';')
        {
            let end = index + 1 + offset;
            if let Some(decoded) = decode_entity(&value[index + 1..end]) {
                out.push(decoded);
                index = end + 1;
                continue;
            }
        }
        match value[index..].chars().next() {
            Some(ch) => {
                out.push(ch);
                index += ch.len_utf8();
            }
            None => break,
        }
    }
    out
}

#[cfg(test)]
mod test {
    use super::*;
    use crate::test_support::ensure_eq;

    #[test]
    fn escape_covers_special_characters() -> Result<(), Box<dyn std::error::Error>> {
        ensure_eq(
            html_escape("<a href=\"x\">it's & fine</a>"),
            "&lt;a href=&quot;x&quot;&gt;it&#39;s &amp; fine&lt;/a&gt;",
        )?;
        ensure_eq(html_escape("plain 你好"), "plain 你好")?;
        Ok(())
    }

    #[test]
    fn unescape_handles_named_and_numeric_entities() -> Result<(), Box<dyn std::error::Error>> {
        ensure_eq(
            html_unescape("&lt;a&gt; &amp; &quot;x&quot; &#39;y&#39;"),
            "<a> & \"x\" 'y'",
        )?;
        ensure_eq(html_unescape("&#20013;&#x4E2D; &nbsp;"), "中中 \u{00A0}")?;
        ensure_eq(html_unescape("&lt;b&gt;"), "<b>")?;
        Ok(())
    }

    #[test]
    fn unescape_is_lenient_and_single_pass() -> Result<(), Box<dyn std::error::Error>> {
        ensure_eq(html_unescape("AT&T & unknown"), "AT&T & unknown")?;
        ensure_eq(html_unescape("&bogus; &#xZZ; &#;"), "&bogus; &#xZZ; &#;")?;
        ensure_eq(html_unescape("&amp;lt;"), "&lt;")?;
        ensure_eq(html_unescape("&#0;"), "&#0;")?;
        Ok(())
    }

    #[test]
    fn escape_round_trips() -> Result<(), Box<dyn std::error::Error>> {
        let original = "<p class=\"x\">a & b's</p>";
        ensure_eq(html_unescape(&html_escape(original)), original)?;
        Ok(())
    }
}

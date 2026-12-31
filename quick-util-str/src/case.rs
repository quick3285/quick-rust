//! Case conversion and naming-style conversion.
//!
//! All functions in this module apply ASCII case mapping only: `A`-`Z` and
//! `a`-`z` are converted, every other character is left unchanged. Lengths
//! and character counts therefore never change. Use the standard library's
//! `to_uppercase` / `to_lowercase` when full Unicode case mapping is needed.

fn word_ranges(value: &str) -> Vec<(usize, usize)> {
    let chars: Vec<(usize, char)> = value.char_indices().collect();
    let mut ranges = Vec::new();
    let mut start: Option<usize> = None;

    for (i, &(index, ch)) in chars.iter().enumerate() {
        if !ch.is_alphanumeric() {
            if let Some(begin) = start.take() {
                ranges.push((begin, index));
            }
            continue;
        }
        let is_new_word = match start {
            None => true,
            Some(_) => {
                let prev = chars[i - 1].1;
                (ch.is_ascii_uppercase() && (prev.is_ascii_lowercase() || prev.is_ascii_digit()))
                    || (prev.is_ascii_uppercase()
                        && ch.is_ascii_uppercase()
                        && chars
                            .get(i + 1)
                            .is_some_and(|&(_, next)| next.is_ascii_lowercase()))
            }
        };
        if is_new_word {
            if let Some(begin) = start.take() {
                ranges.push((begin, index));
            }
            start = Some(index);
        }
    }

    if let Some(begin) = start {
        ranges.push((begin, value.len()));
    }
    ranges
}

fn words(value: &str) -> Vec<&str> {
    word_ranges(value)
        .into_iter()
        .map(|(start, end)| &value[start..end])
        .collect()
}

fn upper_first_lower_rest(word: &str) -> String {
    let mut chars = word.chars();
    match chars.next() {
        Some(first) => {
            let mut out = String::with_capacity(word.len());
            out.push(first.to_ascii_uppercase());
            out.push_str(&chars.as_str().to_ascii_lowercase());
            out
        }
        None => String::new(),
    }
}

/// Converts to `snake_case`, e.g. `HTTPRequest` becomes `http_request`.
pub fn to_snake_case(value: &str) -> String {
    let mut out = String::new();
    for (i, word) in words(value).into_iter().enumerate() {
        if i > 0 {
            out.push('_');
        }
        out.push_str(&word.to_ascii_lowercase());
    }
    out
}

/// Converts to `kebab-case`.
pub fn to_kebab_case(value: &str) -> String {
    let mut out = String::new();
    for (i, word) in words(value).into_iter().enumerate() {
        if i > 0 {
            out.push('-');
        }
        out.push_str(&word.to_ascii_lowercase());
    }
    out
}

/// Converts to `SCREAMING_SNAKE_CASE`.
pub fn to_screaming_snake_case(value: &str) -> String {
    let mut out = String::new();
    for (i, word) in words(value).into_iter().enumerate() {
        if i > 0 {
            out.push('_');
        }
        out.push_str(&word.to_ascii_uppercase());
    }
    out
}

/// Converts to `PascalCase`.
pub fn to_pascal_case(value: &str) -> String {
    let mut out = String::new();
    for word in words(value) {
        out.push_str(&upper_first_lower_rest(word));
    }
    out
}

/// Converts to `camelCase`.
pub fn to_camel_case(value: &str) -> String {
    let pascal = to_pascal_case(value);
    let mut chars = pascal.chars();
    match chars.next() {
        Some(first) => {
            let mut out = String::with_capacity(pascal.len());
            out.push(first.to_ascii_lowercase());
            out.push_str(chars.as_str());
            out
        }
        None => String::new(),
    }
}

/// Uppercases the first ASCII letter, leaving the rest unchanged.
pub fn capitalize(value: &str) -> String {
    let mut chars = value.chars();
    match chars.next() {
        Some(first) => {
            let mut out = String::with_capacity(value.len());
            out.push(first.to_ascii_uppercase());
            out.push_str(chars.as_str());
            out
        }
        None => String::new(),
    }
}

/// Lowercases the first ASCII letter, leaving the rest unchanged.
pub fn uncapitalize(value: &str) -> String {
    let mut chars = value.chars();
    match chars.next() {
        Some(first) => {
            let mut out = String::with_capacity(value.len());
            out.push(first.to_ascii_lowercase());
            out.push_str(chars.as_str());
            out
        }
        None => String::new(),
    }
}

/// Uppercases the first ASCII letter of every alphanumeric word, preserving
/// the original separators and the remaining characters.
pub fn to_title_case(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    let mut previous_alphanumeric = false;
    for ch in value.chars() {
        if ch.is_alphanumeric() {
            if previous_alphanumeric {
                out.push(ch);
            } else {
                out.push(ch.to_ascii_uppercase());
            }
            previous_alphanumeric = true;
        } else {
            out.push(ch);
            previous_alphanumeric = false;
        }
    }
    out
}

#[cfg(test)]
mod test {
    use super::*;
    use crate::test_support::ensure_eq;

    #[test]
    fn snake_case_handles_camel_and_acronyms() -> Result<(), String> {
        ensure_eq(to_snake_case("camelCase"), "camel_case")?;
        ensure_eq(to_snake_case("HTTPRequest"), "http_request")?;
        ensure_eq(to_snake_case("XMLHttpRequest"), "xml_http_request")?;
        ensure_eq(to_snake_case("already_snake"), "already_snake")?;
        ensure_eq(to_snake_case("v2Engine"), "v2_engine")?;
        ensure_eq(to_snake_case(""), "")?;
        Ok(())
    }

    #[test]
    fn other_styles_derive_from_words() -> Result<(), String> {
        ensure_eq(to_kebab_case("Hello World"), "hello-world")?;
        ensure_eq(to_screaming_snake_case("helloWorld"), "HELLO_WORLD")?;
        ensure_eq(to_pascal_case("hello_world"), "HelloWorld")?;
        ensure_eq(to_camel_case("hello_world"), "helloWorld")?;
        Ok(())
    }

    #[test]
    fn capitalize_and_title_case() -> Result<(), String> {
        ensure_eq(capitalize("hello"), "Hello")?;
        ensure_eq(capitalize(""), "")?;
        ensure_eq(uncapitalize("Hello"), "hello")?;
        ensure_eq(uncapitalize(""), "")?;
        ensure_eq(to_title_case("hello world-foo"), "Hello World-Foo")?;
        ensure_eq(to_title_case(""), "")?;
        Ok(())
    }

    #[test]
    fn case_mapping_is_ascii_only() -> Result<(), String> {
        ensure_eq(capitalize("ßeta"), "ßeta")?;
        ensure_eq(to_title_case("élan vital"), "élan Vital")?;
        ensure_eq(to_snake_case("Éclair"), "Éclair")?;
        Ok(())
    }
}

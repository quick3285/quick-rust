//! Counting, reversing, and chunking by character.

/// Counts Unicode scalar values, not bytes.
pub fn char_count(value: &str) -> usize {
    value.chars().count()
}

/// Counts whitespace-separated words.
pub fn word_count(value: &str) -> usize {
    value.split_whitespace().count()
}

/// Counts lines using `str::lines` semantics, so a trailing newline does
/// not add an extra line.
pub fn line_count(value: &str) -> usize {
    value.lines().count()
}

/// Reverses the characters of `value`.
pub fn reverse_chars(value: &str) -> String {
    value.chars().rev().collect()
}

/// Splits `value` into chunks of at most `size` characters.
///
/// A `size` of zero yields an empty result.
pub fn chunk_by_chars(value: &str, size: usize) -> Vec<&str> {
    if size == 0 {
        return Vec::new();
    }
    let mut chunks = Vec::new();
    let mut start = 0;
    let mut count = 0;
    for (index, _) in value.char_indices() {
        if count == size {
            chunks.push(&value[start..index]);
            start = index;
            count = 0;
        }
        count += 1;
    }
    if start < value.len() {
        chunks.push(&value[start..]);
    }
    chunks
}

#[cfg(test)]
mod test {
    use super::*;
    use crate::test_support::ensure_eq;

    #[test]
    fn counts_use_characters_not_bytes() -> Result<(), String> {
        ensure_eq(char_count("中abc"), 4)?;
        ensure_eq(char_count(""), 0)?;
        ensure_eq(word_count("  hello   world "), 2)?;
        ensure_eq(word_count(""), 0)?;
        ensure_eq(line_count("a\nb"), 2)?;
        ensure_eq(line_count("a\n"), 1)?;
        ensure_eq(line_count(""), 0)?;
        Ok(())
    }

    #[test]
    fn reverse_and_chunk_are_character_aware() -> Result<(), String> {
        ensure_eq(reverse_chars("ab中"), "中ba")?;
        ensure_eq(reverse_chars(""), "")?;
        ensure_eq(chunk_by_chars("abcde", 2), vec!["ab", "cd", "e"])?;
        ensure_eq(chunk_by_chars("abcdef", 2), vec!["ab", "cd", "ef"])?;
        ensure_eq(chunk_by_chars("中文字", 2), vec!["中文", "字"])?;
        ensure_eq(chunk_by_chars("abc", 0), Vec::<&str>::new())?;
        ensure_eq(chunk_by_chars("", 2), Vec::<&str>::new())?;
        Ok(())
    }
}

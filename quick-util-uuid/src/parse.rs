//! UUID text validation and canonicalization.

use uuid::Uuid;

/// Returns `true` when `text` is a valid UUID in one of the formats accepted
/// by the `uuid` crate: hyphenated (`8-4-4-4-12`), compact (32 hex digits),
/// braced, or `urn:uuid:` prefixed. Letter case is ignored.
///
/// # Examples
///
/// ```
/// use quick_util_uuid::is_valid;
///
/// assert!(is_valid("F47AC10B-58CC-4372-A567-0E02B2C3D479"));
/// assert!(is_valid("f47ac10b58cc4372a5670e02b2c3d479"));
/// assert!(!is_valid("not-a-uuid"));
/// ```
pub fn is_valid(text: &str) -> bool {
    Uuid::parse_str(text).is_ok()
}

/// Converts any valid UUID text into the canonical hyphenated lowercase form.
///
/// Returns `None` when `text` is not a valid UUID (see [`is_valid`] for the
/// accepted formats).
///
/// # Examples
///
/// ```
/// use quick_util_uuid::normalize;
///
/// assert_eq!(
///     normalize("F47AC10B58CC4372A5670E02B2C3D479"),
///     Some("f47ac10b-58cc-4372-a567-0e02b2c3d479".to_string()),
/// );
/// assert_eq!(normalize("not-a-uuid"), None);
/// ```
pub fn normalize(text: &str) -> Option<String> {
    Uuid::parse_str(text).ok().map(|id| id.to_string())
}

#[cfg(test)]
mod test {
    use super::*;
    use crate::test_support::{ensure, ensure_eq};

    #[test]
    fn is_valid_accepts_standard_forms() -> Result<(), String> {
        ensure(
            is_valid("f47ac10b-58cc-4372-a567-0e02b2c3d479"),
            "hyphenated lowercase",
        )?;
        ensure(
            is_valid("F47AC10B-58CC-4372-A567-0E02B2C3D479"),
            "hyphenated uppercase",
        )?;
        ensure(is_valid("f47ac10b58cc4372a5670e02b2c3d479"), "compact")?;
        ensure(is_valid("{f47ac10b-58cc-4372-a567-0e02b2c3d479}"), "braced")?;
        ensure(
            is_valid("urn:uuid:f47ac10b-58cc-4372-a567-0e02b2c3d479"),
            "urn",
        )?;
        Ok(())
    }

    #[test]
    fn is_valid_rejects_malformed_text() -> Result<(), String> {
        ensure(!is_valid(""), "empty")?;
        ensure(!is_valid("not-a-uuid"), "garbage")?;
        ensure(!is_valid("f47ac10b-58cc-4372-a567"), "too short")?;
        ensure(
            !is_valid("f47ac10b-58cc-4372-a567-0e02b2c3d47g"),
            "non-hex digit",
        )?;
        ensure(!is_valid("f47ac10b58cc4372a5670e02b2c3d4790"), "too long")?;
        Ok(())
    }

    #[test]
    fn normalize_returns_canonical_hyphenated_lowercase() -> Result<(), String> {
        let expected = "f47ac10b-58cc-4372-a567-0e02b2c3d479".to_string();
        ensure_eq(
            normalize("F47AC10B58CC4372A5670E02B2C3D479"),
            Some(expected.clone()),
        )?;
        ensure_eq(
            normalize("{F47AC10B-58CC-4372-A567-0E02B2C3D479}"),
            Some(expected.clone()),
        )?;
        ensure_eq(normalize(&expected), Some(expected))?;
        ensure_eq(normalize("not-a-uuid"), None)?;
        Ok(())
    }
}

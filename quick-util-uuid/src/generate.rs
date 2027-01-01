//! UUID generation: random, time-ordered, name-based, and nil.

use uuid::Uuid;

/// Namespace for fully qualified domain names (standard UUID namespace).
pub const NAMESPACE_DNS: Uuid = Uuid::NAMESPACE_DNS;

/// Namespace for URLs (standard UUID namespace).
pub const NAMESPACE_URL: Uuid = Uuid::NAMESPACE_URL;

/// Namespace for ISO object identifiers (standard UUID namespace).
pub const NAMESPACE_OID: Uuid = Uuid::NAMESPACE_OID;

/// Namespace for X.500 distinguished names (standard UUID namespace).
pub const NAMESPACE_X500: Uuid = Uuid::NAMESPACE_X500;

/// Generates a random (version 4) UUID in canonical hyphenated lowercase form,
/// for example `f47ac10b-58cc-4372-a567-0e02b2c3d479`.
///
/// Each call draws from the operating system random source through the `uuid`
/// crate. The generator panics if that source is unavailable.
///
/// # Examples
///
/// ```
/// use quick_util_uuid::random;
///
/// let id = random();
/// assert_eq!(id.len(), 36);
/// assert!(id.contains('-'));
/// ```
pub fn random() -> String {
    Uuid::new_v4().to_string()
}

/// Generates a random (version 4) UUID without hyphens, 32 lowercase
/// hexadecimal characters, for example `f47ac10b58cc4372a5670e02b2c3d479`.
///
/// The generator panics if the operating system random source is unavailable.
///
/// # Examples
///
/// ```
/// use quick_util_uuid::random_compact;
///
/// let id = random_compact();
/// assert_eq!(id.len(), 32);
/// assert!(!id.contains('-'));
/// ```
pub fn random_compact() -> String {
    Uuid::new_v4().simple().to_string()
}

/// Generates a time-ordered (version 7) UUID in canonical hyphenated lowercase
/// form, for example `0190b8a4-7c3e-7b1a-9f60-2c1d4e5f6a7b`.
///
/// The leading 48 bits are the current Unix timestamp in milliseconds, so
/// string order roughly follows creation time (newer UUIDs sort after older
/// ones) — convenient for database primary keys and index-friendly IDs. The
/// generator panics if the operating system random source is unavailable.
///
/// # Examples
///
/// ```
/// use quick_util_uuid::ordered;
///
/// let id = ordered();
/// assert_eq!(id.len(), 36);
/// ```
pub fn ordered() -> String {
    Uuid::now_v7().to_string()
}

/// Generates a time-ordered (version 7) UUID without hyphens, 32 lowercase
/// hexadecimal characters.
///
/// See [`ordered`] for the ordering semantics.
///
/// # Examples
///
/// ```
/// use quick_util_uuid::ordered_compact;
///
/// let id = ordered_compact();
/// assert_eq!(id.len(), 32);
/// assert!(!id.contains('-'));
/// ```
pub fn ordered_compact() -> String {
    Uuid::now_v7().simple().to_string()
}

/// Generates a deterministic name-based (version 5, SHA-1) UUID in canonical
/// hyphenated lowercase form.
///
/// Calling `named` with the same `namespace` and `name` always returns the
/// same UUID, which is useful for stable identifiers derived from external
/// data (for example a namespace plus a URL or account name). Use the
/// [`NAMESPACE_DNS`], [`NAMESPACE_URL`], [`NAMESPACE_OID`], or
/// [`NAMESPACE_X500`] constants, or any `Uuid` of your own, as `namespace`.
///
/// # Examples
///
/// ```
/// use quick_util_uuid::{NAMESPACE_DNS, named};
///
/// let id = named(NAMESPACE_DNS, "example.com");
/// assert_eq!(id, "cfbff0d1-9375-5685-968c-48ce8b15ae17");
/// assert_eq!(id, named(NAMESPACE_DNS, "example.com"));
/// ```
pub fn named(namespace: Uuid, name: &str) -> String {
    Uuid::new_v5(&namespace, name.as_bytes()).to_string()
}

/// Generates a deterministic name-based legacy (version 3, MD5) UUID in
/// canonical hyphenated lowercase form.
///
/// Keep this only for compatibility with existing systems that already use
/// MD5-based UUIDs; prefer [`named`] for new identifiers.
///
/// # Examples
///
/// ```
/// use quick_util_uuid::{NAMESPACE_DNS, named_legacy};
///
/// let id = named_legacy(NAMESPACE_DNS, "example.com");
/// assert_eq!(id, "9073926b-929f-31c2-abc9-fad77ae3e8eb");
/// ```
pub fn named_legacy(namespace: Uuid, name: &str) -> String {
    Uuid::new_v3(&namespace, name.as_bytes()).to_string()
}

/// Returns the nil UUID, the all-zero value
/// `00000000-0000-0000-0000-000000000000`.
///
/// # Examples
///
/// ```
/// use quick_util_uuid::nil;
///
/// assert_eq!(nil(), "00000000-0000-0000-0000-000000000000");
/// ```
pub fn nil() -> String {
    Uuid::nil().to_string()
}

#[cfg(test)]
mod test {
    use super::*;
    use crate::test_support::{ensure, ensure_eq};

    fn is_lower_hex_hyphenated(text: &str) -> bool {
        text.len() == 36
            && text.bytes().enumerate().all(|(index, byte)| match index {
                8 | 13 | 18 | 23 => byte == b'-',
                _ => byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte),
            })
    }

    fn is_lower_hex_compact(text: &str) -> bool {
        text.len() == 32
            && text
                .bytes()
                .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
    }

    #[test]
    fn random_is_hyphenated_lowercase_version_4() -> Result<(), String> {
        let id = random();
        ensure(is_lower_hex_hyphenated(&id), "random shape")?;
        ensure_eq(&id[14..15], "4")?;
        ensure(
            matches!(&id[19..20], "8" | "9" | "a" | "b"),
            "version 4 variant nibble",
        )?;
        ensure(Uuid::parse_str(&id).is_ok(), "random must parse")?;
        Ok(())
    }

    #[test]
    fn random_values_differ_between_calls() -> Result<(), String> {
        ensure(random() != random(), "two random UUIDs collided")?;
        ensure(
            random_compact() != random_compact(),
            "two compact random UUIDs collided",
        )?;
        Ok(())
    }

    #[test]
    fn random_compact_is_32_lowercase_hex_chars() -> Result<(), String> {
        let id = random_compact();
        ensure(is_lower_hex_compact(&id), "random_compact shape")?;
        ensure_eq(&id[12..13], "4")?;
        ensure(Uuid::parse_str(&id).is_ok(), "random_compact must parse")?;
        Ok(())
    }

    #[test]
    fn ordered_is_hyphenated_lowercase_version_7() -> Result<(), String> {
        let id = ordered();
        ensure(is_lower_hex_hyphenated(&id), "ordered shape")?;
        ensure_eq(&id[14..15], "7")?;
        ensure(
            matches!(&id[19..20], "8" | "9" | "a" | "b"),
            "version 7 variant nibble",
        )?;
        ensure(Uuid::parse_str(&id).is_ok(), "ordered must parse")?;
        Ok(())
    }

    #[test]
    fn ordered_compact_is_32_lowercase_hex_chars() -> Result<(), String> {
        let id = ordered_compact();
        ensure(is_lower_hex_compact(&id), "ordered_compact shape")?;
        ensure_eq(&id[12..13], "7")?;
        ensure(Uuid::parse_str(&id).is_ok(), "ordered_compact must parse")?;
        Ok(())
    }

    #[test]
    fn ordered_values_sort_by_creation_time() -> Result<(), String> {
        let first = ordered();
        std::thread::sleep(std::time::Duration::from_millis(3));
        let second = ordered();
        ensure(first < second, "later ordered UUID must sort after earlier")?;

        let first_compact = ordered_compact();
        std::thread::sleep(std::time::Duration::from_millis(3));
        let second_compact = ordered_compact();
        ensure(
            first_compact < second_compact,
            "later compact ordered UUID must sort after earlier",
        )?;
        Ok(())
    }

    #[test]
    fn named_is_deterministic_and_matches_known_vectors() -> Result<(), String> {
        ensure_eq(
            named(NAMESPACE_DNS, "example.com"),
            "cfbff0d1-9375-5685-968c-48ce8b15ae17".to_string(),
        )?;
        ensure_eq(
            named_legacy(NAMESPACE_DNS, "example.com"),
            "9073926b-929f-31c2-abc9-fad77ae3e8eb".to_string(),
        )?;
        ensure(
            named(NAMESPACE_URL, "example.com") != named(NAMESPACE_DNS, "example.com"),
            "namespace must affect the result",
        )?;
        ensure(
            named(NAMESPACE_DNS, "example.com") != named(NAMESPACE_DNS, "example.org"),
            "name must affect the result",
        )?;
        Ok(())
    }

    #[test]
    fn namespace_constants_match_standard_values() -> Result<(), String> {
        ensure_eq(
            NAMESPACE_DNS.to_string(),
            "6ba7b810-9dad-11d1-80b4-00c04fd430c8".to_string(),
        )?;
        ensure_eq(
            NAMESPACE_URL.to_string(),
            "6ba7b811-9dad-11d1-80b4-00c04fd430c8".to_string(),
        )?;
        ensure_eq(
            NAMESPACE_OID.to_string(),
            "6ba7b812-9dad-11d1-80b4-00c04fd430c8".to_string(),
        )?;
        ensure_eq(
            NAMESPACE_X500.to_string(),
            "6ba7b814-9dad-11d1-80b4-00c04fd430c8".to_string(),
        )?;
        Ok(())
    }

    #[test]
    fn nil_is_all_zero() -> Result<(), String> {
        ensure_eq(nil(), "00000000-0000-0000-0000-000000000000".to_string())?;
        Ok(())
    }
}

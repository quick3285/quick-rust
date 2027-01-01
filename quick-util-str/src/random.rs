//! Random string generation.
//!
//! Two families are provided:
//!
//! * [`random`] / [`random_digit`]: pseudo-random (SplitMix64 seeded once from
//!   the operating system random source), fast and infallible, **not**
//!   suitable for security-sensitive values.
//! * [`secure_random`] / [`secure_random_digit`]: read the operating system
//!   random source directly on every call, suitable for tokens and
//!   verification codes, and return [`RandomError`] when that source fails.
//!
//! No function reads files or configuration.

use std::sync::Mutex;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

/// Characters used by [`random`] and [`secure_random`]:
/// ASCII letters and digits (`A-Z`, `a-z`, `0-9`).
const ALPHANUMERIC: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789";

/// Characters used by [`random_digit`] and [`secure_random_digit`]:
/// ASCII digits (`0-9`).
const DIGITS: &[u8] = b"0123456789";

/// Error returned by [`secure_random`] and [`secure_random_digit`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RandomError {
    /// The operating system random source could not be read.
    RandomUnavailable {
        /// Description reported by the random source.
        message: String,
    },
}

impl std::fmt::Display for RandomError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::RandomUnavailable { message } => {
                write!(f, "random source unavailable: {message}")
            }
        }
    }
}

impl std::error::Error for RandomError {}

/// SplitMix64: a small, fast, non-cryptographic pseudo-random generator.
struct SplitMix64 {
    state: u64,
}

impl SplitMix64 {
    fn new(seed: u64) -> Self {
        Self { state: seed }
    }

    fn next_u64(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut value = self.state;
        value = (value ^ (value >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        value = (value ^ (value >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        value ^ (value >> 31)
    }

    /// Returns an index in `0..size` without modulo bias.
    fn index(&mut self, size: usize) -> usize {
        let bound = size as u64;
        let span = u64::from(u32::MAX) + 1;
        let zone = (span / bound) * bound;
        loop {
            let value = self.next_u64() >> 32;
            if value < zone {
                return (value % bound) as usize;
            }
        }
    }
}

/// Process-wide pseudo-random state, seeded once on first use.
fn generator() -> &'static Mutex<SplitMix64> {
    static GENERATOR: OnceLock<Mutex<SplitMix64>> = OnceLock::new();
    GENERATOR.get_or_init(|| Mutex::new(SplitMix64::new(seed())))
}

/// Seeds from the operating system random source, falling back to time,
/// process id, stack address, and a counter when that source is unavailable.
fn seed() -> u64 {
    let mut bytes = [0u8; 8];
    if getrandom::fill(&mut bytes).is_ok() {
        let value = u64::from_le_bytes(bytes);
        if value != 0 {
            return value;
        }
    }
    fallback_seed()
}

fn fallback_seed() -> u64 {
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|elapsed| elapsed.as_nanos() as u64)
        .unwrap_or(0);
    let stack_marker = 0u8;
    let address = std::ptr::from_ref(&stack_marker) as usize as u64;
    let counter = COUNTER.fetch_add(1, Ordering::Relaxed);
    let mixed = nanos
        ^ (u64::from(std::process::id()) << 32)
        ^ address.rotate_left(17)
        ^ counter.wrapping_mul(0x9E37_79B9_7F4A_7C15);
    let mut rng = SplitMix64::new(mixed);
    rng.next_u64()
}

fn pseudo_from(len: usize, alphabet: &[u8]) -> String {
    if len == 0 {
        return String::new();
    }
    let mut rng = match generator().lock() {
        Ok(guard) => guard,
        Err(poisoned) => poisoned.into_inner(),
    };
    let mut out = String::with_capacity(len);
    let size = alphabet.len();
    while out.len() < len {
        out.push(alphabet[rng.index(size)] as char);
    }
    out
}

fn secure_from(len: usize, alphabet: &[u8]) -> Result<String, RandomError> {
    if len == 0 {
        return Ok(String::new());
    }

    let size = alphabet.len();
    // Reject bytes in the incomplete tail of the 0..=255 range so every index
    // of `alphabet` stays equally likely (`62` and `10` both divide the limit).
    let limit = 256 / size * size;
    let mut out = String::with_capacity(len);
    let mut buffer = [0u8; 64];

    while out.len() < len {
        let need = (len - out.len()).min(buffer.len());
        let chunk = &mut buffer[..need];
        getrandom::fill(chunk).map_err(|error| RandomError::RandomUnavailable {
            message: error.to_string(),
        })?;
        for &byte in chunk.iter() {
            if usize::from(byte) < limit {
                out.push(alphabet[usize::from(byte) % size] as char);
                if out.len() == len {
                    break;
                }
            }
        }
    }

    Ok(out)
}

/// Generates a pseudo-random string of `len` alphanumeric characters
/// (`A-Z`, `a-z`, `0-9`).
///
/// This is the default, infallible random helper: it uses a seeded
/// SplitMix64 generator (seeded once from the operating system random source,
/// with a time/address fallback) and never returns an error. It is fast and
/// suitable for IDs, mock data, and tests, but it is **not** cryptographically
/// secure; use [`secure_random`] for tokens, verification codes, or secrets.
///
/// `len` is the character count; `len == 0` returns an empty string.
///
/// # Examples
///
/// ```
/// use quick_util_str::random;
///
/// let id = random(16);
/// assert_eq!(id.len(), 16);
/// assert!(id.chars().all(|ch| ch.is_ascii_alphanumeric()));
/// ```
pub fn random(len: usize) -> String {
    pseudo_from(len, ALPHANUMERIC)
}

/// Generates a pseudo-random string of `len` ASCII digits (`0-9`).
///
/// This is the default, infallible random helper; see [`random`] for the
/// generator and its security caveat. `len` is the character count, and
/// `len == 0` returns an empty string; a leading `'0'` is kept.
///
/// # Examples
///
/// ```
/// use quick_util_str::random_digit;
///
/// let code = random_digit(6);
/// assert_eq!(code.len(), 6);
/// assert!(code.chars().all(|ch| ch.is_ascii_digit()));
/// ```
pub fn random_digit(len: usize) -> String {
    pseudo_from(len, DIGITS)
}

/// Generates a cryptographically secure random string of `len` alphanumeric
/// characters (`A-Z`, `a-z`, `0-9`) from the operating system random source.
///
/// Each call reads fresh bytes from the operating system, so the result is
/// unpredictable and suitable for tokens, verification codes, and secrets.
///
/// # Errors
///
/// Returns [`RandomError::RandomUnavailable`] when the operating system random
/// source cannot be read.
///
/// # Examples
///
/// ```
/// use quick_util_str::secure_random;
///
/// let token = secure_random(16).expect("operating system random source");
/// assert_eq!(token.len(), 16);
/// assert!(token.chars().all(|ch| ch.is_ascii_alphanumeric()));
/// ```
pub fn secure_random(len: usize) -> Result<String, RandomError> {
    secure_from(len, ALPHANUMERIC)
}

/// Generates a cryptographically secure random string of `len` ASCII digits
/// (`0-9`) from the operating system random source.
///
/// Each call reads fresh bytes from the operating system, so the result is
/// unpredictable and suitable for verification codes and secrets.
///
/// # Errors
///
/// Returns [`RandomError::RandomUnavailable`] when the operating system random
/// source cannot be read.
///
/// # Examples
///
/// ```
/// use quick_util_str::secure_random_digit;
///
/// let code = secure_random_digit(6).expect("operating system random source");
/// assert_eq!(code.len(), 6);
/// assert!(code.chars().all(|ch| ch.is_ascii_digit()));
/// ```
pub fn secure_random_digit(len: usize) -> Result<String, RandomError> {
    secure_from(len, DIGITS)
}

#[cfg(test)]
mod test {
    use super::*;
    use crate::test_support::{ensure, ensure_eq};

    #[test]
    fn random_returns_alphanumeric_characters() -> Result<(), String> {
        ensure_eq(random(0), String::new())?;
        let text = random(64);
        ensure_eq(text.chars().count(), 64)?;
        ensure(
            text.chars().all(|ch| ch.is_ascii_alphanumeric()),
            "random must only use ASCII letters and digits",
        )?;
        Ok(())
    }

    #[test]
    fn random_digit_returns_digits() -> Result<(), String> {
        ensure_eq(random_digit(0), String::new())?;
        let text = random_digit(256);
        ensure_eq(text.chars().count(), 256)?;
        ensure(
            text.chars().all(|ch| ch.is_ascii_digit()),
            "random_digit must only use ASCII digits",
        )?;
        Ok(())
    }

    #[test]
    fn pseudo_random_values_differ_between_calls() -> Result<(), String> {
        let first = random(32);
        let second = random(32);
        ensure(first != second, "two 32-character random strings collided")?;
        Ok(())
    }

    #[test]
    fn pseudo_random_covers_every_alphabet_member() -> Result<(), String> {
        let text = random(4096);
        let mut seen = [false; 62];
        for byte in text.bytes() {
            let index = ALPHANUMERIC
                .iter()
                .position(|candidate| *candidate == byte)
                .ok_or_else(|| format!("unexpected byte {byte}"))?;
            seen[index] = true;
        }
        ensure(seen.iter().all(|flag| *flag), "expected every character")?;
        Ok(())
    }

    #[test]
    fn secure_random_returns_alphanumeric_characters() -> Result<(), String> {
        ensure_eq(secure_random(0).map_err(|e| e.to_string())?, String::new())?;
        let text = secure_random(64).map_err(|e| e.to_string())?;
        ensure_eq(text.chars().count(), 64)?;
        ensure(
            text.chars().all(|ch| ch.is_ascii_alphanumeric()),
            "secure_random must only use ASCII letters and digits",
        )?;
        Ok(())
    }

    #[test]
    fn secure_random_digit_returns_digits() -> Result<(), String> {
        ensure_eq(
            secure_random_digit(0).map_err(|e| e.to_string())?,
            String::new(),
        )?;
        let text = secure_random_digit(256).map_err(|e| e.to_string())?;
        ensure_eq(text.chars().count(), 256)?;
        ensure(
            text.chars().all(|ch| ch.is_ascii_digit()),
            "secure_random_digit must only use ASCII digits",
        )?;
        Ok(())
    }

    #[test]
    fn secure_random_values_differ_between_calls() -> Result<(), String> {
        let first = secure_random(32).map_err(|e| e.to_string())?;
        let second = secure_random(32).map_err(|e| e.to_string())?;
        ensure(first != second, "two 32-character random strings collided")?;
        Ok(())
    }

    #[test]
    fn random_error_displays_reason() -> Result<(), String> {
        let error = RandomError::RandomUnavailable {
            message: "denied".to_string(),
        };
        ensure_eq(
            error.to_string(),
            "random source unavailable: denied".to_string(),
        )?;
        Ok(())
    }
}

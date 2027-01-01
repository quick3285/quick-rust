//! Helpers shared by unit tests. Returning `Err` is the failure path, so tests
//! do not rely on assertion macros.

use std::fmt::Debug;

/// Fails with both values when they differ.
pub fn ensure_eq<A, B>(actual: A, expected: B) -> Result<(), String>
where
    A: PartialEq<B> + Debug,
    B: Debug,
{
    if actual == expected {
        Ok(())
    } else {
        Err(format!("expected {expected:?}, got {actual:?}"))
    }
}

/// Fails with `message` when the condition does not hold.
pub fn ensure(condition: bool, message: &str) -> Result<(), String> {
    if condition {
        Ok(())
    } else {
        Err(message.to_string())
    }
}

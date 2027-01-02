//! Helpers shared by unit tests.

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

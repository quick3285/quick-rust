//! UUID generation and text helpers for server-side development.
//!
//! Every function returns lowercase text unless it is a validation helper:
//!
//! * [`random`] / [`random_compact`]: random (version 4) UUID, hyphenated or
//!   compact.
//! * [`ordered`] / [`ordered_compact`]: time-ordered (version 7) UUID, whose
//!   string order follows creation time, hyphenated or compact.
//! * [`named`] / [`named_legacy`]: deterministic name-based UUID from a
//!   namespace and a name (version 5 / version 3), useful when the same input
//!   must always yield the same identifier.
//! * [`nil`]: the all-zero UUID.
//! * [`is_valid`] / [`normalize`]: validate and canonicalize UUID text.
//!
//! The [`Uuid`] type from the `uuid` crate is re-exported so callers can pass
//! namespaces without depending on `uuid` directly. The random and ordered
//! generators read the operating system random source through `uuid` and
//! never read files or configuration.

#![forbid(unsafe_code)]
#![deny(missing_docs)]

mod generate;
mod parse;

#[cfg(test)]
mod test_support;

pub use generate::{
    NAMESPACE_DNS, NAMESPACE_OID, NAMESPACE_URL, NAMESPACE_X500, named, named_legacy, nil, ordered,
    ordered_compact, random, random_compact,
};
pub use parse::{is_valid, normalize};
pub use uuid::Uuid;

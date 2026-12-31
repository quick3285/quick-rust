//! Path string utilities for server-side development.
//!
//! Every function operates on path strings only and never touches the file
//! system. Input is interpreted under strict POSIX semantics: `/` is the only
//! separator and `\` is an ordinary character. Use
//! [`normalize_from_windows`] once at the boundary when consuming
//! Windows-style paths.

#![forbid(unsafe_code)]
#![deny(missing_docs)]

mod check;
mod join;
mod normalize;

#[cfg(test)]
mod test_support;

pub use check::{is_absolute, is_safe_relative, is_within, relative_to};
pub use join::{ensure_trailing_slash, join, strip_trailing_slash};
pub use normalize::{normalize, normalize_from_windows, normalize_separator};

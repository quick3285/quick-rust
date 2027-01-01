//! Index crate that re-exports all utility crates of the `quick-util-*` family.
//!
//! Each sub-crate is also published independently, so callers can depend on a
//! single utility or on this index:
//!
//! ```rust
//! use quick_util::{encode, encrypt, path, str, time, uuid};
//! ```

#![forbid(unsafe_code)]
#![deny(missing_docs)]

pub use quick_util_encode as encode;
pub use quick_util_encrypt as encrypt;
pub use quick_util_path as path;
pub use quick_util_str as str;
pub use quick_util_time as time;
pub use quick_util_uuid as uuid;

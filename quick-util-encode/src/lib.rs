//! Encoding utilities for server-side development.
//!
//! All functions are total: invalid input is reported through
//! [`EncodeError`] instead of panicking.

#![forbid(unsafe_code)]
#![deny(missing_docs)]

mod base64_codec;
mod error;
mod hex;
mod html;
mod url;

#[cfg(test)]
mod test_support;

pub use base64_codec::{base64_decode, base64_encode, base64_url_decode, base64_url_encode};
pub use error::EncodeError;
pub use hex::{hex_decode, hex_encode, hex_encode_upper};
pub use html::{html_escape, html_unescape};
pub use url::{url_decode, url_encode};

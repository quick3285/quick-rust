//! Encryption, hashing, and message authentication utilities for server-side development.
//!
//! This crate is stateless and performs no file or configuration I/O: keys, PEM
//! text, and plaintext are always passed in memory. Fallible operations report
//! [`EncryptError`] instead of panicking.
//!
//! ```
//! use quick_util_encrypt::{
//!     aes256_gcm_decrypt, aes256_gcm_encrypt, hmac_sha256, random_bytes, sha256,
//! };
//!
//! let key = random_bytes(32)?;
//! let sealed = aes256_gcm_encrypt(&key, b"secret", b"")?;
//! assert_eq!(aes256_gcm_decrypt(&key, &sealed, b"")?, b"secret");
//! assert_eq!(sha256(b"hello").len(), 32);
//! assert_eq!(hmac_sha256(&key, b"hello").len(), 32);
//! # Ok::<(), quick_util_encrypt::EncryptError>(())
//! ```

#![forbid(unsafe_code)]
#![deny(missing_docs)]

mod aes;
mod error;
mod hash;
mod hmac;
mod random;
mod rsa;

#[cfg(test)]
mod test_support;

pub use aes::{
    aes128_cbc_decrypt, aes128_cbc_encrypt, aes128_gcm_decrypt, aes128_gcm_encrypt,
    aes256_cbc_decrypt, aes256_cbc_encrypt, aes256_gcm_decrypt, aes256_gcm_encrypt,
};
pub use error::EncryptError;
pub use hash::{md5, sha1, sha256, sha512};
pub use hmac::{
    hmac_md5, hmac_sha1, hmac_sha256, hmac_sha512, verify_hmac_md5, verify_hmac_sha1,
    verify_hmac_sha256, verify_hmac_sha512,
};
pub use random::{constant_time_eq, random_bytes};
pub use rsa::{RsaPrivateKey, RsaPublicKey, generate_rsa_keypair};

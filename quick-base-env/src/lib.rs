//! Environment configuration loaded from TOML files.
//!
//! By default [`Environment::load`] reads `env.toml` next to the current
//! executable and scans process arguments for `--env:<key>=<value>` options;
//! `--env:path=<dir>` selects another directory that contains `env.toml`.
//!
//! The `[env]` table holds variables: `name` is the environment name and
//! `files` lists other TOML files (relative to the configuration directory)
//! merged into the same template. `${env.KEY}` reads an `[env]` variable,
//! `${KEY}` reads a process environment variable, `${KEY:default}` provides a
//! fallback, and `$${` escapes a literal `${`. All files are merged in order
//! (later overrides earlier field by field) and placeholders are substituted
//! once after merging.
//!
//! String values written as `@enc(...)` are decrypted before placeholders are
//! substituted. The forms are `@enc(ciphertext)`, `@enc(ciphertext, type)`, and
//! `@enc(ciphertext, type:key)`, with whitespace around arguments ignored;
//! types are `aes-gcm` (default), `aes-cbc`, and `rsa` (RSA-OAEP with SHA-256).
//! The default key priority (highest first) is: per-field key, then
//! `[env].keyFile`, then `[env].key`, then the fallback key passed to [`init`]
//! (or [`EnvironmentBuilder::key`]), then the built-in short key
//! `quickkey1234567`. AES keys may be a full 32-byte key (64 hex characters,
//! Base64, or 32 raw bytes in a key file) — recommended for real secrets and
//! compatible with standard AES-256 keys — or a short text of at most 32 bytes
//! padded at the end with ASCII spaces as a convenience/obfuscation fallback;
//! `rsa` requires a PEM private key.
//!
//! Two access styles are available: explicit loading with [`Environment::load`]
//! or [`Environment::builder`], and the process-wide singleton. The singleton
//! must be installed once at the start of `main` with [`init`] (passing `None`
//! or `Some(key)` as a fallback key; configuration keys take priority) or
//! [`init_with`]; [`global`] then returns it as `&'static Environment`.

#![forbid(unsafe_code)]
#![deny(missing_docs)]

mod cli;
mod crypto;
mod environment;
mod error;
mod global;
mod loader;
mod placeholder;

#[cfg(test)]
mod test_support;

pub use environment::Environment;
pub use error::EnvError;
pub use global::{global, init, init_with};
pub use loader::EnvironmentBuilder;

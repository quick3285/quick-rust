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
//! Two access styles are available: explicit loading with [`Environment::load`]
//! or [`Environment::builder`], and the process-wide singleton. The singleton
//! must be installed once at the start of `main` with [`init`] (or
//! [`init_with`]); [`global`] then returns it as `&'static Environment`.

#![forbid(unsafe_code)]
#![deny(missing_docs)]

mod cli;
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

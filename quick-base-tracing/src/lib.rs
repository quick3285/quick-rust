//! Text logging initialized from the `[tracing]` section of `quick-base-env`.
//!
//! [`init`] reads `[tracing]` from the process-wide environment installed by
//! `quick_base_env::init()` and installs a text-format subscriber writing to the
//! console, a rolling log file, or both. Formatting options cover the
//! timestamp pattern and timezone, ANSI colours, and whether level, target,
//! thread, and source location columns are printed. Filtering combines the
//! global `level` with optional per-target `filter` directives.
//!
//! Files rotate on time boundaries (`never`, `minutely`, `hourly`, `daily`)
//! and/or when the active file would exceed `max_size`, keeping at most
//! `max_files` rotated archives. The active file is always
//! `{dir}/{prefix}.{suffix}`; rotated files are renamed to
//! `{dir}/{prefix}.{stamp}[.{sequence}].{suffix}`.

#![forbid(unsafe_code)]
#![deny(missing_docs)]

mod config;
mod error;
mod format;
mod install;
mod module;
mod rolling;

#[cfg(test)]
mod test_support;

pub use error::TracingError;
pub use module::{Tracing, global, init};

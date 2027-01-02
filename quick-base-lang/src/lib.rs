//! Language text for server-side modules.
//!
//! Each module may configure language files in `quick-base-env` through
//! `<module>.langFile` (for example `[web].langFile`) and/or the nested
//! `[lang.<module>].langFile` (for example `[lang.web].langFile`). Both are
//! loaded when present and merged per key; for the same key `<module>.langFile`
//! overrides `[lang.<module>].langFile`. Files are plain text: one
//! `key = value` entry per line, `#` starts a comment line, blank lines are
//! ignored, and values may contain `{arg}` placeholders.
//! Language selection is not configured here: choose the file (or language)
//! through environment placeholders, for example
//! `langFile = "lang/${env.lang}.txt"`.
//!
//! Modules without a `langFile` need no file at all. Their user-visible text
//! lives in code in each module's `src/lang.rs`, as [`LangText`] constants
//! pairing the key with its built-in English default. [`text`] / [`text_with`]
//! resolve through the registered [`Lang`] when initialized and fall back to
//! the built-in default otherwise; [`translate`] is the raw-key equivalent for
//! definitions carrying a key and default string.
//!
//! [`Lang`] implements [`quick_base_module::Module`] and is registered as
//! `lang` by [`init`]; [`global`] returns the registered instance and
//! [`try_global`] returns `None` before initialization.

#![forbid(unsafe_code)]
#![deny(missing_docs)]

mod error;
mod lang;
mod loader;
mod module;

#[cfg(test)]
mod test_support;

pub use error::Error;
pub use lang::{LangText, interpolate, text, text_with, translate};
pub use loader::LangBuilder;
pub use module::{Lang, global, init, init_with, try_global};

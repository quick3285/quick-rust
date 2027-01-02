//! The [`Lang`] module: module type, `Module` implementation, and crate-level
//! process-wide entry points.

use std::collections::HashMap;

use quick_base_module::{InitError, Module, get_optional, register};

use crate::error::Error;

/// Loaded language files: per-module mappings from message key to translated text.
///
/// Modules without a configured `langFile` have no entry and resolve every key
/// to its built-in default text.
#[derive(Debug, Clone, Default)]
pub struct Lang {
    pub(crate) modules: HashMap<String, HashMap<String, String>>,
}

impl Lang {
    pub(crate) fn new(modules: HashMap<String, HashMap<String, String>>) -> Self {
        Self { modules }
    }
}

impl Module for Lang {
    const NAME: &'static str = "lang";
    type Error = Error;

    fn bootstrap() -> Result<Self, Self::Error> {
        Lang::load()
    }
}

/// Loads `<module>.langFile` entries from the process-wide environment and registers [`Lang`].
///
/// Call `quick_base_env::init()` before calling this function. Every section
/// without `langFile` is ignored, so modules only fall back to their built-in
/// default text. Idempotent: later calls return the registered instance
/// without reloading. Equivalent to `<Lang as Module>::init()`.
pub fn init() -> Result<&'static Lang, InitError<Error>> {
    <Lang as Module>::init()
}

/// Returns the process-wide language registry registered by [`init`] or [`init_with`].
///
/// Panics when no instance has been registered yet.
pub fn global() -> &'static Lang {
    <Lang as Module>::global()
}

/// Returns the registered language registry, or `None` when [`init`] has not been called.
///
/// Resolution helpers use this to fall back to built-in default text without
/// requiring the language module to be initialized.
pub fn try_global() -> Option<&'static Lang> {
    get_optional::<Lang>(Lang::NAME)
}

/// Registers an already loaded language registry as the process-wide one.
///
/// Fails with [`InitError::Registry`] when the module name is already
/// registered.
pub fn init_with(lang: Lang) -> Result<&'static Lang, InitError<Error>> {
    register(Lang::NAME, lang).map_err(InitError::Registry)
}

#[cfg(test)]
mod test {
    use quick_base_module::{Error as RegistryError, InitError, Module};

    use super::*;
    use crate::test_support::{TempDir, ensure_eq, load_env, web_text};

    #[test]
    fn init_registers_lang_once() -> Result<(), String> {
        if try_global().is_some() {
            return Err("lang is unexpectedly registered before init()".to_string());
        }
        ensure_eq(crate::text(web_text::TITLE), "Title")?;

        let dir = TempDir::new()?;
        dir.write("lang/zh.txt", "title = 标题\ngreeting = 你好 {name}\n")?;
        let env = load_env(
            &dir,
            r#"
[env]
lang = "zh"

[web]
langFile = "lang/${env.lang}.txt"
"#,
        )?;
        quick_base_env::init_with(env).map_err(|error| error.to_string())?;

        let installed = init().map_err(|error| error.to_string())?;
        let repeated = init().map_err(|error| error.to_string())?;
        if !std::ptr::eq(installed, repeated) {
            return Err("init() returned a different instance".to_string());
        }
        if !std::ptr::eq(global(), installed) {
            return Err("global() returned a different instance".to_string());
        }
        if !std::ptr::eq(try_global().ok_or("missing registered lang")?, installed) {
            return Err("try_global() returned a different instance".to_string());
        }

        ensure_eq(crate::text(web_text::TITLE), "标题")?;
        ensure_eq(crate::text(web_text::SUBTITLE), "Subtitle")?;
        ensure_eq(
            crate::text_with(web_text::GREETING, &[("name", "Ada")]),
            "你好 Ada",
        )?;
        ensure_eq(
            crate::translate("web", "missing", "Fallback", &[("name", "Ada")]),
            "Fallback",
        )?;

        let other = Lang::builder().load().map_err(|error| error.to_string())?;
        match init_with(other) {
            Err(InitError::Registry(RegistryError::AlreadyRegistered { module })) => {
                ensure_eq(module, Lang::NAME)?;
            }
            other => return Err(format!("expected AlreadyRegistered, got {other:?}")),
        }
        Ok(())
    }
}

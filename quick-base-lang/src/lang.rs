//! Language key contract and text resolution.

use crate::error::Error;
use crate::loader::LangBuilder;
use crate::module::{Lang, try_global};

/// A user-visible message key owned by a module.
///
/// Modules that expose user-visible text define one `const` of this type per
/// message in their `src/lang.rs`:
///
/// ```
/// use quick_base_lang::LangText;
///
/// pub const TITLE: LangText = LangText::new("web", "title", "Title");
/// pub const GREETING: LangText = LangText::new("web", "greeting", "Hello {name}");
/// ```
///
/// [`LangText::module`] names the configuration section that may set
/// `<module>.langFile` (or the nested `[lang.<module>].langFile`);
/// [`LangText::key`] is the key written in that file and
/// [`LangText::default_text`] is the built-in English text used when the key
/// has no loaded translation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct LangText {
    module: &'static str,
    key: &'static str,
    default_text: &'static str,
}

impl LangText {
    /// Defines a message key for `module` with its built-in English default.
    pub const fn new(module: &'static str, key: &'static str, default_text: &'static str) -> Self {
        Self {
            module,
            key,
            default_text,
        }
    }

    /// Module that owns the key; matches `[<module>].langFile` or `[lang.<module>].langFile`.
    pub const fn module(&self) -> &'static str {
        self.module
    }

    /// Key written in the module's language file.
    pub const fn key(&self) -> &'static str {
        self.key
    }

    /// Built-in English text used when the key has no loaded translation.
    pub const fn default_text(&self) -> &'static str {
        self.default_text
    }
}

impl Lang {
    /// Loads language files from the process-wide environment configuration.
    ///
    /// Panics when `quick_base_env::init()` has not been called.
    pub fn load() -> Result<Self, Error> {
        Self::builder().env(quick_base_env::global()).load()
    }

    /// Starts a builder for explicit language file sources.
    pub fn builder() -> LangBuilder<'static> {
        LangBuilder::new()
    }

    /// Configured template for `key` in `module`, if a language file defines it.
    pub fn lookup(&self, module: &str, key: &str) -> Option<&str> {
        self.modules.get(module)?.get(key).map(String::as_str)
    }

    /// Resolves `key` in `module`, falling back to `default`, then interpolates `args`.
    pub fn translate(
        &self,
        module: &str,
        key: &str,
        default: &str,
        args: &[(&str, &str)],
    ) -> String {
        interpolate(self.lookup(module, key).unwrap_or(default), args)
    }

    /// Returns the text for `key` with `{arg}` placeholders replaced from `args`.
    pub fn text_with(&self, key: LangText, args: &[(&str, &str)]) -> String {
        self.translate(key.module(), key.key(), key.default_text(), args)
    }

    /// Returns the text for `key` without interpolating any placeholders.
    pub fn text(&self, key: LangText) -> String {
        self.text_with(key, &[])
    }
}

/// Returns the text for `key` from the registered [`Lang`], or its built-in default.
///
/// Returns [`LangText::default_text`] unchanged when `init` has not been called
/// or the key has no loaded translation.
pub fn text(key: LangText) -> String {
    match try_global() {
        Some(lang) => lang.text(key),
        None => key.default_text().to_string(),
    }
}

/// Returns the text for `key` with `{arg}` placeholders replaced from `args`.
///
/// Falls back to [`LangText::default_text`] (with `args` interpolated) when
/// `init` has not been called or the key has no loaded translation.
pub fn text_with(key: LangText, args: &[(&str, &str)]) -> String {
    match try_global() {
        Some(lang) => lang.text_with(key, args),
        None => interpolate(key.default_text(), args),
    }
}

/// Resolves `key` in `module` through the registered [`Lang`], falling back to `default`.
///
/// Returns `default` (with `args` interpolated) when `init` has not been called
/// or the key has no loaded translation. This is the raw-key entry point for
/// definitions that carry a stable key and an English default instead of a
/// [`LangText`] constant.
pub fn translate(module: &str, key: &str, default: &str, args: &[(&str, &str)]) -> String {
    match try_global() {
        Some(lang) => lang.translate(module, key, default, args),
        None => interpolate(default, args),
    }
}

/// Replaces `{name}` placeholders in `template` with the matching argument
/// value (first match in `args`); unknown placeholders stay verbatim.
///
/// This performs no language lookup; it is the interpolation used by
/// [`text_with`] and exposed for callers that render their own templates.
pub fn interpolate(template: &str, args: &[(&str, &str)]) -> String {
    if args.is_empty() || !template.contains('{') {
        return template.to_string();
    }
    let mut output = String::with_capacity(template.len());
    let mut rest = template;
    while let Some(start) = rest.find('{') {
        output.push_str(&rest[..start]);
        let after = &rest[start + 1..];
        match after.find('}') {
            Some(end) => {
                let name = &after[..end];
                match args.iter().find(|(arg, _)| !arg.is_empty() && *arg == name) {
                    Some((_, value)) => output.push_str(value),
                    None => {
                        output.push('{');
                        output.push_str(name);
                        output.push('}');
                    }
                }
                rest = &after[end + 1..];
            }
            None => {
                output.push_str(&rest[start..]);
                return output;
            }
        }
    }
    output.push_str(rest);
    output
}

#[cfg(test)]
mod test {
    use super::*;
    use crate::test_support::{TempDir, ensure_eq, web_text};

    fn load_web(contents: Option<&str>) -> Result<Lang, String> {
        let dir = TempDir::new()?;
        let mut builder = Lang::builder();
        if let Some(contents) = contents {
            dir.write("web.txt", contents)?;
            builder = builder.module("web", dir.path().join("web.txt"));
        }
        builder.load().map_err(|error| error.to_string())
    }

    /// Builds a `Lang` from a temporary `web` language file and runs `run` on it.
    fn with_web_file<T>(
        contents: &str,
        run: impl FnOnce(&Lang) -> Result<T, String>,
    ) -> Result<T, String> {
        let dir = TempDir::new()?;
        dir.write("web.txt", contents)?;
        let lang = Lang::builder()
            .module("web", dir.path().join("web.txt"))
            .load()
            .map_err(|error| error.to_string())?;
        run(&lang)
    }

    #[test]
    fn resolves_translations_and_defaults() -> Result<(), String> {
        let empty = load_web(None)?;
        ensure_eq(empty.text(web_text::TITLE), "Title")?;
        ensure_eq(empty.lookup("web", "title"), None)?;

        with_web_file("title = 标题\n", |lang| {
            ensure_eq(lang.text(web_text::TITLE), "标题")?;
            ensure_eq(lang.text(web_text::SUBTITLE), "Subtitle")?;
            ensure_eq(lang.lookup("web", "subtitle"), None)?;
            ensure_eq(lang.lookup("other", "title"), None)?;
            ensure_eq(lang.translate("web", "title", "Fallback", &[]), "标题")?;
            ensure_eq(
                lang.translate("web", "missing", "Fallback", &[]),
                "Fallback",
            )?;
            ensure_eq(lang.text(web_text::GREETING), "Hello {name}")?;
            Ok(())
        })
    }

    #[test]
    fn interpolates_arguments() -> Result<(), String> {
        with_web_file(
            "greeting = 你好 {name}，{missing}\nrepeat = {name}{name}\n",
            |lang| {
                ensure_eq(
                    lang.text_with(web_text::GREETING, &[("name", "Ada")]),
                    "你好 Ada，{missing}",
                )?;
                ensure_eq(lang.text(web_text::GREETING), "你好 {name}，{missing}")?;
                ensure_eq(
                    lang.translate("web", "repeat", "fallback", &[("name", "x")]),
                    "xx",
                )?;
                ensure_eq(
                    lang.translate("web", "missing", "Hi {name}", &[("name", "Ada")]),
                    "Hi Ada",
                )?;
                Ok(())
            },
        )?;

        let empty = load_web(None)?;
        ensure_eq(
            empty.text_with(web_text::GREETING, &[("name", "Ada")]),
            "Hello Ada",
        )?;
        ensure_eq(
            empty.translate("web", "title", "open {name", &[("name", "Ada")]),
            "open {name",
        )?;
        ensure_eq(
            empty.translate("web", "title", "empty {} kept", &[("", "x")]),
            "empty {} kept",
        )?;
        Ok(())
    }
}

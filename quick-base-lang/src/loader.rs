//! Loading of `<module>.langFile` configuration and plain-text language files.

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

use quick_base_env::Env;
use toml::Value;

use crate::error::{Error, config_error};
use crate::module::Lang;

/// Builder for explicit [`Lang`] loading.
///
/// With [`LangBuilder::env`] the builder collects `<module>.langFile` entries
/// from top-level configuration tables and `[lang.<module>].langFile` entries
/// from `[lang]` sub-tables. Both files are loaded for a module that sets both,
/// merged per key, with `<module>.langFile` overriding
/// `[lang.<module>].langFile`. [`LangBuilder::module`] adds an explicit module
/// file that overrides any configured files for the same module.
#[derive(Debug, Clone, Default)]
pub struct LangBuilder<'a> {
    env: Option<&'a Env>,
    modules: Vec<(String, PathBuf)>,
}

impl<'a> LangBuilder<'a> {
    /// Creates a builder with no environment and no module files.
    pub fn new() -> Self {
        Self::default()
    }

    /// Reads `<module>.langFile` entries from the given configuration.
    pub fn env(self, env: &'a Env) -> LangBuilder<'a> {
        LangBuilder {
            env: Some(env),
            modules: self.modules,
        }
    }

    /// Sets the language file for `module`, overriding any configured `langFile`.
    ///
    /// A relative path is resolved against the configuration directory when an
    /// environment is attached, or against the current directory otherwise.
    pub fn module(mut self, module: impl Into<String>, path: impl Into<PathBuf>) -> Self {
        self.modules.push((module.into(), path.into()));
        self
    }

    /// Loads all configured and explicit language files into a [`Lang`] value.
    pub fn load(self) -> Result<Lang, Error> {
        let base = self.env.map(Env::directory);
        let mut files: Vec<(String, PathBuf)> = Vec::new();
        if let Some(env) = self.env {
            // Nested `[lang.<module>].langFile` enters first so the module's own
            // `<module>.langFile` overrides the same key during merging.
            if let Some(Value::Table(lang_table)) = env.get("lang") {
                for (module, value) in lang_table {
                    let Value::Table(table) = value else {
                        continue;
                    };
                    let Some(file) = table.get("langFile") else {
                        continue;
                    };
                    let key = format!("lang.{module}.langFile");
                    files.push((module.clone(), lang_file_path(&key, file, base)?));
                }
            }
            for (module, table) in env.tables() {
                let Some(value) = table.get("langFile") else {
                    continue;
                };
                let key = format!("{module}.langFile");
                files.push((module.to_string(), lang_file_path(&key, value, base)?));
            }
        }
        for (module, path) in self.modules {
            let path = match base {
                Some(base) if path.is_relative() => base.join(path),
                _ => path,
            };
            files.retain(|(name, _)| *name != module);
            files.push((module, path));
        }

        let mut modules: HashMap<String, HashMap<String, String>> = HashMap::new();
        for (module, path) in files {
            let entries = parse_file(&module, &path)?;
            let table = modules.entry(module).or_default();
            for (key, value) in entries {
                table.insert(key, value);
            }
        }
        Ok(Lang::new(modules))
    }
}

fn lang_file_path(key: &str, value: &Value, base: Option<&Path>) -> Result<PathBuf, Error> {
    let Value::String(text) = value else {
        return Err(config_error(key, "expected string"));
    };
    let text = text.trim();
    if text.is_empty() {
        return Err(config_error(key, "must not be empty"));
    }
    Ok(resolve(base, text))
}

fn resolve(base: Option<&Path>, text: &str) -> PathBuf {
    let path = Path::new(text);
    match base {
        Some(base) if path.is_relative() => base.join(path),
        _ => path.to_path_buf(),
    }
}

fn parse_file(module: &str, path: &Path) -> Result<Vec<(String, String)>, Error> {
    let contents = match fs::read_to_string(path) {
        Ok(contents) => contents,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            return Err(Error::FileNotFound {
                module: module.to_string(),
                path: path.to_path_buf(),
            });
        }
        Err(error) => {
            return Err(Error::Io {
                module: module.to_string(),
                path: path.to_path_buf(),
                message: error.to_string(),
            });
        }
    };
    let contents = contents.strip_prefix('\u{feff}').unwrap_or(&contents);
    let mut entries = Vec::new();
    for (index, raw) in contents.lines().enumerate() {
        let line_number = index + 1;
        let line = raw.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let Some((key, value)) = line.split_once('=') else {
            return Err(invalid_line(
                module,
                path,
                line_number,
                "expected `key = value`",
            ));
        };
        let key = key.trim();
        let value = value.trim();
        if key.is_empty() {
            return Err(invalid_line(module, path, line_number, "empty key"));
        }
        if key.chars().any(char::is_whitespace) {
            return Err(invalid_line(
                module,
                path,
                line_number,
                "key must not contain whitespace",
            ));
        }
        if value.is_empty() {
            return Err(invalid_line(module, path, line_number, "empty value"));
        }
        entries.push((key.to_string(), value.to_string()));
    }
    Ok(entries)
}

fn invalid_line(module: &str, path: &Path, line: usize, message: &str) -> Error {
    Error::InvalidLine {
        module: module.to_string(),
        path: path.to_path_buf(),
        line,
        message: message.to_string(),
    }
}

#[cfg(test)]
mod test {
    use quick_base_module::Module;

    use super::*;
    use crate::test_support::{TempDir, ensure_eq, load_env, web_text};

    #[test]
    fn loads_module_files_configured_in_env() -> Result<(), String> {
        let dir = TempDir::new()?;
        dir.write("lang/web.txt", "title = 标题\n")?;
        dir.write("lang/self.txt", "self = 自身\n")?;
        let env = load_env(
            &dir,
            r#"
[web]
host = "localhost"
langFile = "lang/web.txt"

[lang]
langFile = "lang/self.txt"

[plain]
port = 8080
"#,
        )?;

        let lang = Lang::builder()
            .env(&env)
            .load()
            .map_err(|e| e.to_string())?;
        ensure_eq(lang.lookup("web", "title"), Some("标题"))?;
        ensure_eq(lang.lookup("lang", "self"), Some("自身"))?;
        ensure_eq(lang.lookup("plain", "title"), None)?;
        ensure_eq(lang.text(web_text::TITLE), "标题")?;
        ensure_eq(
            lang.text_with(web_text::GREETING, &[("name", "Ada")]),
            "Hello Ada",
        )?;
        Ok(())
    }

    #[test]
    fn parses_plain_text_entries() -> Result<(), String> {
        let dir = TempDir::new()?;
        let file = dir.path().join("web.txt");
        dir.write(
            "web.txt",
            "\u{feff}# comment\r\n\r\ntitle = 标题\r\n  greeting=你好 {name}  \r\nplain = a = b\r\ntitle = 最终标题\r\nhash = value # kept\r\n",
        )?;

        let lang = Lang::builder()
            .module("web", &file)
            .load()
            .map_err(|e| e.to_string())?;
        ensure_eq(lang.lookup("web", "title"), Some("最终标题"))?;
        ensure_eq(lang.lookup("web", "greeting"), Some("你好 {name}"))?;
        ensure_eq(lang.lookup("web", "plain"), Some("a = b"))?;
        ensure_eq(lang.lookup("web", "hash"), Some("value # kept"))?;
        Ok(())
    }

    #[test]
    fn rejects_invalid_lines_with_line_numbers() -> Result<(), String> {
        let dir = TempDir::new()?;
        let cases = [
            ("title", 1, "expected `key = value`"),
            ("= value", 1, "empty key"),
            ("bad key = value", 1, "key must not contain whitespace"),
            ("title =", 1, "empty value"),
            ("title = ok\nmissing equals", 2, "expected `key = value`"),
        ];
        for (index, (contents, expected_line, expected_message)) in cases.iter().enumerate() {
            let name = format!("case{index}.txt");
            dir.write(&name, contents)?;
            let file = dir.path().join(&name);
            let error = Lang::builder()
                .module("web", &file)
                .load()
                .err()
                .ok_or_else(|| format!("expected error for {contents:?}"))?;
            match error {
                Error::InvalidLine {
                    module,
                    path,
                    line,
                    message,
                } => {
                    ensure_eq(module.as_str(), "web")?;
                    ensure_eq(path, file)?;
                    ensure_eq(line, *expected_line)?;
                    ensure_eq(message.as_str(), *expected_message)?;
                }
                other => return Err(format!("expected InvalidLine, got {other:?}")),
            }
        }
        Ok(())
    }

    #[test]
    fn reports_missing_file() -> Result<(), String> {
        let dir = TempDir::new()?;
        let env = load_env(&dir, "[web]\nlangFile = \"missing.txt\"\n")?;
        match Lang::builder().env(&env).load() {
            Err(Error::FileNotFound { module, path }) => {
                ensure_eq(module.as_str(), "web")?;
                ensure_eq(path, env.directory().join("missing.txt"))?;
            }
            other => return Err(format!("expected FileNotFound, got {other:?}")),
        }
        Ok(())
    }

    #[test]
    fn reports_invalid_lang_file_configuration() -> Result<(), String> {
        let number = TempDir::new()?;
        let env = load_env(&number, "[web]\nlangFile = 5\n")?;
        match Lang::builder().env(&env).load() {
            Err(Error::Config { key, message }) => {
                ensure_eq(key.as_str(), "web.langFile")?;
                ensure_eq(message.as_str(), "expected string")?;
            }
            other => return Err(format!("expected Config, got {other:?}")),
        }

        let empty = TempDir::new()?;
        let env = load_env(&empty, "[web]\nlangFile = \"  \"\n")?;
        match Lang::builder().env(&env).load() {
            Err(Error::Config { key, message }) => {
                ensure_eq(key.as_str(), "web.langFile")?;
                ensure_eq(message.as_str(), "must not be empty")?;
            }
            other => return Err(format!("expected Config, got {other:?}")),
        }
        Ok(())
    }

    #[test]
    fn merges_nested_and_module_files_with_key_priority() -> Result<(), String> {
        let dir = TempDir::new()?;
        dir.write("nested.txt", "title = 嵌套\nsub = 子项\n")?;
        dir.write("direct.txt", "title = 直接\nonly = 顶层\n")?;
        let env = load_env(
            &dir,
            r#"
[lang.web]
langFile = "nested.txt"

[lang.api]
langFile = "nested.txt"

[web]
langFile = "direct.txt"
"#,
        )?;

        let lang = Lang::builder()
            .env(&env)
            .load()
            .map_err(|e| e.to_string())?;
        ensure_eq(lang.lookup("web", "title"), Some("直接"))?;
        ensure_eq(lang.lookup("web", "sub"), Some("子项"))?;
        ensure_eq(lang.lookup("web", "only"), Some("顶层"))?;
        ensure_eq(lang.lookup("api", "sub"), Some("子项"))?;
        ensure_eq(lang.lookup("api", "title"), Some("嵌套"))?;
        ensure_eq(lang.lookup("lang", "title"), None)?;
        Ok(())
    }

    #[test]
    fn explicit_module_file_overrides_both_configured_files() -> Result<(), String> {
        let dir = TempDir::new()?;
        dir.write("nested.txt", "sub = 嵌套\n")?;
        dir.write("direct.txt", "only = 顶层\n")?;
        dir.write("explicit.txt", "title = 显式\n")?;
        let env = load_env(
            &dir,
            r#"
[lang.web]
langFile = "nested.txt"

[web]
langFile = "direct.txt"
"#,
        )?;

        let lang = Lang::builder()
            .env(&env)
            .module("web", "explicit.txt")
            .load()
            .map_err(|e| e.to_string())?;
        ensure_eq(lang.lookup("web", "title"), Some("显式"))?;
        ensure_eq(lang.lookup("web", "sub"), None)?;
        ensure_eq(lang.lookup("web", "only"), None)?;
        Ok(())
    }

    #[test]
    fn reports_invalid_nested_lang_file_configuration() -> Result<(), String> {
        let dir = TempDir::new()?;
        let env = load_env(&dir, "[lang.web]\nlangFile = 5\n")?;
        match Lang::builder().env(&env).load() {
            Err(Error::Config { key, message }) => {
                ensure_eq(key.as_str(), "lang.web.langFile")?;
                ensure_eq(message.as_str(), "expected string")?;
            }
            other => return Err(format!("expected Config, got {other:?}")),
        }

        let empty = TempDir::new()?;
        let env = load_env(&empty, "[lang.web]\nlangFile = \"  \"\n")?;
        match Lang::builder().env(&env).load() {
            Err(Error::Config { key, message }) => {
                ensure_eq(key.as_str(), "lang.web.langFile")?;
                ensure_eq(message.as_str(), "must not be empty")?;
            }
            other => return Err(format!("expected Config, got {other:?}")),
        }

        let nested = TempDir::new()?;
        let env = load_env(&nested, "[lang.web]\nlangFile = \"missing.txt\"\n")?;
        match Lang::builder().env(&env).load() {
            Err(Error::FileNotFound { module, path }) => {
                ensure_eq(module.as_str(), "web")?;
                ensure_eq(path, env.directory().join("missing.txt"))?;
            }
            other => return Err(format!("expected FileNotFound, got {other:?}")),
        }
        Ok(())
    }

    #[test]
    fn explicit_module_file_overrides_env() -> Result<(), String> {
        let dir = TempDir::new()?;
        dir.write("a.txt", "title = A\n")?;
        dir.write("b.txt", "title = B\n")?;
        let env = load_env(&dir, "[web]\nlangFile = \"a.txt\"\n")?;

        let lang = Lang::builder()
            .env(&env)
            .module("web", "b.txt")
            .load()
            .map_err(|e| e.to_string())?;
        ensure_eq(lang.lookup("web", "title"), Some("B"))?;

        let lang = Lang::builder()
            .module("web", dir.path().join("a.txt"))
            .load()
            .map_err(|e| e.to_string())?;
        ensure_eq(lang.lookup("web", "title"), Some("A"))?;
        ensure_eq(Lang::NAME, "lang")?;
        Ok(())
    }
}

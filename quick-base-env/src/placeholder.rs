//! Placeholder substitution for `${...}` templates.

use std::collections::HashMap;

use toml::Value;

use crate::error::EnvError;

const MAX_DEPTH: usize = 32;

/// Resolves placeholders against the `[env]` template table and the process environment.
pub(crate) struct Resolver<'a> {
    env_table: toml::Table,
    os_env: &'a HashMap<String, String>,
    cache: HashMap<String, String>,
    stack: Vec<String>,
}

impl<'a> Resolver<'a> {
    pub(crate) fn new(env_table: &toml::Table, os_env: &'a HashMap<String, String>) -> Self {
        Self {
            env_table: env_table.clone(),
            os_env,
            cache: HashMap::new(),
            stack: Vec::new(),
        }
    }

    pub(crate) fn substitute(&mut self, input: &str) -> Result<String, EnvError> {
        self.substitute_nested(input, 0)
    }

    fn substitute_nested(&mut self, input: &str, nesting: usize) -> Result<String, EnvError> {
        if nesting > MAX_DEPTH {
            return Err(EnvError::PlaceholderTooDeep);
        }
        let mut output = String::with_capacity(input.len());
        let mut index = 0;
        while index < input.len() {
            let rest = &input[index..];
            if rest.starts_with("$${") {
                output.push_str("${");
                index += 3;
                continue;
            }
            if rest.starts_with("${") {
                let content_start = index + 2;
                let content_end = find_placeholder_end(input, content_start)?;
                let content = &input[content_start..content_end];
                output.push_str(&self.resolve(content, nesting)?);
                index = content_end + 1;
                continue;
            }
            let Some(character) = rest.chars().next() else {
                break;
            };
            output.push(character);
            index += character.len_utf8();
        }
        Ok(output)
    }

    fn resolve(&mut self, content: &str, nesting: usize) -> Result<String, EnvError> {
        let (head_raw, default_raw) = split_head_default(content);
        let head_value = self.substitute_nested(head_raw.trim(), nesting + 1)?;
        let head = head_value.trim();
        if head.is_empty() {
            return Err(EnvError::UnknownPlaceholder {
                name: String::new(),
            });
        }
        let found = if let Some(key) = head.strip_prefix("env.") {
            self.context_variable(key)?
        } else {
            self.os_env.get(head).cloned()
        };
        if let Some(value) = found {
            return Ok(value);
        }
        if let Some(default_raw) = default_raw {
            return self.substitute_nested(default_raw.trim(), nesting + 1);
        }
        Err(EnvError::UnknownPlaceholder {
            name: head.to_string(),
        })
    }

    fn context_variable(&mut self, key: &str) -> Result<Option<String>, EnvError> {
        if let Some(cached) = self.cache.get(key) {
            return Ok(Some(cached.clone()));
        }
        let Some(raw) = self.env_table.get(key).cloned() else {
            return Ok(None);
        };
        if self.stack.iter().any(|item| item == key) {
            let mut chain = self.stack.clone();
            chain.push(key.to_string());
            return Err(EnvError::PlaceholderCycle {
                chain: chain.join(" -> "),
            });
        }
        if self.stack.len() >= MAX_DEPTH {
            return Err(EnvError::PlaceholderTooDeep);
        }
        let value = match raw {
            Value::String(text) => {
                self.stack.push(key.to_string());
                let resolved = self.substitute_nested(&text, 0);
                self.stack.pop();
                resolved?
            }
            Value::Integer(number) => number.to_string(),
            Value::Float(number) => number.to_string(),
            Value::Boolean(flag) => flag.to_string(),
            Value::Datetime(datetime) => datetime.to_string(),
            Value::Array(_) | Value::Table(_) => {
                return Err(EnvError::PlaceholderNotScalar {
                    name: format!("env.{key}"),
                });
            }
        };
        self.cache.insert(key.to_string(), value.clone());
        Ok(Some(value))
    }
}

/// Substitutes every string value in `value`, recursing into arrays and tables.
pub(crate) fn substitute_value(
    resolver: &mut Resolver<'_>,
    value: &mut Value,
) -> Result<(), EnvError> {
    match value {
        Value::String(text) => {
            let resolved = resolver.substitute(text)?;
            *text = resolved;
        }
        Value::Array(items) => {
            for item in items {
                substitute_value(resolver, item)?;
            }
        }
        Value::Table(table) => {
            for (_, item) in table.iter_mut() {
                substitute_value(resolver, item)?;
            }
        }
        _ => {}
    }
    Ok(())
}

/// Finds the index of the `}` matching the `${` that ends right before `start`.
fn find_placeholder_end(input: &str, start: usize) -> Result<usize, EnvError> {
    let mut depth = 1usize;
    let mut index = start;
    while index < input.len() {
        let rest = &input[index..];
        if rest.starts_with("$${") {
            index += 3;
            continue;
        }
        if rest.starts_with("${") {
            depth += 1;
            index += 2;
            continue;
        }
        let Some(character) = rest.chars().next() else {
            break;
        };
        if character == '}' {
            depth -= 1;
            if depth == 0 {
                return Ok(index);
            }
        }
        index += character.len_utf8();
    }
    Err(EnvError::UnterminatedPlaceholder)
}

/// Splits placeholder content at the first top-level `:`, ignoring nested `${...}`.
fn split_head_default(content: &str) -> (&str, Option<&str>) {
    let mut depth = 0usize;
    let mut index = 0;
    while index < content.len() {
        let rest = &content[index..];
        if rest.starts_with("$${") {
            index += 3;
            continue;
        }
        if rest.starts_with("${") {
            depth += 1;
            index += 2;
            continue;
        }
        let Some(character) = rest.chars().next() else {
            break;
        };
        if character == '}' && depth > 0 {
            depth -= 1;
        } else if character == ':' && depth == 0 {
            return (&content[..index], Some(&content[index + 1..]));
        }
        index += character.len_utf8();
    }
    (content, None)
}

#[cfg(test)]
mod test {
    use super::*;
    use crate::test_support::{ensure_eq, ok};

    fn run(input: &str, source: &str, os: &[(&str, &str)]) -> Result<String, EnvError> {
        let table: toml::Table = toml::from_str(source).unwrap_or_default();
        let os_env: HashMap<String, String> = os
            .iter()
            .map(|(key, value)| (key.to_string(), value.to_string()))
            .collect();
        let mut resolver = Resolver::new(&table, &os_env);
        resolver.substitute(input)
    }

    fn run_ok(input: &str, source: &str, os: &[(&str, &str)]) -> Result<String, String> {
        ok(run(input, source, os))
    }

    #[test]
    fn resolves_os_env_and_defaults() -> Result<(), String> {
        ensure_eq(
            run_ok("${HOST}", "", &[("HOST", "db.local")])?,
            "db.local".to_string(),
        )?;
        ensure_eq(
            run_ok("${HOST:localhost}", "", &[])?,
            "localhost".to_string(),
        )?;
        ensure_eq(
            run_ok("${HOST:${env.name}.local}", "name = \"dev\"", &[])?,
            "dev.local".to_string(),
        )?;
        ensure_eq(
            run_ok("${DB_URL:postgres://u:p@localhost:5432/db}", "", &[])?,
            "postgres://u:p@localhost:5432/db".to_string(),
        )?;
        ensure_eq(run_ok("${HOST:}", "", &[])?, String::new())?;
        Ok(())
    }

    #[test]
    fn resolves_nested_variable_names() -> Result<(), String> {
        ensure_eq(
            run_ok("${${which}:111}", "", &[("which", "HOST")])?,
            "111".to_string(),
        )?;
        ensure_eq(
            run_ok(
                "${${which}:111}",
                "",
                &[("which", "HOST"), ("HOST", "example")],
            )?,
            "example".to_string(),
        )?;
        Ok(())
    }

    #[test]
    fn resolves_context_variables_recursively() -> Result<(), String> {
        ensure_eq(
            run_ok(
                "${env.base}/data",
                "name = \"dev\"\nbase = \"/opt/${env.name}\"",
                &[],
            )?,
            "/opt/dev/data".to_string(),
        )?;
        ensure_eq(
            run_ok("${env.port}", "port = 8080\nflag = true", &[])?,
            "8080".to_string(),
        )?;
        Ok(())
    }

    #[test]
    fn keeps_escaped_placeholders_literal() -> Result<(), String> {
        ensure_eq(
            run_ok("$${HOST}", "", &[("HOST", "db")])?,
            "${HOST}".to_string(),
        )?;
        ensure_eq(
            run_ok("$${HOST}=${HOST}", "", &[("HOST", "db")])?,
            "${HOST}=db".to_string(),
        )?;
        Ok(())
    }

    #[test]
    fn does_not_rescan_substituted_values() -> Result<(), String> {
        ensure_eq(
            run_ok("${DATA}", "", &[("DATA", "/opt/${USER}"), ("USER", "me")])?,
            "/opt/${USER}".to_string(),
        )?;
        Ok(())
    }

    #[test]
    fn reports_placeholder_errors() -> Result<(), String> {
        if !matches!(
            run("${HOST", "", &[]),
            Err(EnvError::UnterminatedPlaceholder)
        ) {
            return Err("expected UnterminatedPlaceholder".to_string());
        }
        if !matches!(
            run("${HOST:localhost", "", &[]),
            Err(EnvError::UnterminatedPlaceholder)
        ) {
            return Err("expected UnterminatedPlaceholder for nested".to_string());
        }
        if !matches!(
            run("${MISSING}", "", &[]),
            Err(EnvError::UnknownPlaceholder { .. })
        ) {
            return Err("expected UnknownPlaceholder".to_string());
        }
        if !matches!(
            run("${env.a}", "a = \"${env.b}\"\nb = \"${env.a}\"", &[]),
            Err(EnvError::PlaceholderCycle { .. })
        ) {
            return Err("expected PlaceholderCycle".to_string());
        }
        if !matches!(
            run("${env.files}", "files = [\"a.toml\"]", &[]),
            Err(EnvError::PlaceholderNotScalar { .. })
        ) {
            return Err("expected PlaceholderNotScalar".to_string());
        }
        Ok(())
    }

    #[test]
    fn substitutes_multiple_placeholders() -> Result<(), String> {
        ensure_eq(
            run_ok("${A}-${B}-${C:z}", "", &[("A", "1"), ("B", "2")])?,
            "1-2-z".to_string(),
        )?;
        Ok(())
    }
}

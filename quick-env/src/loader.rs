//! Loading, merging, and substituting environment configuration.

use std::collections::{HashMap, HashSet};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use toml::Value;

use crate::cli;
use crate::environment::Environment;
use crate::error::EnvError;
use crate::placeholder::{Resolver, substitute_value};

const MAIN_FILE: &str = "env.toml";
const ENV_SECTION: &str = "env";
const FILES_KEY: &str = "files";

/// Builder that configures where and how [`Environment::load`] reads configuration.
pub struct EnvironmentBuilder {
    path: Option<PathBuf>,
    args: Option<Vec<String>>,
    os_env: Option<HashMap<String, String>>,
}

impl EnvironmentBuilder {
    /// Creates a builder with default sources: executable directory, process arguments, process environment.
    pub fn new() -> Self {
        Self {
            path: None,
            args: None,
            os_env: None,
        }
    }

    /// Directory that contains the main `env.toml`; defaults to the executable directory.
    pub fn path(mut self, path: impl Into<PathBuf>) -> Self {
        self.path = Some(path.into());
        self
    }

    /// Arguments scanned for `--env:` options; defaults to the process arguments after the executable.
    pub fn args<I, S>(mut self, args: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        self.args = Some(args.into_iter().map(Into::into).collect());
        self
    }

    /// Replaces the process environment snapshot used for `${NAME}` lookups.
    pub fn os_env<I, K, V>(mut self, vars: I) -> Self
    where
        I: IntoIterator<Item = (K, V)>,
        K: Into<String>,
        V: Into<String>,
    {
        self.os_env = Some(
            vars.into_iter()
                .map(|(key, value)| (key.into(), value.into()))
                .collect(),
        );
        self
    }

    /// Loads and resolves the configuration.
    pub fn load(self) -> Result<Environment, EnvError> {
        let args = match self.args {
            Some(args) => args,
            None => std::env::args_os()
                .skip(1)
                .map(|arg| arg.to_string_lossy().into_owned())
                .collect(),
        };
        let os_env = match self.os_env {
            Some(vars) => vars,
            None => process_os_env(),
        };
        load(self.path, args, os_env)
    }
}

impl Default for EnvironmentBuilder {
    fn default() -> Self {
        Self::new()
    }
}

fn process_os_env() -> HashMap<String, String> {
    std::env::vars_os()
        .filter_map(|(key, value)| Some((key.into_string().ok()?, value.into_string().ok()?)))
        .collect()
}

fn default_directory() -> Result<PathBuf, EnvError> {
    let executable =
        std::env::current_exe().map_err(|error| EnvError::ExecutablePath(error.to_string()))?;
    executable.parent().map(Path::to_path_buf).ok_or_else(|| {
        EnvError::ExecutablePath(format!("{} has no parent directory", executable.display()))
    })
}

fn load(
    default_dir: Option<PathBuf>,
    args: Vec<String>,
    os_env: HashMap<String, String>,
) -> Result<Environment, EnvError> {
    let cli = cli::parse(args)?;
    let base_dir = match cli.path.clone().or(default_dir) {
        Some(dir) => dir,
        None => default_directory()?,
    };

    let main_path = base_dir.join(MAIN_FILE);
    let main_canonical = canonicalize(&main_path)?;
    let main_text = read_file(&main_path)?;
    let main_table = parse_toml(&main_path, &main_text)?;
    let main_section = env_section(&main_table, &main_path)?;
    let (main_files_declared, main_files) = declared_files(&main_section, &main_path)?;
    let cli_files = collect_cli_files(&cli.vars)?;
    let mut merged_files = main_files;
    merged_files.extend(cli_files);
    let files_declared = main_files_declared || cli.vars.iter().any(|(key, _)| key == FILES_KEY);

    let mut provisional = main_section;
    apply_cli_vars(&mut provisional, &cli.vars)?;
    set_files(&mut provisional, &merged_files, files_declared);

    let mut resolver = Resolver::new(&provisional, &os_env);
    let mut seen: HashSet<PathBuf> = HashSet::new();
    seen.insert(main_canonical.clone());
    let mut imports: Vec<PathBuf> = Vec::new();
    for entry in &merged_files {
        let resolved = resolver.substitute(entry)?;
        if resolved.is_empty() {
            return Err(EnvError::InvalidFiles {
                file: main_path.clone(),
            });
        }
        let candidate = base_dir.join(&resolved);
        let canonical = canonicalize(&candidate)?;
        if seen.insert(canonical.clone()) {
            imports.push(canonical);
        }
    }

    let mut merged = main_table;
    for import_path in &imports {
        let text = read_file(import_path)?;
        let table = parse_toml(import_path, &text)?;
        let section = env_section(&table, import_path)?;
        if section.contains_key(FILES_KEY) {
            return Err(EnvError::NestedFiles {
                file: import_path.clone(),
            });
        }
        merge_table(&mut merged, table);
    }

    let mut merged_env = env_section(&merged, &main_path)?;
    let coercions = apply_cli_vars(&mut merged_env, &cli.vars)?;
    set_files(&mut merged_env, &merged_files, files_declared);
    if merged.get(ENV_SECTION).is_some() || !merged_env.is_empty() {
        merged.insert(ENV_SECTION.to_string(), Value::Table(merged_env.clone()));
    }

    let mut resolver = Resolver::new(&merged_env, &os_env);
    for (_, value) in merged.iter_mut() {
        substitute_value(&mut resolver, value)?;
    }
    apply_coercions(&mut merged, &coercions)?;

    let name = merged
        .get(ENV_SECTION)
        .and_then(Value::as_table)
        .and_then(|section| section.get("name"))
        .and_then(Value::as_str)
        .map(str::to_string);
    let directory = main_canonical
        .parent()
        .map(Path::to_path_buf)
        .unwrap_or(base_dir);
    Ok(Environment::new(merged, name, directory))
}

fn read_file(path: &Path) -> Result<String, EnvError> {
    fs::read_to_string(path).map_err(|error| match error.kind() {
        io::ErrorKind::NotFound => EnvError::FileNotFound {
            path: path.to_path_buf(),
        },
        _ => EnvError::Io {
            path: path.to_path_buf(),
            message: error.to_string(),
        },
    })
}

fn canonicalize(path: &Path) -> Result<PathBuf, EnvError> {
    fs::canonicalize(path).map_err(|error| match error.kind() {
        io::ErrorKind::NotFound => EnvError::FileNotFound {
            path: path.to_path_buf(),
        },
        _ => EnvError::Io {
            path: path.to_path_buf(),
            message: error.to_string(),
        },
    })
}

fn parse_toml(path: &Path, text: &str) -> Result<toml::Table, EnvError> {
    toml::from_str::<toml::Table>(text).map_err(|error| EnvError::Toml {
        path: path.to_path_buf(),
        message: error.to_string(),
    })
}

fn env_section(table: &toml::Table, file: &Path) -> Result<toml::Table, EnvError> {
    match table.get(ENV_SECTION) {
        None => Ok(toml::Table::new()),
        Some(Value::Table(section)) => Ok(section.clone()),
        Some(_) => Err(EnvError::InvalidSection {
            file: file.to_path_buf(),
        }),
    }
}

fn declared_files(section: &toml::Table, file: &Path) -> Result<(bool, Vec<String>), EnvError> {
    let Some(value) = section.get(FILES_KEY) else {
        return Ok((false, Vec::new()));
    };
    let Value::Array(items) = value else {
        return Err(EnvError::InvalidFiles {
            file: file.to_path_buf(),
        });
    };
    let mut entries = Vec::with_capacity(items.len());
    for item in items {
        let Some(text) = item.as_str() else {
            return Err(EnvError::InvalidFiles {
                file: file.to_path_buf(),
            });
        };
        if text.is_empty() {
            return Err(EnvError::InvalidFiles {
                file: file.to_path_buf(),
            });
        }
        entries.push(text.to_string());
    }
    Ok((true, entries))
}

fn collect_cli_files(vars: &[(String, String)]) -> Result<Vec<String>, EnvError> {
    let mut entries = Vec::new();
    for (key, value) in vars {
        if key == FILES_KEY {
            entries.extend(split_cli_list(key, value)?);
        }
    }
    Ok(entries)
}

fn split_cli_list(key: &str, value: &str) -> Result<Vec<String>, EnvError> {
    let argument = format!("--env:{key}={value}");
    if value.is_empty() {
        return Err(EnvError::InvalidArgument { argument });
    }
    let mut items = Vec::new();
    for part in value.split(',') {
        let trimmed = part.trim();
        if trimmed.is_empty() {
            return Err(EnvError::InvalidArgument { argument });
        }
        items.push(trimmed.to_string());
    }
    Ok(items)
}

fn set_files(env_table: &mut toml::Table, entries: &[String], declared: bool) {
    if declared || !entries.is_empty() {
        let values = entries
            .iter()
            .map(|entry| Value::String(entry.clone()))
            .collect();
        env_table.insert(FILES_KEY.to_string(), Value::Array(values));
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum ScalarKind {
    Integer,
    Float,
    Boolean,
    Other,
}

fn scalar_kind(value: &Value) -> ScalarKind {
    match value {
        Value::Integer(_) => ScalarKind::Integer,
        Value::Float(_) => ScalarKind::Float,
        Value::Boolean(_) => ScalarKind::Boolean,
        _ => ScalarKind::Other,
    }
}

#[derive(Clone, Copy)]
enum Coercion {
    Scalar(ScalarKind),
    Array(ScalarKind),
}

fn apply_cli_vars(
    env_table: &mut toml::Table,
    vars: &[(String, String)],
) -> Result<Vec<(String, Coercion)>, EnvError> {
    let mut declared: Vec<(String, Value)> = Vec::new();
    for (key, _) in vars {
        if key == FILES_KEY || declared.iter().any(|(existing, _)| existing == key) {
            continue;
        }
        if let Some(value) = env_table.get(key.as_str()) {
            declared.push((key.clone(), value.clone()));
        }
    }

    let mut scalars: Vec<(String, String)> = Vec::new();
    let mut arrays: Vec<(String, Vec<String>)> = Vec::new();
    for (key, value) in vars {
        if key == FILES_KEY {
            continue;
        }
        let is_array = declared.iter().any(|(existing, declared_value)| {
            existing == key && matches!(declared_value, Value::Array(_))
        });
        if is_array {
            let elements = split_cli_list(key, value)?;
            match arrays.iter_mut().find(|(existing, _)| existing == key) {
                Some((_, collected)) => collected.extend(elements),
                None => arrays.push((key.clone(), elements)),
            }
        } else {
            match scalars.iter_mut().find(|(existing, _)| existing == key) {
                Some((_, slot)) => *slot = value.clone(),
                None => scalars.push((key.clone(), value.clone())),
            }
        }
    }

    let mut coercions = Vec::new();
    for (key, value) in scalars {
        if let Some((_, declared_value)) = declared.iter().find(|(existing, _)| existing == &key) {
            let kind = scalar_kind(declared_value);
            if matches!(
                kind,
                ScalarKind::Integer | ScalarKind::Float | ScalarKind::Boolean
            ) {
                coercions.push((key.clone(), Coercion::Scalar(kind)));
            }
        }
        env_table.insert(key, Value::String(value));
    }
    for (key, elements) in arrays {
        let element_kind = declared
            .iter()
            .find(|(existing, _)| existing == &key)
            .and_then(|(_, value)| match value {
                Value::Array(items) => items.first().map(scalar_kind),
                _ => None,
            });
        if let Some(kind) = element_kind
            && matches!(
                kind,
                ScalarKind::Integer | ScalarKind::Float | ScalarKind::Boolean
            )
        {
            coercions.push((key.clone(), Coercion::Array(kind)));
        }
        let values = elements.into_iter().map(Value::String).collect();
        env_table.insert(key, Value::Array(values));
    }
    Ok(coercions)
}

fn apply_coercions(
    table: &mut toml::Table,
    coercions: &[(String, Coercion)],
) -> Result<(), EnvError> {
    let Some(Value::Table(section)) = table.get_mut(ENV_SECTION) else {
        return Ok(());
    };
    for (key, coercion) in coercions {
        let path = format!("env.{key}");
        match coercion {
            Coercion::Scalar(kind) => {
                let Some(value) = section.get_mut(key) else {
                    continue;
                };
                let Value::String(text) = value else {
                    return Err(type_mismatch(&path, kind_expected(*kind)));
                };
                *value = parse_scalar(text, *kind, &path)?;
            }
            Coercion::Array(kind) => {
                let Some(Value::Array(items)) = section.get_mut(key) else {
                    return Err(type_mismatch(&path, kind_expected(*kind)));
                };
                let mut parsed = Vec::with_capacity(items.len());
                for item in items.iter() {
                    let Value::String(text) = item else {
                        return Err(type_mismatch(&path, kind_expected(*kind)));
                    };
                    parsed.push(parse_scalar(text, *kind, &path)?);
                }
                *items = parsed;
            }
        }
    }
    Ok(())
}

fn parse_scalar(text: &str, kind: ScalarKind, path: &str) -> Result<Value, EnvError> {
    match kind {
        ScalarKind::Integer => text
            .parse::<i64>()
            .map(Value::Integer)
            .map_err(|_| type_mismatch(path, "integer")),
        ScalarKind::Float => text
            .parse::<f64>()
            .map(Value::Float)
            .map_err(|_| type_mismatch(path, "float")),
        ScalarKind::Boolean => text
            .parse::<bool>()
            .map(Value::Boolean)
            .map_err(|_| type_mismatch(path, "boolean")),
        ScalarKind::Other => Ok(Value::String(text.to_string())),
    }
}

fn kind_expected(kind: ScalarKind) -> &'static str {
    match kind {
        ScalarKind::Integer => "integer",
        ScalarKind::Float => "float",
        ScalarKind::Boolean => "boolean",
        ScalarKind::Other => "string",
    }
}

fn type_mismatch(key: &str, expected: &str) -> EnvError {
    EnvError::TypeMismatch {
        key: key.to_string(),
        expected: expected.to_string(),
    }
}

fn merge_table(target: &mut toml::Table, incoming: toml::Table) {
    for (key, value) in incoming {
        match (target.get_mut(&key), value) {
            (Some(Value::Table(target_table)), Value::Table(incoming_table)) => {
                merge_table(target_table, incoming_table);
            }
            (_, value) => {
                target.insert(key, value);
            }
        }
    }
}

#[cfg(test)]
mod test {
    use super::*;
    use crate::test_support::{TempDir, ensure_eq, ok};

    fn load_in(dir: &TempDir, args: &[&str]) -> Result<Environment, EnvError> {
        EnvironmentBuilder::new()
            .path(dir.path())
            .args(args.iter().map(|item| item.to_string()))
            .os_env(Vec::<(String, String)>::new())
            .load()
    }

    fn load_ok(dir: &TempDir, args: &[&str]) -> Result<Environment, String> {
        load_in(dir, args).map_err(|error| error.to_string())
    }

    #[test]
    fn loads_main_file_and_substitutes_placeholders() -> Result<(), String> {
        let dir = TempDir::new()?;
        dir.write(
            "env.toml",
            r#"
[env]
name = "dev"
base = "/opt/${env.name}"

[server]
host = "${HOST:127.0.0.1}"
port = 8080
url = "https://${env.name}.example.com${env.base}"
"#,
        )?;
        let env = EnvironmentBuilder::new()
            .path(dir.path())
            .args(Vec::<String>::new())
            .os_env([("HOST", "10.0.0.5")])
            .load()
            .map_err(|error| error.to_string())?;
        ensure_eq(env.name(), Some("dev"))?;
        ensure_eq(ok(env.get_string("server.host"))?, "10.0.0.5")?;
        ensure_eq(ok(env.get_i64("server.port"))?, 8080)?;
        ensure_eq(
            ok(env.get_string("server.url"))?,
            "https://dev.example.com/opt/dev",
        )?;
        ensure_eq(ok(env.get_string("env.base"))?, "/opt/dev")?;
        Ok(())
    }

    #[test]
    fn merges_imported_files_field_by_field() -> Result<(), String> {
        let dir = TempDir::new()?;
        dir.write(
            "env.toml",
            r#"
[env]
name = "dev"
files = ["common.toml", "prod.toml"]

[app]
host = "main"
port = 1
tags = ["main"]

[only_main]
value = "keep"
"#,
        )?;
        dir.write(
            "common.toml",
            r#"
[app]
host = "common"
port = 2
tags = ["common"]

[common]
enabled = true
"#,
        )?;
        dir.write(
            "prod.toml",
            r#"
[app]
host = "prod"
"#,
        )?;
        let env = load_ok(&dir, &[])?;
        ensure_eq(ok(env.get_string("app.host"))?, "prod")?;
        ensure_eq(ok(env.get_i64("app.port"))?, 2)?;
        ensure_eq(ok(env.get_string("only_main.value"))?, "keep")?;
        ensure_eq(ok(env.get_bool("common.enabled"))?, true)?;
        let Some(Value::Array(tags)) = env.get("app.tags") else {
            return Err("app.tags is not an array".to_string());
        };
        ensure_eq(tags, &vec![Value::String("common".to_string())])?;
        Ok(())
    }

    #[test]
    fn rejects_files_in_imported_configuration() -> Result<(), String> {
        let dir = TempDir::new()?;
        dir.write("env.toml", "[env]\nfiles = [\"sub.toml\"]\n")?;
        dir.write("sub.toml", "[env]\nfiles = []\n")?;
        match load_in(&dir, &[]) {
            Err(EnvError::NestedFiles { .. }) => Ok(()),
            other => Err(format!("expected NestedFiles, got {other:?}")),
        }
    }

    #[test]
    fn merges_and_deduplicates_files_from_cli() -> Result<(), String> {
        let dir = TempDir::new()?;
        dir.write(
            "env.toml",
            "[env]\nfiles = [\"common.toml\", \"./common.toml\"]\n",
        )?;
        dir.write("common.toml", "[app]\nhost = \"common\"\n")?;
        dir.write("prod.toml", "[app]\nhost = \"prod\"\n")?;
        let env = load_ok(
            &dir,
            &["--env:files=prod.toml,prod.toml", "--env:files=common.toml"],
        )?;
        ensure_eq(ok(env.get_string("app.host"))?, "prod")?;
        Ok(())
    }

    #[test]
    fn applies_cli_variables_as_templates() -> Result<(), String> {
        let dir = TempDir::new()?;
        dir.write(
            "env.toml",
            r#"
[env]
name = "dev"

[app]
greeting = "hello ${env.name}"
"#,
        )?;
        let env = load_ok(&dir, &["--env:name=prod"])?;
        ensure_eq(env.name(), Some("prod"))?;
        ensure_eq(ok(env.get_string("app.greeting"))?, "hello prod")?;

        let env = EnvironmentBuilder::new()
            .path(dir.path())
            .args(["--env:name=${STAGE}"])
            .os_env([("STAGE", "staging")])
            .load()
            .map_err(|error| error.to_string())?;
        ensure_eq(env.name(), Some("staging"))?;
        Ok(())
    }

    #[test]
    fn collects_cli_array_values_by_repeat_and_comma() -> Result<(), String> {
        let dir = TempDir::new()?;
        dir.write("env.toml", "[env]\nlabels = [\"base\"]\n")?;
        let env = load_ok(&dir, &["--env:labels=one", "--env:labels=two,three"])?;
        let Some(Value::Array(labels)) = env.get("env.labels") else {
            return Err("env.labels is not an array".to_string());
        };
        ensure_eq(
            labels,
            &vec![
                Value::String("one".to_string()),
                Value::String("two".to_string()),
                Value::String("three".to_string()),
            ],
        )?;
        Ok(())
    }

    #[test]
    fn coerces_cli_values_to_declared_types() -> Result<(), String> {
        let dir = TempDir::new()?;
        dir.write(
            "env.toml",
            "[env]\nport = 8080\nratio = 0.5\nverbose = false\n",
        )?;
        let env = load_ok(
            &dir,
            &["--env:port=9090", "--env:ratio=1.5", "--env:verbose=true"],
        )?;
        ensure_eq(env.get("env.port"), Some(&Value::Integer(9090)))?;
        ensure_eq(env.get("env.ratio"), Some(&Value::Float(1.5)))?;
        ensure_eq(env.get("env.verbose"), Some(&Value::Boolean(true)))?;

        match EnvironmentBuilder::new()
            .path(dir.path())
            .args(["--env:port=abc"])
            .os_env(Vec::<(String, String)>::new())
            .load()
        {
            Err(EnvError::TypeMismatch { key, expected }) => {
                ensure_eq(key.as_str(), "env.port")?;
                ensure_eq(expected.as_str(), "integer")?;
                Ok(())
            }
            other => Err(format!("expected TypeMismatch, got {other:?}")),
        }
    }

    #[test]
    fn resolves_file_entries_with_placeholders() -> Result<(), String> {
        let dir = TempDir::new()?;
        dir.write(
            "env.toml",
            "[env]\nname = \"dev\"\nfiles = [\"${env.name}.toml\"]\n",
        )?;
        dir.write("dev.toml", "[app]\nname = \"from-dev\"\n")?;
        let env = load_ok(&dir, &[])?;
        ensure_eq(ok(env.get_string("app.name"))?, "from-dev")?;
        Ok(())
    }

    #[test]
    fn selects_configuration_directory_with_path_argument() -> Result<(), String> {
        let first = TempDir::new()?;
        let second = TempDir::new()?;
        first.write("env.toml", "[env]\nname = \"one\"\n")?;
        second.write("env.toml", "[env]\nname = \"two\"\n")?;
        let argument = format!("--env:path={}", second.path().display());
        let env = EnvironmentBuilder::new()
            .path(first.path())
            .args([argument])
            .os_env(Vec::<(String, String)>::new())
            .load()
            .map_err(|error| error.to_string())?;
        ensure_eq(env.name(), Some("two"))?;
        Ok(())
    }

    #[test]
    fn reports_configuration_errors() -> Result<(), String> {
        let dir = TempDir::new()?;
        match load_in(&dir, &[]) {
            Err(EnvError::FileNotFound { .. }) => {}
            other => return Err(format!("expected FileNotFound, got {other:?}")),
        }

        dir.write("env.toml", "not = [valid\n")?;
        match load_in(&dir, &[]) {
            Err(EnvError::Toml { .. }) => {}
            other => return Err(format!("expected Toml, got {other:?}")),
        }

        dir.write("env.toml", "env = \"oops\"\n")?;
        match load_in(&dir, &[]) {
            Err(EnvError::InvalidSection { .. }) => {}
            other => return Err(format!("expected InvalidSection, got {other:?}")),
        }

        dir.write("env.toml", "[env]\nfiles = \"a.toml\"\n")?;
        match load_in(&dir, &[]) {
            Err(EnvError::InvalidFiles { .. }) => {}
            other => return Err(format!("expected InvalidFiles, got {other:?}")),
        }

        dir.write("env.toml", "[env]\nfiles = [\"missing.toml\"]\n")?;
        match load_in(&dir, &[]) {
            Err(EnvError::FileNotFound { .. }) => {}
            other => return Err(format!("expected FileNotFound, got {other:?}")),
        }
        Ok(())
    }
}

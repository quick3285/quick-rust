//! SQL fragments with named and positional placeholders.
//!
//! Placeholder syntax inside SQL text:
//!
//! | Form | Meaning |
//! |---|---|
//! | `{name}` | named bound value |
//! | `{0}`, `{1}`, ... | positional bound value at the zero-based index |
//! | `{}` | anonymous bound value, consuming the next positional argument |
//! | `@{name}`, `@{0}`, `@{}` | raw SQL text spliced into the statement |
//!
//! `{{` and `}}` produce literal braces, and `@{{` produces a literal `@{`.
//! Placeholders inside quoted strings, quoted identifiers, and SQL comments are
//! left untouched, and a bare `?` is ordinary SQL text.

use crate::bindings::Bindings;
use crate::database::Database;
use crate::dialect::Dialect;
use crate::error::{CompileError, PlaceholderKey};
use crate::value::Value;

/// A SQL fragment paired with its bound parameters.
///
/// Push SQL text (and optionally bindings) with [`push`](Fragment::push) and
/// [`push_sql`](Fragment::push_sql), bind parameters later with
/// [`bind`](Fragment::bind) — named placeholders may be bound after the SQL
/// that references them. Placeholders are resolved and validated when the
/// fragment is compiled.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Fragment {
    sql: String,
    bindings: Bindings,
}

/// SQL text and bound values ready for a database driver.
#[derive(Debug, Clone, PartialEq)]
pub struct CompiledQuery {
    /// SQL text with placeholders in the dialect's syntax (`?` for MySQL,
    /// `$1` for PostgreSQL) and raw placeholders already spliced in.
    pub sql: String,
    /// Bound values in placeholder occurrence order.
    pub values: Vec<Value>,
}

impl Fragment {
    /// Creates a fragment from SQL text.
    pub fn new(sql: impl Into<String>) -> Self {
        let mut fragment = Self::default();
        fragment.push_sql(sql.into());
        fragment
    }

    /// Appends SQL text without parameters.
    ///
    /// A single space is inserted when the existing text neither ends with
    /// whitespace nor starts with one.
    pub fn push_sql(&mut self, sql: impl AsRef<str>) -> &mut Self {
        let sql = sql.as_ref();
        if sql.is_empty() {
            return self;
        }
        let needs_space = self
            .sql
            .chars()
            .next_back()
            .is_some_and(|character| !character.is_whitespace())
            && !sql.chars().next().is_some_and(char::is_whitespace);
        if needs_space {
            self.sql.push(' ');
        }
        self.sql.push_str(sql);
        self
    }

    /// Appends SQL text and merges its bindings.
    pub fn push(&mut self, sql: impl AsRef<str>, bindings: impl Into<Bindings>) -> &mut Self {
        self.push_sql(sql);
        self.bind(bindings);
        self
    }

    /// Merges parameters into the fragment.
    ///
    /// Named bindings replace earlier ones with the same name; positional
    /// arguments are appended in order. Bindings may reference placeholders in
    /// any SQL text already pushed or pushed later; missing and unused
    /// arguments are reported when the fragment is compiled.
    pub fn bind(&mut self, bindings: impl Into<Bindings>) -> &mut Self {
        self.bindings = std::mem::take(&mut self.bindings).merge(bindings.into());
        self
    }

    /// Appends another fragment's SQL text and bindings.
    pub fn append(&mut self, fragment: &Fragment) -> &mut Self {
        self.push_sql(fragment.sql());
        self.bind(fragment.bindings().clone())
    }

    /// Returns the SQL text as written, with placeholders unresolved.
    pub fn sql(&self) -> &str {
        &self.sql
    }

    /// Returns the bound parameters.
    pub fn bindings(&self) -> &Bindings {
        &self.bindings
    }

    /// Returns whether the fragment has neither SQL text nor bindings.
    pub fn is_empty(&self) -> bool {
        self.sql.is_empty() && self.bindings.is_empty()
    }

    /// Compiles the fragment for `dialect`.
    ///
    /// Bound placeholders become `?` (MySQL) or `$1`, `$2`, ... (PostgreSQL)
    /// with values ordered by placeholder occurrence; raw placeholders are
    /// spliced as text. Missing, unused, conflicting, non-text raw, or mixed
    /// anonymous/indexed placeholders yield a [`CompileError`].
    pub fn compile(&self, dialect: Dialect) -> Result<CompiledQuery, CompileError> {
        compile(self, dialect)
    }

    /// Compiles the fragment using the dialect of `D`.
    pub fn compile_for<D: Database>(&self) -> Result<CompiledQuery, CompileError> {
        self.compile(D::DIALECT)
    }
}

impl From<&str> for Fragment {
    fn from(sql: &str) -> Self {
        Self::new(sql)
    }
}

impl From<String> for Fragment {
    fn from(sql: String) -> Self {
        Self::new(sql)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Role {
    Bind,
    Raw,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Placeholder<'a> {
    Named(&'a str),
    Index(usize),
    Anonymous,
}

struct Compiler<'a> {
    dialect: Dialect,
    named: &'a [(String, Value)],
    positional: &'a [Value],
    used_named: Vec<bool>,
    named_role: Vec<Option<Role>>,
    used_positional: Vec<bool>,
    positional_role: Vec<Option<Role>>,
    bind_anonymous: bool,
    bind_indexed: bool,
    raw_anonymous: bool,
    raw_indexed: bool,
    sql: String,
    values: Vec<Value>,
}

fn compile(fragment: &Fragment, dialect: Dialect) -> Result<CompiledQuery, CompileError> {
    let input = fragment.sql();
    let mut compiler = Compiler {
        dialect,
        named: fragment.bindings().named(),
        positional: fragment.bindings().positional(),
        used_named: vec![false; fragment.bindings().named().len()],
        named_role: vec![None; fragment.bindings().named().len()],
        used_positional: vec![false; fragment.bindings().positional().len()],
        positional_role: vec![None; fragment.bindings().positional().len()],
        bind_anonymous: false,
        bind_indexed: false,
        raw_anonymous: false,
        raw_indexed: false,
        sql: String::with_capacity(input.len()),
        values: Vec::new(),
    };
    compiler.scan(input)?;
    compiler.finish()
}

impl Compiler<'_> {
    fn scan(&mut self, input: &str) -> Result<(), CompileError> {
        let bytes = input.as_bytes();
        let mut index = 0usize;

        while index < bytes.len() {
            match bytes[index] {
                b'\'' => copy_quoted(
                    input,
                    &mut index,
                    &mut self.sql,
                    b'\'',
                    self.dialect == Dialect::MySql,
                ),
                b'"' => copy_quoted(
                    input,
                    &mut index,
                    &mut self.sql,
                    b'"',
                    self.dialect == Dialect::MySql,
                ),
                b'`' => copy_quoted(input, &mut index, &mut self.sql, b'`', false),
                b'-' if is_line_comment(input, index, self.dialect) => {
                    copy_line_comment(input, &mut index, &mut self.sql);
                }
                b'#' if self.dialect == Dialect::MySql => {
                    copy_line_comment(input, &mut index, &mut self.sql);
                }
                b'/' if input[index..].starts_with("/*") => {
                    copy_block_comment(input, &mut index, &mut self.sql);
                }
                b'{' => {
                    if bytes.get(index + 1) == Some(&b'{') {
                        self.sql.push('{');
                        index += 2;
                    } else if let Some((parsed, next)) = read_placeholder(input, index + 1) {
                        match parsed {
                            Some(placeholder) => {
                                self.handle(placeholder, Role::Bind)?;
                                index = next;
                            }
                            None => {
                                self.sql.push_str(&input[index..next]);
                                index = next;
                            }
                        }
                    } else {
                        self.sql.push('{');
                        index += 1;
                    }
                }
                b'}' => {
                    if bytes.get(index + 1) == Some(&b'}') {
                        self.sql.push('}');
                        index += 2;
                    } else {
                        self.sql.push('}');
                        index += 1;
                    }
                }
                b'@' if bytes.get(index + 1) == Some(&b'{')
                    && bytes.get(index + 2) != Some(&b'{') =>
                {
                    if let Some((parsed, next)) = read_placeholder(input, index + 2) {
                        match parsed {
                            Some(placeholder) => {
                                self.handle(placeholder, Role::Raw)?;
                                index = next;
                            }
                            None => {
                                self.sql.push_str(&input[index..next]);
                                index = next;
                            }
                        }
                    } else {
                        self.sql.push('@');
                        index += 1;
                    }
                }
                _ => {
                    let Some(character) = input[index..].chars().next() else {
                        break;
                    };
                    self.sql.push(character);
                    index += character.len_utf8();
                }
            }
        }
        Ok(())
    }

    fn handle(&mut self, placeholder: Placeholder<'_>, role: Role) -> Result<(), CompileError> {
        match placeholder {
            Placeholder::Named(name) => {
                let position = self
                    .named
                    .iter()
                    .position(|(existing, _)| existing == name)
                    .ok_or_else(|| CompileError::MissingParam {
                        name: name.to_string(),
                    })?;
                let target = PlaceholderKey::Named(name.to_string());
                self.claim_named(position, role, target.clone())?;
                let value = self.named[position].1.clone();
                self.emit(role, value, target)
            }
            Placeholder::Index(index) => {
                self.record_form(role, true)?;
                if index >= self.positional.len() {
                    return Err(CompileError::MissingArg { index });
                }
                let target = PlaceholderKey::Position(index);
                self.claim_positional(index, role, target.clone())?;
                let value = self.positional[index].clone();
                self.emit(role, value, target)
            }
            Placeholder::Anonymous => {
                self.record_form(role, false)?;
                let index = (0..self.positional.len())
                    .find(|&candidate| !self.used_positional[candidate])
                    .unwrap_or(self.positional.len());
                if index >= self.positional.len() {
                    return Err(CompileError::MissingArg { index });
                }
                let target = PlaceholderKey::Position(index);
                self.claim_positional(index, role, target.clone())?;
                let value = self.positional[index].clone();
                self.emit(role, value, target)
            }
        }
    }

    fn record_form(&mut self, role: Role, indexed: bool) -> Result<(), CompileError> {
        let (anonymous, seen_indexed) = match role {
            Role::Bind => (&mut self.bind_anonymous, &mut self.bind_indexed),
            Role::Raw => (&mut self.raw_anonymous, &mut self.raw_indexed),
        };
        if indexed {
            if *anonymous {
                return Err(CompileError::MixedPlaceholders {
                    raw: role == Role::Raw,
                });
            }
            *seen_indexed = true;
        } else {
            if *seen_indexed {
                return Err(CompileError::MixedPlaceholders {
                    raw: role == Role::Raw,
                });
            }
            *anonymous = true;
        }
        Ok(())
    }

    fn claim_named(
        &mut self,
        position: usize,
        role: Role,
        target: PlaceholderKey,
    ) -> Result<(), CompileError> {
        if let Some(existing) = self.named_role[position]
            && existing != role
        {
            return Err(CompileError::ConflictingUse { target });
        }
        self.named_role[position] = Some(role);
        self.used_named[position] = true;
        Ok(())
    }

    fn claim_positional(
        &mut self,
        index: usize,
        role: Role,
        target: PlaceholderKey,
    ) -> Result<(), CompileError> {
        if let Some(existing) = self.positional_role[index]
            && existing != role
        {
            return Err(CompileError::ConflictingUse { target });
        }
        self.positional_role[index] = Some(role);
        self.used_positional[index] = true;
        Ok(())
    }

    fn emit(
        &mut self,
        role: Role,
        value: Value,
        target: PlaceholderKey,
    ) -> Result<(), CompileError> {
        match role {
            Role::Bind => {
                self.values.push(value);
                self.sql
                    .push_str(&self.dialect.placeholder(self.values.len()));
                Ok(())
            }
            Role::Raw => match value {
                Value::Text(text) => {
                    self.sql.push_str(&text);
                    Ok(())
                }
                other => Err(CompileError::RawNotText {
                    target,
                    actual: other.kind(),
                }),
            },
        }
    }

    fn finish(self) -> Result<CompiledQuery, CompileError> {
        for (position, (name, _)) in self.named.iter().enumerate() {
            if !self.used_named[position] {
                return Err(CompileError::UnusedParam { name: name.clone() });
            }
        }
        for (index, used) in self.used_positional.iter().enumerate() {
            if !used {
                return Err(CompileError::UnusedArg { index });
            }
        }
        Ok(CompiledQuery {
            sql: self.sql,
            values: self.values,
        })
    }
}

/// Reads `{body}` starting right after the opening brace.
///
/// Returns `None` when there is no closing brace, and `Some((None, next))`
/// when the body is not a valid placeholder (the caller copies the original
/// text verbatim up to `next`).
fn read_placeholder(input: &str, start: usize) -> Option<(Option<Placeholder<'_>>, usize)> {
    let close = input[start..].find('}')?;
    let body = &input[start..start + close];
    let next = start + close + 1;
    Some((parse_placeholder(body), next))
}

fn parse_placeholder(body: &str) -> Option<Placeholder<'_>> {
    if body.is_empty() {
        return Some(Placeholder::Anonymous);
    }
    if body.bytes().all(|byte| byte.is_ascii_digit()) {
        return body.parse::<usize>().ok().map(Placeholder::Index);
    }
    if is_identifier(body) {
        return Some(Placeholder::Named(body));
    }
    None
}

fn is_identifier(body: &str) -> bool {
    let mut characters = body.chars();
    let Some(first) = characters.next() else {
        return false;
    };
    if !(first.is_alphabetic() || first == '_') {
        return false;
    }
    characters.all(|character| character.is_alphanumeric() || character == '_')
}

fn is_line_comment(input: &str, index: usize, dialect: Dialect) -> bool {
    if !input[index..].starts_with("--") {
        return false;
    }
    match dialect {
        Dialect::Postgres => true,
        Dialect::MySql => match input[index + 2..].chars().next() {
            Some(character) => character.is_whitespace(),
            None => true,
        },
    }
}

fn copy_quoted(
    input: &str,
    index: &mut usize,
    output: &mut String,
    quote: u8,
    backslash_escapes: bool,
) {
    let bytes = input.as_bytes();
    output.push(quote as char);
    *index += 1;
    while *index < bytes.len() {
        let byte = bytes[*index];
        let Some(character) = input[*index..].chars().next() else {
            break;
        };
        output.push(character);
        *index += character.len_utf8();
        if byte == quote {
            if bytes.get(*index) == Some(&quote) {
                output.push(quote as char);
                *index += 1;
                continue;
            }
            break;
        }
        if backslash_escapes && byte == b'\\' && *index < bytes.len() {
            let Some(escaped) = input[*index..].chars().next() else {
                break;
            };
            output.push(escaped);
            *index += escaped.len_utf8();
        }
    }
}

fn copy_line_comment(input: &str, index: &mut usize, output: &mut String) {
    let bytes = input.as_bytes();
    while *index < bytes.len() {
        let Some(character) = input[*index..].chars().next() else {
            break;
        };
        output.push(character);
        *index += character.len_utf8();
        if character == '\n' {
            break;
        }
    }
}

fn copy_block_comment(input: &str, index: &mut usize, output: &mut String) {
    let bytes = input.as_bytes();
    output.push_str("/*");
    *index += 2;
    while *index < bytes.len() {
        if input[*index..].starts_with("*/") {
            output.push_str("*/");
            *index += 2;
            return;
        }
        let Some(character) = input[*index..].chars().next() else {
            break;
        };
        output.push(character);
        *index += character.len_utf8();
    }
}

#[cfg(test)]
mod test {
    use super::*;
    use crate::args;
    use crate::error::PlaceholderKey;
    use crate::test_support::ensure_eq;

    struct MySqlDatabase;

    impl Database for MySqlDatabase {
        const NAME: &'static str = "mysql";
        const DIALECT: Dialect = Dialect::MySql;
    }

    #[test]
    fn compiles_named_and_positional_params_per_dialect() -> Result<(), String> {
        let mut query = Fragment::from(
            "select id, title from news where is_publish = {is_publish} and author = {0}",
        );
        query.bind(args![is_publish = true, "alice"]);
        query.push_sql("limit {1}");
        // Positional bindings are appended across `bind` calls.
        query.bind(args![20]);

        let mysql = query
            .compile(Dialect::MySql)
            .map_err(|error| error.to_string())?;
        ensure_eq(
            mysql.sql.clone(),
            "select id, title from news where is_publish = ? and author = ? limit ?".to_string(),
        )?;
        ensure_eq(
            mysql.values.clone(),
            vec![
                Value::Bool(true),
                Value::Text("alice".to_string()),
                Value::Int(20),
            ],
        )?;

        let postgres = query
            .compile(Dialect::Postgres)
            .map_err(|error| error.to_string())?;
        ensure_eq(
            postgres.sql,
            "select id, title from news where is_publish = $1 and author = $2 limit $3".to_string(),
        )?;
        ensure_eq(
            postgres.values,
            vec![
                Value::Bool(true),
                Value::Text("alice".to_string()),
                Value::Int(20),
            ],
        )?;

        let compiled_for = query
            .compile_for::<MySqlDatabase>()
            .map_err(|error| error.to_string())?;
        ensure_eq(compiled_for, mysql)?;
        Ok(())
    }

    #[test]
    fn supports_forward_references_to_later_bindings() -> Result<(), String> {
        let mut query = Fragment::new("select id from t_user where role_washer = {role_washer}");
        query.bind(args![role_washer = 1]);
        let compiled = query
            .compile(Dialect::MySql)
            .map_err(|error| error.to_string())?;
        ensure_eq(
            compiled.sql,
            "select id from t_user where role_washer = ?".to_string(),
        )?;
        ensure_eq(compiled.values, vec![Value::Int(1)])?;
        Ok(())
    }

    #[test]
    fn anonymous_placeholders_consume_positional_args_in_order() -> Result<(), String> {
        let mut query = Fragment::new("select {} as a, {} as b, {} as c");
        query.bind(args![1, "x", true]);
        let compiled = query
            .compile(Dialect::Postgres)
            .map_err(|error| error.to_string())?;
        ensure_eq(compiled.sql, "select $1 as a, $2 as b, $3 as c".to_string())?;
        ensure_eq(
            compiled.values,
            vec![
                Value::Int(1),
                Value::Text("x".to_string()),
                Value::Bool(true),
            ],
        )?;
        Ok(())
    }

    #[test]
    fn repeats_named_and_indexed_placeholder_values() -> Result<(), String> {
        let mut query = Fragment::new("select {id} as a, {id} as b, {0} as c");
        query.bind(args![id = 5, 9]);
        let compiled = query
            .compile(Dialect::Postgres)
            .map_err(|error| error.to_string())?;
        ensure_eq(compiled.sql, "select $1 as a, $2 as b, $3 as c".to_string())?;
        ensure_eq(
            compiled.values,
            vec![Value::Int(5), Value::Int(5), Value::Int(9)],
        )?;
        Ok(())
    }

    #[test]
    fn raw_placeholders_splice_sql_text() -> Result<(), String> {
        let mut query =
            Fragment::new("select id from t_user where role_washer = {0} order by @{1} limit {2}");
        query.bind(args![1, "id desc", 10]);
        let compiled = query
            .compile(Dialect::MySql)
            .map_err(|error| error.to_string())?;
        ensure_eq(
            compiled.sql,
            "select id from t_user where role_washer = ? order by id desc limit ?".to_string(),
        )?;
        ensure_eq(compiled.values, vec![Value::Int(1), Value::Int(10)])?;

        let mut named = Fragment::new("select id from t_user where 1 = 1 order by @{sort}");
        named.bind(args![sort = "id desc"]);
        let compiled = named
            .compile(Dialect::MySql)
            .map_err(|error| error.to_string())?;
        ensure_eq(
            compiled.sql,
            "select id from t_user where 1 = 1 order by id desc".to_string(),
        )?;
        ensure_eq(compiled.values, Vec::new())?;

        let mut anonymous = Fragment::new("select id from t_user where id = {} order by @{}");
        anonymous.bind(args![7, "id desc"]);
        let compiled = anonymous
            .compile(Dialect::MySql)
            .map_err(|error| error.to_string())?;
        ensure_eq(
            compiled.sql,
            "select id from t_user where id = ? order by id desc".to_string(),
        )?;
        ensure_eq(compiled.values, vec![Value::Int(7)])?;

        // Anonymous placeholders pick the next positional slot not already
        // claimed by an explicit index, so mixed raw/positional usage works.
        let mut mixed = Fragment::new("select id from t_user order by @{0} limit {} offset {}");
        mixed.bind(args!["id desc", 20, 0]);
        let compiled = mixed
            .compile(Dialect::MySql)
            .map_err(|error| error.to_string())?;
        ensure_eq(
            compiled.sql,
            "select id from t_user order by id desc limit ? offset ?".to_string(),
        )?;
        ensure_eq(compiled.values, vec![Value::Int(20), Value::Int(0)])?;
        Ok(())
    }

    #[test]
    fn supports_brace_escapes() -> Result<(), String> {
        let mut query =
            Fragment::new("select {{}} as braces, @{{name}} as literal from t where id = {id}");
        query.bind(args![id = 7]);
        let compiled = query
            .compile(Dialect::MySql)
            .map_err(|error| error.to_string())?;
        ensure_eq(
            compiled.sql,
            "select {} as braces, @{name} as literal from t where id = ?".to_string(),
        )?;
        ensure_eq(compiled.values, vec![Value::Int(7)])?;
        Ok(())
    }

    #[test]
    fn keeps_non_placeholder_braces_and_question_marks() -> Result<(), String> {
        let query = Fragment::new("select {a b}, {fn now()}, {not closed from t where x = ?");
        let compiled = query
            .compile(Dialect::MySql)
            .map_err(|error| error.to_string())?;
        ensure_eq(
            compiled.sql,
            "select {a b}, {fn now()}, {not closed from t where x = ?".to_string(),
        )?;
        ensure_eq(compiled.values, Vec::new())?;
        Ok(())
    }

    #[test]
    fn ignores_placeholders_in_quoted_text_and_comments() -> Result<(), String> {
        let mut query = Fragment::new(
            "select '{missing}' as a, \"{missing}\" as b, /* {comment} @{raw} */ now()::date \
             from t where id = {id} and note = 'it''s {other}' -- {line}",
        );
        query.bind(args![id = 7]);
        let compiled = query
            .compile(Dialect::Postgres)
            .map_err(|error| error.to_string())?;
        ensure_eq(
            compiled.sql,
            "select '{missing}' as a, \"{missing}\" as b, /* {comment} @{raw} */ now()::date \
             from t where id = $1 and note = 'it''s {other}' -- {line}"
                .to_string(),
        )?;
        ensure_eq(compiled.values, vec![Value::Int(7)])?;
        Ok(())
    }

    #[test]
    fn honors_mysql_quotes_and_comments() -> Result<(), String> {
        let mut query = Fragment::new(
            "select 'it\\'s {missing}', \"text {missing}\", `col {missing}` from t \
             where id = {id} # {comment} @{raw}\n",
        );
        query.bind(args![id = 1]);
        let compiled = query
            .compile(Dialect::MySql)
            .map_err(|error| error.to_string())?;
        ensure_eq(
            compiled.sql,
            "select 'it\\'s {missing}', \"text {missing}\", `col {missing}` from t \
             where id = ? # {comment} @{raw}\n"
                .to_string(),
        )?;
        ensure_eq(compiled.values, vec![Value::Int(1)])?;
        Ok(())
    }

    #[test]
    fn reports_missing_and_unused_params() -> Result<(), String> {
        let query = Fragment::new("select id from news where id = {id}");
        if !matches!(
            query.compile(Dialect::MySql),
            Err(CompileError::MissingParam { ref name }) if name == "id"
        ) {
            return Err("expected MissingParam for id".to_string());
        }

        let mut query = Fragment::new("select id from news where id = {id}");
        query.bind(args![id = 1, unused = 2]);
        if !matches!(
            query.compile(Dialect::MySql),
            Err(CompileError::UnusedParam { ref name }) if name == "unused"
        ) {
            return Err("expected UnusedParam for unused".to_string());
        }

        let query = Fragment::new("select {0}, {1}");
        if !matches!(
            query.compile(Dialect::MySql),
            Err(CompileError::MissingArg { index: 0 })
        ) {
            return Err("expected MissingArg 0".to_string());
        }

        let mut query = Fragment::new("select {}");
        query.bind(args![1, 2]);
        if !matches!(
            query.compile(Dialect::MySql),
            Err(CompileError::UnusedArg { index: 1 })
        ) {
            return Err("expected UnusedArg 1".to_string());
        }

        let mut query = Fragment::new("select {}, {}");
        query.bind(args![1]);
        if !matches!(
            query.compile(Dialect::MySql),
            Err(CompileError::MissingArg { index: 1 })
        ) {
            return Err("expected MissingArg 1".to_string());
        }

        let mut query = Fragment::new("select id from news order by @{sort}");
        query.bind(args![sort = "id desc", extra = 1]);
        if !matches!(
            query.compile(Dialect::MySql),
            Err(CompileError::UnusedParam { ref name }) if name == "extra"
        ) {
            return Err("expected UnusedParam for extra".to_string());
        }
        Ok(())
    }

    #[test]
    fn reports_raw_and_conflicting_usage() -> Result<(), String> {
        let mut query = Fragment::new("select id from news order by @{0}");
        query.bind(args![10]);
        if !matches!(
            query.compile(Dialect::MySql),
            Err(CompileError::RawNotText {
                target: PlaceholderKey::Position(0),
                actual: "int"
            })
        ) {
            return Err("expected RawNotText for positional int".to_string());
        }

        let mut query = Fragment::new("select id from news order by @{sort}");
        query.bind(args![sort = 1]);
        if !matches!(
            query.compile(Dialect::MySql),
            Err(CompileError::RawNotText {
                target: PlaceholderKey::Named(ref name),
                actual: "int"
            }) if name == "sort"
        ) {
            return Err("expected RawNotText for named int".to_string());
        }

        let mut query = Fragment::new("select {id}, @{id}");
        query.bind(args![id = "id"]);
        if !matches!(
            query.compile(Dialect::MySql),
            Err(CompileError::ConflictingUse {
                target: PlaceholderKey::Named(ref name)
            }) if name == "id"
        ) {
            return Err("expected ConflictingUse for named id".to_string());
        }

        let mut query = Fragment::new("select {0}, @{0}");
        query.bind(args!["id"]);
        if !matches!(
            query.compile(Dialect::MySql),
            Err(CompileError::ConflictingUse {
                target: PlaceholderKey::Position(0)
            })
        ) {
            return Err("expected ConflictingUse for position 0".to_string());
        }
        Ok(())
    }

    #[test]
    fn rejects_mixing_anonymous_and_indexed_placeholders() -> Result<(), String> {
        let mut query = Fragment::new("select {}, {0}");
        query.bind(args![1, 2]);
        if !matches!(
            query.compile(Dialect::MySql),
            Err(CompileError::MixedPlaceholders { raw: false })
        ) {
            return Err("expected MixedPlaceholders for bound placeholders".to_string());
        }

        let mut query = Fragment::new("select @{0}, @{}");
        query.bind(args!["a", "b"]);
        if !matches!(
            query.compile(Dialect::MySql),
            Err(CompileError::MixedPlaceholders { raw: true })
        ) {
            return Err("expected MixedPlaceholders for raw placeholders".to_string());
        }
        Ok(())
    }

    #[test]
    fn pushes_spacing_appends_fragments_and_shares_filters() -> Result<(), String> {
        let mut query = Fragment::new("select id from news where 1 = 1");
        query.push_sql("and is_publish = 1");
        query.push_sql(" order by id");
        query.push_sql(" desc");
        ensure_eq(
            query.sql(),
            "select id from news where 1 = 1 and is_publish = 1 order by id desc".to_string(),
        )?;

        let mut filter = Fragment::new("from news where 1 = 1");
        filter.push("and is_publish = {is_publish}", args![is_publish = true]);
        let mut list = Fragment::new("select id, title");
        list.append(&filter);
        list.push("limit {limit}", args![limit = 20]);
        let compiled = list
            .compile(Dialect::MySql)
            .map_err(|error| error.to_string())?;
        ensure_eq(
            compiled.sql,
            "select id, title from news where 1 = 1 and is_publish = ? limit ?".to_string(),
        )?;
        ensure_eq(compiled.values, vec![Value::Bool(true), Value::Int(20)])?;

        let mut count = Fragment::new("select count(*)");
        count.append(&filter);
        let compiled = count
            .compile(Dialect::MySql)
            .map_err(|error| error.to_string())?;
        ensure_eq(
            compiled.sql,
            "select count(*) from news where 1 = 1 and is_publish = ?".to_string(),
        )?;
        ensure_eq(compiled.values, vec![Value::Bool(true)])?;

        // SQL may be appended first and its named binding supplied afterwards.
        let mut open = Fragment::new("from news where role_washer = {role_washer}");
        let mut page = Fragment::new("select id");
        page.append(&open);
        page.bind(args![role_washer = 1]);
        open.bind(args![role_washer = 1]);
        let compiled = page
            .compile(Dialect::MySql)
            .map_err(|error| error.to_string())?;
        ensure_eq(
            compiled.sql,
            "select id from news where role_washer = ?".to_string(),
        )?;
        ensure_eq(compiled.values, vec![Value::Int(1)])?;
        Ok(())
    }

    #[test]
    fn expands_fields_into_named_placeholders() -> Result<(), Box<dyn std::error::Error>> {
        #[derive(serde::Serialize)]
        struct Filter {
            role_washer: i64,
        }

        let filter = Filter { role_washer: 1 };
        let mut query = Fragment::new(
            "select id from t_user where role_washer = {role_washer} order by @{} limit {}",
        );
        query.bind(args![fields!(filter)?, "id desc", 10]);
        let compiled = query
            .compile(Dialect::MySql)
            .map_err(|error| error.to_string())?;
        ensure_eq(
            compiled.sql,
            "select id from t_user where role_washer = ? order by id desc limit ?".to_string(),
        )?;
        ensure_eq(compiled.values, vec![Value::Int(1), Value::Int(10)])?;
        Ok(())
    }

    #[test]
    fn compiles_sql_without_params() -> Result<(), String> {
        let query = Fragment::new("select 1");
        let compiled = query
            .compile(Dialect::MySql)
            .map_err(|error| error.to_string())?;
        ensure_eq(compiled.sql, "select 1".to_string())?;
        ensure_eq(compiled.values, Vec::new())?;
        ensure_eq(query.is_empty(), false)?;
        ensure_eq(Fragment::default().is_empty(), true)?;
        Ok(())
    }

    #[test]
    fn later_binding_replaces_earlier_named_value() -> Result<(), String> {
        let mut query = Fragment::new("select {id}, {id}");
        query.bind(args![id = 1]);
        query.bind(args![id = 2]);
        let compiled = query
            .compile(Dialect::MySql)
            .map_err(|error| error.to_string())?;
        ensure_eq(compiled.sql, "select ?, ?".to_string())?;
        ensure_eq(compiled.values, vec![Value::Int(2), Value::Int(2)])?;
        Ok(())
    }
}

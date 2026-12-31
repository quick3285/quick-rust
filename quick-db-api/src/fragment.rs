use crate::database::Database;
use crate::dialect::Dialect;
use crate::error::Error;
use crate::params::Params;
use crate::value::Value;

/// A SQL fragment paired with its named parameters.
///
/// Push SQL and parameters together with [`Fragment::push`]; placeholders are
/// written as `:name` and resolved when the fragment is compiled.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Fragment {
    sql: String,
    params: Params,
}

/// SQL text and positional values ready for a database driver.
#[derive(Debug, Clone, PartialEq)]
pub struct CompiledQuery {
    /// SQL text with placeholders in the dialect's syntax.
    pub sql: String,
    /// Values in placeholder order.
    pub values: Vec<Value>,
}

impl Fragment {
    /// Creates a fragment from raw SQL text.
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

    /// Appends SQL text and binds its named parameters.
    pub fn push(&mut self, sql: impl AsRef<str>, params: impl Into<Params>) -> &mut Self {
        self.push_sql(sql);
        self.bind(params);
        self
    }

    /// Binds named parameters used by placeholders in the existing SQL text.
    ///
    /// Binding the same name again replaces the previous value.
    pub fn bind(&mut self, params: impl Into<Params>) -> &mut Self {
        self.params.merge(params.into());
        self
    }

    /// Appends another fragment's SQL text and parameters.
    pub fn append(&mut self, fragment: &Fragment) -> &mut Self {
        self.push_sql(fragment.sql());
        self.bind(fragment.params().clone())
    }

    /// Returns the SQL text as written, with `:name` placeholders.
    pub fn sql(&self) -> &str {
        &self.sql
    }

    /// Returns the bound parameters.
    pub fn params(&self) -> &Params {
        &self.params
    }

    /// Returns whether the fragment has neither SQL text nor parameters.
    pub fn is_empty(&self) -> bool {
        self.sql.is_empty() && self.params.is_empty()
    }

    /// Compiles the fragment for `dialect`, replacing `:name` placeholders with
    /// positional placeholders and ordering values by placeholder occurrence.
    pub fn compile(&self, dialect: Dialect) -> Result<CompiledQuery, Error> {
        compile(self, dialect)
    }

    /// Compiles the fragment using the dialect of `D`.
    pub fn compile_for<D: Database>(&self) -> Result<CompiledQuery, Error> {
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

fn compile(fragment: &Fragment, dialect: Dialect) -> Result<CompiledQuery, Error> {
    let input = fragment.sql();
    let entries = fragment.params().entries();
    let mut used = vec![false; entries.len()];
    let mut sql = String::with_capacity(input.len());
    let mut values = Vec::new();
    let bytes = input.as_bytes();
    let mut index = 0usize;

    while index < bytes.len() {
        let byte = bytes[index];
        match byte {
            b'\'' => copy_quoted(
                input,
                &mut index,
                &mut sql,
                b'\'',
                dialect == Dialect::MySql,
            ),
            b'"' => copy_quoted(input, &mut index, &mut sql, b'"', dialect == Dialect::MySql),
            b'`' => copy_quoted(input, &mut index, &mut sql, b'`', false),
            b'-' if is_line_comment(input, index, dialect) => {
                copy_line_comment(input, &mut index, &mut sql);
            }
            b'#' if dialect == Dialect::MySql => {
                copy_line_comment(input, &mut index, &mut sql);
            }
            b'/' if input[index..].starts_with("/*") => {
                copy_block_comment(input, &mut index, &mut sql);
            }
            b':' => {
                if bytes.get(index + 1) == Some(&b':') {
                    sql.push_str("::");
                    index += 2;
                    continue;
                }
                let Some((name, length)) = read_identifier(&input[index + 1..]) else {
                    sql.push(':');
                    index += 1;
                    continue;
                };
                let Some(position) = entries.iter().position(|(existing, _)| existing == name)
                else {
                    return Err(Error::MissingParam {
                        name: name.to_string(),
                    });
                };
                used[position] = true;
                values.push(entries[position].1.clone());
                sql.push_str(&dialect.placeholder(values.len()));
                index += 1 + length;
            }
            _ => {
                let Some(character) = input[index..].chars().next() else {
                    break;
                };
                sql.push(character);
                index += character.len_utf8();
            }
        }
    }

    for (position, (name, _)) in entries.iter().enumerate() {
        if !used[position] {
            return Err(Error::UnusedParam { name: name.clone() });
        }
    }

    Ok(CompiledQuery { sql, values })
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

fn read_identifier(input: &str) -> Option<(&str, usize)> {
    let mut end = 0usize;
    for (offset, character) in input.char_indices() {
        let valid = if offset == 0 {
            character.is_alphabetic() || character == '_'
        } else {
            character.is_alphanumeric() || character == '_'
        };
        if !valid {
            break;
        }
        end = offset + character.len_utf8();
    }
    if end == 0 {
        None
    } else {
        Some((&input[..end], end))
    }
}

#[cfg(test)]
mod test {
    use super::*;
    use crate::params;
    use crate::test_support::ensure_eq;

    struct MySqlDatabase;

    impl Database for MySqlDatabase {
        const NAME: &'static str = "mysql";
        const DIALECT: Dialect = Dialect::MySql;
    }

    #[test]
    fn compiles_named_params_per_dialect() -> Result<(), String> {
        let mut query = Fragment::from("select id, title from news where 1 = 1");
        query.push("and is_publish = :is_publish", params! { is_publish: true });
        query.push("and author = :author", params! { author: "alice" });

        let mysql = query
            .compile(Dialect::MySql)
            .map_err(|error| error.to_string())?;
        ensure_eq(
            mysql.sql.clone(),
            "select id, title from news where 1 = 1 and is_publish = ? and author = ?".to_string(),
        )?;
        ensure_eq(
            mysql.values.clone(),
            vec![Value::Bool(true), Value::Text("alice".to_string())],
        )?;

        let postgres = query
            .compile(Dialect::Postgres)
            .map_err(|error| error.to_string())?;
        ensure_eq(
            postgres.sql,
            "select id, title from news where 1 = 1 and is_publish = $1 and author = $2"
                .to_string(),
        )?;
        ensure_eq(
            postgres.values,
            vec![Value::Bool(true), Value::Text("alice".to_string())],
        )?;

        let compiled_for = query
            .compile_for::<MySqlDatabase>()
            .map_err(|error| error.to_string())?;
        ensure_eq(compiled_for, mysql)?;
        Ok(())
    }

    #[test]
    fn repeats_placeholder_values_in_occurrence_order() -> Result<(), String> {
        let mut query = Fragment::new("select :id as a, :id as b, :name as c");
        query.bind(params! { id: 5, name: "news" });
        let compiled = query
            .compile(Dialect::Postgres)
            .map_err(|error| error.to_string())?;
        ensure_eq(compiled.sql, "select $1 as a, $2 as b, $3 as c".to_string())?;
        ensure_eq(
            compiled.values,
            vec![
                Value::Int(5),
                Value::Int(5),
                Value::Text("news".to_string()),
            ],
        )?;
        Ok(())
    }

    #[test]
    fn ignores_placeholders_in_quoted_text_and_comments() -> Result<(), String> {
        let mut query = Fragment::new(
            "select ':missing' as a, \"col:missing\" as b, /* :comment */ now()::date \
             from t where id = :id and note = 'it''s :other' -- :line",
        );
        query.bind(params! { id: 7 });
        let compiled = query
            .compile(Dialect::Postgres)
            .map_err(|error| error.to_string())?;
        ensure_eq(
            compiled.sql,
            "select ':missing' as a, \"col:missing\" as b, /* :comment */ now()::date \
             from t where id = $1 and note = 'it''s :other' -- :line"
                .to_string(),
        )?;
        ensure_eq(compiled.values, vec![Value::Int(7)])?;
        Ok(())
    }

    #[test]
    fn honors_mysql_quotes_and_comments() -> Result<(), String> {
        let mut query = Fragment::new(
            "select 'it\\'s :missing', \"text:missing\", `col:missing` from t \
             where id = :id # :comment\n",
        );
        query.bind(params! { id: 1 });
        let compiled = query
            .compile(Dialect::MySql)
            .map_err(|error| error.to_string())?;
        ensure_eq(
            compiled.sql,
            "select 'it\\'s :missing', \"text:missing\", `col:missing` from t \
             where id = ? # :comment\n"
                .to_string(),
        )?;
        ensure_eq(compiled.values, vec![Value::Int(1)])?;
        Ok(())
    }

    #[test]
    fn leaves_non_placeholder_colons_untouched() -> Result<(), String> {
        let mut query = Fragment::new("select 1:2 as a, :_hidden as b from t where x = :x");
        query.bind(params! { _hidden: "h", x: 1 });
        let compiled = query
            .compile(Dialect::MySql)
            .map_err(|error| error.to_string())?;
        ensure_eq(
            compiled.sql,
            "select 1:2 as a, ? as b from t where x = ?".to_string(),
        )?;
        ensure_eq(
            compiled.values,
            vec![Value::Text("h".to_string()), Value::Int(1)],
        )?;
        Ok(())
    }

    #[test]
    fn reports_missing_and_unused_params() -> Result<(), String> {
        let mut query = Fragment::new("select id from news where id = :id");
        query.bind(params! { other: 1 });
        if !matches!(
            query.compile(Dialect::MySql),
            Err(Error::MissingParam { ref name }) if name == "id"
        ) {
            return Err("expected MissingParam for id".to_string());
        }

        let mut query = Fragment::new("select id from news where id = :id");
        query.bind(params! { id: 1, unused: 2 });
        if !matches!(
            query.compile(Dialect::MySql),
            Err(Error::UnusedParam { ref name }) if name == "unused"
        ) {
            return Err("expected UnusedParam for unused".to_string());
        }
        Ok(())
    }

    #[test]
    fn pushes_spacing_and_appends_fragments() -> Result<(), String> {
        let mut query = Fragment::new("select id from news where 1 = 1");
        query.push_sql("and is_publish = 1");
        query.push_sql(" order by id");
        query.push_sql(" desc");
        ensure_eq(
            query.sql(),
            "select id from news where 1 = 1 and is_publish = 1 order by id desc".to_string(),
        )?;

        let mut filter = Fragment::new("from news where 1 = 1");
        filter.push("and is_publish = :is_publish", params! { is_publish: true });
        let mut list = Fragment::new("select id, title");
        list.append(&filter);
        list.push("limit :limit", params! { limit: 20 });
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
    fn later_binding_replaces_earlier_value() -> Result<(), String> {
        let mut query = Fragment::new("select :id, :id");
        query.bind(params! { id: 1 });
        query.bind(params! { id: 2 });
        let compiled = query
            .compile(Dialect::MySql)
            .map_err(|error| error.to_string())?;
        ensure_eq(compiled.sql, "select ?, ?".to_string())?;
        ensure_eq(compiled.values, vec![Value::Int(2), Value::Int(2)])?;
        Ok(())
    }
}

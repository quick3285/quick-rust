/// SQL dialect used when compiling a [`Fragment`](crate::Fragment).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Dialect {
    /// MySQL: `?` placeholders and backtick-quoted identifiers.
    MySql,
    /// PostgreSQL: `$1`-style placeholders and double-quoted identifiers.
    Postgres,
}

impl Dialect {
    /// Placeholder text for the value at the given one-based position.
    pub fn placeholder(self, index: usize) -> String {
        match self {
            Self::MySql => "?".to_string(),
            Self::Postgres => format!("${index}"),
        }
    }

    /// Quotes a possibly qualified identifier such as `schema.table` or `table.column`.
    ///
    /// Segments are split on `.` and quoted individually; `*` segments stay
    /// unquoted so `table.*` remains valid. Quote characters inside a segment
    /// are doubled.
    pub fn quote_identifier(self, identifier: &str) -> String {
        let (quote_open, quote_close) = match self {
            Self::MySql => ('`', '`'),
            Self::Postgres => ('"', '"'),
        };
        let mut output = String::with_capacity(identifier.len() + 4);
        for (position, segment) in identifier.split('.').enumerate() {
            if position > 0 {
                output.push('.');
            }
            if segment == "*" {
                output.push('*');
                continue;
            }
            output.push(quote_open);
            for character in segment.chars() {
                if character == quote_close {
                    output.push(quote_close);
                }
                output.push(character);
            }
            output.push(quote_close);
        }
        output
    }
}

#[cfg(test)]
mod test {
    use super::*;
    use crate::test_support::ensure_eq;

    #[test]
    fn formats_placeholders_per_dialect() -> Result<(), String> {
        ensure_eq(Dialect::MySql.placeholder(1), "?".to_string())?;
        ensure_eq(Dialect::MySql.placeholder(3), "?".to_string())?;
        ensure_eq(Dialect::Postgres.placeholder(1), "$1".to_string())?;
        ensure_eq(Dialect::Postgres.placeholder(3), "$3".to_string())?;
        Ok(())
    }

    #[test]
    fn quotes_identifiers_per_dialect() -> Result<(), String> {
        ensure_eq(
            Dialect::MySql.quote_identifier("news.title"),
            "`news`.`title`".to_string(),
        )?;
        ensure_eq(
            Dialect::Postgres.quote_identifier("public.news"),
            "\"public\".\"news\"".to_string(),
        )?;
        ensure_eq(
            Dialect::MySql.quote_identifier("odd`name"),
            "`odd``name`".to_string(),
        )?;
        ensure_eq(
            Dialect::Postgres.quote_identifier("odd\"name"),
            "\"odd\"\"name\"".to_string(),
        )?;
        ensure_eq(
            Dialect::MySql.quote_identifier("news.*"),
            "`news`.*".to_string(),
        )?;
        Ok(())
    }
}

//! Parsing of `--env:` command-line arguments.

use std::path::PathBuf;

use crate::error::EnvError;

/// Values collected from `--env:` arguments.
pub(crate) struct Cli {
    pub(crate) path: Option<PathBuf>,
    pub(crate) vars: Vec<(String, String)>,
}

/// Scans arguments for `--env:<key>=<value>` and `--env:path=<dir>`; other arguments are ignored.
pub(crate) fn parse<I>(args: I) -> Result<Cli, EnvError>
where
    I: IntoIterator<Item = String>,
{
    let mut cli = Cli {
        path: None,
        vars: Vec::new(),
    };
    for argument in args {
        let Some(rest) = argument.strip_prefix("--env:") else {
            continue;
        };
        let Some((key, value)) = rest.split_once('=') else {
            return Err(EnvError::InvalidArgument { argument });
        };
        if key.is_empty() {
            return Err(EnvError::InvalidArgument { argument });
        }
        if key == "path" {
            if value.is_empty() {
                return Err(EnvError::InvalidArgument { argument });
            }
            cli.path = Some(PathBuf::from(value));
        } else {
            cli.vars.push((key.to_string(), value.to_string()));
        }
    }
    Ok(cli)
}

#[cfg(test)]
mod test {
    use super::*;
    use crate::test_support::{ensure_eq, ok};

    fn args(items: &[&str]) -> Vec<String> {
        items.iter().map(|item| item.to_string()).collect()
    }

    #[test]
    fn parses_env_arguments_and_ignores_others() -> Result<(), String> {
        let parsed = ok(parse(args(&[
            "--verbose",
            "--env:name=prod",
            "--env:files=a.toml,b.toml",
            "--env:path=.",
            "positional",
        ])))?;
        ensure_eq(parsed.path, Some(PathBuf::from(".")))?;
        ensure_eq(
            parsed.vars,
            vec![
                ("name".to_string(), "prod".to_string()),
                ("files".to_string(), "a.toml,b.toml".to_string()),
            ],
        )?;
        Ok(())
    }

    #[test]
    fn splits_only_at_the_first_equals_sign() -> Result<(), String> {
        let parsed = ok(parse(args(&["--env:url=a=b"])))?;
        ensure_eq(parsed.vars, vec![("url".to_string(), "a=b".to_string())])?;
        Ok(())
    }

    #[test]
    fn reports_malformed_arguments() -> Result<(), String> {
        if !matches!(
            parse(args(&["--env:name"])),
            Err(EnvError::InvalidArgument { .. })
        ) {
            return Err("expected InvalidArgument without '='".to_string());
        }
        if !matches!(
            parse(args(&["--env:=value"])),
            Err(EnvError::InvalidArgument { .. })
        ) {
            return Err("expected InvalidArgument for empty key".to_string());
        }
        if !matches!(
            parse(args(&["--env:path="])),
            Err(EnvError::InvalidArgument { .. })
        ) {
            return Err("expected InvalidArgument for empty path".to_string());
        }
        Ok(())
    }
}

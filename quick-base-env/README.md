# quick-base-env

Environment configuration loader for server-side binaries. Configuration is written in TOML, merged from a main `env.toml` and any files it imports, and resolved from `${...}` placeholders that read configuration variables and process environment variables. Command-line options can inject or override `[env]` variables.

Copy-ready template: [`env.template.toml`](env.template.toml) — every `[env]` feature with commented example values; copy it to your application as `env.toml` and edit.

## How it works

By default `Environment::load()` reads `env.toml` from the directory of the current executable and scans process arguments for `--env:<key>=<value>`. `--env:path=<dir>` selects another directory containing `env.toml`.

```toml
# env.toml
[env]
name  = "dev"
files = ["common.toml", "${env.name}.toml"]
host  = "${HOST:localhost}"

[server]
host = "${env.host}"
port = 8080
```

```toml
# common.toml
[log]
level = "info"
```

```toml
# dev.toml
[log]
level = "debug"
```

- `[env]` holds variables: `name` is the environment name, `files` lists TOML files to merge (relative to the configuration directory or absolute), and any other keys are custom variables.
- Placeholders: `${NAME}` reads a process environment variable, `${env.KEY}` reads an `[env]` variable, `${KEY:default}` provides a fallback (defaults may contain colons and nested placeholders), `${${name}:default}` nests variable names, and `$${` escapes a literal `${`. Substituted values are not rescanned.
- Files listed in `files` are merged in order; later files override earlier fields, tables merge field by field, and arrays are replaced wholesale (`files` lists merge and deduplicate). Nested files must not declare `files`.
- `--env:<key>=<value>` variables are applied as overrides after files are merged (last scalar wins; array keys accumulate by repeated options or comma-separated values) and participate in placeholder substitution.
- CLI values for non-string fields declared in TOML are parsed into the declared type; a parse failure returns `TypeMismatch`.

## Usage

```toml
[dependencies]
quick-base-env = { path = "quick-base-env" }
```

### Global access

Install the configuration once at the start of `main` with `init()`, then read it anywhere through `global()`, which returns `&'static Environment` directly:

```rust
fn main() -> Result<(), quick_base_env::EnvError> {
    quick_base_env::init()?; // load env.toml and install the global configuration
    let env = quick_base_env::global();
    println!("{}", env.get_string("server.host")?);
    Ok(())
}
```

`init()` loads with the default sources (executable directory, process arguments) and is idempotent: calling it again returns the installed configuration without reloading. A failed load is not cached. `init_with(environment)` installs an already loaded configuration and returns `EnvError::GlobalAlreadyInitialized` if the slot is already taken. Calling `global()` before any configuration is installed panics with a hint to call `quick_base_env::init()`; the singleton is process-wide, so tests and multi-configuration code should use explicit loading instead.

### Explicit loading

```rust
use quick_base_env::Environment;

fn main() -> Result<(), quick_base_env::EnvError> {
    let env = Environment::load()?;
    let host = env.get_string("server.host")?;
    let port = env.get_i64("server.port")?;
    let level = env.get_string("log.level")?;
    println!("{host}:{port} level={level} name={:?}", env.name());
    Ok(())
}
```

Run with overrides:

```bash
./app --env:path=/etc/app --env:name=prod --env:host=10.0.0.5
```

For tests or custom CLI handling, inject all inputs explicitly:

```rust
let env = quick_base_env::Environment::builder()
    .path("tests/fixtures")
    .args(["--env:name=prod", "--env:files=common.toml,prod.toml"])
    .os_env([("HOST", "10.0.0.5")])
    .load()?;
```

## Errors

`EnvError` covers I/O, missing files, TOML syntax, invalid `[env]`/`files`, nested `files`, invalid arguments, missing keys, type mismatches, and placeholder errors (unterminated, unknown, cycle, non-scalar reference, excessive nesting). It implements `Display` and `std::error::Error`.

## API

Full configuration model and API tables: [index.md](index.md)

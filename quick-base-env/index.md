# Module Index

Crate: `quick-base-env`  
Role: environment configuration loader for server-side binaries; reads `env.toml` (TOML), resolves `${...}` placeholders, merges imported files, and applies `--env:` command-line overrides.  
Dependencies: `toml` 1.2 (`toml::Table`, `toml::Value`).

## Source layout

| File | Responsibility |
| --- | --- |
| `src/lib.rs` | Crate entry, module declarations, root re-exports |
| `src/global.rs` | Process-wide singleton: `global`, `init`, `init_with` |
| `src/environment.rs` | `Environment` type and typed accessors |
| `src/loader.rs` | `EnvironmentBuilder`, file discovery, merging, CLI variable application, type coercion |
| `src/cli.rs` | `--env:<key>=<value>` and `--env:path=<dir>` argument parsing |
| `src/placeholder.rs` | `${...}` substitution engine (nesting, defaults, cycles, context variables) |
| `src/error.rs` | `EnvError` definition |
| `src/test_support.rs` | Test helpers only (`cfg(test)`) |

## Configuration model

- Main file: `env.toml` in the executable directory, or the directory given by `--env:path=<dir>` (or [`EnvironmentBuilder::path`]).
- `[env]` table holds variables: `name` (environment name) and `files` (array of imported TOML files, relative to the config directory or absolute). Imported files must not declare `files`.
- `--env:<key>=<value>` injects `[env]` variables (highest priority; last scalar wins, array keys accumulate by repeat or comma split). `--env:path=<dir>` selects the config directory. Other arguments are ignored.
- Load order: main file → imported files in listed order (deduplicated by canonical path) → CLI variables. Later files override earlier fields; tables merge field by field; arrays are replaced wholesale (`files` lists merge and deduplicate).
- Placeholders are substituted once after merging: `${NAME}` reads the process environment, `${env.KEY}` reads an `[env]` variable, `${KEY:default}` falls back to `default` (may contain colons and nested placeholders), nested names such as `${${which}:111}` are supported, `$${` escapes a literal `${`. Substituted values are not rescanned.
- CLI values override declared non-string slots with parsing to the TOML type (`integer`, `float`, `boolean`); parse failures return `TypeMismatch`.
- Configuration template: [`env.template.toml`](env.template.toml) at the crate root covers `[env]`, placeholder forms, and `--env:` overrides with commented demo values. It is reference only and never loaded at runtime; copy it into an application as `env.toml`.

## Public API

### global

| Item | Purpose |
| --- | --- |
| `init() -> Result<&'static Environment, EnvError>` | Load with default sources and install the process-wide configuration; call once at the start of `main`. Idempotent; failed loads are not cached |
| `global() -> &'static Environment` | Return the installed process-wide configuration without `Result`; panics when `init()`/`init_with()` has not been called |
| `init_with(Environment) -> Result<&'static Environment, EnvError>` | Install an already loaded configuration; returns `GlobalAlreadyInitialized` when a configuration is already installed |

### environment

| Item | Purpose |
| --- | --- |
| `Environment::load() -> Result<Environment, EnvError>` | Load `env.toml` from the executable directory using process arguments |
| `Environment::builder() -> EnvironmentBuilder` | Configure explicit path, arguments, and process environment |
| `Environment::directory() -> &Path` | Canonical directory containing the main `env.toml`, after `--env:path` resolution |
| `Environment::name() -> Option<&str>` | Environment name from `[env].name` |
| `Environment::get(path) -> Option<&Value>` | Raw value at a dotted key path such as `server.port` |
| `Environment::get_required(path) -> Result<&Value, EnvError>` | Raw value; `KeyNotFound` when absent |
| `Environment::get_string(path) -> Result<&str, EnvError>` | String value; `TypeMismatch` otherwise |
| `Environment::get_i64(path) -> Result<i64, EnvError>` | Integer value; parses decimal strings |
| `Environment::get_f64(path) -> Result<f64, EnvError>` | Float value; accepts integers and numeric strings |
| `Environment::get_bool(path) -> Result<bool, EnvError>` | Boolean value; parses `true`/`false` strings |

### builder

| Method | Purpose |
| --- | --- |
| `EnvironmentBuilder::new()` / `Default` | Default sources: executable directory, process args, process environment |
| `.path(dir)` | Directory containing `env.toml` |
| `.args(iter)` | Arguments scanned for `--env:` options |
| `.os_env(iter)` | Replace process environment snapshot used by `${NAME}` |
| `.load()` | Run the load pipeline |

### error

`EnvError` variants: `Io { path, message }`, `FileNotFound { path }`, `Toml { path, message }`, `ExecutablePath(String)`, `InvalidSection { file }`, `InvalidFiles { file }`, `NestedFiles { file }`, `InvalidArgument { argument }`, `KeyNotFound { key }`, `TypeMismatch { key, expected }`, `UnterminatedPlaceholder`, `UnknownPlaceholder { name }`, `PlaceholderCycle { chain }`, `PlaceholderNotScalar { name }`, `PlaceholderTooDeep`, `GlobalAlreadyInitialized`; implements `Display` and `std::error::Error`.

# Module Index

Crate: `quick-base-env`  
Role: environment configuration loader for server-side binaries; reads `env.toml` (TOML), resolves `${...}` placeholders, merges imported files, decrypts `@enc(...)` values, and applies `--env:` command-line overrides.  
Dependencies: `toml` 1.2 (`toml::Table`, `toml::Value`), `quick-base-module` (module trait and process-wide registry), `quick-util-encode` (Base64/hex decoding), `quick-util-encrypt` (AES/RSA decryption).

## Source layout

| File | Responsibility |
| --- | --- |
| `src/lib.rs` | Crate entry, module declarations, root re-exports |
| `src/module.rs` | `Env` struct, `EnvOptions`, `impl Module` + `impl ModuleWithOptions for Env`, and crate-level process-wide entry points `global`, `init`, `init_with_key`, `init_with` |
| `src/env.rs` | `impl Env`: typed accessors and explicit loading (`load`, `builder`) |
| `src/loader.rs` | `EnvBuilder`, file discovery, merging, CLI variable application, decryption invocation, type coercion |
| `src/cli.rs` | `--env:<key>=<value>` and `--env:path=<dir>` argument parsing |
| `src/placeholder.rs` | `${...}` substitution engine (nesting, defaults, cycles, context variables) |
| `src/crypto.rs` | `@enc(...)` value parsing/decryption, key resolution (`[env].keyFile`, `[env].key`, init fallback key), AES-256 / RSA key parsing |
| `src/error.rs` | `Error` definition |
| `src/test_support.rs` | Test helpers only (`cfg(test)`) |

## Configuration model

- Main file: `env.toml` in the executable directory, or the directory given by `--env:path=<dir>` (or [`EnvBuilder::path`]).
- `[env]` table holds variables: `name` (environment name) and `files` (array of imported TOML files, relative to the config directory or absolute). Imported files must not declare `files`.
- `--env:<key>=<value>` injects `[env]` variables (highest priority; last scalar wins, array keys accumulate by repeat or comma split). `--env:path=<dir>` selects the config directory. Other arguments are ignored.
- Load order: main file → imported files in listed order (deduplicated by canonical path) → CLI variables. Later files override earlier fields; tables merge field by field; arrays are replaced wholesale (`files` lists merge and deduplicate).
- Placeholders are substituted once after merging and decryption: `${NAME}` reads the process environment, `${env.KEY}` reads an `[env]` variable, `${KEY:default}` falls back to `default` (may contain colons and nested placeholders), nested names such as `${${which}:111}` are supported, `$${` escapes a literal `${`. Substituted values are not rescanned.
- Encrypted values: any whole string starting with `@enc` (surrounding whitespace ignored) is decrypted after merging/CLI overrides and before placeholder substitution, recursively in tables and arrays (`[env].files`, `[env].key`, `[env].keyFile` are skipped). Forms (whitespace around arguments ignored): `@enc(ciphertext)` = default scheme `aes-gcm` + default key; `@enc(ciphertext, type)` = explicit type `aes-gcm`/`aes-cbc`/`rsa` (RSA-OAEP-SHA256) + default key; `@enc(ciphertext, type:key)` = per-field key overriding the default key (empty type such as `@enc(ciphertext, :key)` uses the default scheme). Ciphertext is Base64 matching `enctool` output.
- Default key priority (highest first): per-field `@enc(ciphertext, type:key)` key > `[env].keyFile` (path relative to config directory or absolute) > `[env].key` (inline) > fallback key passed at initialization (`init_with_key(key)` / `Env::init_with_options(EnvOptions::new().key(key))` or `EnvBuilder::key(key)`; no fallback by default) > built-in short key `quickkey1234567` padded with spaces to 32 bytes. Configuration keys always take priority over the init key. AES keys accept a full 32-byte key as 64 hex chars or Base64 (key files may also hold 32 raw bytes), or short text of at most 32 bytes trimmed and padded at the end with ASCII spaces (`0x20`) to 32 bytes; both `aes-gcm` and `aes-cbc` share this rule. A full 32-byte key is recommended for real secrets; the 32-byte form stays compatible with standard AES-256 keys, while short keys serve as an obfuscation/convenience fallback. Keys over 32 bytes are rejected. `rsa` requires a PKCS#8/PKCS#1 private key PEM (short keys are not padded into RSA keys). Key configuration (including the init key) is read only when at least one `@enc` value exists.
- CLI values override declared non-string slots with parsing to the TOML type (`integer`, `float`, `boolean`); parse failures return `TypeMismatch`. Encrypted values are decrypted to strings before coercion, so a decrypted CLI override is coerced to the declared type as well.
- Configuration template: [`env.template.toml`](env.template.toml) at the crate root covers `[env]`, placeholder forms, and `--env:` overrides with commented demo values. It is reference only and never loaded at runtime; copy it into an application as `env.toml`.

## Public API

### global

| Item | Purpose |
| --- | --- |
| `impl quick_base_module::Module for Env` | `NAME = "env"`, `Error = Error`; `bootstrap()` loads with `EnvOptions::default()`; `Module::init` registers it in the process-wide module registry |
| `impl quick_base_module::ModuleWithOptions for Env` | `Options = EnvOptions`; `bootstrap_with(options)` loads with `options.key()` as fallback; `init_with_options(options)` registers idempotently |
| `EnvOptions` | Initialization options for `Env`: `new()` (no fallback key), `.key(key)` (fallback decryption key used only when `[env]` sets no `key`/`keyFile`) |
| `init() -> Result<&'static Env, InitError<Error>>` | Equivalent to `<Env as Module>::init()`: load with default sources (`EnvOptions::new()`) and register; call once at the start of `main`. Idempotent; failed loads are not registered |
| `init_with_key(key: &str) -> Result<&'static Env, InitError<Error>>` | Equivalent to `<Env as ModuleWithOptions>::init_with_options(EnvOptions::new().key(key))`: same as `init()` with a fallback decryption key; configuration keys take priority |
| `global() -> &'static Env` | Return the registered configuration without `Result`; panics when no configuration is registered (delegates to `Module::global`) |
| `init_with(Env) -> Result<&'static Env, InitError<Error>>` | Register an already loaded configuration; fails with `InitError::Registry(Error::AlreadyRegistered)` when the module name is already registered |

### environment

| Item | Purpose |
| --- | --- |
| `Env::load() -> Result<Env, Error>` | Load `env.toml` from the executable directory using process arguments (no init fallback key; use `builder().key(..)` to add one) |
| `Env::builder() -> EnvBuilder` | Configure explicit path, arguments, and process environment |
| `Env::directory() -> &Path` | Canonical directory containing the main `env.toml`, after `--env:path` resolution |
| `Env::name() -> Option<&str>` | Env name from `[env].name` |
| `Env::get(path) -> Option<&Value>` | Raw value at a dotted key path such as `server.port` |
| `Env::tables() -> impl Iterator<Item = (&str, &toml::Table)>` | Iterates top-level configuration tables by name (used by `quick-base-lang` to scan `[<module>].langFile` sections as well as nested `[lang.<module>].langFile` entries) |
| `Env::get_required(path) -> Result<&Value, Error>` | Raw value; `KeyNotFound` when absent |
| `Env::get_string(path) -> Result<&str, Error>` | String value; `TypeMismatch` otherwise |
| `Env::get_i64(path) -> Result<i64, Error>` | Integer value; parses decimal strings |
| `Env::get_f64(path) -> Result<f64, Error>` | Float value; accepts integers and numeric strings |
| `Env::get_bool(path) -> Result<bool, Error>` | Boolean value; parses `true`/`false` strings |

### builder

| Method | Purpose |
| --- | --- |
| `EnvBuilder::new()` / `Default` | Default sources: executable directory, process args, process environment |
| `.path(dir)` | Directory containing `env.toml` |
| `.args(iter)` | Arguments scanned for `--env:` options |
| `.os_env(iter)` | Replace process environment snapshot used by `${NAME}` lookups |
| `.key(key)` | Optional fallback decryption key text used only when the configuration sets no `[env].keyFile`/`[env].key`; same formats as `[env].key` |
| `.load()` | Run the load pipeline |

### error

`Error` variants: `Io { path, message }`, `FileNotFound { path }`, `Toml { path, message }`, `ExecutablePath(String)`, `InvalidSection { file }`, `InvalidFiles { file }`, `NestedFiles { file }`, `InvalidArgument { argument }`, `KeyNotFound { key }`, `TypeMismatch { key, expected }`, `UnterminatedPlaceholder`, `UnknownPlaceholder { name }`, `PlaceholderCycle { chain }`, `PlaceholderNotScalar { name }`, `PlaceholderTooDeep`, `InvalidKey { message }`, `InvalidEncryptedValue { key, message }`, `DecryptionFailed { key, message }`; implements `Display` and `std::error::Error`.

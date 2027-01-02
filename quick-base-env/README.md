# quick-base-env

Env configuration loader for server-side binaries. Configuration is written in TOML, merged from a main `env.toml` and any files it imports, resolved from `${...}` placeholders that read configuration variables and process environment variables, and decrypted where values are written as `@enc(...)`. Command-line options can inject or override `[env]` variables.

Copy-ready template: [`env.template.toml`](env.template.toml) — every `[env]` feature with commented example values; copy it to your application as `env.toml` and edit.

## How it works

By default `Env::load()` reads `env.toml` from the directory of the current executable and scans process arguments for `--env:<key>=<value>`. `--env:path=<dir>` selects another directory containing `env.toml`.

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

## Encrypted values

Write an encrypted value as `@enc(...)`; leading/trailing whitespace and whitespace around arguments is ignored. Accepted forms:

| Form | Meaning |
| --- | --- |
| `@enc(ciphertext)` | Default scheme `aes-gcm` and default key |
| `@enc(ciphertext, type)` | Explicit type (`aes-gcm`/`aes-cbc`/`rsa`) and default key |
| `@enc(ciphertext, type:key)` | Explicit type and per-field key |

An empty type (`@enc(ciphertext, :key)`) uses the default scheme `aes-gcm` with the per-field key.

Supported schemes:

| Scheme | Meaning |
| --- | --- |
| `aes-gcm` | AES-256-GCM (authenticated, recommended); ciphertext is `nonce \|\| ciphertext \|\| tag` |
| `aes-cbc` | AES-256-CBC with PKCS#7 padding (compatibility only); ciphertext is `iv \|\| ciphertext` |
| `rsa` | RSA-OAEP with SHA-256; plaintext size is limited by the key size |

The Base64 payload matches the output of [`enctool`](../../tool/enctool/README.md), e.g.:

```bash
# default type aes-gcm + built-in default key (omit -k when env.toml uses the built-in key)
enctool -e "s3cr3t"
# or with the key configured in env.toml
enctool -e "s3cr3t" -k <key>
enctool -e "s3cr3t" -f env.key      # same as [env].keyFile
# put the printed Base64 into @enc(...)
```

```toml
# env.toml
[env]
# Optional default key sources: keyFile takes priority over key.
# keyFile = "env.key"  # relative to the configuration directory
key = "quickkey1234567"  # short key: padded with spaces to 32 bytes
password = "@enc(<Base64 from enctool>, aes-gcm)"

[db]
dsn = "mysql://app:${env.password}@db.local/app"
```

Key rules:

- Default key resolution (highest first): `[env].keyFile` → `[env].key` → the fallback key passed at initialization (`init_with_key(key)` or `EnvBuilder::key(key)`; no fallback by default) → built-in short key `quickkey1234567` (padded with spaces to 32 bytes). Configuration keys always take precedence over the init key. The `key` part of `@enc(ciphertext, type:key)` overrides all of them for that value.
- `[env].key` is inline key material; `[env].keyFile` is a path relative to the configuration directory (or absolute). Both are reserved fields and are never decrypted.
- AES key formats: a full 32-byte key as 64 hex characters, Base64 text, or 32 raw bytes in a key file; or a short key text of at most 32 bytes. **A 32-byte key is recommended** for real secrets; the full 32-byte form is kept compatible with standard AES-256 keys, while short keys are a convenience mainly useful for obfuscation. A short key is trimmed of surrounding whitespace and padded at the end with ASCII spaces (`0x20`) to 32 bytes, e.g. `"abc"` becomes `abc` + 29 spaces. Both `aes-gcm` and `aes-cbc` use the same 32-byte padding rule (a different type needs no different key format). Keys longer than 32 bytes are rejected.
- `rsa` always requires an RSA private key in PEM (PKCS#8 or PKCS#1); short keys cannot be padded into an RSA key.
- The built-in default key (`quickkey1234567` padded with spaces) is public and shipped in source: it provides only obfuscation. Configure `keyFile` or `key`, or pass a fallback key to `init_with_key(key)`, for production secrets.

Decryption rules:

- Encrypted values are decrypted after merging and `--env:` overrides, and **before** `${...}` substitution. An encrypted `[env]` variable can therefore be referenced as `${env.password}`; the decrypted text then participates in placeholder substitution like any other value and is not decrypted a second time.
- Only whole string values starting with `@enc` are decrypted, recursively in tables and arrays. `[env].files`, `[env].key`, and `[env].keyFile` are not decrypted.
- Key configuration is only read when at least one `@enc(...)` value exists; otherwise broken `key`/`keyFile` settings and an invalid init key are ignored.
- Failure modes: unusable/mismatched key (`InvalidKey`), malformed value or unknown scheme (`InvalidEncryptedValue`), authentication or decoding failure such as a wrong key (`DecryptionFailed`), missing key file (`FileNotFound`). Error messages name the key path and never include key material.
- Decrypted plaintext is held in memory in the loaded configuration; reading it through `get`/`get_string` returns the plaintext.

## Usage

```toml
[dependencies]
quick-base-env = { path = "quick-base-env" }
```

### Global access

Install the configuration once at the start of `main` with `init()` (or `init_with_key(key)` / `<Env as ModuleWithOptions>::init_with_options(EnvOptions::new().key(key))` to pass a fallback decryption key), then read it anywhere through `global()`, which returns `&'static Env` directly:

```rust
fn main() -> Result<(), quick_base_env::EnvError> {
    quick_base_env::init()?; // load env.toml and register the process-wide configuration
    let env = quick_base_env::global();
    println!("{}", env.get_string("server.host")?);
    Ok(())
}
```

`init()` loads with the default sources (executable directory, process arguments) and is idempotent: calling it again returns the registered configuration without reloading. A failed load is not registered. `Env` implements `quick_base_module::Module` (default construction) and `quick_base_module::ModuleWithOptions` with `type Options = EnvOptions`: `bootstrap_with(options)` loads the configuration, using `options.key()` as a fallback decryption key when present. `init_with_key(key)` is a semantic helper equivalent to `<Env as ModuleWithOptions>::init_with_options(EnvOptions::new().key(key))`; without a key the built-in default key is used, and configuration keys always take priority. `init_with(environment)` registers an already loaded configuration and fails with `ModuleInitError::Registry(RegistryError::AlreadyRegistered { .. })` when one is already registered. `quick_base_env::init()` / `global()` and `<Env as Module>::init()` / `global()` are both supported and equivalent, and the same value is available through `quick_base_module::get::<Env>("env")`. Calling `global()` before any configuration is registered panics; the singleton is process-wide, so tests and multi-configuration code should use explicit loading instead.

### Explicit loading

```rust
use quick_base_env::Env;

fn main() -> Result<(), quick_base_env::EnvError> {
    let env = Env::load()?;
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
let env = quick_base_env::Env::builder()
    .path("tests/fixtures")
    .args(["--env:name=prod", "--env:files=common.toml,prod.toml"])
    .os_env([("HOST", "10.0.0.5")])
    .key("fallback-key") // optional; [env].keyFile/[env].key take priority
    .load()?;
```

## Errors

`EnvError` covers I/O, missing files, TOML syntax, invalid `[env]`/`files`/nested `files`, invalid arguments, missing keys, type mismatches, placeholder errors (unterminated, unknown, cycle, non-scalar reference, excessive nesting), and encrypted-value errors (invalid key, invalid encrypted value, decryption failure). It implements `Display` and `std::error::Error`. The global entry points return `ModuleInitError<EnvError>`: `Module(EnvError)` for load failures and `Registry(RegistryError)` for module-registry failures such as duplicate registration.

## API

Full configuration model and API tables: [index.md](index.md)

# quick-rust

A collection of reusable Rust crates for server-side applications: stateless utilities, TOML environment configuration, `tracing`-based logging, database API contracts, and the web service foundation.

Library crates live directly at the repository root in directories named exactly like their Cargo package; command-line tools live under `tool/<package>`.

## Crates

| Crate | Directory | Responsibility |
| --- | --- | --- |
| [`quick-db`](quick-db/README.md) | `quick-db/` | Driver-agnostic database API: `Fragment` with `{name}` / `{N}` / `{}` bind placeholders and `@{...}` raw placeholders compiled per dialect, `Bindings` with `args!` / `fields!`, `Value`, `Row`, serde-based struct mapping for `query`, three error domains (`CompileError` / `DatabaseError` / `MappingError` under `Error`), `Pool` / `Connection` / `Transaction` facade, and the driver registry and backend traits (`Driver`, `PoolBackend`, `ConnectionBackend`, `TransactionBackend`); `Pool::connect()` connects through the first registered driver while `Pool::connect_driver` selects a driver by name |
| [`quick-base-env`](quick-base-env/README.md) | `quick-base-env/` | TOML environment configuration: `env.toml`, imported `files`, `${...}` placeholders, encrypted `@enc(...)` values, `--env:` command-line overrides, and a process-wide `Module`-based `init()` / `init_with_key(key)` / `global()` accessor (`Module` + `ModuleWithOptions` with `EnvOptions`) |
| [`quick-base-lang`](quick-base-lang/README.md) | `quick-base-lang/` | Per-module plain-text language files configured as `<module>.langFile` and/or nested `[lang.<module>].langFile` (both loaded and merged; `<module>.langFile` overrides the same key; env placeholders choose the file, e.g. `langFile = "lang/${env.lang}.txt"`), `LangText` key constants with built-in English defaults defined in each module's `src/lang.rs`, `{arg}` interpolation, and fallback resolution through a `Module`-registered `Lang` (`init()` / `global()` / `try_global()`) |
| [`quick-base-module`](quick-base-module/README.md) | `quick-base-module/` | Process-wide module registry and initialization contract: `Module` trait (`bootstrap`, default `init` / `global`) and `ModuleWithOptions: Module` (`Options`, `bootstrap_with`, default `init_with_options`), separate module-name and value tables, lock-free reads (`get`, `get_optional`, `module_registered`) and locked writes (`register`, `register_module`); convention: each module exposes both `Type::init()`/`Type::global()` and crate-level `init()`/`global()` |
| [`quick-base-tracing`](quick-base-tracing/README.md) | `quick-base-tracing/` | Text logging initialization from the `[tracing]` section of `quick-base-env`: console / file / both outputs, filtering, timestamp format, and time- or size-based rotation |
| [`quick-web-base`](quick-web-base/README.md) | `quick-web-base/` | Web service foundation: (1) layered error model (`Error` is one enum with seven variants — `System` / `Service` / `Resource` / `RemoteResource` wrap arbitrary underlying errors, `Validation` is a separate field-issue rule system with `ValidationError` / `FieldIssue` / `ValidationReason`, `Auth` / `Business` take upper-layer error types via `AuthError` / `BusinessError`); call-site layer macros (`system!` / `service!` / `resource!` / `remote_resource!` / `auth!` / `business!`, with `?` inside or outside) and seven `bail_*!` early-return macros; validation messages resolve through `quick-base-lang` (`[web].langFile`); codes, messages, masking, and the four-field payload belong to the `WebResponseApi` response contract of later capability modules; (2) transport-neutral routing core: `Web` (`web` module; `init()` only registers the module and creates the operation registry — no I/O, no listener), `Operation` (stable name + typed handler, `call(payload, ctx)`), `RequestContext` / `Transport` / `Extensions`, `RouteError`; transport bindings, ports, matching, and `serve` belong to capability modules |
| [`quick-db-mysql`](quick-db-mysql/README.md) | `quick-db-mysql/` | MySQL driver for `quick-db`: reads `[mysql]` (default scope) and named `[mysql.<scope>]` scopes, registers the `"mysql"` driver in `init()`, and implements the backend traits over `sqlx` |
| [`quick-db-postgres`](quick-db-postgres/README.md) | `quick-db-postgres/` | PostgreSQL driver for `quick-db`: reads `[postgres]` (default scope) and named `[postgres.<scope>]` scopes, registers the `"postgres"` driver in `init()`, and implements the backend traits over `sqlx` |
| [`quick-util`](quick-util/README.md) | `quick-util/` | Aggregate crate re-exporting the six `quick-util-*` crates as modules |
| [`quick-util-encode`](quick-util-encode/README.md) | `quick-util-encode/` | Base64, hex, URL percent encoding, HTML escaping |
| [`quick-util-encrypt`](quick-util-encrypt/README.md) | `quick-util-encrypt/` | Hashing (MD5, SHA-1, SHA-256, SHA-512), HMAC, AES-GCM / AES-CBC, RSA (OAEP, PKCS#1 v1.5, PSS, PEM in memory), random bytes |
| [`quick-util-path`](quick-util-path/README.md) | `quick-util-path/` | Pure string path normalization, joining, containment checks (no file system access) |
| [`quick-util-str`](quick-util-str/README.md) | `quick-util-str/` | String width, truncation, masking, case conversion, whitespace, splitting, joining, formatting, random strings |
| [`quick-util-time`](quick-util-time/README.md) | `quick-util-time/` | UTC time, Unix timestamps, RFC 3339, pattern formats, durations |
| [`quick-util-uuid`](quick-util-uuid/README.md) | `quick-util-uuid/` | Random, time-ordered, and name-based UUID generation with validation/normalization helpers |
| [`example`](example/) | `example/` | Runnable example: `quick-base-env` configuration, `quick-base-tracing` logging, a paginated `t_user` query, and transaction commit / rollback demos through `quick-db` and `quick-db-mysql` |
| `example-db` | `example/example-db/` | Runnable database example inside `example/`, with the same `t_user` query and transaction demo under its own package name |
| [`enctool`](tool/enctool/README.md) | `tool/enctool/` | CLI tool: `enctool [-t aes-gcm\|aes-cbc\|rsa] -e/-d <text> [-k <key> \| -f <key-file>]` encrypts to Base64 / decrypts; defaults match `quick-base-env` (`aes-gcm` + built-in key), `-h`/`--help` for usage |

Every crate ships two documents: `README.md` for people and `index.md` as a structured API and source-layout reference. Configurable crates also ship `env.template.toml` templates with commented example values to copy into your own `env.toml`: `quick-base-env/`, `quick-base-lang/`, `quick-base-tracing/`, `quick-web-base/`, `quick-db-mysql/`, and `quick-db-postgres/`; `quick-db/` has one documenting the shared database configuration conventions.

## Quick start

```toml
# env.toml next to the executable
[env]
name = "dev"
files = ["common.toml", "${env.name}.toml"]
host = "${HOST:localhost}"

[server]
host = "${env.host}"
port = 8080

[tracing]
level = "info"
output = "console"
```

```rust
fn main() -> Result<(), Box<dyn std::error::Error>> {
    quick_base_env::init()?;
    quick_base_tracing::init()?;
    let env = quick_base_env::global();

    tracing::info!("listening on {}:{}", env.get_string("server.host")?, env.get_i64("server.port")?);
    Ok(())
}
```

Run the bundled example:

```bash
cargo run -p example -- --env:path=example
cargo run -p example -- --env:path=example --env:name=prod --env:host=10.0.0.5
cargo run -p example -- --env:path=example --env:mysql.host=127.0.0.1 --env:mysql.user=root --env:mysql.password=secret

cargo run -p example-db -- --env:path=example/example-db
cargo run -p example-db -- --env:path=example/example-db --env:name=prod --env:host=10.0.0.5
cargo run -p example-db -- --env:path=example/example-db --env:mysql.host=127.0.0.1 --env:mysql.user=root --env:mysql.password=secret

cargo run -q -p enctool -- -h
cargo run -q -p enctool -- -e "hello"
cargo run -q -p enctool -- -t rsa -e "hello" -f public.pem
```

See [`quick-base-env/README.md`](quick-base-env/README.md) and [`quick-base-tracing/README.md`](quick-base-tracing/README.md) for the full configuration reference, and [`quick-util/README.md`](quick-util/README.md) for the utility family.

## Development

```bash
cargo test --workspace
cargo fmt --all --check
cargo clippy --workspace --all-targets
```

## License

MIT, see [LICENSE](LICENSE).

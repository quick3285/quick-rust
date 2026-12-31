# quick-rust

A collection of reusable Rust crates for server-side applications: stateless utilities, TOML environment configuration, `tracing`-based logging, and database API contracts.

All crates live directly at the repository root in directories named exactly like their Cargo package.

## Crates

| Crate | Directory | Responsibility |
| --- | --- | --- |
| [`quick-db-api`](quick-db-api/README.md) | `quick-db-api/` | Driver-agnostic database API: named-placeholder `Fragment` compilation (`?` / `$1`), `Value`, `Row`, `Error`, `Pool` / `Connection` / `Transaction` facade, and the driver registry and backend traits (`Driver`, `PoolBackend`, `ConnectionBackend`, `TransactionBackend`) |
| [`quick-base-env`](quick-base-env/README.md) | `quick-base-env/` | TOML environment configuration: `env.toml`, imported `files`, `${...}` placeholders, `--env:` command-line overrides, and a process-wide `init()` / `global()` accessor |
| [`quick-base-tracing`](quick-base-tracing/README.md) | `quick-base-tracing/` | Text logging initialization from the `[tracing]` section of `quick-base-env`: console / file / both outputs, filtering, timestamp format, and time- or size-based rotation |
| [`quick-db-mysql`](quick-db-mysql/README.md) | `quick-db-mysql/` | MySQL driver for `quick-db-api`: reads `[mysql]` (with named `[mysql.<name>]` sources), registers the `"mysql"` driver in `init()`, and implements the backend traits over `sqlx` |
| [`quick-util`](quick-util/README.md) | `quick-util/` | Aggregate crate re-exporting the four `quick-util-*` crates as modules |
| [`quick-util-encode`](quick-util-encode/README.md) | `quick-util-encode/` | Base64, hex, URL percent encoding, HTML escaping |
| [`quick-util-path`](quick-util-path/README.md) | `quick-util-path/` | Pure string path normalization, joining, containment checks (no file system access) |
| [`quick-util-str`](quick-util-str/README.md) | `quick-util-str/` | String width, truncation, masking, case conversion, whitespace, splitting, joining, formatting |
| [`quick-util-time`](quick-util-time/README.md) | `quick-util-time/` | UTC time, Unix timestamps, RFC 3339, pattern formats, durations |
| [`example`](example/) | `example/` | Runnable example: `quick-base-env` configuration, `quick-base-tracing` logging, and a paginated `t_user` query through `quick-db-api` and `quick-db-mysql` |

Every crate ships two documents: `README.md` for people and `index.md` as a structured API and source-layout reference.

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

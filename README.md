# quick-rust

A collection of reusable Rust crates for server-side applications: stateless utilities, TOML environment configuration, and `tracing`-based logging.

All crates live directly at the repository root in directories named exactly like their Cargo package.

## Crates

| Crate | Directory | Responsibility |
| --- | --- | --- |
| [`quick-env`](quick-env/README.md) | `quick-env/` | TOML environment configuration: `env.toml`, imported `files`, `${...}` placeholders, `--env:` command-line overrides, and a process-wide `init()` / `global()` accessor |
| [`quick-tracing`](quick-tracing/README.md) | `quick-tracing/` | Text logging initialization from the `[tracing]` section of `quick-env`: console / file / both outputs, filtering, timestamp format, and time- or size-based rotation |
| [`quick-util`](quick-util/README.md) | `quick-util/` | Aggregate crate re-exporting the four `quick-util-*` crates as modules |
| [`quick-util-encode`](quick-util-encode/README.md) | `quick-util-encode/` | Base64, hex, URL percent encoding, HTML escaping |
| [`quick-util-path`](quick-util-path/README.md) | `quick-util-path/` | Pure string path normalization, joining, containment checks (no file system access) |
| [`quick-util-str`](quick-util-str/README.md) | `quick-util-str/` | String width, truncation, masking, case conversion, whitespace, splitting, joining, formatting |
| [`quick-util-time`](quick-util-time/README.md) | `quick-util-time/` | UTC time, Unix timestamps, RFC 3339, pattern formats, durations |
| [`example-env`](example-env/) | `example-env/` | Runnable `quick-env` usage example |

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
    quick_env::init()?;
    quick_tracing::init()?;
    let env = quick_env::global();

    tracing::info!("listening on {}:{}", env.get_string("server.host")?, env.get_i64("server.port")?);
    Ok(())
}
```

Run the bundled example:

```bash
cargo run -p example-env -- --env:path=example-env
cargo run -p example-env -- --env:path=example-env --env:name=prod --env:host=10.0.0.5
```

See [`quick-env/README.md`](quick-env/README.md) and [`quick-tracing/README.md`](quick-tracing/README.md) for the full configuration reference, and [`quick-util/README.md`](quick-util/README.md) for the utility family.

## Development

```bash
cargo test --workspace
cargo fmt --all --check
cargo clippy --workspace --all-targets
```

## License

MIT, see [LICENSE](LICENSE).

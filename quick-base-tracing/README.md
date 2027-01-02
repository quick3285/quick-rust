# quick-base-tracing

Text logging for server-side binaries, initialized from the `[tracing]` section of `quick-base-env`. It wraps `tracing` and `tracing-subscriber`, so application code logs with the usual `tracing::info!` / `tracing::warn!` macros.

## Features

- Console, rolling file, or both outputs.
- Text log lines with configurable timestamp pattern and timezone, ANSI colours, and level / target / thread / source columns.
- Global level filtering plus per-target directives (`filter` array) using `tracing-subscriber`'s `EnvFilter` syntax.
- File rotation on minute, hour, or day boundaries **and/or** when the active file exceeds `max_size`; retention via `max_files`.

## Usage

```toml
[dependencies]
quick-base-env = { path = "quick-base-env" }
quick-base-tracing = { path = "quick-base-tracing" }
tracing = "0.1"
```

```rust
fn main() -> Result<(), Box<dyn std::error::Error>> {
    quick_base_env::init()?;
    quick_base_tracing::init()?;
    tracing::info!("server started");
    Ok(())
}
```

`quick_base_env::init()` must run before `quick_base_tracing::init()` because `[tracing]` is read through `quick_base_env::global()`.

## Configuration

A fully commented, copy-ready template is [`env.template.toml`](env.template.toml); the block below shows the same fields.

```toml
[tracing]
level = "info"
output = "both"                 # console | file | both
filter = ["quick_redis::pool=debug", "hyper=warn"]

[tracing.console]
format = "text"
date_format = "%Y-%m-%d %H:%M:%S%.3f"
timezone = "local"              # local | utc
ansi = "auto"                   # auto | always | never
level = true
target = true
thread = false
source = false

[tracing.file]
dir = "logs"                    # relative to env.toml directory, or absolute
prefix = "app"
suffix = "log"
format = "text"
date_format = "%Y-%m-%dT%H:%M:%S%.3f%:z"
timezone = "local"
level = true
target = true
thread = false
source = false
rolling = "daily"               # never | minutely | hourly | daily
max_files = 7                   # 0 disables cleanup
max_size = "10MB"               # 0 disables size rotation
```

Every field has a default; omitting `[tracing]` entirely gives console output at `info`. `format` only accepts `text`. Any `[tracing]` value may use `quick-base-env` placeholders, for example `filter = ["${env.log_filter}"]` with `[env] log_filter = "quick_redis=debug"`, which can be overridden on the command line with `--env:log_filter=quick_redis=debug`.

### Filtering

`filter` entries are `target=level` directives; `target` defaults to the Rust module path at the log call site (`crate_name::module`; a package `quick-redis` uses `quick_redis` with an underscore). Example:

```toml
[tracing]
level = "info"
filter = ["quick_web_server::db=debug", "hyper=warn"]
```

Unmatched targets fall back to the top-level `level`. Invalid directives fail at `init()`.

### Files and rotation

The active file is `{dir}/{prefix}.{suffix}` (for example `logs/app.log`). Rotation happens when the configured time boundary is crossed or when the next write would push the file past `max_size`, whichever comes first. The active file is renamed to `{prefix}.{stamp}.{suffix}`, where `stamp` is `YYYY-MM-DD` (daily), `YYYY-MM-DD-HH` (hourly), `YYYY-MM-DD-HH-MM` (minutely), or `YYYY-MM-DD-HH-MM-SS` when `rolling = "never"`. Repeated rotations within the same stamp get a numeric segment (`app.2026-12-31.1.log`). At most `max_files` rotated archives are kept, oldest removed first; the active file is not counted.

## API

`Tracing` implements `quick_base_module::Module` (`NAME = "tracing"`, `Error = TracingError`; `bootstrap` reads `[tracing]` and installs the global subscriber). `quick_base_tracing::init()` initializes and registers it, returning `Result<&'static Tracing, ModuleInitError<TracingError>>`; later calls return the same handle without installing another subscriber. `quick_base_tracing::global()` returns `&'static Tracing` directly and panics when `init()` was not called (see R-030). Both `quick_base_tracing::init()` / `global()` and `<Tracing as Module>::init()` / `global()` are supported and equivalent.

Full configuration model and API tables: [index.md](index.md)

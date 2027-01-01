# Module Index

Crate: `quick-base-tracing`  
Role: text logging initialization backed by `tracing` and `tracing-subscriber`; reads the `[tracing]` section from `quick-base-env`, installs the global subscriber once, and supports console / file / both outputs with configurable timestamp, ANSI colour, column toggles, filtering, and file rotation (time and size).  
Dependencies: `tracing` 0.1, `tracing-subscriber` 0.3 (`fmt`, `env-filter`), `chrono` 0.4, `toml` 1.2, `quick-base-env` 0.1.

## Source layout

| File | Responsibility |
| --- | --- |
| `src/lib.rs` | Crate entry, module declarations, root re-exports |
| `src/global.rs` | `init`, `global`, `Tracing` handle, subscriber assembly, `EnvFilter` construction |
| `src/config.rs` | `[tracing]` configuration parsing with all defaults applied and validation |
| `src/format.rs` | `TimestampTimer` implementing `FormatTime` with chrono strftime patterns |
| `src/rolling.rs` | `RollingWriter` (time + size rotation, archive naming, retention) and `SharedWriter` (`MakeWriter`) |
| `src/error.rs` | `TracingError` definition |
| `src/test_support.rs` | Test helpers only (`cfg(test)`) |

## Configuration model

Read through `quick_base_env::global()`, so `quick_base_env::init(None)` must run before `quick_base_tracing::init()`. `[tracing]` is optional; every field has a default.

- Configuration template: [`env.template.toml`](env.template.toml) at the crate root lists every `[tracing]`, `[tracing.console]`, and `[tracing.file]` field with commented demo values. It is reference only and never loaded at runtime; copy it into an application's `env.toml`.

- Top level: `level` (`trace|debug|info|warn|error`, default `info`), `output` (`console|file|both`, default `console`), `filter` (array of EnvFilter directives such as `quick_redis::pool=debug`; elements support `${env.xxx}` placeholders; default `[]`).
- `[tracing.console]` / `[tracing.file]`: `format` (only `text`), `date_format` (chrono strftime; `""` disables timestamps), `timezone` (`local|utc`, default `local`), `ansi` (`auto|always|never`; default `auto` for console, `never` for file), `level`, `target` (default `true`), `thread`, `source` (default `false`).
- `[tracing.file]`: `dir` (default `logs`, relative to `Environment::directory()` or absolute), `prefix` (default `app`), `suffix` (default `log`), `rolling` (`never|minutely|hourly|daily`, default `daily`), `max_files` (default `7`; `0` disables cleanup), `max_size` (default `"10MB"`; `0` disables size rotation; accepts `B/KB/MB/GB` case-insensitively or an integer byte count).
- Rotation combines conditions: rotate when the time bucket changes and/or when the next write would exceed `max_size`, whichever happens first. Active file is `{dir}/{prefix}.{suffix}`; rotated files are renamed to `{prefix}.{stamp}[.{sequence}].{suffix}`, where stamp is `%Y-%m-%d` (daily), `%Y-%m-%d-%H` (hourly), `%Y-%m-%d-%H-%M` (minutely), or `%Y-%m-%d-%H-%M-%S` (never).
- Filtering: `filter` directives are joined with `,` followed by the top-level `level` as the default fallback; EnvFilter is built at init time and invalid directives return `TracingError::Config`.
- Output is text only; `format` values other than `text` are rejected.

## Public API

### global

| Item | Purpose |
| --- | --- |
| `init() -> Result<&'static Tracing, TracingError>` | Read `[tracing]` from `quick_base_env::global()`, install the global subscriber, and return the handle. Idempotent after success |
| `global() -> &'static Tracing` | Return the installed handle; panics when `init()` has not been called |
| `Tracing` | Marker handle for the installed subscriber |

### error

`TracingError` variants: `Config { key, message }`, `Io { path, message }`, `AlreadyInitialized`; implements `Display` and `std::error::Error`.

# quick-web-base

Foundation crate for the web module family. The current stage implements the **layered error model** and the **transport-neutral routing core**.

- **Error model**: `Error` is a single enum with one variant per layer (`Validation` / `Auth` / `Business` / `RemoteResource` / `Resource` / `Service` / `System`). The error model describes only the error itself — numeric codes, caller-facing messages, masking, and the `{ code, message, error, data }` payload belong to the response contract (`WebResponseApi`, implemented by a capability module in later stages).
- **Routing core**: `Web` (module name `web`) owns a registry of named `Operation`s (typed handler + neutral payload boundary). Capability modules (`quick-web-http`, `quick-web-socket`) own transport bindings and dispatch through `Operation::call`. `init()` only builds the registry and registers the module — it never binds a port; transport settings (host, port, timeouts, TLS) and `serve` belong to capability modules; the public API never exposes HTTP implementation types.

Dependencies are declared explicitly: framework components `axum` (0.8), `tokio` (1, `rt-multi-thread` / `macros` / `net` / `signal` / `sync` / `time`), `serde` (derive), `serde_json` — internal only, never exposed by the public API — and local modules `quick-base-module`, `quick-base-env`, `quick-base-tracing`, `quick-base-lang`. `axum` is bound to `tokio` as its runtime; its dependency on `serde` is feature-gated (`json` / `form` / `query`) and is enabled by default. `serde` / `serde_json` back the `Operation` payload boundary today; `axum` / `tokio` stay reserved for capability modules (bindings / `serve`).

## Error model

| Variant | Payload | Layer meaning |
| --- | --- | --- |
| `Error::Validation` | `ValidationError` | Invalid request input; collected field issues and rules |
| `Error::Auth` | `Box<dyn AuthError>` | Unauthenticated, invalid/expired credentials, forbidden; type declared by upper layers |
| `Error::Business` | `Box<dyn BusinessError>` | Business rule or resource state does not allow the operation; type declared by upper layers |
| `Error::RemoteResource` | any `Error + Send + Sync + 'static` | Remote resource failures: HTTP/RPC, databases, caches, queues, object storage (including timeouts) |
| `Error::Resource` | any `Error + Send + Sync + 'static` | Local resource failures: files, directories, local sockets, processes, system configuration |
| `Error::Service` | any `Error + Send + Sync + 'static` | Fixed ingress rejections (unknown route, method not allowed, unsupported media type, oversized/unparsable body, framework timeout, rate limit); reserved for the framework |
| `Error::System` | any `Error + Send + Sync + 'static` | Defects, broken invariants, invalid configuration, lifecycle failures |

Rules:

- `System`, `Service`, `Resource`, `RemoteResource` are thin wrappers: they box any underlying error and keep it as `std::error::Error::source`.
- `Validation` is a separate rule system: `ValidationError` collects `FieldIssue`s (never fail-fast) with flat-parameter rule methods and localized messages.
- `Auth` and `Business` only accept error types that explicitly implement `AuthError` / `BusinessError`; arbitrary errors such as `std::io::Error` are rejected at compile time.
- `Error` has no blanket `From`: this crate cannot know downstream error types, a blanket `From` would collide with `Error` implementing `std::error::Error`, and it could not tell which layer an error belongs to. Select the layer at the call site with the layer macros or constructors.
- `layer()` returns the stable lowercase layer name (`system`, `service`, `resource`, `remote_resource`, `validation`, `auth`, `business`); `is_server_fault()` is `true` for `System` / `Resource` / `RemoteResource`.

## Usage scope

`Error` is the application-layer error type for the `service` and `api` (controller / handler) layers:

- `api` layer: always returns `Result<T, Error>`; input validation (`Validation`), authentication (`Auth`), calls the service, and never produces business-rule errors itself.
- `service` layer: returns `Result<T, Error>` when it only serves this web application; if it must be reused from CLI, scheduled jobs, or messaging, or shipped as an independent business crate, return its own domain error and map to `Error` at the `api` boundary.
- `dao` / repository and storage modules (for example `quick-db`): never use `Error`; keep their own error types and map them to a layer with the layer macros at the `service` or `api` boundary (for `quick_db::Error`, `Compile` / `Mapping` and driver-registration failures are `System`; `DatabaseError::Backend` is `RemoteResource`).
- Keep one convention per layer (do not mix `Error` and domain errors in the same layer). Internal decisions such as retries, rollback, or fallback inspect variants or `source()` downcasts, never `Display` / `layer()` text.

## Features

- `Error`: seven variants with distinct payloads (no shared `ErrorData`); `layer()`, `is_server_fault()`, `issues()`, `Display`, `Error` (`source()` returns the wrapped error for wrapper / Auth / Business layers), `From<ValidationError>`.
- Layer macros `system!`, `service!`, `resource!`, `remote_resource!`, `auth!`, `business!`: accept the trailing `?` inside or outside the macro; `system!(expr?)` and `system!(expr)?` are equivalent, `system!(expr)` yields `Result<_, Error>`.
- Early-return macros `bail_system!`, `bail_service!`, `bail_resource!`, `bail_remote_resource!`, `bail_validation!`, `bail_auth!`, `bail_business!`: shorthand for `return Err(Error::layer(error))`; they take an error value (not a `Result`) and return from the enclosing function.
- Layer constructors `Error::system` / `service` / `resource` / `remote_resource` accept any `Error + Send + Sync + 'static`; `Error::validation` accepts a `ValidationError`, a summary message (`String` / `&str`), or any `Into<ValidationError>`; `Error::auth` / `Error::business` accept upper-layer error types.
- `ValidationError` rule methods with flat positional arguments: `required`, `invalid_type`, `invalid_format`, `min_len`, `max_len`, `range`, `allowed`, `check`; issue model `FieldIssue` (`field`, `ValidationReason`, `{arg}` arguments, optional message override); `ValidationReason` covers `missing`, `invalid_type`, `invalid_format`, `too_short`, `too_long`, `out_of_range`, `not_allowed`.
- Automatic localization for validation messages: issue messages and the validation summary resolve through `quick-base-lang` using `validation.<reason>` / `error.validation_failed` keys from `[web].langFile` (or `[lang.web].langFile`); without a loaded translation the built-in English default is used.
- `AuthError` / `BusinessError` marker traits: upper layers define their own error types for `Auth` and `Business`.
- Routing core: `Web` (`Module` name `web`, crate `init()` / `global()` / `try_global()`) with `register(Operation)` / `operation(name)` / `operations()`; `Operation::new(name, handler)` for `async fn(I, RequestContext) -> Result<O, Error>` (`I: DeserializeOwned`, `O: Serialize`); `Operation::call(payload, ctx)` returns `Result<serde_json::Value, Error>`; `RequestContext` (`request_id`, `transport`, `param` / `param_as`, typed `extension`); `Transport` (open identifier supplied by the capability module: `Transport::new("http")`, `as_str()`); `Extensions`; `RouteError` (`InvalidOperationName` / `DuplicateOperation` / `OperationNotFound` / `OutputNotSerializable`, wrapped in the `System` layer). Init performs no I/O and binds no port.

## Install

```toml
[dependencies]
quick-web-base = { path = "quick-web-base" }
```

## Usage

### Wrapping underlying errors

```rust
use quick_web_base::{Error, remote_resource, system};

fn read_config() -> Result<String, std::io::Error> {
    Ok("config".to_string())
}

fn handler() -> Result<String, Error> {
    let cfg = system!(read_config()?);
    let row = remote_resource!(read_config())?;
    Ok(format!("{cfg}/{row}"))
}

assert_eq!(handler().unwrap(), "config/config");
```

`system!(expr?)` expands to `(expr).map_err(Error::system)?`; the trailing `?` can also stay outside (`system!(expr)?`). When you want to build a `Result` value directly, call the constructors: `Error::resource(err)`, `Error::remote_resource(err)`, etc. The original error is preserved as `source`.

### Early return

```rust
use quick_web_base::{BusinessError, Error, bail_business, business};

#[derive(Debug)]
struct OrderClosed;

impl std::fmt::Display for OrderClosed {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("order is closed")
    }
}

impl std::error::Error for OrderClosed {}
impl BusinessError for OrderClosed {}

fn close(open: bool) -> Result<u32, Error> {
    if !open {
        bail_business!(OrderClosed);
    }
    Ok(1)
}

assert_eq!(close(false).unwrap_err().layer(), "business");
```

`bail_business!(error)` expands to `return Err(Error::business(error))`; the other layers have matching `bail_*!` macros. `business!` wraps an existing `Result<T, E>` (like `map_err`), while `bail_business!` returns an error value immediately from the current function.

### Validation errors

```rust
use quick_web_base::{ValidationError, Error};

let validation = ValidationError::new()
    .required("email", false)
    .min_len("password", 3, 8)
    .range("age", 200, 1, 120)
    .allowed("role", &"guest", &["user", "admin"]);

let error = Error::validation(validation);
assert_eq!(error.issues().len(), 4);
assert_eq!(error.issues()[1].resolved_message(), "must be at least 8 characters");
assert_eq!(error.issues()[3].resolved_message(), "is not allowed");
```

Rule methods take flat positional parameters (`field, len, min`, `field, value, min, max`, ...) and collect only failed rules. `ValidationError::new().with_issue(FieldIssue::new(field, reason).with_arg(..).with_message(..))` remains available for manual issues; `ValidationError::from("message")` or `.with_message("message")` overrides the summary message.

### Auth and business errors

```rust
use quick_web_base::{AuthError, BusinessError, Error};

#[derive(Debug)]
struct TokenExpired;

impl std::fmt::Display for TokenExpired {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("token expired")
    }
}

impl std::error::Error for TokenExpired {}
impl AuthError for TokenExpired {}

#[derive(Debug)]
struct OrderClosed {
    id: u32,
}

impl std::fmt::Display for OrderClosed {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "order {} is closed", self.id)
    }
}

impl std::error::Error for OrderClosed {}
impl BusinessError for OrderClosed {}

assert_eq!(Error::auth(TokenExpired).layer(), "auth");
assert_eq!(Error::business(OrderClosed { id: 7 }).layer(), "business");
```

Only explicitly declared types implement these traits, so `Error::business(std::io::Error::other("x"))` does not compile.

### Localization

```toml
# env.toml
[web]
langFile = "lang/${env.lang}.txt"   # or [lang.web].langFile = "..."
```

`lang/zh-CN.txt`:

```text
error.validation_failed = 参数不合法
validation.missing = 不能为空
validation.too_short = 长度至少为 {min}
validation.out_of_range = 需在 {min} 到 {max} 之间
```

Rules:

- Validation issue messages resolve from the reason's `validation.<reason>` template with arguments (`{min}`, `{max}`, ...) interpolated; the summary resolves from `error.validation_failed`.
- `[web].langFile` and `[lang.web].langFile` are both loaded and merged per key, with `[web].langFile` winning the same key.
- `.with_message(...)` overrides (issue or summary) are final and never looked up in language files.
- Raw input values are never put into arguments; arguments carry constraint parameters only.

## Routing core

```rust
use quick_web_base::{Error, Operation, RequestContext, Transport, Web};
use serde::{Deserialize, Serialize};
use serde_json::json;

#[derive(Deserialize)]
struct CreateInput { name: String }

#[derive(Serialize)]
struct CreateOutput { id: u32, name: String }

async fn create(input: CreateInput, ctx: RequestContext) -> Result<CreateOutput, Error> {
    Ok(CreateOutput { id: 42, name: format!("{}-{}", ctx.param("tenant").unwrap_or("none"), input.name) })
}

let web = Web::new();
web.register(Operation::new("order.create", create))?;

// Capability modules bind their own transport route to "order.create" and call:
let operation = web.operation("order.create")?;
let ctx = RequestContext::new(Transport::new("http")).with_param("tenant", "acme");
let output = operation.call(json!({"name": "demo"}), ctx).await?;
assert_eq!(output, json!({"id": 42, "name": "acme-demo"}));
```

Rules:

- Names are non-empty and contain no whitespace; duplicate names and missing lookups are `System` errors carrying `RouteError`.
- The handler's typed input comes from the neutral primary payload (HTTP body, socket payload); `()` pairs with a `null` payload. A payload that fails to deserialize becomes a `Validation` error. Other inputs (path parameters, query values, session attributes) are named parameters on `RequestContext`; socket/http-specific objects travel as typed extensions.
- Output is serialized to the neutral payload; a handler error is returned unchanged.
- Bindings (`method + path -> operation`, socket message -> operation) are **not** stored here: capability modules keep them and validate via `web.operation(name)` during their own initialization, so missing bindings fail at startup.

## Behavior notes

- The error model carries no `code`, `message`, `error` identifier, or response payload; those belong to the response contract (`WebResponseApi`) implemented by capability modules. `Display` is the log-oriented text of the error itself.
- Server-side faults (`System` / `Resource` / `RemoteResource`) are identified by `is_server_fault()`; masking of caller-facing messages is the response layer's responsibility.
- Wrapping a lower-level failure in another layer keeps the underlying error as `source`; never drop causes.
- `ValidationError` is not fail-fast: collect all issues, then return `Err(error.into())` (or `Err(Error::validation(...))`).
- `Auth` and `Business` errors are upper-layer types: define an enum or struct per domain, implement `std::error::Error` plus the corresponding marker trait, and use it at the raise site.

## API

Full API and source layout: [index.md](index.md)

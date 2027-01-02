# Module Index

Crate: `quick-web-base`  
Role: foundation of the web module family; implements (1) the layered error model (`Error` single enum with seven variants, thin wrapper layers, validation rules, upper-layer Auth/Business error contracts, call-site layer macros) with `quick-base-lang` resolution for validation messages, carrying no `code` / `message` / response payload (those belong to the `WebResponseApi` response contract of a capability module), and (2) the transport-neutral routing core: `Web` (`web` module) owns an operation registry, `Operation` pairs a stable name with a typed handler, capability modules own transport bindings and dispatch via `Operation::call`; `init()` performs no I/O and binds no port; no lifecycle/`serve`, config loading, or HTTP integration yet.  
Dependencies: local — `quick-base-lang` (`LangText`, `text`, `text_with`), `quick-base-module` (`Module` init/registry), `quick-base-env` (configuration), `quick-base-tracing` (logging); framework (internal only, never exposed by the public API) — `axum` 0.8, `tokio` 1 (`rt-multi-thread`, `macros`, `net`, `signal`, `sync`, `time`), `serde` 1 (`derive`), `serde_json` 1.

## Source layout

| File | Responsibility |
| --- | --- |
| `src/lib.rs` | Crate entry, `pub mod error`, `pub mod route`, private `lang` / `macros` / `module` / `test_support`, root re-exports |
| `src/module.rs` | `Web` struct (operation registry), `impl Module` (`NAME = "web"`), `Web::register` / `Operation` lookup / snapshot, crate-level `init()` / `global()` / `try_global()` |
| `src/lang.rs` | `LangText` constants owned by the `web` module for validation: `error.validation_failed`, `validation.<reason>` |
| `src/macros.rs` | Exported layer macros `system!`, `service!`, `resource!`, `remote_resource!`, `auth!`, `business!` (tt-munching so `?` works inside or outside) and early-return macros `bail_system!`, `bail_service!`, `bail_resource!`, `bail_remote_resource!`, `bail_validation!`, `bail_auth!`, `bail_business!` |
| `src/error/mod.rs` | `Error` enum (seven layer variants with distinct payloads), constructors, `layer`, `is_server_fault`, `issues`, `Display`, `Error`, `From<ValidationError>` |
| `src/error/auth.rs` | `AuthError` marker trait for upper-layer error types |
| `src/error/business.rs` | `BusinessError` marker trait for upper-layer error types |
| `src/error/validation.rs` | `ValidationReason`, `FieldIssue`, `ValidationError` with flat-parameter rule methods and lang-based message resolution |
| `src/error/test.rs` | Unit tests (`cfg(test)`) |
| `src/route/mod.rs` | Routing core module docs and re-exports (`Operation`, `RequestContext`, `Transport`, `Extensions`, `RouteError`) |
| `src/route/operation.rs` | `Operation`: named handler with typed input/output erased behind the `serde_json::Value` boundary |
| `src/route/context.rs` | `RequestContext`, `Transport`, `Extensions`, request id generation, `param_as` validation |
| `src/route/error.rs` | `RouteError` (invalid name, duplicate, not found, unserializable output), wrapped in the `System` layer |
| `src/route/test.rs` | Routing unit tests (`cfg(test)`) |
| `src/test_support.rs` | Test helper only (`cfg(test)`): `ensure_eq` |
| `tests/lang.rs` | Integration test: validation messages and summary translate through `[web].langFile` |

## Public API

### Error model (`error/mod.rs`)

| Item | Purpose |
| --- | --- |
| `enum Error` | Single error model with seven variants, ordered caller-facing to internal: `Validation(ValidationError)`, `Auth(Box<dyn AuthError>)`, `Business(Box<dyn BusinessError>)`, `RemoteResource(Box<dyn Error + Send + Sync>)`, `Resource(Box<dyn Error + Send + Sync>)`, `Service(Box<dyn Error + Send + Sync>)`, `System(Box<dyn Error + Send + Sync>)` |
| `Error::system<E>(E) -> Error` | `System` variant wrapping any `Error + Send + Sync + 'static` |
| `Error::service<E>(E) -> Error` | `Service` variant wrapping any `Error + Send + Sync + 'static` |
| `Error::resource<E>(E) -> Error` | `Resource` variant wrapping any `Error + Send + Sync + 'static` |
| `Error::remote_resource<E>(E) -> Error` | `RemoteResource` variant wrapping any `Error + Send + Sync + 'static` |
| `Error::validation(impl Into<ValidationError>) -> Error` | `Validation` variant from a `ValidationError`, summary `String` / `&str`, or convertible value |
| `Error::auth<E: AuthError>(E) -> Error` | `Auth` variant; only explicitly declared upper-layer types |
| `Error::business<E: BusinessError>(E) -> Error` | `Business` variant; only explicitly declared upper-layer types |
| `layer() -> &'static str` | `system`, `service`, `resource`, `remote_resource`, `validation`, `auth`, `business` |
| `is_server_fault() -> bool` | `true` for `System`, `Resource`, `RemoteResource` |
| `issues() -> &[FieldIssue]` | Validation issues; empty for every other layer |
| `impl From<ValidationError> for Error` | Conversion used by `?` |
| `impl Display`, `impl Error` | Log text; `source()` returns the wrapped error for `System` / `Service` / `Resource` / `RemoteResource` / `Auth` / `Business`, `None` for `Validation` |

### Layer macros (`src/macros.rs`, exported at crate root)

| Macro | Expansion (with `?` inside or outside) | Layer constructor |
| --- | --- | --- |
| `system!` | `(expr).map_err(Error::system)?` / `(expr).map_err(Error::system)` | `Error::system` |
| `service!` | same pattern | `Error::service` |
| `resource!` | same pattern | `Error::resource` |
| `remote_resource!` | same pattern | `Error::remote_resource` |
| `auth!` | same pattern; requires `E: AuthError` | `Error::auth` |
| `business!` | same pattern; requires `E: BusinessError` | `Error::business` |

`macro!(expr?)` strips the trailing top-level `?` and emits `map_err(...)?` (value `T`); `macro!(expr)` emits `map_err(...)` (`Result<T, Error>`) so an outer `?` also works. Only a single trailing top-level `?` is rewritten; nested or non-trailing `?` is left to normal `From` rules.

| Bail macro | Expansion | Layer constructor | Input |
| --- | --- | --- | --- |
| `bail_system!` | `return Err(Error::system(error))` | `Error::system` | any `Error + Send + Sync + 'static` |
| `bail_service!` | same pattern | `Error::service` | any `Error + Send + Sync + 'static` (framework reserved) |
| `bail_resource!` | same pattern | `Error::resource` | any `Error + Send + Sync + 'static` |
| `bail_remote_resource!` | same pattern | `Error::remote_resource` | any `Error + Send + Sync + 'static` |
| `bail_validation!` | same pattern | `Error::validation` | anything `Into<ValidationError>` |
| `bail_auth!` | same pattern | `Error::auth` | `E: AuthError` |
| `bail_business!` | same pattern | `Error::business` | `E: BusinessError` |

`bail_*!` takes an error value (not a `Result`) and returns from the enclosing function, which must return `Error` or a type convertible from it; `business!` and friends instead transform a `Result`'s error and evaluate to the success value or `Result<T, Error>`.

### Upper-layer traits (`error/auth.rs`, `error/business.rs`)

| Item | Purpose |
| --- | --- |
| `trait AuthError: Error + Send + Sync + 'static` | Marker trait; upper layers implement it on their auth error types |
| `trait BusinessError: Error + Send + Sync + 'static` | Marker trait; upper layers implement it on their business error types |

### Validation (`error/validation.rs`)

| Item | Purpose |
| --- | --- |
| `enum ValidationReason` | `Missing`, `InvalidType`, `InvalidFormat`, `TooShort`, `TooLong`, `OutOfRange`, `NotAllowed`; `ALL`, `as_str()` (`snake_case`), `Display`; message key `validation.<reason>` |
| `struct FieldIssue` | `new(field, reason)`, `with_arg(name, value)` (template argument, constraint parameters only), `with_message(impl Into<String>)` (final override), `field()`, `reason()`, `args()`, `override_message()`, `resolved_message()` |
| `struct ValidationError` | `new()`, `from_issue(issue)`, `with_issue`, `with_issues`, `with_message` (summary override), `issues()`, `override_message()`, `is_empty()`, `message()` (summary: override or translated `error.validation_failed`) |
| `ValidationError` rule methods | Flat positional arguments, consuming `Self` and appending only failed rules: `check(field, passed, reason)`, `required(field, present)`, `invalid_type(field)`, `invalid_format(field)`, `min_len(field, len, min)`, `max_len(field, len, max)`, `range(field, value, min, max)`, `allowed(field, value, allowed)` |
| `impl From<String> / From<&str> for ValidationError` | Message-only validation error (summary override, no issues) |
| `impl Display`, `impl Error` for `ValidationError` | Log text (`validation failed[: summary]: field reason, ...`) |

### Routing core (`module.rs`, `route/*`)

| Item | Purpose |
| --- | --- |
| `struct Web` | Process-wide web foundation owning `Mutex<HashMap<String, Arc<Operation>>>`; `new()`, `register(Operation) -> Result<(), Error>`, `operation(name) -> Result<Arc<Operation>, Error>`, `operations() -> Vec<Arc<Operation>>` |
| `impl Module for Web` | `NAME = "web"`, `Error = Error`, `bootstrap()` creates an empty registry (no I/O, no listener) |
| `init() -> Result<&'static Web, InitError<Error>>`, `global() -> &'static Web`, `try_global() -> Option<&'static Web>` | Crate-level entry points |
| `struct Operation` | `new<I, O, F, Fut>(name, handler)` for `F: Fn(I, RequestContext) -> Fut`, `I: DeserializeOwned`, `O: Serialize`, `Fut: Future<Output = Result<O, Error>> + Send + 'static`; `name()`, `call(payload: serde_json::Value, ctx) -> Pin<Box<dyn Future<Output = Result<Value, Error>> + Send>>` |
| `enum RouteError` | `InvalidOperationName`, `DuplicateOperation`, `OperationNotFound`, `OutputNotSerializable`; wrapped with `Error::system` |
| `struct RequestContext` | `new(transport)` (generated request id), `with_request_id`, `with_param`, `with_extension`, `request_id()`, `transport()`, `param()`, `param_as::<T>()` (validation errors `missing` / `invalid_format`), `extension::<T>()` |
| `struct Transport` | Open transport identifier: `new(&'static str)`, `as_str()`, `Display`; the base enumerates no transports — names are chosen by capability modules |
| `struct Extensions` | Typed `TypeId` map with `Arc` sharing: `new()`, `insert`, `get`, `contains` |
| Payload rules | Typed input comes from the neutral primary payload (`null` pairs with `()`); deserialize failure → `Validation` error; handler error passes through; output serialize failure → `System` (`RouteError::OutputNotSerializable`) |
| Binding rules | Transport bindings (method/path or socket message → operation) are owned by capability modules; they validate via `Web::operation(name)` during their initialization |

### Crate root (`lib.rs`)

Re-exports `Error`, `AuthError`, `BusinessError`, `ValidationError`, `FieldIssue`, `ValidationReason`, `Web`, `init`, `global`, `try_global`, `Operation`, `RequestContext`, `Transport`, `Extensions`, `RouteError`; macro exports `system!`, `service!`, `resource!`, `remote_resource!`, `auth!`, `business!`, `bail_system!`, `bail_service!`, `bail_resource!`, `bail_remote_resource!`, `bail_validation!`, `bail_auth!`, `bail_business!`. `pub mod error` and `pub mod route` expose the module trees.

## Conventions

- `Error` is the whole error model: seven layers with distinct payloads; no concrete error catalog, code, message, or response payload lives here.
- Underlying error layers (`System` / `Service` / `Resource` / `RemoteResource`) box the original error and preserve it via `source()`; select the layer at the call site with the layer macro or constructor. No blanket `From` (coherence conflict with `std::error::Error` + no layer information; orphan rules block app-side `From<ExternalError> for Error`).
- Layer mapping: local resources → `Resource`; remote calls (DB, cache, MQ, object storage, HTTP/RPC) → `RemoteResource`; malformed/missing/out-of-range input → `Validation`; identity/permission → `Auth`; rule/state rejection → `Business`; framework dispatch rejections → `Service`; defects/config/lifecycle → `System`.
- Usage scope: `Error` is the application-layer error type for the `service` and `api` (controller / handler) layers; `dao` / repository and storage modules (such as `quick-db`) keep their own error types and map them to a layer at the `service` or `api` boundary (R-039).
- `Auth` and `Business` error types are supplied by upper layers: define the type, implement `Error` + the marker trait; only declared types compile into those layers.
- Validation is non-fail-fast; rule methods take flat positional arguments; `FieldIssue` arguments are constraint parameters only (never raw input); per-issue and summary overrides are final and bypass language lookup.
- Validation messages resolve through `quick-base-lang` keys owned by the `web` module (`validation.<reason>`, `error.validation_failed`), translated via `[web].langFile` / `[lang.web].langFile` with built-in English defaults.
- Response concerns (codes, caller-facing messages, masking, `{ code, message, error?, data }`, HTTP status mapping, `outputError`) belong to `WebResponseApi` / capability modules in later stages; `is_server_fault()` marks the server-fault layers for masking decisions there.
- Routing is an operation registry, not a URL router: base owns named `Operation`s and the transport-neutral `RequestContext`; capability modules own transport bindings, matching, port/TLS settings, and `serve`. `init()` builds the registry only and must not perform I/O.
- Same handler/operation can be bound by HTTP and socket independently; `Transport` records the delivering capability module, and operation names are the stable tag for logging/tracing/metrics.
- Error naming convention: each crate exposes its top-level error type as `Error`; named sub-errors keep descriptive names (`ValidationError`, `InitError`, `RouteError`, `FieldIssue`).

## Tests

Unit tests (`src/error/test.rs`, `src/route/test.rs`): routing tests cover registration, duplicate/invalid names, missing lookup, payload round trip, validation error on bad payload, serialization failure, context params/extensions/request ids, and module init; error tests cover wrapper layers box errors and preserve `source` / `Display` / `layer` / `is_server_fault`; validation rule methods collect all failed issues with flat inputs, args, English templates, summary, overrides, `From<&str>` / `From<String>`; upper-layer `Auth` / `Business` types and source downcast; layer macros with `?` both inside and outside (all six macros, success and failure). Integration test (`tests/lang.rs`): validation messages and summary translate through `[web].langFile` and overrides stay final. Doctests cover constructors, validation, macros, and compile-fail rejection of arbitrary errors by `Auth` / `Business`.

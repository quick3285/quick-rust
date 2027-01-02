# Module Index

Crate: `quick-base-module`  
Role: process-wide module registry and initialization contract: the `Module` trait marks modules that require startup initialization (`Module::init` constructs and registers them automatically), `ModuleWithOptions: Module` adds argument-taking initialization (`init_with_options`), and reads are lock-free lookups by module name over two separate tables (registered modules and registered values).  
Dependencies: `arc-swap` 1.9.

## Source layout

| File | Responsibility |
| --- | --- |
| `src/lib.rs` | Crate entry, module declarations, root re-exports, overview docs, unit tests |
| `src/module.rs` | `Module` trait (`NAME`, `Error`, `bootstrap`, default `init` / `global`) and `ModuleWithOptions: Module` (`Options`, `bootstrap_with`, default `init_with_options`); shared internal register-once helper |
| `src/registry.rs` | Snapshot registry (`ArcSwap` over two maps), `register`, `register_module`, `get`, `get_optional`, `module_registered` |
| `src/error.rs` | `RegistryError`, `ModuleInitError<E>` definitions |

## Registry model

- One `ArcSwap<RegistrySnapshot>` holds two separate maps: `modules: HashSet<&'static str>` (registered module names) and `values: HashMap<&'static str, ValueEntry>` (module name to leaked `&'static (dyn Any + Send + Sync)` + type name). Keeping both in one snapshot makes `register` update the module set and the value map atomically for readers.
- Reads (`get`, `get_optional`, `module_registered`) perform `ArcSwap::load()` and map lookups only: no mutex, no poisoning error, no blocking.
- Writes (`register`, `register_module`) take one global `Mutex<()>`, clone the current snapshot, mutate the maps and `store` a fresh `Arc`. `register` checks for a duplicate module name before leaking the value; duplicate names return `RegistryError::AlreadyRegistered` and never overwrite.
- Values are `Box::leak`ed to obtain `&'static T`, upcast to `&'static (dyn Any + Send + Sync)`, and stored with `type_name::<T>()`. They live until process exit and are never dropped.
- `get::<T>(module)` downcasts by type: missing value -> `NotRegistered`, wrong type -> `TypeMismatch { module, expected, actual }`. `get_optional::<T>(module)` returns `None` for both cases. `module_registered(module)` returns `bool` for any registered name (including marker-only modules).
- `register(module, value)` records the module name and the value in one swap; `register_module(module)` records only the module name (for modules without a process-wide value).
- `Module::init()` first checks `get_optional::<Self>(NAME)`; if absent it calls `bootstrap()`, then `register(NAME, value)`. `ModuleWithOptions::init_with_options(options)` does the same with `bootstrap_with(options)` and shares the internal register-once helper. If a concurrent init wins the registration race, the existing value is reused when its type matches. `Module::global` panics with the registry error when the module is not initialized or the type does not match.
- Crate-level entry convention: every module crate implements `Module` and also exposes package-level `init()` / `global()` wrappers delegating to `<Type as Module>::init()` / `<Type as Module>::global()`; both forms are supported and equivalent. Argument-taking modules implement both `Module` and `ModuleWithOptions`; semantic package-level helpers such as `init_with_key(key)` delegate to `ModuleWithOptions::init_with_options(...)`.
- Module type naming convention: `Type` is the UpperCamelCase form of the registry `NAME` (`env` → `Env`, `tracing` → `Tracing`, `mysql` → `Mysql`, `postgres` → `Postgres`); registry names are generic domain names, never crate names.
- File layout convention: every crate implementing `Module` has `src/module.rs` containing only the module struct, `impl Module`, and crate-level `init()` / `global()` / `init_<suffix>(...)` entry points (plus init-specific private helpers and tests); loading, parsing, connection, and subscriber-installation logic stay in other files.

## Public API

### trait `Module`

| Item | Purpose |
| --- | --- |
| `const NAME: &'static str` | Unique registry key and module ledger name |
| `type Error: std::error::Error + Send + Sync + 'static` | Error returned by `bootstrap` / `bootstrap_with` |
| `fn bootstrap() -> Result<Self, Self::Error>` | Constructs the module value using default settings |
| `fn init() -> Result<&'static Self, ModuleInitError<Self::Error>>` | Idempotent initialization: bootstrap (if needed) + automatic register of module name and value |
| `fn global() -> &'static Self` | Returns the registered reference; panics when not initialized or type mismatch |

### trait `ModuleWithOptions: Module`

Optional companion trait for modules whose construction takes arguments; it adds no `init()` (the `Module::init()` path stays the default).

| Item | Purpose |
| --- | --- |
| `type Options: Default` | Initialization options consumed by `bootstrap_with` |
| `fn bootstrap_with(options: Self::Options) -> Result<Self, Self::Error>` | Constructs the module value from explicit options |
| `fn init_with_options(options: Self::Options) -> Result<&'static Self, ModuleInitError<Self::Error>>` | Idempotent initialization with explicit options: bootstrap_with (if needed) + automatic register; returns the existing instance if already registered |

### Registry functions

| Item | Purpose |
| --- | --- |
| `register<T: Any + Send + Sync>(module: &'static str, value: T) -> Result<&'static T, RegistryError>` | Leaks and registers a value, records the module name |
| `register_module(module: &'static str) -> Result<(), RegistryError>` | Records a module name without a value |
| `get<T: Any + Send + Sync>(module: &'static str) -> Result<&'static T, RegistryError>` | Typed lookup; `NotRegistered` or `TypeMismatch` |
| `get_optional<T: Any + Send + Sync>(module: &'static str) -> Option<&'static T>` | Optional typed lookup, never fails |
| `module_registered(module: &str) -> bool` | Lock-free presence check on the module table |

### Errors

- `RegistryError`: `NotRegistered { module }`, `TypeMismatch { module, expected, actual }`, `AlreadyRegistered { module }`, `WriteLockPoisoned`; implements `Display` and `std::error::Error`.
- `ModuleInitError<E>`: `Module(E)` (bootstrap failed) or `Registry(RegistryError)`; implements `Display` and `std::error::Error` (with `source`).

## Tests

Unit tests in `src/lib.rs`: register/get/get_optional happy path, missing module errors, duplicate rejection, marker-only module, type mismatch, trait init idempotence and auto-registration, `ModuleWithOptions::init_with_options` option passing, bootstrap failure, and concurrent registrations.

# quick-base-module

Process-wide module registry and initialization contract for server-side binaries. Modules that need startup initialization implement `Module`; modules whose initialization takes arguments also implement `ModuleWithOptions`. `Module::init` / `ModuleWithOptions::init_with_options` constructs the value once and registers it, and the registry exposes lock-free lookups by module name.

## Features

- `Module` trait as an explicit marker that a module requires initialization (`bootstrap()`, default `init()` / `global()`).
- `ModuleWithOptions: Module` extension for argument-taking initialization (`Options`, `bootstrap_with(options)`, default `init_with_options(options)`; no extra `init`).
- Automatic registration in `Module::init`: both the module name and the value are recorded in one snapshot swap.
- Two separate tables: registered module names and registered values.
- Lock-free reads (`get`, `get_optional`, `module_registered`); writes serialized by one global mutex.
- Typed retrieval by module name with `Option` and `Result` forms.

## Install

```toml
[dependencies]
quick-base-module = { path = "quick-base-module" }
```

## Usage

```rust
use quick_base_module::{Module, get, get_optional, module_registered};

struct Lang {
    // loaded translations, configuration, ...
}

impl Module for Lang {
    const NAME: &'static str = "lang";
    type Error = std::io::Error;

    fn bootstrap() -> Result<Self, Self::Error> {
        Ok(Self { /* read config, load tables */ })
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let lang = Lang::init()?;                 // bootstrap + register (module name and value)
    let same = Lang::global();                // &'static Lang, panics if not initialized
    let checked = get::<Lang>("lang")?;       // Result<&'static Lang, RegistryError>
    let optional = get_optional::<Lang>("lang"); // Option<&'static Lang>
    let ready = module_registered("lang");    // bool, lock-free

    let _ = (lang, same, checked, optional, ready);
    Ok(())
}
```

Modules without a stored value can still be recorded:

```rust
quick_base_module::register_module("metrics")?;
let ready = quick_base_module::module_registered("metrics"); // true
```

Parameterized initialization goes through `ModuleWithOptions`; the module implements both traits (the `Module` path handles default options, `ModuleWithOptions` adds `init_with_options`):

```rust
use quick_base_module::ModuleWithOptions;

impl Module for Lang {
    const NAME: &'static str = "lang";
    type Error = std::io::Error;

    fn bootstrap() -> Result<Self, Self::Error> {
        <Self as ModuleWithOptions>::bootstrap_with(LangOptions::default())
    }
}

impl ModuleWithOptions for Lang {
    type Options = LangOptions;

    fn bootstrap_with(options: LangOptions) -> Result<Self, Self::Error> {
        Ok(Self { /* use options.locale() ... */ })
    }
}

let lang = Lang::init_with_options(LangOptions::default().locale("zh"))?;
```

Manual registration remains available when construction happens outside the trait:

```rust
let value = SomeModule::load_with_key(Some("fallback"))?;
quick_base_module::register(SomeModule::NAME, value)?;
```

## Behavior notes

- Module names are unique: registering the same name twice (by `register`, `register_module`, or the trait path) returns `RegistryError::AlreadyRegistered`; existing values are never overwritten.
- Values must be `Send + Sync + 'static`. They are stored as leaked `&'static` references and are never dropped; resource cleanup must happen in explicit shutdown code, not through `Drop`.
- Reads are lock-free snapshot loads; `get` returns `Err(NotRegistered)` or `Err(TypeMismatch)` while `get_optional` returns `None` in both cases. `module_registered` returns `bool` and never fails.
- Writes take a global mutex and return `RegistryError::WriteLockPoisoned` if a previous writer panicked while holding it. No module code is executed under the lock.
- `Module::init` and `ModuleWithOptions::init_with_options` are idempotent; calling either again returns the same instance without re-running `bootstrap` / `bootstrap_with` (options are ignored once initialized). A module implementing both traits shares one registry entry (`NAME`). Initialize modules explicitly at the start of `main`.
- Convention for every module crate: expose both the trait entry (`Type::init()` / `Type::global()`) and a crate-level convenience function (`crate::init()` / `crate::global()`) that delegates to the trait method. Both forms are equivalent; argument-taking initialization requires implementing both `Module` and `ModuleWithOptions` (like `Env`), with optional semantic crate-level helpers such as `init_with_key(key)` delegating to `init_with_options(...)` (for example `quick_base_env::init_with_key(key)` calls `<Env as ModuleWithOptions>::init_with_options(EnvOptions::new().key(key))`).
- The module type name matches its registry name in UpperCamelCase: `env` → `Env`, `tracing` → `Tracing`, `mysql` → `Mysql`, `postgres` → `Postgres`.
- File layout convention: a crate implementing `Module` keeps the module struct, `impl Module`, and crate-level `init()` / `global()` / `init_<suffix>(...)` entry points in `src/module.rs` (plus `impl ModuleWithOptions` for argument-taking modules); configuration loading, connection handling, and other business logic live in their own files and are called from `bootstrap` / `bootstrap_with` / `init`.

## API

Full API and source layout: [index.md](index.md)

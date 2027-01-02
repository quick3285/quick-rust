# Module Index

Crate: `quick-base-lang`  
Role: server-side language text; loads optional per-module plain-text language files configured as `<module>.langFile` and/or `[lang.<module>].langFile` in `quick-base-env` (both loaded and merged), resolves message keys declared as `LangText` constants with built-in English defaults (`src/lang.rs` per module), supports fallback and `{arg}` interpolation, and registers the process-wide `Lang` through `quick-base-module`.  
Dependencies: `quick-base-env` (configuration and top-level table access), `quick-base-module` (module registry), `toml` 1.2 (reading raw `langFile` values from env tables).

## Source layout

| File | Responsibility |
| --- | --- |
| `src/lib.rs` | Crate entry, module declarations, root re-exports, crate-level docs |
| `src/module.rs` | `Lang` struct, `impl quick_base_module::Module`, crate-level `init`, `global`, `try_global`, `init_with`, module test |
| `src/lang.rs` | `LangText` constant type, `impl Lang` (`load`, `builder`, `lookup`, `translate`, `text`, `text_with`), crate-level `text`, `text_with`, `translate`, `{arg}` interpolation, unit tests |
| `src/loader.rs` | `LangBuilder` (`new`, `env`, `module`, `load`), scanning `<module>.langFile` and `[lang.<module>].langFile` from env tables, plain-text file parsing, unit tests |
| `src/error.rs` | `Error` definition and `Display` |
| `src/test_support.rs` | Test helpers only (`cfg(test)`): `TempDir`, `ensure_eq`, `load_env`, `web_text` sample `LangText` constants |

## Configuration model

- A module section may set `langFile` as a non-empty string: `[lang].langFile` for the `lang` module's own keys, `[web].langFile` for module `web`, and so on. Any module may also be nested under `[lang]`: `[lang.<module>].langFile` (for example `[lang.web].langFile`, key path `lang.web.langFile`). When a module has both, both files are loaded and merged per key; for the same key `<module>.langFile` overrides `[lang.<module>].langFile`. Sections without `langFile` (in either place) are ignored (no file needed; built-in defaults apply).
- Language selection is not part of this crate's configuration: the path is an ordinary `quick-base-env` string value, so `${...}` placeholders choose the language, e.g. `langFile = "lang/${env.lang}.txt"` or `langFile = "${WEB_LANG_FILE:lang/en.txt}"`.
- Relative paths resolve against the directory of `env.toml` (`Env::directory()`); absolute paths are used as-is.
- `LangBuilder::load` scans every top-level table returned by `Env::tables()` for a `langFile` key and the sub-tables of `[lang]` for `langFile` keys, loading nested files first and module sections second so the module section overrides the same keys; any module section can opt in without registrations.
- Configuration template: [`env.template.toml`](env.template.toml) at the crate root; reference only, never loaded at runtime.

## Language file format

- Plain text, UTF-8; optional leading BOM ignored; `\n` / `\r\n` line endings.
- Non-empty lines whose first non-whitespace character is `#` are comments; blank lines are ignored.
- Every other line is `key = value`: split on the first `=`, trim both sides; key non-empty without whitespace; value non-empty and taken literally after trimming (may contain `=`, `#`, `{arg}`).
- Duplicate keys in one file: last entry wins.
- `{arg}` placeholders: `text_with` / `translate` replace `{name}` with the matching argument value (first match in the slice); unknown placeholders stay verbatim; args are also interpolated into built-in default text. No escaping, pluralization, gender, date, or number formatting.

## Public API

### Module and global access (`module.rs`)

| Item | Purpose |
| --- | --- |
| `impl quick_base_module::Module for Lang` | `NAME = "lang"`, `Error = Error`; `bootstrap()` loads via `Lang::load()`; registered idempotently through the default `Module::init` |
| `Lang` | Loaded per-module tables (`module` → `key` → text); immutable after loading, no lock on reads |
| `init() -> Result<&'static Lang, InitError<Error>>` | Equivalent to `<Lang as Module>::init()`: scan `<module>.langFile` / `[lang.<module>].langFile` in the registered env and register; requires `quick_base_env::init()` first; call at the start of `main` |
| `global() -> &'static Lang` | Registered instance; panics when `init` was not called |
| `try_global() -> Option<&'static Lang>` | Registered instance or `None`; used by resolution helpers to fall back to defaults without panicking |
| `init_with(Lang) -> Result<&'static Lang, InitError<Error>>` | Register an already built instance; fails with `InitError::Registry(AlreadyRegistered)` when `lang` is taken |

### Resolution (`lang.rs`)

| Item | Purpose |
| --- | --- |
| `struct LangText` (`Copy`) | Constant message key defined in each module's `src/lang.rs`: `const fn new(module, key, default_text) -> LangText`, accessors `module()` (config section owning the key), `key()` (key in the language file), `default_text()` (built-in English text) |
| `text(key: LangText) -> String` | Registered `Lang` translation when available, otherwise `default_text()`; never panics when uninitialized |
| `text_with(key: LangText, args: &[(&str, &str)]) -> String` | Same as `text` with `{arg}` interpolation (also applied to the default fallback) |
| `translate(module: &str, key: &str, default: &str, args: &[(&str, &str)]) -> String` | Raw-key resolution: translated text from `module`'s table, else `default`, then `{arg}` interpolation; uninitialized → `default` interpolated |
| `interpolate(template: &str, args: &[(&str, &str)]) -> String` | `{arg}` placeholder replacement without language lookup; unknown placeholders stay verbatim |
| `Lang::load() -> Result<Lang, Error>` | Load from `quick_base_env::global()`; panics when env is not initialized |
| `Lang::builder() -> LangBuilder<'static>` | Explicit loading entry point |
| `Lang::lookup(&self, module: &str, key: &str) -> Option<&str>` | Raw configured template; `None` when module/key absent |
| `Lang::translate(&self, module, key, default, args) -> String` | Instance form of raw-key resolution |
| `Lang::text_with(&self, key: LangText, args) -> String` / `Lang::text(&self, key: LangText) -> String` | Instance forms of key resolution (`text` leaves placeholders untouched) |

### Builder and loader (`loader.rs`)

| Item | Purpose |
| --- | --- |
| `LangBuilder::new()` / `Default` | Empty builder (no env, no explicit modules) |
| `.env(&'a Env) -> LangBuilder<'a>` | Scans top-level env tables for `<module>.langFile` and `[lang]` sub-tables for `[lang.<module>].langFile`, merging both per module with module-section keys winning (non-string or empty value → `Error::Config`) |
| `.module(module, path) -> Self` | Explicit module file; replaces all configured files for that module (highest priority); relative path resolves against the env directory when attached, else the current directory |
| `.load() -> Result<Lang, Error>` | Reads all files and builds the immutable `Lang` |

### Errors (`error.rs`)

`Error` variants: `Config { key, message }` (`langFile` not a non-empty string; `key` is `<module>.langFile` or `lang.<module>.langFile`), `FileNotFound { module, path }`, `Io { module, path, message }`, `InvalidLine { module, path, line, message }` (one-based line); implements `Display` and `std::error::Error`.

## Conventions

- Key ownership: every module that exposes user-visible text defines its keys in its own `src/lang.rs` as `quick_base_lang::LangText` constants (`LangText::new(module, key, default_text)`), with `module` equal to its configuration section name; default English text is the constant's `default_text()` (no external default file). No enum or trait is required, so large key sets stay flat.
- Translation files are optional per module and are selected through `<module>.langFile` and/or `[lang.<module>].langFile` (env placeholders choose the language; both merge when set, with `<module>.langFile` overriding the same key); no locale/language lists or global current-language state exist.
- `quick-base-lang` itself defines `LangText` in `src/lang.rs`; it currently exposes no user-visible message keys of its own.
- Resolution points: use `text` / `text_with` with `LangText` constants; use `translate(module, key, default, args)` for definitions that store a stable key plus English default. Missing translations never error.

## Tests

Unit tests: env-configured (`<module>.langFile` and nested `[lang.<module>].langFile` merging, key priority, nested config errors) and explicit module loading, relative/absolute paths, plain-text parsing (BOM, CRLF, comments, whitespace, `=` and `#` in values, duplicate keys), invalid line errors with line numbers, missing file, invalid `langFile` config, explicit override, typed lookup and default fallback, interpolation (unknown placeholders, defaults, unmatched braces), raw `translate`, `init` idempotence, `try_global` before/after init, `global`, `init_with` duplicate rejection.

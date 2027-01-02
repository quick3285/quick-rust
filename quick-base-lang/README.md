# quick-base-lang

Server-side language text for modules. Each module can point at plain-text language files through `<module>.langFile` and/or the nested `[lang.<module>].langFile` (both loaded and merged when set); modules without one need no file and use their built-in English defaults, which live in code in each module's `src/lang.rs` as `LangText` constants. Text lookup falls back to the default when a key is missing or the module is not initialized, and supports `{arg}` placeholders.

## Features

- Optional per-module language files in `quick-base-env`: `<module>.langFile` (for example `[lang].langFile`, `[web].langFile`) and/or the nested `[lang.<module>].langFile` (for example `[lang.web].langFile`). When both are set for one module, both files are loaded and merged per key, and `<module>.langFile` overrides `[lang.<module>].langFile` for the same key. No file is required by default.
- Simple plain-text file format: one `key = value` entry per line, `#` comment lines and blank lines ignored, values may contain `{arg}` placeholders.
- Language selection is not configured here: choose the language through `quick-base-env` placeholders, for example `langFile = "lang/${env.lang}.txt"`.
- `LangText` constants: each module declares its existing keys and English defaults as plain `const` items in `src/lang.rs` (no enum needed).
- `text` / `text_with` resolve through the registered `Lang` when initialized and fall back to the key's built-in default otherwise; `translate` is the raw-key equivalent for definitions carrying a key and default string; `interpolate` fills `{arg}` placeholders in any template without language lookup.
- `Lang` implements `quick_base_module::Module` as `lang`, with `init()`, `global()`, `try_global()`, `init_with()`, and explicit `Lang::builder()`.

## Install

```toml
[dependencies]
quick-base-lang = { path = "quick-base-lang" }
```

## Configuration

```toml
# env.toml
[env]
lang = "zh-CN"

[web]
langFile = "lang/${env.lang}.txt"
```

`lang/zh-CN.txt` (relative to the directory of `env.toml`):

```text
# web messages
title = 标题
greeting = 你好 {name}
```

Every section is optional. `[web]` without `langFile` uses the built-in defaults; `[lang].langFile` works the same way for keys owned by the `lang` module itself. A module's file can also be nested under `[lang]` as `[lang.<module>].langFile`:

```toml
[lang.web]
langFile = "lang/${env.lang}.txt"
```

For a given module both configured files are loaded; keys present in both take the value from `<module>.langFile` (the nested file still contributes every other key).

## Defining module keys

Each module defines the keys it owns in `src/lang.rs` as `LangText` constants — one `const` per message, so a large key set stays flat without an enum:

```rust
use quick_base_lang::LangText;

pub const TITLE: LangText = LangText::new("web", "title", "Title");
pub const GREETING: LangText = LangText::new("web", "greeting", "Hello {name}");
```

`LangText::new(module, key, default_text)`:

- `module` is the configuration section that may set `<module>.langFile` (`"web"` → `[web].langFile`) or `[lang.web].langFile`.
- `key` is the key written in the language file.
- `default_text` is the built-in English text used when no translation is loaded for the key.

Accessors: `module()`, `key()`, `default_text()`.

## Usage

```rust
use quick_base_lang::{text, text_with};

mod web {
    pub const TITLE: quick_base_lang::LangText =
        quick_base_lang::LangText::new("web", "title", "Title");
    pub const GREETING: quick_base_lang::LangText =
        quick_base_lang::LangText::new("web", "greeting", "Hello {name}");
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    quick_base_env::init()?;
    quick_base_lang::init()?;

    let title = text(web::TITLE);                                  // 标题
    let greeting = text_with(web::GREETING, &[("name", "Ada")]);   // 你好 Ada
    let fallback = quick_base_lang::translate("web", "missing", "Fallback", &[]);

    let _ = (title, greeting, fallback);
    Ok(())
}
```

Explicit loading (tests, multiple instances):

```rust
let lang = quick_base_lang::Lang::builder()
    .env(quick_base_env::global())         // scan `<module>.langFile` and `[lang.<module>].langFile`
    .module("web", "override/web.txt")     // explicit file replacing configured files of `web`
    .load()?;

let title = lang.text(web::TITLE);
let raw = lang.lookup("web", "title");     // Option<&str>
```

## Language file format

- UTF-8; an optional leading BOM is ignored; `\n` and `\r\n` line endings are accepted.
- One `key = value` entry per line; the first `=` splits the key from the value, and surrounding whitespace on both sides is trimmed.
- Keys must be non-empty and contain no whitespace. Values must be non-empty; a value may contain `=`, `#` (only a line beginning with `#` is a comment), and `{arg}` placeholders.
- Blank lines and comment lines are ignored.
- Duplicate keys in one file: the last entry wins.
- `{arg}` placeholders are replaced by `text_with` / `translate` arguments matched by name; unknown placeholders stay verbatim (no error). There is no escaping, pluralization, gender, or date/number formatting.

## Behavior notes

- Any configured `langFile` must be a non-empty string; a non-string or empty value fails with `Error::Config { key: "<module>.langFile" | "lang.<module>.langFile", .. }`. Both files are validated and loaded when both are configured.
- Relative `langFile` paths resolve against the `env.toml` directory; absolute paths are used as-is. Placeholders are already substituted by `quick-base-env`.
- A configured file that does not exist fails with `Error::FileNotFound`; unreadable files fail with `Error::Io`; malformed lines fail with `Error::InvalidLine` including the one-based line number.
- Sections without `langFile` are ignored; any malformed `langFile` value fails initialization.
- `init()` requires `quick_base_env::init()` first (it scans the registered environment). It is idempotent and a failed load is not registered. `init_with(lang)` registers an already loaded instance and fails with `AlreadyRegistered` if `lang` is taken.
- `try_global()` returns `None` before initialization. The crate-level `text` / `text_with` / `translate` functions never panic: without a registered instance they return the built-in default (with `{arg}` args interpolated).
- `Lang` is immutable after loading; lookups take no lock. There is no locale state: the active language is whichever file the environment resolves `langFile` to.
- Scope: no hot reload, plural rules, gender, or date/number formatting; only key → text with simple `{arg}` interpolation.

## API

Full API and source layout: [index.md](index.md)

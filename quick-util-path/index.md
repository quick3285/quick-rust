# Module Index

Crate: `quick-util-path`
Role: path string utilities for server-side development; never touches the file system.
Conventions: strict POSIX semantics. Only `/` is a separator; `\` and `C:` are ordinary characters. Use `normalize_from_windows` once at the boundary for Windows-style input.

## Source layout

| File | Responsibility |
| --- | --- |
| `src/lib.rs` | Crate entry, module declarations, root re-exports |
| `src/normalize.rs` | `normalize`, `normalize_separator`, `normalize_from_windows` |
| `src/join.rs` | `join`, trailing-slash helpers |
| `src/check.rs` | `is_absolute`, `is_safe_relative`, `is_within`, `relative_to` |
| `src/test_support.rs` | Test helpers only (`cfg(test)`) |

## Public API

### normalize

| Function | Purpose |
| --- | --- |
| `normalize(value)` | Collapse `/`, drop `.`, resolve `..` lexically, drop trailing `/`; empty input stays empty; paths reducing to nothing become `.`; absolute paths never climb above `/` |
| `normalize_separator(value)` | Collapse consecutive `/` only; keeps `.`, `..`, and trailing `/` |
| `normalize_from_windows(value)` | Replace `\` with `/` and normalize; drive letters stay ordinary segments and UNC leading `\\` collapses to `/` |

### join

| Function | Purpose |
| --- | --- |
| `join(base, parts)` | Append `parts` to `base` and normalize; leading `/` on parts is stripped, empty parts are skipped, absolute/base-relative result follows `base` only |
| `strip_trailing_slash(value)` | Remove trailing `/`; all-slash input becomes `/`, empty stays empty |
| `ensure_trailing_slash(value)` | Append `/` when missing; empty stays empty |

### check

| Function | Purpose |
| --- | --- |
| `is_absolute(value)` | Starts with `/` |
| `is_safe_relative(value)` | Normalized path is relative and does not start with `..`; empty is rejected |
| `is_within(base, target)` | Normalized `target` equals or lies under `base`, compared by whole segments |
| `relative_to(base, target)` | Relative path when `target` equals or lies under `base`; equal paths yield `.`; otherwise `None` |

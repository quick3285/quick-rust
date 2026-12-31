# quick-util-path

Path-string utilities for server-side development. Every function operates on strings only and never touches the file system, so the result is deterministic and safe to use during request handling and validation.

Semantics are strict POSIX: `/` is the only separator, and `\` and drive letters are ordinary characters. Normalize Windows-style input once at the boundary with `normalize_from_windows`.

## Install

```toml
[dependencies]
quick-util-path = { path = "quick-util-path" }
```

## Quick start

```rust
use quick_util_path::{
    is_safe_relative, is_within, join, normalize, normalize_from_windows, relative_to,
};

normalize("/srv/app//./data/../bin/");             // "/srv/app/bin"
normalize("a/../../b");                            // "../b"
join("/srv/app", &["/etc", "..", "conf"]);         // "/srv/app/conf"
is_safe_relative("data/file.txt");                 // true
is_safe_relative("../../etc/passwd");              // false
is_within("/srv/app", "/srv/app/data");            // true
is_within("/srv/app", "/srv/app2");                // false
relative_to("/srv/app", "/srv/app/data");          // Some("data")
normalize_from_windows(r"C:\Users\alice\..\bob");  // "C:/Users/bob"
```

## Behavior notes

- **`normalize`** collapses `/`, drops `.`, resolves `..` lexically, and drops a trailing `/`. Empty input stays empty; a path that reduces to nothing becomes `.`; absolute paths never climb above `/`; unresolved leading `..` of relative paths are preserved.
- **`join(base, parts)`** treats every part as relative: a leading `/` on a part is stripped rather than replacing `base` (unlike `std::path::Path::join`), and whether the result is absolute is decided by `base` alone.
- **Containment checks** (`is_within`, `relative_to`) compare whole segments after normalization, so `/srv/app2` is not considered inside `/srv/app`.
- **`normalize_from_windows`** replaces `\` with `/`, then normalizes. Drive letters stay ordinary segments (`C:/Users/bob`), and a UNC leading `\\` collapses to a single `/`.
- No function accesses the file system; `is_safe_relative` is a lexical check against traversal, not a substitute for resolving symlinks when reading files.

## API

Full function tables by module: [index.md](index.md)

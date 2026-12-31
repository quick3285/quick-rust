# quick-util

Index crate for the stateless utility crates of the `quick-util-*` family. It only re-exports sub-crates as modules; it contains no logic of its own.

## Modules

| Module | Crate | Responsibility |
| --- | --- | --- |
| `quick_util::str` | `quick-util-str` | String width, truncation, masking, case conversion, whitespace, splitting, joining, formatting |
| `quick_util::encode` | `quick-util-encode` | Base64, hex, URL percent encoding, HTML escaping |
| `quick_util::path` | `quick-util-path` | Pure string path normalization, joining, and containment checks |
| `quick_util::time` | `quick-util-time` | UTC current time, Unix timestamps, RFC 3339, pattern formats, durations |

## Usage

```rust
use quick_util::{encode, path, str, time};
```

Each sub-crate can still be depended on directly when only one utility is needed.

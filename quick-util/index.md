# quick-util

Index crate for the stateless utility crates of the `quick-util-*` family. It only re-exports sub-crates as modules; it contains no logic of its own.

## Modules

| Module | Crate | Responsibility |
| --- | --- | --- |
| `quick_util::str` | `quick-util-str` | String width, truncation, masking, case conversion, whitespace, splitting, joining, formatting, random strings |
| `quick_util::encode` | `quick-util-encode` | Base64, hex, URL percent encoding, HTML escaping |
| `quick_util::encrypt` | `quick-util-encrypt` | Hashing, HMAC, AES-GCM/CBC, RSA, random bytes |
| `quick_util::path` | `quick-util-path` | Pure string path normalization, joining, and containment checks |
| `quick_util::time` | `quick-util-time` | UTC current time, Unix timestamps, RFC 3339, pattern formats, durations |
| `quick_util::uuid` | `quick-util-uuid` | Random / time-ordered / name-based UUID generation and text helpers |

## Usage

```rust
use quick_util::{encode, encrypt, path, str, time, uuid};
```

Each sub-crate can still be depended on directly when only one utility is needed.

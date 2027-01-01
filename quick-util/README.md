# quick-util

Aggregate crate for the stateless utility crates of the `quick-util-*` family. It contains no logic of its own: it re-exports each utility crate as a module so an application can pull in all six through a single dependency.

## Modules

| Module | Crate | Responsibility |
| --- | --- | --- |
| `quick_util::str` | `quick-util-str` | String width, truncation, masking, case conversion, whitespace, splitting, joining, formatting, random strings |
| `quick_util::encode` | `quick-util-encode` | Base64, hex, URL percent encoding, HTML escaping |
| `quick_util::encrypt` | `quick-util-encrypt` | Hashing, HMAC, AES-GCM/CBC, RSA, random bytes |
| `quick_util::path` | `quick-util-path` | Path-string normalization, joining, and containment checks (no file system access) |
| `quick_util::time` | `quick-util-time` | UTC current time, Unix timestamps, RFC 3339, pattern formats, durations |
| `quick_util::uuid` | `quick-util-uuid` | Random / time-ordered / name-based UUID generation and text helpers |

## Usage

```toml
[dependencies]
quick-util = { path = "quick-util" }
```

```rust
use quick_util::{encode, encrypt, path, str, time, uuid};

let slug = str::to_kebab_case("Hello World");            // "hello-world"
let token = encode::base64_encode(b"hello");             // "aGVsbG8="
let clean = path::normalize("/srv/app//./data/../bin/"); // "/srv/app/bin"
let stamp = time::now();
```

Every module is a re-export of the matching crate, so the full API lives in that crate's index file:

- [quick-util-str](../quick-util-str/index.md)
- [quick-util-encode](../quick-util-encode/index.md)
- [quick-util-encrypt](../quick-util-encrypt/index.md)
- [quick-util-path](../quick-util-path/index.md)
- [quick-util-time](../quick-util-time/index.md)
- [quick-util-uuid](../quick-util-uuid/index.md)

Depend on an individual crate (`quick-util-str`, `quick-util-encrypt`, …) when only one utility is needed.

Full API index: [index.md](index.md)

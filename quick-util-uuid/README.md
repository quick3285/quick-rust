# quick-util-uuid

UUID generation and text helpers for server-side development, built on the [`uuid`](https://crates.io/crates/uuid) crate. Functions are named by meaning (random, time-ordered, name-based) instead of version numbers.

- All generation and text helpers return lowercase `String`; `Uuid` from the `uuid` crate is re-exported for callers that need the typed form or custom namespaces.
- Random and time-ordered generators read the operating system random source through `uuid`; nothing reads files or configuration.

## Install

```toml
[dependencies]
quick-util-uuid = { path = "quick-util-uuid" }
```

## Quick start

```rust
use quick_util_uuid::{
    NAMESPACE_DNS, is_valid, named, nil, normalize, ordered, ordered_compact, random,
    random_compact,
};

random();                          // "f47ac10b-58cc-4372-a567-0e02b2c3d479" (version 4, hyphenated)
random_compact();                  // "f47ac10b58cc4372a5670e02b2c3d479" (version 4, no hyphens)
ordered();                         // "0190b8a4-7c3e-7b1a-9f60-2c1d4e5f6a7b" (version 7, time-ordered)
ordered_compact();                 // same, 32 chars without hyphens
named(NAMESPACE_DNS, "example.com"); // "cfbff0d1-9375-5685-968c-48ce8b15ae17" (version 5, deterministic)
nil();                             // "00000000-0000-0000-0000-000000000000"
is_valid("F47AC10B58CC4372A5670E02B2C3D479");          // true
normalize("F47AC10B58CC4372A5670E02B2C3D479");         // Some("f47ac10b-58cc-4372-a567-0e02b2c3d479")
```

## Behavior notes

- **`random` / `random_compact`** — random (version 4) UUID. Suitable for general identifiers; not sortable.
- **`ordered` / `ordered_compact`** — time-ordered (version 7) UUID. The leading 48 bits are the Unix timestamp in milliseconds, so string order roughly follows creation time; good for primary keys and index-friendly IDs.
- **`named(namespace, name)`** — deterministic version 5 (SHA-1) UUID: the same namespace and name always produce the same UUID. Use the exported `NAMESPACE_DNS`, `NAMESPACE_URL`, `NAMESPACE_OID`, `NAMESPACE_X500`, or any `Uuid` you build yourself.
- **`named_legacy(namespace, name)`** — version 3 (MD5), kept for compatibility with existing data; prefer `named` for new identifiers.
- **`is_valid`** accepts every format recognized by `uuid` parsing: hyphenated (36 chars), compact (32 hex digits), braced, and `urn:uuid:` prefixed; letter case is ignored.
- **`normalize`** returns the canonical hyphenated lowercase form, or `None` for invalid input.
- **Panics**: the random and time-ordered generators draw from the operating system random source and panic only if the `uuid` crate cannot obtain randomness (practically never on supported platforms).

## API

Full function table and source layout: [index.md](index.md)

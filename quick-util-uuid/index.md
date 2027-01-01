# Module Index

Crate: `quick-util-uuid`  
Role: UUID generation and text helpers built on the `uuid` crate.  
Conventions: every generator returns lowercase `String`; helpers are infallible (`bool` / `Option<String>`). Functions are named by meaning, not version number. `Uuid` is re-exported from `uuid`.

## Source layout

| File | Responsibility |
| --- | --- |
| `src/lib.rs` | Crate entry, module declarations, root re-exports (`Uuid`, namespaces, functions) |
| `src/generate.rs` | `random`, `random_compact`, `ordered`, `ordered_compact`, `named`, `named_legacy`, `nil`, namespace constants |
| `src/parse.rs` | `is_valid`, `normalize` |
| `src/test_support.rs` | Test helpers only (`cfg(test)`) |

## Public API

### generate

| Function | Version | Output | Purpose |
| --- | --- | --- | --- |
| `random() -> String` | v4 | 36-char hyphenated lowercase | Random UUID; general-purpose identifier |
| `random_compact() -> String` | v4 | 32-char lowercase hex | Random UUID without hyphens |
| `ordered() -> String` | v7 | 36-char hyphenated lowercase | Time-ordered UUID (millisecond timestamp prefix); string order follows creation time |
| `ordered_compact() -> String` | v7 | 32-char lowercase hex | Time-ordered UUID without hyphens |
| `named(namespace: Uuid, name: &str) -> String` | v5 | 36-char hyphenated lowercase | Deterministic UUID from namespace + name (SHA-1); same input → same output |
| `named_legacy(namespace: Uuid, name: &str) -> String` | v3 | 36-char hyphenated lowercase | Deterministic UUID from namespace + name (MD5); compatibility only |
| `nil() -> String` | — | `00000000-0000-0000-0000-000000000000` | The all-zero UUID |

Namespace constants (type `Uuid`): `NAMESPACE_DNS`, `NAMESPACE_URL`, `NAMESPACE_OID`, `NAMESPACE_X500`.

### parse

| Function | Purpose |
| --- | --- |
| `is_valid(text: &str) -> bool` | True for any `uuid`-parseable form: hyphenated, compact, braced, `urn:uuid:`, case-insensitive |
| `normalize(text: &str) -> Option<String>` | Canonical hyphenated lowercase text, or `None` when invalid |

### re-exports

| Item | Source |
| --- | --- |
| `Uuid` | `uuid::Uuid`, usable as a `named` / `named_legacy` namespace or to build custom IDs |

## Behavior / edge cases

- `random*` draws from the operating system random source via `uuid` (`v4` feature with RNG); `ordered*` uses `uuid`'s `now_v7` (`v7` feature); both panic only if `uuid` cannot obtain randomness.
- `named` / `named_legacy` encode `name` as UTF-8 bytes; unknown namespaces are allowed (any `Uuid` works).
- `is_valid` returns `false` for empty, truncated, over-long, or non-hex text; `normalize` returns `None` for the same inputs.
- No file, configuration, or environment access anywhere in the crate.

## Tests

- `generate::test`: shapes and version/variant nibbles for `random*` / `ordered*`; uniqueness between calls; time ordering (with a 3 ms sleep) for both ordered variants; `named` / `named_legacy` known vectors (`example.com` under `NAMESPACE_DNS`) and namespace/name sensitivity; standard namespace constant values; `nil` value.
- `parse::test`: `is_valid` accepts hyphenated (upper/lower), compact, braced, and `urn:uuid:`; rejects empty, short, long, and non-hex; `normalize` canonicalizes upper/compact/braced and rejects garbage.
- Doc-tests: every public generation/parse function has a runnable example, including the known `named` vector.

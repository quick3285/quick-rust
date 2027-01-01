# Module Index

Package: `enctool`  
Role: CLI encryption/decryption tool over `quick-util-encrypt`.  
Binary: `enctool` (in `tool/enctool/`).  
Conventions: Base64 ciphertext on stdout; UTF-8 plain text on stdout; failures go to stderr with exit code 1 (clap usage errors exit 2).

## Source layout

| File | Responsibility |
| --- | --- |
| `src/main.rs` | clap CLI (`Cli`, `Algorithm`), `run` / `encrypt` / `decrypt`, PEM loading, AES key parsing, unit tests |
| `tests/cli.rs` | End-to-end tests invoking the built binary (`CARGO_BIN_EXE_enctool`) |

## CLI contract

```
enctool [-t <TYPE>] (-e <TEXT> | -d <TEXT>) [-k <KEY> | -f <PATH>]
```

| Flag | Type | Meaning |
| --- | --- | --- |
| `-t, --type` | `aes-gcm` (default) \| `aes-cbc` \| `rsa` | Cipher |
| `-e, --encrypt` | text | Plaintext to encrypt → Base64 ciphertext |
| `-d, --decrypt` | Base64 text | Ciphertext to decrypt → UTF-8 plaintext |
| `-k, --key` | inline text (optional for AES; required for `rsa` unless `-f`) | Inline only. RSA: inline PEM (`-----BEGIN`; hyphen values allowed). AES: full 32-byte key as hex/Base64 text (recommended; compatible with standard AES-256 keys), or short text of at most 32 bytes trimmed and padded at the end with ASCII spaces (`0x20`) to 32 bytes for convenience/obfuscation; omitted (with no `-f`) → built-in short key `quickkey1234567` (same as `quick-base-env`) |
| `-f, --key-file` | path (optional for AES; required for `rsa` unless `-k`) | Key file. AES: short text, hex/Base64 text, or 32 raw bytes. RSA: PEM file. Relative paths resolve against the working directory. Mutually exclusive with `-k` |
| `-h, --help` | — | Help with option list, algorithm descriptions, examples |
| `-V, --version` | — | Version |

Constraints enforced by clap: `-e` and `-d` conflict; one of them is required. `-k` and `-f` conflict. Keys are optional at parse time; `rsa` fails at runtime when both are missing.

## Flow

| Type | Encrypt | Decrypt |
| --- | --- | --- |
| `rsa` | `-f` read PEM file / `-k` inline PEM → `RsaPublicKey::from_pem`, else `RsaPrivateKey::from_pem().public_key()` → `oaep_encrypt` → Base64 | same key loading → `RsaPrivateKey::from_pem` → Base64 decode (whitespace stripped) → `oaep_decrypt` → UTF-8 |
| `aes-gcm` | `resolve_aes_key` (`-f` key file text/32 raw bytes; `-k` inline hex/Base64 or short text padded with spaces; neither → built-in short key) → `aes256_gcm_encrypt(key, plaintext, &[])` → Base64 | Base64 decode → `resolve_aes_key` → `aes256_gcm_decrypt` → UTF-8 |
| `aes-cbc` | `resolve_aes_key` → `aes256_cbc_encrypt` → Base64 | Base64 decode → `resolve_aes_key` → `aes256_cbc_decrypt` → UTF-8 |

Error mapping: all failures become `error: <message>` on stderr, exit code 1. Non-UTF-8 decrypted bytes yield `decrypted data is not valid UTF-8 text`.

## Dependencies

- `clap` (`derive` feature) — argument parsing, `-h/--help`, `-V/--version`
- `quick-util-encrypt` — RSA / AES operations and PEM handling (in-memory)
- `quick-util-encode` — Base64 and hex helpers

## Tests

- Unit (`src/main.rs`): argument parsing (default `aes-gcm`, `-k`/`-f` fields and conflict, missing operation, inline PEM starting with `-`), AES key parsing (full hex/Base64 keys, short keys padded with spaces, over-length rejection), AES-GCM and AES-CBC round trips with full, short, and default keys, RSA inline-PEM round trip, missing-file/missing-key and short-key-with-rsa errors.
- Integration (`tests/cli.rs`): `-h` and `--help` output contains usage, all flags, algorithm names, and examples; default `aes-gcm` + built-in key round trip and key mismatch; short keys padded with spaces; AES key from `-f` hex, short-text, and 32-byte raw key files plus missing-file error; RSA round trip with `-f` PEM key files; AES-GCM/AES-CBC round trips; Base64 whitespace stripping; non-zero exit with stderr messages for wrong key, conflicting `-e`/`-d`, conflicting `-k`/`-f`, and `rsa` without a key.

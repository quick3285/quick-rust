# enctool

Command-line encryption/decryption helper built on [`quick-util-encrypt`](../../quick-util-encrypt/README.md). It supports AES-256-GCM (default), AES-256-CBC, and RSA-OAEP.

```
enctool [-t <TYPE>] (-e <TEXT> | -d <TEXT>) [-k <KEY> | -f <PATH>]
```

- Defaults match [`quick-base-env`](../../quick-base-env/README.md): the default type is `aes-gcm`, and when neither `-k` nor `-f` is given for AES types the built-in short key is padded with spaces to 32 bytes, so `enctool -e "secret"` produces a value that works directly in `env.toml` as `@enc(<Base64>)` or `@enc(<Base64>, aes-gcm)`.
- `-k` takes inline key material only; `-f` takes a path to a key file. The two options are mutually exclusive.
- Encryption prints Base64 ciphertext to stdout.
- Decryption takes Base64 ciphertext (whitespace is ignored) and prints UTF-8 plain text.
- `-h` / `--help` prints usage, options, algorithm descriptions, and examples.

## Install / build

```bash
cargo build -p enctool --release
# binary: target/release/enctool
```

Or run directly from the workspace:

```bash
cargo run -q -p enctool -- -h
```

## Options

| Option | Description |
| --- | --- |
| `-t, --type <TYPE>` | Algorithm: `aes-gcm` (default), `aes-cbc`, or `rsa` |
| `-e, --encrypt <TEXT>` | Encrypt `TEXT`, print Base64 ciphertext |
| `-d, --decrypt <TEXT>` | Decrypt Base64 `TEXT`, print UTF-8 plain text |
| `-k, --key <KEY>` | Inline key material: optional for AES (omit to use the built-in default key); required for `rsa` unless `-f` is given (inline PEM) |
| `-f, --key-file <PATH>` | Path to a key file: AES key file (short text, hex/Base64 text, or 32 raw bytes) or RSA PEM file; mutually exclusive with `-k` |
| `-h, --help` | Print help |
| `-V, --version` | Print version |

`-e` and `-d` are mutually exclusive and one of them is required. `-k` and `-f` are mutually exclusive.

## Defaults and key rules

These match `quick-base-env`:

- Default type: `aes-gcm`. Default key (when neither `-k` nor `-f` is given for `aes-gcm`/`aes-cbc`): the built-in short key `quickkey1234567`, padded at the end with 17 spaces to 32 bytes — the same key `quick-base-env` uses as its fallback. It provides obfuscation only; pass `-k`/`-f` for real secrets.
- AES key material via `-k`: inline text only — a full 32-byte key (64 hex characters or Base64 text), or a short key text of at most 32 bytes. **A 32-byte key is recommended** for real secrets and stays compatible with standard AES-256 keys; short keys are a convenience mainly useful for obfuscation. Short text is trimmed and padded at the end with ASCII spaces (`0x20`) to 32 bytes, so `"abc"` becomes `abc` + 29 spaces. Both AES types share this rule; keys longer than 32 bytes are rejected.
- AES key material via `-f`: a key file containing hex/Base64 text, short text of at most 32 bytes, or 32 raw bytes.
- RSA key material: via `-f`, a PEM file path (public key for `-e`, private key for `-d`; a private key is also accepted for `-e`, its public part is derived); via `-k`, inline PEM text containing `-----BEGIN`. One of `-k`/`-f` is required for `rsa`, and short space-padded keys only apply to `aes-gcm`/`aes-cbc`.

## Examples

### RSA-OAEP (SHA-256)

```bash
# Encrypt with a public key file (or a private key: its public part is derived)
enctool -t rsa -e "hello" -f public.pem

# Decrypt with the private key file; input is the Base64 ciphertext printed above
enctool -t rsa -d "Base64Ciphertext..." -f private.pem
```

- RSA key files are read as PEM text from the path given to `-f`; `-k` accepts inline PEM text (containing `-----BEGIN`, useful for quoting keys in scripts).
- Private keys may be PKCS#8 or PKCS#1; public keys may be SPKI or PKCS#1.
- Plaintext length is limited by the key size (for a 2048-bit key, OAEP-SHA256 allows up to 190 bytes).
- For long data use AES and wrap the AES key with RSA.

### AES-256-GCM / AES-256-CBC

```bash
# Default type aes-gcm + built-in short key (usable directly in env.toml as @enc(<base64>, aes-gcm))
enctool -e "hello"
enctool -d "Base64Ciphertext..."

# Short key: trimmed, padded at the end with spaces to 32 bytes
enctool -e "hello" -k quickkey1234567
enctool -e "hello" -k abc

# Full 32-byte key: 64 hex chars or Base64 text
enctool -t aes-gcm -e "hello" -k 000102030405060708090a0b0c0d0e0f101112131415161718191a1b1c1d1e1f
enctool -d "Base64Ciphertext..." -k 000102030405060708090a0b0c0d0e0f101112131415161718191a1b1c1d1e1f

# Key from a file (short text, hex/Base64 text, or 32 raw bytes)
enctool -t aes-cbc -e "hello" -f env.key
```

- `aes-gcm` is authenticated (tampering or a wrong key fails decryption) and is the recommended AES mode.
- `aes-cbc` is provided for compatibility only: it uses PKCS#7 padding and has no authentication.

## Behavior notes

- Exit code `0` on success with the result on stdout; on failure the error message is printed to stderr as `error: ...` with exit code `1` (argument errors from `-h`-style parsing exit with clap's code `2`).
- Decrypted bytes that are not valid UTF-8 are rejected with an error; plaintext input is treated as UTF-8 bytes.
- No configuration files or environment variables are required.

## Source layout

- `src/main.rs` — CLI definition (clap), `encrypt` / `decrypt` logic, unit tests.
- `tests/cli.rs` — end-to-end tests running the built binary (`-h`/`--help`, RSA and AES round trips, error paths).

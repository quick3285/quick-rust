# quick-util-encrypt

Stateless encryption, hashing, and message authentication helpers for server-side development: MD5 / SHA-1 / SHA-256 / SHA-512 digests, HMAC, AES-GCM and AES-CBC, RSA (OAEP, PKCS#1 v1.5, PSS, PEM parsing in memory), and secure random bytes.

This is a base utility crate: it performs **no file or configuration I/O** and never touches the environment. Keys are supplied as byte slices or in-memory PEM text (or generated), and every fallible operation reports `EncryptError` (implements `std::error::Error`) instead of panicking.

## Install

```toml
[dependencies]
quick-util-encrypt = { path = "quick-util-encrypt" }
```

## Quick start

```rust
use quick_util_encrypt::{
    aes256_gcm_decrypt, aes256_gcm_encrypt, generate_rsa_keypair, hmac_sha256,
    random_bytes, sha256, verify_hmac_sha256, EncryptError, RsaPrivateKey, RsaPublicKey,
};

fn run() -> Result<(), EncryptError> {
// Digests return raw bytes; encode them with quick-util-encode when text is needed.
let digest = sha256("hello");                                  // [u8; 32]

// HMAC and constant-time verification (expected tag is raw bytes).
let key = random_bytes(32)?;
let tag = hmac_sha256(&key, b"payload");
assert!(verify_hmac_sha256(&key, b"payload", &tag));

// AES-256-GCM: output = 12-byte nonce || ciphertext || 16-byte tag.
let sealed = aes256_gcm_encrypt(&key, b"secret", b"aad")?;
let opened = aes256_gcm_decrypt(&key, &sealed, b"aad")?;
assert_eq!(opened, b"secret");

// RSA: keys come from PEM text in memory or from the generator.
let (private, public) = generate_rsa_keypair(2048)?;
let private_pem = private.to_pem()?;
let public_pem = public.to_pem()?;
let private = RsaPrivateKey::from_pem(&private_pem)?;
let public = RsaPublicKey::from_pem(&public_pem)?;

let wrapped = public.oaep_encrypt(b"session key")?;
assert_eq!(private.oaep_decrypt(&wrapped)?, b"session key");

let signature = private.pss_sign(b"message")?;
assert!(public.pss_verify(b"message", &signature)?);
Ok(())
}
```

## Behavior notes

### Hashing and HMAC

- `md5`, `sha1`, `sha256`, and `sha512` accept anything that is `AsRef<[u8]>` (byte slices, `&str`, `String`) and return fixed-size raw arrays (`[u8; 16]`, `[u8; 20]`, `[u8; 32]`, `[u8; 64]`). Convert to hex or Base64 with `quick-util-encode` (`hex_encode(&sha256(data))`).
- MD5 and SHA-1 are **not** collision resistant and are provided only for compatibility with existing protocols; do not use them for new signatures or password storage.
- `hmac_md5` / `hmac_sha1` / `hmac_sha256` / `hmac_sha512` return the raw tag bytes; keys of any length are accepted. `verify_hmac_*` recompute the tag and compare it with `expected` in constant time (`expected` is the raw tag, not its hex/Base64 text), returning `false` on any mismatch including wrong tag length.
- Passwords are not hashed here; use a dedicated password-hashing scheme (Argon2, bcrypt) for credential storage.

### AES

| Function | Key length | Output layout |
| --- | --- | --- |
| `aes128_gcm_encrypt` / `aes128_gcm_decrypt` | 16 bytes | `nonce (12) || ciphertext || tag (16)` |
| `aes256_gcm_encrypt` / `aes256_gcm_decrypt` | 32 bytes | `nonce (12) || ciphertext || tag (16)` |
| `aes128_cbc_encrypt` / `aes128_cbc_decrypt` | 16 bytes | `iv (16) || ciphertext` (PKCS#7 padding) |
| `aes256_cbc_encrypt` / `aes256_cbc_decrypt` | 32 bytes | `iv (16) || ciphertext` (PKCS#7 padding) |

- **AES-GCM** is the recommended mode. Every encryption generates a fresh 12-byte nonce from the operating system random source and prepends it to the output, so decryption needs only the key. The `aad` argument is authenticated but not encrypted; pass `&[]` when unused, and pass the identical value when decrypting. Any key mismatch, wrong `aad`, or modified ciphertext returns `EncryptError::DecryptFailed`.
- **AES-CBC** is provided for compatibility with existing protocols. It does **not** authenticate the ciphertext, so it cannot detect tampering or wrong keys reliably; prefer AES-GCM unless an external protocol requires CBC.

### RSA

- Private keys parse from PKCS#8 (`-----BEGIN PRIVATE KEY-----`) or PKCS#1 (`-----BEGIN RSA PRIVATE KEY-----`) PEM text; public keys parse from SubjectPublicKeyInfo (`-----BEGIN PUBLIC KEY-----`) or PKCS#1 (`-----BEGIN RSA PUBLIC KEY-----`) PEM text. `to_pem` exports PKCS#8 private keys and SPKI public keys with LF line endings. PEM handling is purely in memory — this crate never opens files; reading or storing key files is the caller's responsibility.
- `oaep_encrypt` / `oaep_decrypt` use RSA-OAEP with SHA-256 for both the label hash and MGF1. The maximum plaintext length is `k - 2 * 32 - 2` bytes (`RsaPublicKey::oaep_max_plaintext_len`); for larger payloads, encrypt the data with AES-GCM and wrap only the AES key with RSA. OAEP decryption failure returns `EncryptError::DecryptFailed` without distinguishing wrong key from corrupted input.
- `pkcs1v15_sign` / `pkcs1v15_verify` and `pss_sign` / `pss_verify` use SHA-256; PSS uses a salt length equal to the SHA-256 output size (32 bytes). Verification functions return `Ok(true)` for a valid signature and `Ok(false)` for an invalid one; `Err` indicates the operation itself could not be performed.
- `generate_rsa_keypair(bits)` generates a key from the operating system random source; `bits` must be at least 1024, and 2048 or 3072 is recommended. The pair is returned as `(private, public)`.

### Randomness and comparison

- `random_bytes(len)` fills a new vector from the operating system's secure random source and fails with `EncryptError::RandomUnavailable` when the source is unavailable.
- `constant_time_eq` compares two byte slices without leaking their contents through timing; different lengths are unequal.

### Errors

| Variant | Meaning |
| --- | --- |
| `EncryptError::InvalidKeyLength { algorithm, expected, actual }` | AES key length does not match the selected algorithm |
| `EncryptError::InvalidCiphertext { algorithm, reason }` | Ciphertext is too short or not block-aligned |
| `EncryptError::EncryptFailed { algorithm }` | Encryption failed (for example input too long for the mode) |
| `EncryptError::DecryptFailed { algorithm }` | GCM authentication, CBC padding, or RSA-OAEP decryption failed |
| `EncryptError::InvalidKey { message }` | PEM text could not be parsed or a key could not be exported |
| `EncryptError::KeyGeneration { message }` | RSA key size rejected or generation failed |
| `EncryptError::MessageTooLong { max, actual }` | Plaintext exceeds the RSA-OAEP limit for the key |
| `EncryptError::RsaOperation { message }` | Other RSA failure (signing, verification infrastructure) |
| `EncryptError::RandomUnavailable { message }` | Operating system random source failed |

## API

Full type and function tables: [index.md](index.md)

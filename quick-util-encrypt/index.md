# Module Index

Crate: `quick-util-encrypt`  
Role: stateless hashing, HMAC, AES, RSA, and randomness utilities for server-side development.  
Conventions: base module — never reads files or configuration and performs no I/O; keys and PEM text are passed in memory; failures are reported through `EncryptError` (implements `std::error::Error`); functions never panic.

## Source layout

| File | Responsibility |
| --- | --- |
| `src/lib.rs` | Crate entry, module declarations, root re-exports |
| `src/error.rs` | `EncryptError` definition and `Display` |
| `src/hash.rs` | MD5, SHA-1, SHA-256, SHA-512 digest functions |
| `src/hmac.rs` | HMAC-MD5 / SHA-1 / SHA-256 / SHA-512 and constant-time verification |
| `src/aes.rs` | AES-128/256-GCM (AEAD) and AES-128/256-CBC (PKCS#7) |
| `src/rsa.rs` | `RsaPublicKey` / `RsaPrivateKey`, PEM parsing/export, OAEP, PKCS#1 v1.5 and PSS signatures, key generation |
| `src/random.rs` | `random_bytes`, `constant_time_eq` |
| `src/test_support.rs` | Test helpers only (`cfg(test)`) |
| `tests/fixtures/*.pem` | RSA key fixtures embedded at compile time by unit tests (`include_str!`) |

## Public API

### error

| Type | Purpose |
| --- | --- |
| `EncryptError::InvalidKeyLength { algorithm, expected, actual }` | AES key length does not match the algorithm |
| `EncryptError::InvalidCiphertext { algorithm, reason }` | Ciphertext too short or not block-aligned |
| `EncryptError::EncryptFailed { algorithm }` | Encryption failed (for example input too long) |
| `EncryptError::DecryptFailed { algorithm }` | GCM authentication, CBC padding, or RSA-OAEP decryption failed |
| `EncryptError::InvalidKey { message }` | PEM parsing or key export failed |
| `EncryptError::KeyGeneration { message }` | RSA key size rejected or generation failed |
| `EncryptError::MessageTooLong { max, actual }` | Plaintext exceeds RSA-OAEP limit |
| `EncryptError::RsaOperation { message }` | Other RSA failure |
| `EncryptError::RandomUnavailable { message }` | OS random source failed |

### hash

| Function | Purpose |
| --- | --- |
| `md5(data) -> [u8; 16]` | MD5 digest (legacy compatibility only) |
| `sha1(data) -> [u8; 20]` | SHA-1 digest (legacy compatibility only) |
| `sha256(data) -> [u8; 32]` | SHA-256 digest |
| `sha512(data) -> [u8; 64]` | SHA-512 digest |

Inputs are `impl AsRef<[u8]>`; outputs are raw digest bytes (encode with `quick-util-encode` for hex/Base64).

### hmac

| Function | Purpose |
| --- | --- |
| `hmac_md5(key, data) -> [u8; 16]` | HMAC-MD5 tag (legacy compatibility only) |
| `hmac_sha1(key, data) -> [u8; 20]` | HMAC-SHA1 tag (legacy compatibility only) |
| `hmac_sha256(key, data) -> [u8; 32]` | HMAC-SHA256 tag |
| `hmac_sha512(key, data) -> [u8; 64]` | HMAC-SHA512 tag |
| `verify_hmac_md5(key, data, expected) -> bool` | Constant-time tag check (raw tag bytes) |
| `verify_hmac_sha1(key, data, expected) -> bool` | Constant-time tag check (raw tag bytes) |
| `verify_hmac_sha256(key, data, expected) -> bool` | Constant-time tag check (raw tag bytes) |
| `verify_hmac_sha512(key, data, expected) -> bool` | Constant-time tag check (raw tag bytes) |

Keys of any length are accepted. Verification returns `false` for mismatches and wrong-length `expected`.

### aes

| Function | Key length | Output / input layout |
| --- | --- | --- |
| `aes128_gcm_encrypt(key, plaintext, aad) -> Result<Vec<u8>, EncryptError>` | 16 | `nonce (12) \|\| ciphertext \|\| tag (16)` |
| `aes128_gcm_decrypt(key, ciphertext, aad) -> Result<Vec<u8>, EncryptError>` | 16 | same layout |
| `aes256_gcm_encrypt(key, plaintext, aad) -> Result<Vec<u8>, EncryptError>` | 32 | `nonce (12) \|\| ciphertext \|\| tag (16)` |
| `aes256_gcm_decrypt(key, ciphertext, aad) -> Result<Vec<u8>, EncryptError>` | 32 | same layout |
| `aes128_cbc_encrypt(key, plaintext) -> Result<Vec<u8>, EncryptError>` | 16 | `iv (16) \|\| ciphertext` (PKCS#7) |
| `aes128_cbc_decrypt(key, ciphertext) -> Result<Vec<u8>, EncryptError>` | 16 | same layout |
| `aes256_cbc_encrypt(key, plaintext) -> Result<Vec<u8>, EncryptError>` | 32 | `iv (16) \|\| ciphertext` (PKCS#7) |
| `aes256_cbc_decrypt(key, ciphertext) -> Result<Vec<u8>, EncryptError>` | 32 | same layout |

GCM generates a fresh 12-byte nonce per call and requires the same `aad` for decryption (`&[]` when unused). CBC generates a fresh 16-byte IV per call and is unauthenticated; prefer GCM unless required for compatibility. Key length failures return `InvalidKeyLength`; shape failures return `InvalidCiphertext`; authentication/padding failures return `DecryptFailed`.

### rsa

| Type / Function | Purpose |
| --- | --- |
| `RsaPublicKey::from_pem(pem) -> Result<Self, EncryptError>` | Parse SPKI or PKCS#1 public key PEM text in memory |
| `RsaPublicKey::to_pem(&self) -> Result<String, EncryptError>` | Export SPKI PEM (LF line endings) |
| `RsaPublicKey::oaep_max_plaintext_len(&self) -> usize` | `k - 2 * 32 - 2` bytes |
| `RsaPublicKey::oaep_encrypt(&self, plaintext) -> Result<Vec<u8>, EncryptError>` | RSA-OAEP with SHA-256 / MGF1-SHA256, OS RNG |
| `RsaPublicKey::pkcs1v15_verify(&self, message, signature) -> Result<bool, EncryptError>` | Verify PKCS#1 v1.5 signature with SHA-256; `Ok(false)` when invalid |
| `RsaPublicKey::pss_verify(&self, message, signature) -> Result<bool, EncryptError>` | Verify PSS signature with SHA-256 and 32-byte salt; `Ok(false)` when invalid |
| `RsaPrivateKey::from_pem(pem) -> Result<Self, EncryptError>` | Parse PKCS#8 or PKCS#1 private key PEM text in memory |
| `RsaPrivateKey::to_pem(&self) -> Result<String, EncryptError>` | Export PKCS#8 PEM (LF line endings) |
| `RsaPrivateKey::public_key(&self) -> RsaPublicKey` | Derive the matching public key |
| `RsaPrivateKey::oaep_decrypt(&self, ciphertext) -> Result<Vec<u8>, EncryptError>` | RSA-OAEP decryption with SHA-256 / MGF1-SHA256 |
| `RsaPrivateKey::pkcs1v15_sign(&self, message) -> Result<Vec<u8>, EncryptError>` | Sign with PKCS#1 v1.5 and SHA-256 (blinded) |
| `RsaPrivateKey::pss_sign(&self, message) -> Result<Vec<u8>, EncryptError>` | Sign with PSS, SHA-256, 32-byte salt, OS RNG |
| `generate_rsa_keypair(bits) -> Result<(RsaPrivateKey, RsaPublicKey), EncryptError>` | Generate a key pair from OS RNG; `bits >= 1024` |

Keys are plain in-memory values (`Clone`); no file or configuration access. PEM parse failures return `InvalidKey`, plaintext over the OAEP limit returns `MessageTooLong { max, actual }`, OAEP decryption failures return `DecryptFailed { algorithm: "rsa-oaep-sha256" }`, and other RSA failures return `RsaOperation` or `RandomUnavailable`.

### random

| Function | Purpose |
| --- | --- |
| `random_bytes(len) -> Result<Vec<u8>, EncryptError>` | OS secure random bytes (`RandomUnavailable` on failure) |
| `constant_time_eq(left, right) -> bool` | Constant-time slice comparison; unequal lengths are unequal |

## Tests

Unit tests live inside each module: known-answer vectors for hashes and HMACs (composed with `quick-util-encode`'s `hex_encode`), AES-GCM/CBC round trips and tamper/shape/key error paths, RSA parsing of PKCS#8 / PKCS#1 / SPKI / PKCS#1 public fixtures, OAEP round trip and limit enforcement, PKCS#1 v1.5 and PSS sign/verify with tampered message/signature rejection, key generation (1024-bit) round trip, and invalid key size rejection. The crate root doctest exercises random key generation, AES-GCM, SHA-256, and HMAC end to end.

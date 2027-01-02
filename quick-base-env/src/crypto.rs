//! Decryption of `@enc(...)` configuration values.
//!
//! Any whole string value that starts with `@enc` (leading and trailing
//! whitespace is ignored) is decrypted during loading. Accepted forms, with
//! whitespace around arguments ignored:
//!
//! - `@enc(ciphertext)` — default scheme (`aes-gcm`) and default key
//! - `@enc(ciphertext, type)` — explicit scheme and default key
//! - `@enc(ciphertext, type:key)` — explicit scheme and field key
//!
//! An empty type (`@enc(ciphertext, :key)`) selects the default scheme.
//!
//! Schemes are `aes-gcm`, `aes-cbc`, and `rsa` (RSA-OAEP with SHA-256). The
//! default key priority (highest first) is: per-field key, `[env].keyFile`,
//! `[env].key`, the fallback key passed to initialization (`init_with_key` /
//! `EnvBuilder::key`), and the built-in default short key.
//!
//! AES keys accept three forms: a 32-byte key as 64 hex characters or Base64
//! text, 32 raw bytes from a key file, or a short key text of at most 32
//! bytes. A short key text is padded at the end with ASCII spaces (`0x20`)
//! to 32 bytes. RSA always requires a private key PEM.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use toml::Value;

use quick_util_encode::{base64_decode, hex_decode};
use quick_util_encrypt::{RsaPrivateKey, aes256_cbc_decrypt, aes256_gcm_decrypt};

use crate::error::EnvError;

/// Name of the `[env]` field holding inline key material.
pub(crate) const KEY_FIELD: &str = "key";
/// Name of the `[env]` field holding a path to key material.
pub(crate) const KEY_FILE_FIELD: &str = "keyFile";

const PREFIX: &str = "@enc";
const AES_KEY_LEN: usize = 32;

/// Built-in default short key text (`quickkey1234567`), padded with spaces to
/// 32 bytes when no key is configured. Shared with `enctool`.
pub(crate) const DEFAULT_KEY_TEXT: &str = "quickkey1234567";

/// Pads a short key text with ASCII spaces to the 32-byte AES-256 key length.
const fn pad_key(text: &str) -> [u8; AES_KEY_LEN] {
    let bytes = text.as_bytes();
    let mut key = [b' '; AES_KEY_LEN];
    let mut index = 0;
    while index < bytes.len() && index < AES_KEY_LEN {
        key[index] = bytes[index];
        index += 1;
    }
    key
}

/// Built-in default AES-256 key: [`DEFAULT_KEY_TEXT`] padded with spaces.
const DEFAULT_KEY: [u8; AES_KEY_LEN] = pad_key(DEFAULT_KEY_TEXT);

#[derive(Clone, Copy)]
enum Scheme {
    AesGcm,
    AesCbc,
    Rsa,
}

impl Scheme {
    fn parse(path: &str, text: &str) -> Result<Self, EnvError> {
        match text {
            "aes-gcm" => Ok(Self::AesGcm),
            "aes-cbc" => Ok(Self::AesCbc),
            "rsa" => Ok(Self::Rsa),
            other => Err(invalid_encrypted(
                path,
                format!("unsupported scheme '{other}'"),
            )),
        }
    }

    fn label(self) -> &'static str {
        match self {
            Self::AesGcm => "aes-gcm",
            Self::AesCbc => "aes-cbc",
            Self::Rsa => "rsa",
        }
    }
}

struct EncryptedValue<'a> {
    scheme: Scheme,
    payload: &'a str,
    key: Option<&'a str>,
}

enum DecryptionKey {
    Aes([u8; AES_KEY_LEN]),
    Rsa(Box<RsaPrivateKey>),
}

/// Replaces every `@enc(...)` string in `table` with its decrypted plaintext.
///
/// `init_key` is the fallback key text supplied at initialization; it is used
/// only when the configuration does not set `[env].keyFile` or `[env].key`.
/// `[env].files`, `[env].key`, and `[env].keyFile` are never decrypted.
pub(crate) fn decrypt_encrypted_values(
    table: &mut toml::Table,
    base_dir: &Path,
    init_key: Option<&str>,
) -> Result<(), EnvError> {
    if !has_encrypted(table) {
        return Ok(());
    }
    let global_key = load_global_key(table, base_dir, init_key)?;
    decrypt_table_at(table, "", &global_key)
}

fn has_encrypted(table: &toml::Table) -> bool {
    has_in_table(table, "")
}

fn has_in_table(table: &toml::Table, prefix: &str) -> bool {
    table.iter().any(|(key, value)| {
        if is_reserved(prefix, key) {
            return false;
        }
        let path = join_path(prefix, key);
        has_in_value(value, &path)
    })
}

fn has_in_value(value: &Value, path: &str) -> bool {
    match value {
        Value::String(text) => is_encrypted(text),
        Value::Array(items) => items
            .iter()
            .enumerate()
            .any(|(index, item)| has_in_value(item, &format!("{path}[{index}]"))),
        Value::Table(table) => has_in_table(table, path),
        _ => false,
    }
}

fn is_reserved(prefix: &str, key: &str) -> bool {
    prefix == "env" && (key == "files" || key == KEY_FIELD || key == KEY_FILE_FIELD)
}

fn is_encrypted(text: &str) -> bool {
    let trimmed = text.trim_start();
    let Some(rest) = trimmed.strip_prefix(PREFIX) else {
        return false;
    };
    rest.chars()
        .next()
        .is_none_or(|character| character == '(' || character.is_whitespace())
}

fn join_path(prefix: &str, key: &str) -> String {
    if prefix.is_empty() {
        key.to_string()
    } else {
        format!("{prefix}.{key}")
    }
}

fn load_global_key(
    table: &toml::Table,
    base_dir: &Path,
    init_key: Option<&str>,
) -> Result<DecryptionKey, EnvError> {
    if let Some(section) = table.get("env").and_then(Value::as_table) {
        if let Some(value) = section.get(KEY_FILE_FIELD) {
            let Value::String(text) = value else {
                return Err(invalid_key(format!(
                    "env.{KEY_FILE_FIELD} must be a string"
                )));
            };
            let trimmed = text.trim();
            if trimmed.is_empty() {
                return Err(invalid_key(format!(
                    "env.{KEY_FILE_FIELD} must not be empty"
                )));
            }
            let path = PathBuf::from(trimmed);
            let path = if path.is_absolute() {
                path
            } else {
                base_dir.join(path)
            };
            return load_key_file(path);
        }
        if let Some(value) = section.get(KEY_FIELD) {
            let Value::String(text) = value else {
                return Err(invalid_key(format!("env.{KEY_FIELD} must be a string")));
            };
            return parse_key_text(text).map_err(invalid_key);
        }
    }
    if let Some(text) = init_key {
        return parse_key_text(text).map_err(|message| invalid_key(format!("init key: {message}")));
    }
    Ok(default_key())
}

fn default_key() -> DecryptionKey {
    DecryptionKey::Aes(DEFAULT_KEY)
}

fn decrypt_table_at(
    table: &mut toml::Table,
    prefix: &str,
    global: &DecryptionKey,
) -> Result<(), EnvError> {
    for (key, value) in table.iter_mut() {
        if is_reserved(prefix, key) {
            continue;
        }
        let path = join_path(prefix, key);
        decrypt_value(value, &path, global)?;
    }
    Ok(())
}

fn decrypt_value(value: &mut Value, path: &str, global: &DecryptionKey) -> Result<(), EnvError> {
    match value {
        Value::String(text) if is_encrypted(text) => {
            *text = decrypt_text(path, text, global)?;
        }
        Value::Array(items) => {
            for (index, item) in items.iter_mut().enumerate() {
                decrypt_value(item, &format!("{path}[{index}]"), global)?;
            }
        }
        Value::Table(table) => decrypt_table_at(table, path, global)?,
        _ => {}
    }
    Ok(())
}

fn decrypt_text(path: &str, text: &str, global: &DecryptionKey) -> Result<String, EnvError> {
    let parsed = parse_encrypted(path, text)?;
    match parsed.key {
        Some(key_text) => {
            let key = parse_key_text(key_text)
                .map_err(|message| invalid_key(format!("key in {path}: {message}")))?;
            decrypt_payload(path, &parsed, &key)
        }
        None => decrypt_payload(path, &parsed, global),
    }
}

fn parse_encrypted<'a>(path: &str, text: &'a str) -> Result<EncryptedValue<'a>, EnvError> {
    let trimmed = text.trim();
    let rest = trimmed
        .strip_prefix(PREFIX)
        .ok_or_else(|| invalid_encrypted(path, "value must start with @enc"))?;
    let rest = rest.trim_start();
    let Some(inner) = rest.strip_prefix('(') else {
        return Err(invalid_encrypted(path, "expected '(' after @enc"));
    };
    let Some(inner) = inner.strip_suffix(')') else {
        return Err(invalid_encrypted(path, "expected ')' at the end"));
    };
    let args: Vec<&str> = inner.split(',').map(str::trim).collect();
    match args.as_slice() {
        [payload] => {
            if payload.is_empty() {
                return Err(invalid_encrypted(path, "missing ciphertext"));
            }
            Ok(EncryptedValue {
                scheme: Scheme::AesGcm,
                payload,
                key: None,
            })
        }
        [payload, spec] => {
            if payload.is_empty() {
                return Err(invalid_encrypted(path, "missing ciphertext"));
            }
            if spec.is_empty() {
                return Err(invalid_encrypted(path, "missing type or key"));
            }
            let (scheme, key) = match spec.split_once(':') {
                Some((scheme, key)) => {
                    let key = key.trim();
                    if key.is_empty() {
                        return Err(invalid_encrypted(path, "missing key after ':'"));
                    }
                    (scheme.trim(), Some(key))
                }
                None => (*spec, None),
            };
            let scheme = if scheme.is_empty() {
                Scheme::AesGcm
            } else {
                Scheme::parse(path, scheme)?
            };
            Ok(EncryptedValue {
                scheme,
                payload,
                key,
            })
        }
        _ => Err(invalid_encrypted(
            path,
            "expected @enc(ciphertext), @enc(ciphertext, type), or @enc(ciphertext, type:key)",
        )),
    }
}

fn decrypt_payload(
    path: &str,
    parsed: &EncryptedValue<'_>,
    key: &DecryptionKey,
) -> Result<String, EnvError> {
    let ciphertext = decode_ciphertext(path, parsed.payload)?;
    let plaintext = match parsed.scheme {
        Scheme::AesGcm => {
            let key = aes_key(key, path, parsed.scheme)?;
            aes256_gcm_decrypt(key, &ciphertext, &[])
                .map_err(|error| decrypt_failed(path, &error))?
        }
        Scheme::AesCbc => {
            let key = aes_key(key, path, parsed.scheme)?;
            aes256_cbc_decrypt(key, &ciphertext).map_err(|error| decrypt_failed(path, &error))?
        }
        Scheme::Rsa => {
            let DecryptionKey::Rsa(private) = key else {
                return Err(invalid_key(format!(
                    "{} value at {path} requires an RSA private key PEM",
                    parsed.scheme.label()
                )));
            };
            private
                .oaep_decrypt(&ciphertext)
                .map_err(|error| decrypt_failed(path, &error))?
        }
    };
    String::from_utf8(plaintext).map_err(|_| EnvError::DecryptionFailed {
        key: path.to_string(),
        message: "decrypted value is not UTF-8 text".to_string(),
    })
}

fn decode_ciphertext(path: &str, payload: &str) -> Result<Vec<u8>, EnvError> {
    let compact: String = payload
        .chars()
        .filter(|character| !character.is_whitespace())
        .collect();
    if compact.is_empty() {
        return Err(invalid_encrypted(path, "missing ciphertext"));
    }
    base64_decode(&compact).map_err(|_| invalid_encrypted(path, "ciphertext is not valid Base64"))
}

fn aes_key<'a>(
    key: &'a DecryptionKey,
    path: &str,
    scheme: Scheme,
) -> Result<&'a [u8; AES_KEY_LEN], EnvError> {
    match key {
        DecryptionKey::Aes(bytes) => Ok(bytes),
        DecryptionKey::Rsa(_) => Err(invalid_key(format!(
            "{} value at {path} requires an AES-256 key",
            scheme.label()
        ))),
    }
}

fn load_key_file(path: PathBuf) -> Result<DecryptionKey, EnvError> {
    let bytes = match fs::read(&path) {
        Ok(bytes) => bytes,
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            return Err(EnvError::FileNotFound { path });
        }
        Err(error) => {
            return Err(EnvError::Io {
                path,
                message: error.to_string(),
            });
        }
    };
    parse_key_bytes(bytes)
}

fn parse_key_bytes(bytes: Vec<u8>) -> Result<DecryptionKey, EnvError> {
    if let Ok(text) = std::str::from_utf8(&bytes) {
        let trimmed = text.trim();
        if !trimmed.starts_with("-----BEGIN") {
            match parse_key_text(trimmed) {
                Ok(key) => return Ok(key),
                Err(message) => {
                    if bytes.len() == AES_KEY_LEN {
                        return raw_aes_key(bytes);
                    }
                    return Err(invalid_key(message));
                }
            }
        }
        return parse_key_text(trimmed).map_err(invalid_key);
    }
    raw_aes_key(bytes)
}

fn raw_aes_key(bytes: Vec<u8>) -> Result<DecryptionKey, EnvError> {
    let length = bytes.len();
    let key: [u8; AES_KEY_LEN] = bytes.try_into().map_err(|_| {
        invalid_key(format!(
            "key file must contain a PEM private key or an AES-256 key, got {length} bytes"
        ))
    })?;
    Ok(DecryptionKey::Aes(key))
}

fn parse_key_text(text: &str) -> Result<DecryptionKey, String> {
    let trimmed = text.trim();
    if trimmed.starts_with("-----BEGIN") {
        let key = RsaPrivateKey::from_pem(trimmed)
            .map_err(|error| format!("cannot parse RSA private key: {error}"))?;
        return Ok(DecryptionKey::Rsa(Box::new(key)));
    }
    let compact: String = trimmed
        .chars()
        .filter(|character| !character.is_whitespace())
        .collect();
    if compact.is_empty() {
        return Err("key must not be empty".to_string());
    }
    if let Ok(bytes) = hex_decode(&compact)
        && bytes.len() == AES_KEY_LEN
    {
        return aes_key_from_bytes(bytes);
    }
    if let Ok(bytes) = base64_decode(&compact)
        && bytes.len() == AES_KEY_LEN
    {
        return aes_key_from_bytes(bytes);
    }
    padded_aes_key(trimmed).map(DecryptionKey::Aes)
}

/// Builds an AES-256 key from short text: at most 32 bytes, padded at the end
/// with ASCII spaces (`0x20`).
fn padded_aes_key(text: &str) -> Result<[u8; AES_KEY_LEN], String> {
    let bytes = text.as_bytes();
    if bytes.is_empty() {
        return Err("key must not be empty".to_string());
    }
    if bytes.len() > AES_KEY_LEN {
        return Err(format!(
            "key must be an RSA private key PEM, a 32-byte AES key (hex/Base64/32 raw bytes), \
             or short text of at most {AES_KEY_LEN} bytes, got {} bytes",
            bytes.len()
        ));
    }
    Ok(pad_key(text))
}

fn aes_key_from_bytes(bytes: Vec<u8>) -> Result<DecryptionKey, String> {
    let length = bytes.len();
    let key: [u8; AES_KEY_LEN] = bytes
        .try_into()
        .map_err(|_| format!("AES key must be {AES_KEY_LEN} bytes, got {length}"))?;
    Ok(DecryptionKey::Aes(key))
}

fn invalid_key(message: impl Into<String>) -> EnvError {
    EnvError::InvalidKey {
        message: message.into(),
    }
}

fn invalid_encrypted(key: &str, message: impl Into<String>) -> EnvError {
    EnvError::InvalidEncryptedValue {
        key: key.to_string(),
        message: message.into(),
    }
}

fn decrypt_failed(path: &str, error: &quick_util_encrypt::EncryptError) -> EnvError {
    EnvError::DecryptionFailed {
        key: path.to_string(),
        message: error.to_string(),
    }
}

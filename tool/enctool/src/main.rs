//! `enctool`: command-line encryption/decryption helper built on
//! `quick-util-encrypt`.
//!
//! Encrypt prints Base64 ciphertext; decrypt takes Base64 ciphertext and
//! prints UTF-8 plain text. The defaults match `quick-base-env`: the default
//! type is `aes-gcm` and the default key is the same built-in short key
//! (`quickkey1234567`, padded with spaces to 32 bytes). `-k/--key` takes
//! inline key material only (AES short text / 32-byte hex or Base64, or an
//! inline RSA PEM); `-f/--key-file` takes a path to a key file (AES key text
//! or 32 raw bytes, or an RSA PEM file). `-k` and `-f` are mutually exclusive.

use std::process::ExitCode;

use clap::{Parser, ValueEnum};
use quick_util_encode::{base64_decode, base64_encode, hex_decode};
use quick_util_encrypt::{
    RsaPrivateKey, RsaPublicKey, aes256_cbc_decrypt, aes256_cbc_encrypt, aes256_gcm_decrypt,
    aes256_gcm_encrypt,
};

/// Built-in default short key, identical to the default key of `quick-base-env`.
/// It is padded at the end with spaces to 32 bytes.
const DEFAULT_KEY_TEXT: &str = "quickkey1234567";
const AES_KEY_LEN: usize = 32;

/// Pads a short key text with ASCII spaces to the 32-byte AES key length.
fn pad_key(text: &str) -> [u8; AES_KEY_LEN] {
    let bytes = text.as_bytes();
    let mut key = [b' '; AES_KEY_LEN];
    let len = bytes.len().min(AES_KEY_LEN);
    key[..len].copy_from_slice(&bytes[..len]);
    key
}

/// Cipher algorithm selected with `-t/--type`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
enum Algorithm {
    /// AES-256-GCM (authenticated encryption, default); `-k` is a 32-byte key
    /// (hex/Base64/raw file), a short text padded with spaces, or omitted for
    /// the built-in default key.
    AesGcm,
    /// AES-256-CBC (legacy, no authentication); `-k` follows the same rules
    /// as `aes-gcm`.
    AesCbc,
    /// RSA-OAEP (SHA-256) with PEM keys: `-e` uses a public key (a private key
    /// is also accepted, its public part is derived), `-d` uses a private key.
    /// `-k` is required and must be a PEM file or inline PEM.
    Rsa,
}

/// Encrypt or decrypt text from the command line.
#[derive(Debug, Parser)]
#[command(
    name = "enctool",
    version,
    about = "Encrypt and decrypt text with AES or RSA",
    long_about = "Encrypt and decrypt text from the command line.\n\n\
        Encryption prints Base64 ciphertext; decryption takes Base64 ciphertext \
        (whitespace is ignored) and prints UTF-8 plain text.\n\n\
        Defaults match quick-base-env: -t defaults to aes-gcm and, when -k is \
        omitted for AES types, the built-in short key \"quickkey1234567\" is \
        padded with spaces to 32 bytes.\n\n\
        AES keys: -k takes inline key material (32 bytes as hex or Base64 text, \
        or short text of at most 32 bytes padded at the end with ASCII spaces); \
        -f takes a key file (hex/Base64 text, short text, or 32 raw bytes). \
        A 32-byte key is recommended for real secrets and is compatible with \
        standard AES-256 keys; short keys are a convenience fallback.\n\
        RSA keys: -k takes an inline PEM string; -f takes a PEM file path \
        (public key for encryption, private key for decryption).\n\
        -k and -f are mutually exclusive.",
    after_help = "Examples:\n  \
        enctool -e \"hello\"                      # default aes-gcm + built-in key\n  \
        enctool -d \"<base64>\"                   # decrypt with the same defaults\n  \
        enctool -e \"hello\" -k quickkey1234567\n  \
        enctool -e \"hello\" -k 000102030405060708090a0b0c0d0e0f101112131415161718191a1b1c1d1e1f\n  \
        enctool -t aes-cbc -e \"hello\" -f env.key\n  \
        enctool -t rsa -e \"hello\" -f public.pem\n  \
        enctool -t rsa -d \"<base64>\" -f private.pem"
)]
struct Cli {
    /// Algorithm to use
    #[arg(
        short = 't',
        long = "type",
        value_name = "TYPE",
        value_enum,
        default_value = "aes-gcm"
    )]
    algorithm: Algorithm,

    /// Encrypt TEXT and print Base64 ciphertext
    #[arg(
        short = 'e',
        long = "encrypt",
        value_name = "TEXT",
        conflicts_with = "decrypt",
        required_unless_present = "decrypt"
    )]
    encrypt: Option<String>,

    /// Decrypt Base64 TEXT and print UTF-8 plain text
    #[arg(
        short = 'd',
        long = "decrypt",
        value_name = "TEXT",
        conflicts_with = "encrypt"
    )]
    decrypt: Option<String>,

    /// Inline key material: AES short key or 32-byte hex/Base64; RSA inline PEM
    #[arg(
        short = 'k',
        long = "key",
        value_name = "KEY",
        conflicts_with = "key_file",
        allow_hyphen_values = true
    )]
    key: Option<String>,

    /// Key file path: AES key file (text or 32 raw bytes); RSA PEM key file
    #[arg(
        short = 'f',
        long = "key-file",
        value_name = "PATH",
        conflicts_with = "key"
    )]
    key_file: Option<String>,
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    match run(&cli) {
        Ok(output) => {
            println!("{output}");
            ExitCode::SUCCESS
        }
        Err(message) => {
            eprintln!("error: {message}");
            ExitCode::from(1)
        }
    }
}

fn run(cli: &Cli) -> Result<String, String> {
    let key = cli.key.as_deref();
    let key_file = cli.key_file.as_deref();
    if let Some(text) = &cli.encrypt {
        encrypt(cli.algorithm, text, key, key_file)
    } else if let Some(text) = &cli.decrypt {
        decrypt(cli.algorithm, text, key, key_file)
    } else {
        Err("either -e/--encrypt or -d/--decrypt is required".to_string())
    }
}

fn encrypt(
    algorithm: Algorithm,
    plaintext: &str,
    key_spec: Option<&str>,
    key_file: Option<&str>,
) -> Result<String, String> {
    let ciphertext = match algorithm {
        Algorithm::Rsa => {
            let pem = resolve_rsa_pem(key_spec, key_file)?;
            let public = rsa_public_key(&pem)?;
            public
                .oaep_encrypt(plaintext.as_bytes())
                .map_err(|error| format!("rsa encrypt failed: {error}"))?
        }
        Algorithm::AesGcm => {
            let key = resolve_aes_key(key_spec, key_file)?;
            aes256_gcm_encrypt(&key, plaintext.as_bytes(), &[])
                .map_err(|error| format!("aes-gcm encrypt failed: {error}"))?
        }
        Algorithm::AesCbc => {
            let key = resolve_aes_key(key_spec, key_file)?;
            aes256_cbc_encrypt(&key, plaintext.as_bytes())
                .map_err(|error| format!("aes-cbc encrypt failed: {error}"))?
        }
    };
    Ok(base64_encode(&ciphertext))
}

fn decrypt(
    algorithm: Algorithm,
    ciphertext: &str,
    key_spec: Option<&str>,
    key_file: Option<&str>,
) -> Result<String, String> {
    let data = decode_base64_text(ciphertext)?;
    let plaintext = match algorithm {
        Algorithm::Rsa => {
            let pem = resolve_rsa_pem(key_spec, key_file)?;
            let private = RsaPrivateKey::from_pem(&pem)
                .map_err(|error| format!("cannot load RSA private key: {error}"))?;
            private
                .oaep_decrypt(&data)
                .map_err(|error| format!("rsa decrypt failed: {error}"))?
        }
        Algorithm::AesGcm => {
            let key = resolve_aes_key(key_spec, key_file)?;
            aes256_gcm_decrypt(&key, &data, &[])
                .map_err(|error| format!("aes-gcm decrypt failed: {error}"))?
        }
        Algorithm::AesCbc => {
            let key = resolve_aes_key(key_spec, key_file)?;
            aes256_cbc_decrypt(&key, &data)
                .map_err(|error| format!("aes-cbc decrypt failed: {error}"))?
        }
    };
    String::from_utf8(plaintext).map_err(|_| "decrypted data is not valid UTF-8 text".to_string())
}

fn resolve_rsa_pem(key_spec: Option<&str>, key_file: Option<&str>) -> Result<String, String> {
    if let Some(inline) = key_spec {
        if inline.contains("-----BEGIN") {
            return Ok(inline.to_string());
        }
        return Err(
            "-k/--key for rsa takes inline PEM text; use -f/--key-file for a key file \
             (space-padded short keys only apply to aes-gcm/aes-cbc)"
                .to_string(),
        );
    }
    let Some(path) = key_file else {
        return Err("rsa requires -k/--key (inline PEM) or -f/--key-file (PEM file)".to_string());
    };
    let bytes =
        std::fs::read(path).map_err(|error| format!("cannot read key file '{path}': {error}"))?;
    let text =
        String::from_utf8(bytes).map_err(|_| format!("key file '{path}' is not PEM text"))?;
    let trimmed = text.trim();
    if !trimmed.starts_with("-----BEGIN") {
        return Err(format!("key file '{path}' does not contain a PEM key"));
    }
    Ok(trimmed.to_string())
}

fn rsa_public_key(pem: &str) -> Result<RsaPublicKey, String> {
    match RsaPublicKey::from_pem(pem) {
        Ok(key) => Ok(key),
        Err(public_error) => match RsaPrivateKey::from_pem(pem) {
            Ok(private) => Ok(private.public_key()),
            Err(_) => Err(format!("cannot load RSA public key: {public_error}")),
        },
    }
}

/// Resolves the AES-256 key: `-f` reads a key file (hex/Base64 text, short
/// text, or 32 raw bytes); `-k` takes inline text (a 32-byte hex/Base64 key or
/// short text padded with spaces); with neither, the built-in default short
/// key is used.
fn resolve_aes_key(
    key_spec: Option<&str>,
    key_file: Option<&str>,
) -> Result<[u8; AES_KEY_LEN], String> {
    if let Some(path) = key_file {
        let bytes = std::fs::read(path)
            .map_err(|error| format!("cannot read key file '{path}': {error}"))?;
        if let Ok(text) = std::str::from_utf8(&bytes) {
            if let Some(key) = full_aes_key(text) {
                return Ok(key);
            }
            if let Ok(key) = short_aes_key(text.trim()) {
                return Ok(key);
            }
        }
        let length = bytes.len();
        let key: [u8; AES_KEY_LEN] = bytes.try_into().map_err(|_| {
            format!(
                "key file '{path}' must contain a 32-byte AES key (hex/Base64 text, \
                 short text of at most {AES_KEY_LEN} bytes, or 32 raw bytes), got {length} bytes"
            )
        })?;
        return Ok(key);
    }
    let Some(spec) = key_spec else {
        return short_aes_key(DEFAULT_KEY_TEXT);
    };
    if let Some(key) = full_aes_key(spec) {
        return Ok(key);
    }
    short_aes_key(spec.trim())
}

/// Parses a full 32-byte AES key encoded as hex or Base64 text.
fn full_aes_key(spec: &str) -> Option<[u8; AES_KEY_LEN]> {
    let compact: String = spec
        .chars()
        .filter(|character| !character.is_whitespace())
        .collect();
    if compact.is_empty() {
        return None;
    }
    if let Ok(bytes) = hex_decode(&compact)
        && let Ok(key) = <[u8; AES_KEY_LEN]>::try_from(bytes)
    {
        return Some(key);
    }
    if let Ok(bytes) = base64_decode(&compact)
        && let Ok(key) = <[u8; AES_KEY_LEN]>::try_from(bytes)
    {
        return Some(key);
    }
    None
}

/// Builds a 32-byte AES key from short text (at most 32 bytes) by padding the
/// end with ASCII spaces.
fn short_aes_key(text: &str) -> Result<[u8; AES_KEY_LEN], String> {
    let bytes = text.as_bytes();
    if bytes.is_empty() {
        return Err("key must not be empty".to_string());
    }
    if bytes.len() > AES_KEY_LEN {
        return Err(format!(
            "key must be a 32-byte AES key (hex/Base64/32 raw bytes) or a short text of at most \
             {AES_KEY_LEN} bytes, got {} bytes",
            bytes.len()
        ));
    }
    Ok(pad_key(text))
}

fn decode_base64_text(text: &str) -> Result<Vec<u8>, String> {
    let compact: String = text.chars().filter(|ch| !ch.is_whitespace()).collect();
    base64_decode(&compact).map_err(|_| "ciphertext is not valid Base64".to_string())
}

#[cfg(test)]
mod test {
    use super::*;

    fn parse(args: &[&str]) -> Result<Cli, String> {
        Cli::try_parse_from(args).map_err(|error| error.to_string())
    }

    #[test]
    fn parses_rsa_encrypt_arguments() -> Result<(), String> {
        let cli = parse(&["enctool", "-t", "rsa", "-e", "hello", "-f", "public.pem"])?;
        assert_eq!(cli.algorithm, Algorithm::Rsa);
        assert_eq!(cli.encrypt.as_deref(), Some("hello"));
        assert_eq!(cli.decrypt, None);
        assert_eq!(cli.key, None);
        assert_eq!(cli.key_file.as_deref(), Some("public.pem"));
        let cli = parse(&[
            "enctool",
            "-t",
            "rsa",
            "-e",
            "hello",
            "-k",
            "-----BEGIN PUBLIC KEY-----",
        ])?;
        assert_eq!(cli.key.as_deref(), Some("-----BEGIN PUBLIC KEY-----"));
        assert_eq!(cli.key_file, None);
        Ok(())
    }

    #[test]
    fn defaults_to_aes_gcm_and_allows_omitted_key() -> Result<(), String> {
        let cli = parse(&["enctool", "-e", "hi"])?;
        assert_eq!(cli.algorithm, Algorithm::AesGcm);
        assert_eq!(cli.key, None);
        assert_eq!(cli.key_file, None);
        let cli = parse(&["enctool", "-t", "aes-gcm", "-e", "hi", "-k", "k"])?;
        assert_eq!(cli.algorithm, Algorithm::AesGcm);
        assert_eq!(cli.key.as_deref(), Some("k"));
        let cli = parse(&["enctool", "-t", "aes-cbc", "-d", "aGk=", "-f", "k"])?;
        assert_eq!(cli.algorithm, Algorithm::AesCbc);
        assert_eq!(cli.key_file.as_deref(), Some("k"));
        let cli = parse(&["enctool", "-t", "rsa", "-e", "hi", "-k", "pem"])?;
        assert_eq!(cli.algorithm, Algorithm::Rsa);
        Ok(())
    }

    #[test]
    fn rejects_missing_operation_and_conflicting_options() -> Result<(), String> {
        assert!(parse(&["enctool", "-k", "k"]).is_err());
        assert!(parse(&["enctool", "-e", "a", "-d", "b"]).is_err());
        assert!(parse(&["enctool", "-e", "a", "-k", "k", "-f", "path"]).is_err());
        Ok(())
    }

    const FULL_KEY_HEX: &str = "000102030405060708090a0b0c0d0e0f101112131415161718191a1b1c1d1e1f";

    #[test]
    fn parses_full_keys_and_pads_short_keys() -> Result<(), String> {
        let bytes = full_aes_key(FULL_KEY_HEX).ok_or("hex key should decode")?;
        assert_eq!(bytes.len(), 32);
        let base64_key = base64_encode(&bytes);
        assert_eq!(full_aes_key(&base64_key), Some(bytes));
        assert_eq!(full_aes_key("00010203"), None);
        assert_eq!(full_aes_key(&"ff".repeat(32)), Some([0xff; 32]));

        let padded = short_aes_key(DEFAULT_KEY_TEXT)?;
        assert_eq!(padded.len(), 32);
        assert_eq!(
            &padded[..DEFAULT_KEY_TEXT.len()],
            DEFAULT_KEY_TEXT.as_bytes()
        );
        assert!(
            padded[DEFAULT_KEY_TEXT.len()..]
                .iter()
                .all(|byte| *byte == b' ')
        );
        assert_eq!(short_aes_key("abc")?, pad_key("abc"));
        assert!(short_aes_key("").is_err());
        assert!(short_aes_key(&"x".repeat(33)).is_err());
        Ok(())
    }

    #[test]
    fn aes_gcm_and_cbc_round_trip() -> Result<(), String> {
        for (algorithm, plaintext) in [
            (Algorithm::AesGcm, "hello 世界"),
            (Algorithm::AesCbc, "hello 世界"),
        ] {
            // Full 32-byte hex key.
            let ciphertext = encrypt(algorithm, plaintext, Some(FULL_KEY_HEX), None)?;
            assert_eq!(
                decrypt(algorithm, &ciphertext, Some(FULL_KEY_HEX), None)?,
                plaintext
            );
            // Short key text padded with spaces; different types use the same rule.
            let ciphertext = encrypt(algorithm, plaintext, Some("abc"), None)?;
            assert_eq!(
                decrypt(algorithm, &ciphertext, Some("abc"), None)?,
                plaintext
            );
            assert!(decrypt(algorithm, &ciphertext, Some(FULL_KEY_HEX), None).is_err());
            // Omitted key uses the built-in short default key.
            let default_ciphertext = encrypt(algorithm, plaintext, None, None)?;
            assert_eq!(
                decrypt(algorithm, &default_ciphertext, None, None)?,
                plaintext
            );
            assert_eq!(
                decrypt(algorithm, &default_ciphertext, Some(DEFAULT_KEY_TEXT), None)?,
                plaintext
            );
            assert!(decrypt(algorithm, &default_ciphertext, Some(FULL_KEY_HEX), None).is_err());
        }
        Ok(())
    }

    #[test]
    fn rsa_round_trip_with_inline_pem() -> Result<(), String> {
        let (private, public) =
            quick_util_encrypt::generate_rsa_keypair(1024).map_err(|e| e.to_string())?;
        let public_pem = public.to_pem().map_err(|e| e.to_string())?;
        let private_pem = private.to_pem().map_err(|e| e.to_string())?;
        let ciphertext = encrypt(Algorithm::Rsa, "hello", Some(&public_pem), None)?;
        assert_eq!(
            decrypt(Algorithm::Rsa, &ciphertext, Some(&private_pem), None)?,
            "hello"
        );
        assert!(encrypt(Algorithm::Rsa, "hello", Some("missing.pem"), None).is_err());
        assert!(encrypt(Algorithm::Rsa, "hello", None, Some("missing.pem")).is_err());
        assert!(encrypt(Algorithm::Rsa, "hello", None, None).is_err());
        let short_key_error = encrypt(Algorithm::Rsa, "hello", Some(DEFAULT_KEY_TEXT), None)
            .err()
            .unwrap_or_default();
        assert!(short_key_error.contains("PEM"));
        let file_hint = encrypt(Algorithm::Rsa, "hello", Some(DEFAULT_KEY_TEXT), None)
            .err()
            .unwrap_or_default();
        assert!(file_hint.contains("-f/--key-file"));
        Ok(())
    }
}

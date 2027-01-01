//! End-to-end tests for the `enctool` binary.

use std::fs;
use std::path::PathBuf;
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

use quick_util_encrypt::generate_rsa_keypair;

const FULL_KEY_HEX: &str = "000102030405060708090a0b0c0d0e0f101112131415161718191a1b1c1d1e1f";

fn ensure(condition: bool, message: &str) -> Result<(), String> {
    if condition {
        Ok(())
    } else {
        Err(message.to_string())
    }
}

fn ensure_eq<A: PartialEq<B> + std::fmt::Debug, B: std::fmt::Debug>(
    actual: A,
    expected: B,
) -> Result<(), String> {
    if actual == expected {
        Ok(())
    } else {
        Err(format!("expected {expected:?}, got {actual:?}"))
    }
}

fn run(args: &[&str]) -> Result<std::process::Output, String> {
    Command::new(env!("CARGO_BIN_EXE_enctool"))
        .args(args)
        .output()
        .map_err(|error| format!("failed to run enctool: {error}"))
}

fn run_ok(args: &[&str]) -> Result<String, String> {
    let output = run(args)?;
    if !output.status.success() {
        return Err(format!(
            "expected success, got {:?}: {}",
            output.status.code(),
            String::from_utf8_lossy(&output.stderr)
        ));
    }
    Ok(String::from_utf8_lossy(&output.stdout)
        .trim_end()
        .to_string())
}

fn temp_dir(tag: &str) -> Result<PathBuf, String> {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|elapsed| elapsed.as_nanos())
        .unwrap_or(0);
    let dir = std::env::temp_dir().join(format!("enctool-{tag}-{}-{nanos}", std::process::id()));
    fs::create_dir_all(&dir).map_err(|error| format!("create {}: {error}", dir.display()))?;
    Ok(dir)
}

#[test]
fn help_flags_print_usage_and_examples() -> Result<(), String> {
    for flag in ["-h", "--help"] {
        let output = run(&[flag])?;
        ensure(
            output.status.success(),
            &format!("{flag} should exit successfully"),
        )?;
        let stdout = String::from_utf8_lossy(&output.stdout);
        for needle in [
            "Usage:",
            "-t, --type",
            "-e, --encrypt",
            "-d, --decrypt",
            "-k, --key",
            "-f, --key-file",
            "rsa",
            "aes-gcm",
            "aes-cbc",
            "Examples:",
        ] {
            ensure(
                stdout.contains(needle),
                &format!("{flag} help should mention {needle:?}"),
            )?;
        }
    }
    Ok(())
}

#[test]
fn rsa_round_trip_with_key_files() -> Result<(), String> {
    let (private, public) = generate_rsa_keypair(1024).map_err(|error| error.to_string())?;
    let dir = temp_dir("rsa")?;
    let public_path = dir.join("public.pem");
    let private_path = dir.join("private.pem");
    fs::write(&public_path, public.to_pem().map_err(|e| e.to_string())?)
        .map_err(|error| format!("write public key: {error}"))?;
    fs::write(&private_path, private.to_pem().map_err(|e| e.to_string())?)
        .map_err(|error| format!("write private key: {error}"))?;
    let public_arg = public_path.to_string_lossy().into_owned();
    let private_arg = private_path.to_string_lossy().into_owned();

    let encrypted = run_ok(&["-t", "rsa", "-e", "hello world", "-f", &public_arg])?;
    let decrypted = run_ok(&["-t", "rsa", "-d", &encrypted, "-f", &private_arg])?;
    // Passing a key file path to -k must not read the file; it is inline key text.
    let inline_path_error = run(&["-t", "rsa", "-e", "hello world", "-k", &public_arg])?;
    ensure(
        !inline_path_error.status.success(),
        "-k with a non-PEM string must fail for rsa",
    )?;
    let _ = fs::remove_dir_all(&dir);
    ensure_eq(decrypted, "hello world".to_string())
}

#[test]
fn aes_round_trips_through_binary() -> Result<(), String> {
    for algorithm in ["aes-gcm", "aes-cbc"] {
        let encrypted = run_ok(&["-t", algorithm, "-e", "hello 世界", "-k", FULL_KEY_HEX])?;
        let decrypted = run_ok(&["-t", algorithm, "-d", &encrypted, "-k", FULL_KEY_HEX])?;
        ensure_eq(decrypted, "hello 世界".to_string())?;
    }
    Ok(())
}

#[test]
fn defaults_to_aes_gcm_with_builtin_key() -> Result<(), String> {
    let encrypted = run_ok(&["-e", "hello 世界"])?;
    let decrypted = run_ok(&["-d", &encrypted])?;
    ensure_eq(decrypted, "hello 世界".to_string())?;
    // The built-in default short key is padded with spaces to 32 bytes.
    let decrypted = run_ok(&["-t", "aes-gcm", "-d", &encrypted, "-k", "quickkey1234567"])?;
    ensure_eq(decrypted, "hello 世界".to_string())?;
    // A different key must not decrypt the default ciphertext.
    let wrong = run(&["-d", &encrypted, "-k", FULL_KEY_HEX])?;
    ensure(!wrong.status.success(), "non-default key must fail")?;
    Ok(())
}

#[test]
fn short_keys_are_padded_with_spaces() -> Result<(), String> {
    for algorithm in ["aes-gcm", "aes-cbc"] {
        let encrypted = run_ok(&["-t", algorithm, "-e", "hello", "-k", "abc"])?;
        let decrypted = run_ok(&["-t", algorithm, "-d", &encrypted, "-k", "abc"])?;
        ensure_eq(decrypted, "hello".to_string())?;
    }
    let too_long = "x".repeat(33);
    let failed = run(&["-e", "hello", "-k", &too_long])?;
    ensure(
        !failed.status.success(),
        "short key over 32 bytes must fail",
    )?;
    Ok(())
}

#[test]
fn aes_key_can_come_from_a_key_file() -> Result<(), String> {
    let dir = temp_dir("keyfile")?;
    let hex_path = dir.join("hex.key");
    fs::write(&hex_path, format!("{FULL_KEY_HEX}\n"))
        .map_err(|error| format!("write hex key: {error}"))?;
    let raw_path = dir.join("raw.key");
    // Non-UTF-8 raw bytes still work as a 32-byte key file.
    fs::write(&raw_path, [0xffu8; 32]).map_err(|error| format!("write raw key: {error}"))?;
    let text_path = dir.join("short.key");
    fs::write(&text_path, "my short key\n").map_err(|error| format!("write short key: {error}"))?;
    let hex_arg = hex_path.to_string_lossy().into_owned();
    let raw_arg = raw_path.to_string_lossy().into_owned();
    let text_arg = text_path.to_string_lossy().into_owned();

    let encrypted = run_ok(&["-e", "hello", "-f", &hex_arg])?;
    let from_hex = run_ok(&["-d", &encrypted, "-f", &hex_arg])?;
    ensure_eq(from_hex, "hello".to_string())?;
    let from_raw = run_ok(&["-t", "aes-cbc", "-e", "hello", "-f", &raw_arg])?;
    let decrypted = run_ok(&["-t", "aes-cbc", "-d", &from_raw, "-f", &raw_arg])?;
    ensure_eq(decrypted, "hello".to_string())?;
    let from_text = run_ok(&["-e", "hello", "-f", &text_arg])?;
    let decrypted = run_ok(&["-d", &from_text, "-k", "my short key"])?;
    ensure_eq(decrypted, "hello".to_string())?;
    let missing_file = run(&["-e", "hello", "-f", &format!("{hex_arg}.missing")])?;
    ensure(
        !missing_file.status.success(),
        "missing key file with -f must fail",
    )?;
    let _ = fs::remove_dir_all(&dir);
    Ok(())
}

#[test]
fn decrypts_base64_with_embedded_whitespace() -> Result<(), String> {
    let encrypted = run_ok(&["-t", "aes-gcm", "-e", "hello", "-k", FULL_KEY_HEX])?;
    let wrapped = format!("{}\n{}", &encrypted[..8], &encrypted[8..]);
    let decrypted = run_ok(&["-t", "aes-gcm", "-d", &wrapped, "-k", FULL_KEY_HEX])?;
    ensure_eq(decrypted, "hello".to_string())
}

#[test]
fn reports_failures_with_non_zero_exit() -> Result<(), String> {
    let wrong_key = "ffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffff";
    let encrypted = run_ok(&["-t", "aes-gcm", "-e", "hello", "-k", FULL_KEY_HEX])?;
    let tampered = run(&["-t", "aes-gcm", "-d", &encrypted, "-k", wrong_key])?;
    ensure(!tampered.status.success(), "wrong key must fail")?;
    ensure(
        String::from_utf8_lossy(&tampered.stderr).contains("aes-gcm decrypt failed"),
        "stderr should describe the failure",
    )?;

    let conflict = run(&["-t", "aes-gcm", "-e", "a", "-d", "b", "-k", FULL_KEY_HEX])?;
    ensure(!conflict.status.success(), "-e with -d must fail")?;

    let key_conflict = run(&["-e", "a", "-k", "abc", "-f", "keyfile"])?;
    ensure(!key_conflict.status.success(), "-k with -f must fail")?;

    let missing_key = run(&["-t", "rsa", "-e", "a"])?;
    ensure(!missing_key.status.success(), "rsa without -k must fail")?;
    ensure(
        String::from_utf8_lossy(&missing_key.stderr).contains("-k"),
        "stderr should mention the missing key option",
    )?;
    Ok(())
}

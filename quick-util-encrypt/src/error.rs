use std::fmt;

/// Error returned when a cryptographic operation fails.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EncryptError {
    /// A key has the wrong length for the selected algorithm.
    InvalidKeyLength {
        /// Algorithm name, such as `"aes-256-gcm"`.
        algorithm: &'static str,
        /// Required key length in bytes.
        expected: usize,
        /// Actual key length in bytes.
        actual: usize,
    },
    /// Ciphertext bytes are too short or structurally invalid for the algorithm.
    InvalidCiphertext {
        /// Algorithm name, such as `"aes-256-cbc"`.
        algorithm: &'static str,
        /// What is wrong with the input.
        reason: &'static str,
    },
    /// Encryption failed (for example the input is too long for the algorithm).
    EncryptFailed {
        /// Algorithm name, such as `"aes-256-gcm"`.
        algorithm: &'static str,
    },
    /// Decryption or authentication failed: wrong key, wrong associated data,
    /// tampered ciphertext, or invalid padding.
    DecryptFailed {
        /// Algorithm name, such as `"aes-256-gcm"` or `"rsa-oaep-sha256"`.
        algorithm: &'static str,
    },
    /// A key could not be parsed or exported.
    InvalidKey {
        /// Underlying parser or encoder message.
        message: String,
    },
    /// Generating an RSA key pair failed.
    KeyGeneration {
        /// Underlying generator message.
        message: String,
    },
    /// Plaintext is longer than the RSA scheme accepts for the key.
    MessageTooLong {
        /// Maximum plaintext length in bytes.
        max: usize,
        /// Actual plaintext length in bytes.
        actual: usize,
    },
    /// An RSA operation failed for another reason, such as an invalid key or a
    /// signing failure.
    RsaOperation {
        /// Underlying operation message.
        message: String,
    },
    /// The operating system random source failed.
    RandomUnavailable {
        /// Underlying random source message.
        message: String,
    },
}

impl fmt::Display for EncryptError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidKeyLength {
                algorithm,
                expected,
                actual,
            } => write!(
                formatter,
                "invalid key length for {algorithm}: expected {expected} bytes, got {actual}"
            ),
            Self::InvalidCiphertext { algorithm, reason } => {
                write!(formatter, "invalid ciphertext for {algorithm}: {reason}")
            }
            Self::EncryptFailed { algorithm } => {
                write!(formatter, "encryption failed for {algorithm}")
            }
            Self::DecryptFailed { algorithm } => {
                write!(formatter, "decryption failed for {algorithm}")
            }
            Self::InvalidKey { message } => write!(formatter, "invalid key: {message}"),
            Self::KeyGeneration { message } => {
                write!(formatter, "key generation failed: {message}")
            }
            Self::MessageTooLong { max, actual } => write!(
                formatter,
                "plaintext too long: maximum {max} bytes, got {actual}"
            ),
            Self::RsaOperation { message } => write!(formatter, "RSA operation failed: {message}"),
            Self::RandomUnavailable { message } => {
                write!(formatter, "random source unavailable: {message}")
            }
        }
    }
}

impl std::error::Error for EncryptError {}

#[cfg(test)]
mod test {
    use super::*;
    use crate::test_support::ensure_eq;

    #[test]
    fn display_describes_the_failure() -> Result<(), String> {
        ensure_eq(
            EncryptError::InvalidKeyLength {
                algorithm: "aes-256-gcm",
                expected: 32,
                actual: 16,
            }
            .to_string(),
            "invalid key length for aes-256-gcm: expected 32 bytes, got 16",
        )?;
        ensure_eq(
            EncryptError::DecryptFailed {
                algorithm: "aes-256-gcm",
            }
            .to_string(),
            "decryption failed for aes-256-gcm",
        )?;
        ensure_eq(
            EncryptError::MessageTooLong {
                max: 190,
                actual: 200,
            }
            .to_string(),
            "plaintext too long: maximum 190 bytes, got 200",
        )?;
        Ok(())
    }
}

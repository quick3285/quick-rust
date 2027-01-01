//! RSA encryption, signatures, key parsing, and key generation.
//!
//! Keys are always supplied as in-memory PEM text; nothing in this module reads
//! files or configuration.

use rsa::pkcs1::{DecodeRsaPrivateKey, DecodeRsaPublicKey};
use rsa::pkcs8::{
    DecodePrivateKey, DecodePublicKey, EncodePrivateKey, EncodePublicKey, LineEnding,
};
use rsa::traits::PublicKeyParts;
use rsa::{PrivateKey, PublicKey};
use sha2::Sha256;

use crate::error::EncryptError;

const RSA_OAEP: &str = "rsa-oaep-sha256";
const OAEP_SHA256_HASH_LEN: usize = 32;

fn map_rsa_error(error: rsa::Error) -> EncryptError {
    let message = error.to_string();
    match error {
        rsa::Error::Rng => EncryptError::RandomUnavailable { message },
        _ => EncryptError::RsaOperation { message },
    }
}

/// An RSA public key used for OAEP encryption and signature verification.
///
/// Created from in-memory PEM text with [`from_pem`](Self::from_pem), exported
/// with [`to_pem`](Self::to_pem), or obtained from [`RsaPrivateKey::public_key`].
#[derive(Clone)]
pub struct RsaPublicKey {
    inner: PublicKey,
}

impl RsaPublicKey {
    /// Parses a public key from PEM text.
    ///
    /// Accepts SubjectPublicKeyInfo (`-----BEGIN PUBLIC KEY-----`) and PKCS#1
    /// (`-----BEGIN RSA PUBLIC KEY-----`). The PEM text is used in memory; no
    /// file is read.
    ///
    /// # Errors
    ///
    /// Returns [`EncryptError::InvalidKey`] when the text is not a valid RSA public key.
    pub fn from_pem(pem: &str) -> Result<Self, EncryptError> {
        match PublicKey::from_public_key_pem(pem) {
            Ok(key) => Ok(Self { inner: key }),
            Err(spki_error) => PublicKey::from_pkcs1_pem(pem)
                .map(|key| Self { inner: key })
                .map_err(|pkcs1_error| EncryptError::InvalidKey {
                    message: format!("SPKI: {spki_error}; PKCS#1: {pkcs1_error}"),
                }),
        }
    }

    /// Exports the key as SubjectPublicKeyInfo PEM (`-----BEGIN PUBLIC KEY-----`)
    /// with LF line endings.
    ///
    /// # Errors
    ///
    /// Returns [`EncryptError::InvalidKey`] when the key cannot be encoded.
    pub fn to_pem(&self) -> Result<String, EncryptError> {
        self.inner
            .to_public_key_pem(LineEnding::LF)
            .map_err(|error| EncryptError::InvalidKey {
                message: error.to_string(),
            })
    }

    /// Maximum plaintext length in bytes accepted by OAEP with SHA-256 for this key.
    ///
    /// This is `k - 2 * 32 - 2`, where `k` is the modulus length in bytes.
    pub fn oaep_max_plaintext_len(&self) -> usize {
        self.inner
            .size()
            .saturating_sub(2 * OAEP_SHA256_HASH_LEN + 2)
    }

    /// Encrypts `plaintext` with RSA-OAEP using SHA-256 (for both the label hash
    /// and MGF1) and the operating system random source.
    ///
    /// The plaintext length must not exceed [`oaep_max_plaintext_len`](Self::oaep_max_plaintext_len);
    /// for larger data, encrypt it with AES-GCM and wrap only the AES key with RSA.
    ///
    /// # Errors
    ///
    /// Returns [`EncryptError::MessageTooLong`] when `plaintext` is too long, and
    /// [`EncryptError::RandomUnavailable`] or [`EncryptError::RsaOperation`] when
    /// the underlying operation fails.
    pub fn oaep_encrypt(&self, plaintext: &[u8]) -> Result<Vec<u8>, EncryptError> {
        let max = self.oaep_max_plaintext_len();
        if plaintext.len() > max {
            return Err(EncryptError::MessageTooLong {
                max,
                actual: plaintext.len(),
            });
        }
        self.inner
            .oaep_encrypt::<Sha256>(plaintext)
            .map_err(|error| match error {
                rsa::Error::MessageTooLong => EncryptError::MessageTooLong {
                    max,
                    actual: plaintext.len(),
                },
                other => map_rsa_error(other),
            })
    }

    /// Verifies a PKCS#1 v1.5 signature over `message` computed with SHA-256.
    ///
    /// Returns `Ok(true)` when the signature is valid, `Ok(false)` when it is
    /// invalid, and `Err` only when the operation itself fails.
    ///
    /// # Errors
    ///
    /// Returns [`EncryptError::RsaOperation`] when verification cannot be completed.
    pub fn pkcs1v15_verify(&self, message: &[u8], signature: &[u8]) -> Result<bool, EncryptError> {
        match self.inner.pkcs1v15_verify::<Sha256>(message, signature) {
            Ok(()) => Ok(true),
            Err(rsa::Error::Verification) => Ok(false),
            Err(error) => Err(map_rsa_error(error)),
        }
    }

    /// Verifies a PSS signature over `message` computed with SHA-256 and a salt
    /// length equal to the SHA-256 output size.
    ///
    /// Returns `Ok(true)` when the signature is valid, `Ok(false)` when it is
    /// invalid, and `Err` only when the operation itself fails.
    ///
    /// # Errors
    ///
    /// Returns [`EncryptError::RsaOperation`] when verification cannot be completed.
    pub fn pss_verify(&self, message: &[u8], signature: &[u8]) -> Result<bool, EncryptError> {
        match self.inner.pss_verify::<Sha256>(message, signature) {
            Ok(()) => Ok(true),
            Err(rsa::Error::Verification) => Ok(false),
            Err(error) => Err(map_rsa_error(error)),
        }
    }
}

/// An RSA private key used for OAEP decryption and signing.
///
/// Created from in-memory PEM text with [`from_pem`](Self::from_pem), exported
/// with [`to_pem`](Self::to_pem), or generated with [`generate_rsa_keypair`].
#[derive(Clone)]
pub struct RsaPrivateKey {
    inner: PrivateKey,
}

impl RsaPrivateKey {
    /// Parses a private key from PEM text.
    ///
    /// Accepts PKCS#8 (`-----BEGIN PRIVATE KEY-----`) and PKCS#1
    /// (`-----BEGIN RSA PRIVATE KEY-----`). The PEM text is used in memory; no
    /// file is read.
    ///
    /// # Errors
    ///
    /// Returns [`EncryptError::InvalidKey`] when the text is not a valid RSA private key.
    pub fn from_pem(pem: &str) -> Result<Self, EncryptError> {
        match PrivateKey::from_pkcs8_pem(pem) {
            Ok(key) => Ok(Self { inner: key }),
            Err(pkcs8_error) => PrivateKey::from_pkcs1_pem(pem)
                .map(|key| Self { inner: key })
                .map_err(|pkcs1_error| EncryptError::InvalidKey {
                    message: format!("PKCS#8: {pkcs8_error}; PKCS#1: {pkcs1_error}"),
                }),
        }
    }

    /// Exports the key as PKCS#8 PEM (`-----BEGIN PRIVATE KEY-----`) with LF
    /// line endings.
    ///
    /// # Errors
    ///
    /// Returns [`EncryptError::InvalidKey`] when the key cannot be encoded.
    pub fn to_pem(&self) -> Result<String, EncryptError> {
        self.inner
            .to_pkcs8_pem(LineEnding::LF)
            .map(|pem| pem.to_string())
            .map_err(|error| EncryptError::InvalidKey {
                message: error.to_string(),
            })
    }

    /// Derives the matching public key.
    pub fn public_key(&self) -> RsaPublicKey {
        RsaPublicKey {
            inner: self.inner.to_public_key(),
        }
    }

    /// Decrypts RSA-OAEP ciphertext produced by
    /// [`RsaPublicKey::oaep_encrypt`] (SHA-256 for both the label hash and MGF1).
    ///
    /// # Errors
    ///
    /// Returns [`EncryptError::DecryptFailed`] when the ciphertext is invalid or
    /// was not produced for this key, and [`EncryptError::RandomUnavailable`] or
    /// [`EncryptError::RsaOperation`] when the underlying operation fails.
    pub fn oaep_decrypt(&self, ciphertext: &[u8]) -> Result<Vec<u8>, EncryptError> {
        self.inner
            .oaep_decrypt::<Sha256>(ciphertext)
            .map_err(|error| match error {
                rsa::Error::Decryption => EncryptError::DecryptFailed {
                    algorithm: RSA_OAEP,
                },
                other => map_rsa_error(other),
            })
    }

    /// Signs `message` with PKCS#1 v1.5 using SHA-256 and the operating system
    /// random source for blinding.
    ///
    /// # Errors
    ///
    /// Returns [`EncryptError::RandomUnavailable`] or [`EncryptError::RsaOperation`]
    /// when the underlying operation fails.
    pub fn pkcs1v15_sign(&self, message: &[u8]) -> Result<Vec<u8>, EncryptError> {
        self.inner
            .pkcs1v15_sign::<Sha256>(message)
            .map_err(map_rsa_error)
    }

    /// Signs `message` with PSS using SHA-256, a salt length equal to the SHA-256
    /// output size, and the operating system random source.
    ///
    /// # Errors
    ///
    /// Returns [`EncryptError::RandomUnavailable`] or [`EncryptError::RsaOperation`]
    /// when the underlying operation fails.
    pub fn pss_sign(&self, message: &[u8]) -> Result<Vec<u8>, EncryptError> {
        self.inner
            .pss_sign::<Sha256>(message)
            .map_err(map_rsa_error)
    }
}

/// Generates a new RSA key pair with a `bits`-bit modulus and public exponent 65537.
///
/// `bits` must be at least 1024; 2048 or 3072 are recommended. The key pair is
/// generated from the operating system random source and returned as
/// `(private, public)`. The private key can be exported to PEM with
/// [`RsaPrivateKey::to_pem`] and stored by the caller; this module performs no
/// file I/O.
///
/// # Errors
///
/// Returns [`EncryptError::KeyGeneration`] when `bits` is too small or generation fails.
pub fn generate_rsa_keypair(bits: usize) -> Result<(RsaPrivateKey, RsaPublicKey), EncryptError> {
    let private = PrivateKey::new(&mut getrandom::SysRng, bits).map_err(|error| {
        EncryptError::KeyGeneration {
            message: error.to_string(),
        }
    })?;
    let public = private.to_public_key();
    Ok((
        RsaPrivateKey { inner: private },
        RsaPublicKey { inner: public },
    ))
}

#[cfg(test)]
mod test {
    use super::*;
    use crate::test_support::ensure;

    const PRIVATE_PKCS8_PEM: &str = include_str!("../tests/fixtures/private_pkcs8.pem");
    const PRIVATE_PKCS1_PEM: &str = include_str!("../tests/fixtures/private_pkcs1.pem");
    const PUBLIC_SPKI_PEM: &str = include_str!("../tests/fixtures/public_spki.pem");
    const PUBLIC_PKCS1_PEM: &str = include_str!("../tests/fixtures/public_pkcs1.pem");

    #[test]
    fn parses_all_supported_pem_formats() -> Result<(), String> {
        let private = RsaPrivateKey::from_pem(PRIVATE_PKCS8_PEM).map_err(|e| e.to_string())?;
        let private_pkcs1 =
            RsaPrivateKey::from_pem(PRIVATE_PKCS1_PEM).map_err(|e| e.to_string())?;
        let public = RsaPublicKey::from_pem(PUBLIC_SPKI_PEM).map_err(|e| e.to_string())?;
        let public_pkcs1 = RsaPublicKey::from_pem(PUBLIC_PKCS1_PEM).map_err(|e| e.to_string())?;

        ensure(
            private.public_key().to_pem().map_err(|e| e.to_string())?
                == public.to_pem().map_err(|e| e.to_string())?,
            "derived public key should match the fixture",
        )?;
        ensure(
            private_pkcs1
                .public_key()
                .to_pem()
                .map_err(|e| e.to_string())?
                == public_pkcs1.to_pem().map_err(|e| e.to_string())?,
            "PKCS#1 public key should match the fixture",
        )?;

        let exported = private.to_pem().map_err(|e| e.to_string())?;
        ensure(
            exported.starts_with("-----BEGIN PRIVATE KEY-----"),
            "PKCS#8 label",
        )?;
        let public_exported = public.to_pem().map_err(|e| e.to_string())?;
        ensure(
            public_exported.starts_with("-----BEGIN PUBLIC KEY-----"),
            "SPKI label",
        )?;
        ensure(
            RsaPrivateKey::from_pem(&exported).is_ok()
                && RsaPublicKey::from_pem(&public_exported).is_ok(),
            "exported PEM should parse again",
        )?;
        Ok(())
    }

    #[test]
    fn rejects_invalid_pem() -> Result<(), String> {
        ensure(
            matches!(
                RsaPrivateKey::from_pem("not a pem"),
                Err(EncryptError::InvalidKey { .. })
            ),
            "invalid private key PEM should fail",
        )?;
        ensure(
            matches!(
                RsaPublicKey::from_pem("not a pem"),
                Err(EncryptError::InvalidKey { .. })
            ),
            "invalid public key PEM should fail",
        )?;
        Ok(())
    }

    #[test]
    fn oaep_round_trips_and_enforces_length_limit() -> Result<(), String> {
        let private = RsaPrivateKey::from_pem(PRIVATE_PKCS8_PEM).map_err(|e| e.to_string())?;
        let public = RsaPublicKey::from_pem(PUBLIC_SPKI_PEM).map_err(|e| e.to_string())?;
        ensure(
            public.oaep_max_plaintext_len() == 190,
            "2048-bit OAEP-SHA256 limit",
        )?;

        let ciphertext = public
            .oaep_encrypt(b"secret message")
            .map_err(|e| e.to_string())?;
        ensure(
            private
                .oaep_decrypt(&ciphertext)
                .map_err(|e| e.to_string())?
                == b"secret message",
            "OAEP round trip",
        )?;

        ensure(
            matches!(
                public.oaep_encrypt(&[0u8; 191]),
                Err(EncryptError::MessageTooLong {
                    max: 190,
                    actual: 191
                })
            ),
            "plaintext over the OAEP limit should be rejected",
        )?;

        let mut tampered = ciphertext;
        tampered[0] ^= 0x01;
        ensure(
            matches!(
                private.oaep_decrypt(&tampered),
                Err(EncryptError::DecryptFailed {
                    algorithm: RSA_OAEP
                })
            ),
            "tampered OAEP ciphertext should fail",
        )?;
        Ok(())
    }

    #[test]
    fn pkcs1v15_and_pss_signatures_verify() -> Result<(), String> {
        let private = RsaPrivateKey::from_pem(PRIVATE_PKCS8_PEM).map_err(|e| e.to_string())?;
        let public = RsaPublicKey::from_pem(PUBLIC_SPKI_PEM).map_err(|e| e.to_string())?;

        let signature = private
            .pkcs1v15_sign(b"message")
            .map_err(|e| e.to_string())?;
        ensure(
            public
                .pkcs1v15_verify(b"message", &signature)
                .map_err(|e| e.to_string())?,
            "PKCS#1 v1.5 signature should verify",
        )?;
        ensure(
            !public
                .pkcs1v15_verify(b"other", &signature)
                .map_err(|e| e.to_string())?,
            "PKCS#1 v1.5 signature should reject a modified message",
        )?;
        let mut tampered = signature;
        tampered[0] ^= 0x01;
        ensure(
            !public
                .pkcs1v15_verify(b"message", &tampered)
                .map_err(|e| e.to_string())?,
            "PKCS#1 v1.5 signature should reject a modified signature",
        )?;

        let signature = private.pss_sign(b"message").map_err(|e| e.to_string())?;
        ensure(
            public
                .pss_verify(b"message", &signature)
                .map_err(|e| e.to_string())?,
            "PSS signature should verify",
        )?;
        ensure(
            !public
                .pss_verify(b"other", &signature)
                .map_err(|e| e.to_string())?,
            "PSS signature should reject a modified message",
        )?;
        let mut tampered = signature;
        tampered[0] ^= 0x01;
        ensure(
            !public
                .pss_verify(b"message", &tampered)
                .map_err(|e| e.to_string())?,
            "PSS signature should reject a modified signature",
        )?;
        Ok(())
    }

    #[test]
    fn generates_a_usable_key_pair() -> Result<(), String> {
        let (private, public) = generate_rsa_keypair(1024).map_err(|e| e.to_string())?;
        let ciphertext = public
            .oaep_encrypt(b"generated")
            .map_err(|e| e.to_string())?;
        ensure(
            private
                .oaep_decrypt(&ciphertext)
                .map_err(|e| e.to_string())?
                == b"generated",
            "generated key pair should round-trip OAEP",
        )?;
        let signature = private.pss_sign(b"msg").map_err(|e| e.to_string())?;
        ensure(
            public
                .pss_verify(b"msg", &signature)
                .map_err(|e| e.to_string())?,
            "generated key pair should sign and verify",
        )?;
        Ok(())
    }

    #[test]
    fn rejects_too_small_key_size() -> Result<(), String> {
        ensure(
            matches!(
                generate_rsa_keypair(512),
                Err(EncryptError::KeyGeneration { .. })
            ),
            "keys below 1024 bits should be rejected",
        )?;
        Ok(())
    }
}

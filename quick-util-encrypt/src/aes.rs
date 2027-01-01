//! AES symmetric encryption: AES-GCM (authenticated) and AES-CBC (unauthenticated,
//! for compatibility with existing protocols).

use aes_gcm::aead::{Aead, AeadCore, KeyInit, Nonce, Payload};
use aes_gcm::aes::cipher::consts::U12;
use aes_gcm::{Aes128Gcm, Aes256Gcm};
use cbc::cipher::block_padding::Pkcs7;
use cbc::cipher::{BlockModeDecrypt, BlockModeEncrypt, KeyIvInit};
use cbc::{Decryptor, Encryptor};

use crate::error::EncryptError;
use crate::random::fill_random;

const AES128_KEY_LEN: usize = 16;
const AES256_KEY_LEN: usize = 32;
const GCM_NONCE_LEN: usize = 12;
const GCM_TAG_LEN: usize = 16;
const CBC_BLOCK_LEN: usize = 16;

const AES128_GCM: &str = "aes-128-gcm";
const AES256_GCM: &str = "aes-256-gcm";
const AES128_CBC: &str = "aes-128-cbc";
const AES256_CBC: &str = "aes-256-cbc";

fn gcm_encrypt<C>(
    key: &[u8],
    plaintext: &[u8],
    aad: &[u8],
    algorithm: &'static str,
    key_len: usize,
) -> Result<Vec<u8>, EncryptError>
where
    C: Aead + KeyInit + AeadCore<NonceSize = U12>,
{
    let cipher = C::new_from_slice(key).map_err(|_| EncryptError::InvalidKeyLength {
        algorithm,
        expected: key_len,
        actual: key.len(),
    })?;
    let mut nonce_bytes = [0u8; GCM_NONCE_LEN];
    fill_random(&mut nonce_bytes)?;
    let nonce = Nonce::<C>::from(nonce_bytes);
    let ciphertext = cipher
        .encrypt(
            &nonce,
            Payload {
                msg: plaintext,
                aad,
            },
        )
        .map_err(|_| EncryptError::EncryptFailed { algorithm })?;
    let mut output = Vec::with_capacity(GCM_NONCE_LEN + ciphertext.len());
    output.extend_from_slice(&nonce_bytes);
    output.extend_from_slice(&ciphertext);
    Ok(output)
}

fn gcm_decrypt<C>(
    key: &[u8],
    ciphertext: &[u8],
    aad: &[u8],
    algorithm: &'static str,
    key_len: usize,
) -> Result<Vec<u8>, EncryptError>
where
    C: Aead + KeyInit + AeadCore<NonceSize = U12>,
{
    let cipher = C::new_from_slice(key).map_err(|_| EncryptError::InvalidKeyLength {
        algorithm,
        expected: key_len,
        actual: key.len(),
    })?;
    if ciphertext.len() < GCM_NONCE_LEN + GCM_TAG_LEN {
        return Err(EncryptError::InvalidCiphertext {
            algorithm,
            reason: "ciphertext is shorter than nonce and tag",
        });
    }
    let mut nonce_bytes = [0u8; GCM_NONCE_LEN];
    nonce_bytes.copy_from_slice(&ciphertext[..GCM_NONCE_LEN]);
    let nonce = Nonce::<C>::from(nonce_bytes);
    cipher
        .decrypt(
            &nonce,
            Payload {
                msg: &ciphertext[GCM_NONCE_LEN..],
                aad,
            },
        )
        .map_err(|_| EncryptError::DecryptFailed { algorithm })
}

/// Encrypts `plaintext` with AES-128-GCM and returns `nonce || ciphertext || tag`.
///
/// A fresh 12-byte nonce is generated for every call from the operating system
/// random source; the returned value starts with that nonce so decryption needs
/// only the key. `aad` is authenticated but not encrypted (pass `&[]` when unused).
///
/// # Errors
///
/// Returns [`EncryptError::InvalidKeyLength`] when `key` is not 16 bytes and
/// [`EncryptError::RandomUnavailable`] when the nonce cannot be generated.
pub fn aes128_gcm_encrypt(
    key: &[u8],
    plaintext: &[u8],
    aad: &[u8],
) -> Result<Vec<u8>, EncryptError> {
    gcm_encrypt::<Aes128Gcm>(key, plaintext, aad, AES128_GCM, AES128_KEY_LEN)
}

/// Decrypts a value produced by [`aes128_gcm_encrypt`].
///
/// `aad` must match the value passed during encryption.
///
/// # Errors
///
/// Returns [`EncryptError::InvalidKeyLength`] when `key` is not 16 bytes,
/// [`EncryptError::InvalidCiphertext`] when the input is too short to hold a
/// nonce and tag, and [`EncryptError::DecryptFailed`] when authentication fails
/// (wrong key, wrong `aad`, or modified ciphertext).
pub fn aes128_gcm_decrypt(
    key: &[u8],
    ciphertext: &[u8],
    aad: &[u8],
) -> Result<Vec<u8>, EncryptError> {
    gcm_decrypt::<Aes128Gcm>(key, ciphertext, aad, AES128_GCM, AES128_KEY_LEN)
}

/// Encrypts `plaintext` with AES-256-GCM and returns `nonce || ciphertext || tag`.
///
/// A fresh 12-byte nonce is generated for every call from the operating system
/// random source; the returned value starts with that nonce so decryption needs
/// only the key. `aad` is authenticated but not encrypted (pass `&[]` when unused).
///
/// # Errors
///
/// Returns [`EncryptError::InvalidKeyLength`] when `key` is not 32 bytes and
/// [`EncryptError::RandomUnavailable`] when the nonce cannot be generated.
pub fn aes256_gcm_encrypt(
    key: &[u8],
    plaintext: &[u8],
    aad: &[u8],
) -> Result<Vec<u8>, EncryptError> {
    gcm_encrypt::<Aes256Gcm>(key, plaintext, aad, AES256_GCM, AES256_KEY_LEN)
}

/// Decrypts a value produced by [`aes256_gcm_encrypt`].
///
/// `aad` must match the value passed during encryption.
///
/// # Errors
///
/// Returns [`EncryptError::InvalidKeyLength`] when `key` is not 32 bytes,
/// [`EncryptError::InvalidCiphertext`] when the input is too short to hold a
/// nonce and tag, and [`EncryptError::DecryptFailed`] when authentication fails
/// (wrong key, wrong `aad`, or modified ciphertext).
pub fn aes256_gcm_decrypt(
    key: &[u8],
    ciphertext: &[u8],
    aad: &[u8],
) -> Result<Vec<u8>, EncryptError> {
    gcm_decrypt::<Aes256Gcm>(key, ciphertext, aad, AES256_GCM, AES256_KEY_LEN)
}

fn cbc_split_iv<'a>(
    ciphertext: &'a [u8],
    algorithm: &'static str,
) -> Result<(&'a [u8], &'a [u8]), EncryptError> {
    if ciphertext.len() < 2 * CBC_BLOCK_LEN {
        return Err(EncryptError::InvalidCiphertext {
            algorithm,
            reason: "ciphertext is shorter than IV and one block",
        });
    }
    let (iv, body) = ciphertext.split_at(CBC_BLOCK_LEN);
    if !body.len().is_multiple_of(CBC_BLOCK_LEN) {
        return Err(EncryptError::InvalidCiphertext {
            algorithm,
            reason: "ciphertext length is not a multiple of the block size",
        });
    }
    Ok((iv, body))
}

fn cbc_decrypt<C>(
    key: &[u8],
    ciphertext: &[u8],
    algorithm: &'static str,
    key_len: usize,
) -> Result<Vec<u8>, EncryptError>
where
    C: cbc::cipher::BlockCipherDecrypt + KeyInit,
    Decryptor<C>: KeyIvInit + BlockModeDecrypt,
{
    let (iv, body) = cbc_split_iv(ciphertext, algorithm)?;
    let cipher = <Decryptor<C> as KeyIvInit>::new_from_slices(key, iv).map_err(|_| {
        EncryptError::InvalidKeyLength {
            algorithm,
            expected: key_len,
            actual: key.len(),
        }
    })?;
    cipher
        .decrypt_padded_vec::<Pkcs7>(body)
        .map_err(|_| EncryptError::DecryptFailed { algorithm })
}

/// Encrypts `plaintext` with AES-256-CBC and PKCS#7 padding, returning `iv || ciphertext`.
///
/// A fresh 16-byte IV is generated for every call. CBC does not authenticate the
/// ciphertext, so it cannot detect tampering; prefer [`aes256_gcm_encrypt`] unless
/// you are interoperating with an existing protocol.
///
/// # Errors
///
/// Returns [`EncryptError::InvalidKeyLength`] when `key` is not 32 bytes and
/// [`EncryptError::RandomUnavailable`] when the IV cannot be generated.
pub fn aes256_cbc_encrypt(key: &[u8], plaintext: &[u8]) -> Result<Vec<u8>, EncryptError> {
    let key_array: [u8; AES256_KEY_LEN] =
        key.try_into().map_err(|_| EncryptError::InvalidKeyLength {
            algorithm: AES256_CBC,
            expected: AES256_KEY_LEN,
            actual: key.len(),
        })?;
    let mut iv = [0u8; CBC_BLOCK_LEN];
    fill_random(&mut iv)?;
    let cipher = Encryptor::<aes::Aes256>::new_from_slices(&key_array, &iv).map_err(|_| {
        EncryptError::InvalidKeyLength {
            algorithm: AES256_CBC,
            expected: AES256_KEY_LEN,
            actual: key.len(),
        }
    })?;
    let ciphertext = cipher.encrypt_padded_vec::<Pkcs7>(plaintext);
    let mut output = Vec::with_capacity(CBC_BLOCK_LEN + ciphertext.len());
    output.extend_from_slice(&iv);
    output.extend_from_slice(&ciphertext);
    Ok(output)
}

/// Decrypts a value produced by [`aes256_cbc_encrypt`] and removes PKCS#7 padding.
///
/// # Errors
///
/// Returns [`EncryptError::InvalidKeyLength`] when `key` is not 32 bytes,
/// [`EncryptError::InvalidCiphertext`] when the input does not contain a full IV
/// plus whole blocks, and [`EncryptError::DecryptFailed`] when the padding is
/// invalid (wrong key or modified ciphertext).
pub fn aes256_cbc_decrypt(key: &[u8], ciphertext: &[u8]) -> Result<Vec<u8>, EncryptError> {
    cbc_decrypt::<aes::Aes256>(key, ciphertext, AES256_CBC, AES256_KEY_LEN)
}

/// Encrypts `plaintext` with AES-128-CBC and PKCS#7 padding, returning `iv || ciphertext`.
///
/// A fresh 16-byte IV is generated for every call. CBC does not authenticate the
/// ciphertext, so it cannot detect tampering; prefer [`aes128_gcm_encrypt`] unless
/// you are interoperating with an existing protocol.
///
/// # Errors
///
/// Returns [`EncryptError::InvalidKeyLength`] when `key` is not 16 bytes and
/// [`EncryptError::RandomUnavailable`] when the IV cannot be generated.
pub fn aes128_cbc_encrypt(key: &[u8], plaintext: &[u8]) -> Result<Vec<u8>, EncryptError> {
    let key_array: [u8; AES128_KEY_LEN] =
        key.try_into().map_err(|_| EncryptError::InvalidKeyLength {
            algorithm: AES128_CBC,
            expected: AES128_KEY_LEN,
            actual: key.len(),
        })?;
    let mut iv = [0u8; CBC_BLOCK_LEN];
    fill_random(&mut iv)?;
    let cipher = Encryptor::<aes::Aes128>::new_from_slices(&key_array, &iv).map_err(|_| {
        EncryptError::InvalidKeyLength {
            algorithm: AES128_CBC,
            expected: AES128_KEY_LEN,
            actual: key.len(),
        }
    })?;
    let ciphertext = cipher.encrypt_padded_vec::<Pkcs7>(plaintext);
    let mut output = Vec::with_capacity(CBC_BLOCK_LEN + ciphertext.len());
    output.extend_from_slice(&iv);
    output.extend_from_slice(&ciphertext);
    Ok(output)
}

/// Decrypts a value produced by [`aes128_cbc_encrypt`] and removes PKCS#7 padding.
///
/// # Errors
///
/// Returns [`EncryptError::InvalidKeyLength`] when `key` is not 16 bytes,
/// [`EncryptError::InvalidCiphertext`] when the input does not contain a full IV
/// plus whole blocks, and [`EncryptError::DecryptFailed`] when the padding is
/// invalid (wrong key or modified ciphertext).
pub fn aes128_cbc_decrypt(key: &[u8], ciphertext: &[u8]) -> Result<Vec<u8>, EncryptError> {
    cbc_decrypt::<aes::Aes128>(key, ciphertext, AES128_CBC, AES128_KEY_LEN)
}

#[cfg(test)]
mod test {
    use super::*;
    use crate::test_support::ensure_eq;

    #[test]
    fn gcm_round_trips_with_and_without_aad() -> Result<(), String> {
        let key128 = [0x11u8; 16];
        let key256 = [0x22u8; 32];
        for plaintext in [&b""[..], b"hello", &[0u8; 64][..]] {
            let sealed = aes128_gcm_encrypt(&key128, plaintext, b"").map_err(|e| e.to_string())?;
            ensure_eq(
                aes128_gcm_decrypt(&key128, &sealed, b"").map_err(|e| e.to_string())?,
                plaintext,
            )?;

            let sealed =
                aes256_gcm_encrypt(&key256, plaintext, b"header").map_err(|e| e.to_string())?;
            ensure_eq(
                aes256_gcm_decrypt(&key256, &sealed, b"header").map_err(|e| e.to_string())?,
                plaintext,
            )?;
        }
        Ok(())
    }

    #[test]
    fn gcm_binds_aad_and_detects_tampering() -> Result<(), String> {
        let key = [0x33u8; 32];
        let sealed = aes256_gcm_encrypt(&key, b"payload", b"aad").map_err(|e| e.to_string())?;
        ensure(
            matches!(
                aes256_gcm_decrypt(&key, &sealed, b"other"),
                Err(EncryptError::DecryptFailed {
                    algorithm: AES256_GCM
                })
            ),
            "wrong AAD should fail authentication",
        )?;
        ensure(
            matches!(
                aes256_gcm_decrypt(&[0x44u8; 32], &sealed, b"aad"),
                Err(EncryptError::DecryptFailed {
                    algorithm: AES256_GCM
                })
            ),
            "wrong key should fail authentication",
        )?;
        let mut tampered = sealed.clone();
        let last = tampered.len() - 1;
        tampered[last] ^= 0x01;
        ensure(
            matches!(
                aes256_gcm_decrypt(&key, &tampered, b"aad"),
                Err(EncryptError::DecryptFailed {
                    algorithm: AES256_GCM
                })
            ),
            "modified tag should fail authentication",
        )?;
        Ok(())
    }

    #[test]
    fn gcm_reports_key_and_ciphertext_shape_errors() -> Result<(), String> {
        ensure_eq(
            aes256_gcm_encrypt(&[0u8; 16], b"x", b""),
            Err(EncryptError::InvalidKeyLength {
                algorithm: AES256_GCM,
                expected: 32,
                actual: 16,
            }),
        )?;
        ensure_eq(
            aes128_gcm_encrypt(&[0u8; 32], b"x", b""),
            Err(EncryptError::InvalidKeyLength {
                algorithm: AES128_GCM,
                expected: 16,
                actual: 32,
            }),
        )?;
        ensure_eq(
            aes256_gcm_decrypt(&[0u8; 32], &[0u8; 20], b""),
            Err(EncryptError::InvalidCiphertext {
                algorithm: AES256_GCM,
                reason: "ciphertext is shorter than nonce and tag",
            }),
        )?;
        Ok(())
    }

    #[test]
    fn cbc_round_trips_various_lengths() -> Result<(), String> {
        let key128 = [0x55u8; 16];
        let key256 = [0x66u8; 32];
        for len in [0usize, 1, 15, 16, 17, 100] {
            let plaintext = vec![0xab; len];
            let sealed = aes128_cbc_encrypt(&key128, &plaintext).map_err(|e| e.to_string())?;
            ensure_eq(
                aes128_cbc_decrypt(&key128, &sealed).map_err(|e| e.to_string())?,
                plaintext.clone(),
            )?;
            let sealed = aes256_cbc_encrypt(&key256, &plaintext).map_err(|e| e.to_string())?;
            ensure_eq(
                aes256_cbc_decrypt(&key256, &sealed).map_err(|e| e.to_string())?,
                plaintext.clone(),
            )?;
        }
        Ok(())
    }

    #[test]
    fn cbc_reports_key_and_ciphertext_shape_errors() -> Result<(), String> {
        ensure_eq(
            aes128_cbc_encrypt(&[0u8; 32], b"x"),
            Err(EncryptError::InvalidKeyLength {
                algorithm: AES128_CBC,
                expected: 16,
                actual: 32,
            }),
        )?;
        ensure_eq(
            aes256_cbc_decrypt(&[0u8; 16], &[0u8; 32]),
            Err(EncryptError::InvalidKeyLength {
                algorithm: AES256_CBC,
                expected: 32,
                actual: 16,
            }),
        )?;
        ensure_eq(
            aes256_cbc_decrypt(&[0u8; 32], &[0u8; 16]),
            Err(EncryptError::InvalidCiphertext {
                algorithm: AES256_CBC,
                reason: "ciphertext is shorter than IV and one block",
            }),
        )?;
        ensure_eq(
            aes256_cbc_decrypt(&[0u8; 32], &[0u8; 33]),
            Err(EncryptError::InvalidCiphertext {
                algorithm: AES256_CBC,
                reason: "ciphertext length is not a multiple of the block size",
            }),
        )?;
        Ok(())
    }

    fn ensure(condition: bool, message: &str) -> Result<(), String> {
        if condition {
            Ok(())
        } else {
            Err(message.to_string())
        }
    }
}

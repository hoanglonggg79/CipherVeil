use argon2::{Algorithm, Argon2, Params, Version};
use chacha20poly1305::{KeyInit, XChaCha20Poly1305, XNonce, aead::Aead};
use getrandom::fill as fill_random;
use std::{fs, path::Path};
use thiserror::Error;
use zeroize::Zeroizing;

const MAGIC: &[u8; 4] = b"CVDB";
const FORMAT_VERSION: u8 = 1;
const SALT_LENGTH: usize = 16;
const NONCE_LENGTH: usize = 24;
const KEY_LENGTH: usize = 32;
const HEADER_LENGTH: usize = MAGIC.len() + 1 + SALT_LENGTH + NONCE_LENGTH;

/// Errors returned by the local encrypted storage format.
#[derive(Debug, Error)]
pub enum CryptoError {
    #[error("secure random number generation failed: {0}")]
    Randomness(#[from] getrandom::Error),
    #[error("key derivation failed: {0}")]
    KeyDerivation(#[from] argon2::Error),
    #[error("identity key derivation failed")]
    IdentityKeyDerivation,
    #[error("invalid recovery phrase: {0}")]
    Mnemonic(#[from] bip39::Error),
    #[error("encrypted data has an invalid format")]
    InvalidFormat,
    #[error("the password is incorrect or the encrypted data is corrupted")]
    AuthenticationFailed,
    #[error("master password must not be empty")]
    EmptyPassword,
    #[error("identity key material has an invalid length")]
    InvalidKeyMaterial,
    #[error("encrypted identity data has an invalid format")]
    InvalidIdentityEnvelope,
    #[error("I/O operation failed: {0}")]
    Io(#[from] std::io::Error),
}

/// Encrypt bytes using Argon2id and XChaCha20-Poly1305.
///
/// The output is a self-contained format: magic, version, salt, nonce, and
/// authenticated ciphertext. The password is borrowed and is not retained by
/// this function.
pub fn encrypt(password: &str, plaintext: &[u8]) -> Result<Vec<u8>, CryptoError> {
    if password.is_empty() {
        return Err(CryptoError::EmptyPassword);
    }

    let mut salt = [0u8; SALT_LENGTH];
    let mut nonce = [0u8; NONCE_LENGTH];
    fill_random(&mut salt)?;
    fill_random(&mut nonce)?;

    let key = derive_key(password, &salt)?;
    let cipher = XChaCha20Poly1305::new_from_slice(key.as_ref())
        .expect("a 32-byte key is valid for XChaCha20-Poly1305");
    let ciphertext = cipher
        .encrypt(
            &XNonce::try_from(nonce.as_slice()).expect("nonce length is fixed"),
            plaintext,
        )
        .map_err(|_| CryptoError::AuthenticationFailed)?;

    let mut output = Vec::with_capacity(HEADER_LENGTH + ciphertext.len());
    output.extend_from_slice(MAGIC);
    output.push(FORMAT_VERSION);
    output.extend_from_slice(&salt);
    output.extend_from_slice(&nonce);
    output.extend_from_slice(&ciphertext);
    Ok(output)
}

/// Decrypt bytes produced by [`encrypt`].
pub fn decrypt(password: &str, encrypted: &[u8]) -> Result<Vec<u8>, CryptoError> {
    if password.is_empty() {
        return Err(CryptoError::EmptyPassword);
    }

    if encrypted.len() <= HEADER_LENGTH
        || &encrypted[..MAGIC.len()] != MAGIC
        || encrypted[MAGIC.len()] != FORMAT_VERSION
    {
        return Err(CryptoError::InvalidFormat);
    }

    let salt_start = MAGIC.len() + 1;
    let nonce_start = salt_start + SALT_LENGTH;
    let salt = &encrypted[salt_start..nonce_start];
    let nonce = &encrypted[nonce_start..HEADER_LENGTH];
    let ciphertext = &encrypted[HEADER_LENGTH..];

    let key = derive_key(password, salt)?;
    let cipher = XChaCha20Poly1305::new_from_slice(key.as_ref())
        .expect("a 32-byte key is valid for XChaCha20-Poly1305");
    cipher
        .decrypt(
            &XNonce::try_from(nonce).expect("nonce length was validated"),
            ciphertext,
        )
        .map_err(|_| CryptoError::AuthenticationFailed)
}

/// Encrypt a file without exposing plaintext on disk through this API.
pub fn encrypt_file(
    password: &str,
    plaintext: &[u8],
    destination: impl AsRef<Path>,
) -> Result<(), CryptoError> {
    let encrypted = encrypt(password, plaintext)?;
    fs::write(destination, encrypted)?;
    Ok(())
}

/// Read and decrypt an encrypted file.
pub fn decrypt_file(password: &str, source: impl AsRef<Path>) -> Result<Vec<u8>, CryptoError> {
    let encrypted = fs::read(source)?;
    decrypt(password, &encrypted)
}

fn derive_key(password: &str, salt: &[u8]) -> Result<Zeroizing<[u8; KEY_LENGTH]>, CryptoError> {
    let params = Params::new(19 * 1024, 2, 1, Some(KEY_LENGTH))?;
    let argon2 = Argon2::new(Algorithm::Argon2id, Version::V0x13, params);
    let mut key = Zeroizing::new([0u8; KEY_LENGTH]);
    argon2.hash_password_into(password.as_bytes(), salt, key.as_mut())?;
    Ok(key)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::crypto::IdentityKeypair;

    #[test]
    fn encrypts_and_decrypts_round_trip() {
        let plaintext = b"CipherVeil local data";
        let encrypted = encrypt("correct horse battery staple", plaintext).unwrap();

        assert_ne!(encrypted, plaintext);
        assert_eq!(
            decrypt("correct horse battery staple", &encrypted).unwrap(),
            plaintext
        );
        assert!(matches!(
            decrypt("wrong password", &encrypted),
            Err(CryptoError::AuthenticationFailed)
        ));
    }

    #[test]
    fn identity_private_material_round_trips() {
        let identity = IdentityKeypair::generate().unwrap();
        let restored = IdentityKeypair::from_private_bytes(&identity.private_bytes()).unwrap();

        assert_eq!(
            identity.signing_public_key().to_bytes(),
            restored.signing_public_key().to_bytes()
        );
        assert_eq!(
            identity.encryption_public_key(),
            restored.encryption_public_key()
        );
    }
}

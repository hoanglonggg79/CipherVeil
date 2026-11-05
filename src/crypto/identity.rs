use bip39::{Language, Mnemonic, WordCount};
use ed25519_dalek::{SigningKey, VerifyingKey};
use getrandom::fill as fill_random;
use hkdf::Hkdf;
use sha2::Sha512;
use x25519_dalek::{X25519_BASEPOINT_BYTES, x25519};
use zeroize::{Zeroize, ZeroizeOnDrop, Zeroizing};

use super::{CryptoError, decrypt_file, encrypt_file};

const PRIVATE_KEY_BYTES: usize = 64;
const IDENTITY_PAYLOAD_MAGIC: &[u8; 4] = b"CVIK";
const IDENTITY_PAYLOAD_VERSION: u8 = 1;
const IDENTITY_PAYLOAD_LENGTH: usize = 4 + 1 + PRIVATE_KEY_BYTES;
const SIGNING_KEY_INFO: &[u8] = b"CipherVeil identity Ed25519 signing key v1";
const ENCRYPTION_KEY_INFO: &[u8] = b"CipherVeil identity X25519 encryption key v1";
const DERIVATION_SALT: &[u8] = b"CipherVeil BIP39 identity derivation v1";
const SHORT_CODE_LENGTH: usize = 54;

/// Supported recovery phrase lengths for the initial identity flow.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RecoveryPhraseLength {
    /// 128 bits of entropy plus checksum, represented by 12 words.
    Words12,
    /// 256 bits of entropy plus checksum, represented by 24 words.
    Words24,
}

impl RecoveryPhraseLength {
    fn word_count(self) -> WordCount {
        match self {
            Self::Words12 => WordCount::Words12,
            Self::Words24 => WordCount::Words24,
        }
    }
}

/// A locally generated identity consisting of signing and key-agreement keys.
///
/// The private material is never formatted for display. Callers should keep
/// the value in memory only for as long as it is needed and encrypt its
/// serialized form with [`crate::crypto::encrypt`] before persisting it.
#[derive(Zeroize, ZeroizeOnDrop)]
pub struct IdentityKeypair {
    signing_private: [u8; 32],
    x25519_private: [u8; 32],
}

impl IdentityKeypair {
    /// Generate a fresh Ed25519/X25519 identity using the operating system RNG.
    pub fn generate() -> Result<Self, CryptoError> {
        let mut signing_bytes = [0u8; 32];
        let mut x25519_bytes = [0u8; 32];

        fill_random(&mut signing_bytes)?;
        fill_random(&mut x25519_bytes)?;

        Ok(Self {
            signing_private: signing_bytes,
            x25519_private: x25519_bytes,
        })
    }

    /// Generate an English BIP-39 recovery phrase and derive an identity from it.
    ///
    /// The optional passphrase is part of BIP-39's seed derivation. A different
    /// passphrase produces a different identity from the same recovery phrase,
    /// so callers must preserve it alongside the phrase.
    pub fn generate_with_mnemonic(
        length: RecoveryPhraseLength,
        passphrase: &str,
    ) -> Result<(Self, Zeroizing<String>), CryptoError> {
        let mnemonic = Mnemonic::generate_in(Language::English, length.word_count())?;
        let phrase = Zeroizing::new(mnemonic.to_string());
        let identity = Self::from_parsed_mnemonic(&mnemonic, passphrase)?;
        Ok((identity, phrase))
    }

    /// Restore an identity from an English BIP-39 recovery phrase.
    ///
    /// The phrase checksum and word list are validated before any keys are
    /// derived. An empty passphrase is valid and is the usual default.
    pub fn from_mnemonic(mnemonic: &str, passphrase: &str) -> Result<Self, CryptoError> {
        let mnemonic = Mnemonic::parse_in(Language::English, mnemonic)?;
        Self::from_parsed_mnemonic(&mnemonic, passphrase)
    }

    fn from_parsed_mnemonic(mnemonic: &Mnemonic, passphrase: &str) -> Result<Self, CryptoError> {
        let bip39_seed = Zeroizing::new(mnemonic.to_seed(passphrase));
        let hkdf = Hkdf::<Sha512>::new(Some(DERIVATION_SALT), bip39_seed.as_ref());
        let mut signing_private = Zeroizing::new([0u8; 32]);
        let mut x25519_private = Zeroizing::new([0u8; 32]);

        hkdf.expand(SIGNING_KEY_INFO, signing_private.as_mut())
            .map_err(|_| CryptoError::IdentityKeyDerivation)?;
        hkdf.expand(ENCRYPTION_KEY_INFO, x25519_private.as_mut())
            .map_err(|_| CryptoError::IdentityKeyDerivation)?;

        Ok(Self {
            signing_private: *signing_private,
            x25519_private: *x25519_private,
        })
    }

    /// Restore an identity from its 64-byte private representation.
    ///
    /// This method does not decrypt data. The caller must decrypt the bytes
    /// with [`crate::crypto::decrypt`] before passing them here.
    pub fn from_private_bytes(bytes: &[u8]) -> Result<Self, CryptoError> {
        if bytes.len() != PRIVATE_KEY_BYTES {
            return Err(CryptoError::InvalidKeyMaterial);
        }

        let mut signing_bytes = [0u8; 32];
        let mut x25519_bytes = [0u8; 32];
        signing_bytes.copy_from_slice(&bytes[..32]);
        x25519_bytes.copy_from_slice(&bytes[32..]);

        let identity = Self {
            signing_private: signing_bytes,
            x25519_private: x25519_bytes,
        };
        Ok(identity)
    }

    /// Return the private representation for encrypted persistence.
    pub fn private_bytes(&self) -> [u8; PRIVATE_KEY_BYTES] {
        let mut bytes = [0u8; PRIVATE_KEY_BYTES];
        bytes[..32].copy_from_slice(&self.signing_private);
        bytes[32..].copy_from_slice(&self.x25519_private);
        bytes
    }

    /// Persist the private identity material in an authenticated encrypted file.
    ///
    /// The file contains no plaintext private key. The master password is
    /// processed by Argon2id and the resulting key is used by the XChaCha20-
    /// Poly1305 storage envelope.
    pub fn save_encrypted(
        &self,
        master_password: &str,
        destination: impl AsRef<std::path::Path>,
    ) -> Result<(), CryptoError> {
        let mut payload = [0u8; IDENTITY_PAYLOAD_LENGTH];
        payload[..IDENTITY_PAYLOAD_MAGIC.len()].copy_from_slice(IDENTITY_PAYLOAD_MAGIC);
        payload[IDENTITY_PAYLOAD_MAGIC.len()] = IDENTITY_PAYLOAD_VERSION;
        let mut private_key = self.private_bytes();
        payload[IDENTITY_PAYLOAD_MAGIC.len() + 1..].copy_from_slice(&private_key);
        private_key.zeroize();

        let result = encrypt_file(master_password, &payload, destination);
        payload.zeroize();
        result
    }

    /// Load private identity material from an authenticated encrypted file.
    pub fn load_encrypted(
        master_password: &str,
        source: impl AsRef<std::path::Path>,
    ) -> Result<Self, CryptoError> {
        let mut payload = decrypt_file(master_password, source)?;
        let result = if payload.len() != IDENTITY_PAYLOAD_LENGTH
            || &payload[..IDENTITY_PAYLOAD_MAGIC.len()] != IDENTITY_PAYLOAD_MAGIC
            || payload[IDENTITY_PAYLOAD_MAGIC.len()] != IDENTITY_PAYLOAD_VERSION
        {
            Err(CryptoError::InvalidIdentityEnvelope)
        } else {
            Self::from_private_bytes(&payload[IDENTITY_PAYLOAD_MAGIC.len() + 1..])
        };
        payload.zeroize();
        result
    }

    /// Return the Ed25519 public identity key.
    pub fn signing_public_key(&self) -> VerifyingKey {
        SigningKey::from_bytes(&self.signing_private).verifying_key()
    }

    /// Return a stable, display-only shorthand for this identity.
    ///
    /// The result is 54 lowercase hex characters derived from the Ed25519
    /// public key. It is **not** a v3 onion address and cannot be dialled.
    ///
    /// The real inbound address is the one Arti assigns to the launched Onion
    /// Service (see `EmbeddedTorClient::start_onion_service`) and is only
    /// available once Tor has bootstrapped. This shorthand exists so the
    /// interface can show *something* identifying while Tor is still starting,
    /// without ever presenting a fake dialable address.
    pub fn identity_short_code(&self) -> String {
        let signing_hex = hex::encode(self.signing_public_key().to_bytes());
        signing_hex[..SHORT_CODE_LENGTH].to_string()
    }

    /// Return the X25519 public key used for key agreement.
    pub fn encryption_public_key(&self) -> [u8; 32] {
        x25519(self.x25519_private, X25519_BASEPOINT_BYTES)
    }

    /// Derive a shared X25519 secret with a peer's public encryption key.
    ///
    /// The result is rejected when X25519 produces the all-zero value, which
    /// indicates a low-order or otherwise invalid peer public key.
    pub(crate) fn shared_secret(
        &self,
        peer_public_key: [u8; 32],
    ) -> Result<Zeroizing<[u8; 32]>, CryptoError> {
        let shared = x25519(self.x25519_private, peer_public_key);
        if shared == [0u8; 32] {
            return Err(CryptoError::InvalidKeyMaterial);
        }
        Ok(Zeroizing::new(shared))
    }

    /// Sign a message with the local identity key.
    pub fn sign(&self, message: &[u8]) -> ed25519_dalek::Signature {
        use ed25519_dalek::Signer;

        SigningKey::from_bytes(&self.signing_private).sign(message)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ed25519_dalek::Verifier;

    #[test]
    fn generates_and_restores_a_12_word_identity() {
        let (identity, phrase) =
            IdentityKeypair::generate_with_mnemonic(RecoveryPhraseLength::Words12, "").unwrap();
        let restored = IdentityKeypair::from_mnemonic(&phrase, "").unwrap();

        assert_eq!(phrase.split_whitespace().count(), 12);
        assert_eq!(
            identity.signing_public_key().to_bytes(),
            restored.signing_public_key().to_bytes()
        );
        assert_eq!(
            identity.encryption_public_key(),
            restored.encryption_public_key()
        );
    }

    #[test]
    fn generates_a_24_word_identity() {
        let (_identity, phrase) =
            IdentityKeypair::generate_with_mnemonic(RecoveryPhraseLength::Words24, "").unwrap();

        assert_eq!(phrase.split_whitespace().count(), 24);
        assert!(IdentityKeypair::from_mnemonic(&phrase, "").is_ok());
    }

    #[test]
    fn passphrase_changes_the_derived_identity() {
        let phrase = "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about";
        let without_passphrase = IdentityKeypair::from_mnemonic(phrase, "").unwrap();
        let with_passphrase = IdentityKeypair::from_mnemonic(phrase, "CipherVeil").unwrap();

        assert_ne!(
            without_passphrase.signing_public_key().to_bytes(),
            with_passphrase.signing_public_key().to_bytes()
        );
    }

    #[test]
    fn derived_identity_can_sign_and_verify() {
        let phrase = "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about";
        let identity = IdentityKeypair::from_mnemonic(phrase, "").unwrap();
        let message = b"CipherVeil identity test";
        let signature = identity.sign(message);

        identity
            .signing_public_key()
            .verify(message, &signature)
            .unwrap();
    }

    #[test]
    fn short_code_is_stable_and_never_looks_like_a_dialable_address() {
        let (identity, _phrase) =
            IdentityKeypair::generate_with_mnemonic(RecoveryPhraseLength::Words12, "").unwrap();
        let short_code = identity.identity_short_code();

        assert_eq!(short_code.len(), SHORT_CODE_LENGTH);
        assert!(short_code.chars().all(|c| c.is_ascii_hexdigit()));
        assert_eq!(short_code, identity.identity_short_code());
        assert!(!short_code.contains(".onion"));
    }

    #[test]
    fn rejects_invalid_recovery_phrase() {
        let result = IdentityKeypair::from_mnemonic(
            "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon",
            "",
        );

        assert!(matches!(result, Err(CryptoError::Mnemonic(_))));
    }
}

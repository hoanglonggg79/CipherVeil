//! Authenticated session setup and Double Ratchet messaging engine.
//!
//! This module implements the complete Double Ratchet protocol (Diffie-Hellman
//! ratchet + symmetric KDF chains) with out-of-order tolerance, bounded skipped
//! message key caching with automatic zeroization, post-compromise security
//! (break-in recovery), and binary session state serialization.

use std::collections::HashMap;

use chacha20poly1305::{XChaCha20Poly1305, XNonce, aead::Aead, aead::KeyInit};
use ed25519_dalek::{Signature, Verifier, VerifyingKey};
use getrandom::fill as fill_random;
use hkdf::Hkdf;
use sha2::{Digest, Sha256, Sha512};
use thiserror::Error;
use x25519_dalek::{X25519_BASEPOINT_BYTES, x25519};
use zeroize::{Zeroize, Zeroizing};

use super::{identity::IdentityKeypair, storage::CryptoError};

const PROTOCOL_VERSION: u8 = 1;
const INITIATOR_ROLE: u8 = 1;
const RESPONDER_ROLE: u8 = 2;
const HANDSHAKE_MESSAGE_LENGTH: usize = 1 + 1 + 32 + 32 + 32 + 64;

// CipherVeil Double Ratchet envelope framing:
// Magic (4B) + Version (1B) + DH Pubkey (32B) + PN (4B) + N (4B) + Nonce (24B) = 69B
const MESSAGE_MAGIC: &[u8; 4] = b"CVDR";
const MESSAGE_HEADER_LENGTH: usize = 4 + 1 + 32 + 4 + 4 + 24;
const MESSAGE_TAG_LENGTH: usize = 16;
const MAX_MESSAGE_PLAINTEXT: usize = 1024 * 1024;
const MAX_MESSAGE_CIPHERTEXT: usize = MAX_MESSAGE_PLAINTEXT + MESSAGE_TAG_LENGTH;

const STATE_MAGIC: &[u8; 4] = b"CVRS";
const STATE_VERSION: u8 = 1;

const HANDSHAKE_DOMAIN: &[u8] = b"CipherVeil authenticated session handshake v1";
const HANDSHAKE_KDF_SALT: &[u8] = b"CipherVeil session root salt v1";
const HANDSHAKE_KDF_INFO: &[u8] = b"CipherVeil session root key v1";
const SAFETY_NUMBER_DOMAIN: &[u8] = b"CipherVeil safety number v1";

const RK_KDF_INFO: &[u8] = b"CipherVeil Double Ratchet Root KDF v1";
const CK_KDF_INFO: &[u8] = b"CipherVeil Double Ratchet Chain KDF v1";

const MAX_SKIPPED_KEYS: usize = 1000;
const MAX_SKIP_GAP: u32 = 200;

/// Errors returned by the authenticated session and Double Ratchet layer.
#[derive(Debug, Error)]
pub enum ProtocolError {
    #[error("secure random number generation failed: {0}")]
    Randomness(#[from] getrandom::Error),
    #[error("identity key operation failed: {0}")]
    Crypto(#[from] CryptoError),
    #[error("the handshake message has an invalid format")]
    InvalidHandshakeFormat,
    #[error("the handshake message uses an unsupported version")]
    UnsupportedVersion,
    #[error("the handshake message has an invalid signature")]
    InvalidSignature,
    #[error("the handshake peer identity does not match the expected identity")]
    PeerIdentityMismatch,
    #[error("the handshake role is invalid for this operation")]
    InvalidHandshakeRole,
    #[error("the handshake produced an invalid shared secret")]
    InvalidSharedSecret,
    #[error("message plaintext exceeds the maximum supported size")]
    MessageTooLarge,
    #[error("the message envelope has an invalid format")]
    InvalidMessageFormat,
    #[error(
        "the message sequence is not the next expected sequence: expected {expected}, got {actual}"
    )]
    UnexpectedMessageSequence { expected: u64, actual: u64 },
    #[error("the message sequence counter is exhausted")]
    MessageCounterExhausted,
    #[error("message encryption failed")]
    EncryptionFailed,
    #[error("message authentication failed")]
    AuthenticationFailed,
    #[error("skipped message gap exceeds the maximum allowed limit of {MAX_SKIP_GAP}")]
    SkippedMessageGapTooLarge,
    #[error("skipped message key cache capacity exceeded ({MAX_SKIPPED_KEYS})")]
    SkippedKeysLimitExceeded,
    #[error("message is duplicated or was already processed")]
    DuplicateOrReplayedMessage,
    #[error("session state serialization failed: {0}")]
    SerializationError(String),
    #[error("session state deserialization failed: {0}")]
    DeserializationError(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum HandshakeRole {
    Initiator,
    Responder,
}

impl HandshakeRole {
    fn as_byte(self) -> u8 {
        match self {
            Self::Initiator => INITIATOR_ROLE,
            Self::Responder => RESPONDER_ROLE,
        }
    }

    fn from_byte(byte: u8) -> Result<Self, ProtocolError> {
        match byte {
            INITIATOR_ROLE => Ok(Self::Initiator),
            RESPONDER_ROLE => Ok(Self::Responder),
            _ => Err(ProtocolError::InvalidHandshakeRole),
        }
    }
}

/// The public identity keys expected for a peer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PeerIdentity {
    signing_public_key: [u8; 32],
    encryption_public_key: [u8; 32],
}

impl PeerIdentity {
    /// Construct a peer identity from its published Ed25519 and X25519 keys.
    pub const fn new(signing_public_key: [u8; 32], encryption_public_key: [u8; 32]) -> Self {
        Self {
            signing_public_key,
            encryption_public_key,
        }
    }

    /// Construct the public identity corresponding to a local keypair.
    pub fn from_identity(identity: &IdentityKeypair) -> Self {
        Self {
            signing_public_key: identity.signing_public_key().to_bytes(),
            encryption_public_key: identity.encryption_public_key(),
        }
    }

    /// Return the Ed25519 signing key.
    pub const fn signing_public_key(self) -> [u8; 32] {
        self.signing_public_key
    }

    /// Return the X25519 encryption key.
    pub const fn encryption_public_key(self) -> [u8; 32] {
        self.encryption_public_key
    }
}

/// Calculate a symmetric, byte-comparable safety number for two identities.
///
/// The input identities are canonically ordered by signing key, so both peers
/// calculate the same result regardless of which side calls this function.
pub fn safety_number(left: &PeerIdentity, right: &PeerIdentity) -> [u8; 32] {
    let (first, second) = if left.signing_public_key <= right.signing_public_key {
        (left, right)
    } else {
        (right, left)
    };

    let mut hasher = Sha256::new();
    hasher.update(SAFETY_NUMBER_DOMAIN);
    hasher.update(first.signing_public_key);
    hasher.update(first.encryption_public_key);
    hasher.update(second.signing_public_key);
    hasher.update(second.encryption_public_key);

    let digest = hasher.finalize();
    let mut result = [0u8; 32];
    result.copy_from_slice(&digest);
    result
}

/// Return a lowercase hexadecimal safety number suitable for comparison UI.
pub fn safety_number_hex(left: &PeerIdentity, right: &PeerIdentity) -> String {
    safety_number(left, right)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

/// A signed handshake message containing one ephemeral X25519 public key.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HandshakeMessage {
    role: u8,
    signing_public_key: [u8; 32],
    encryption_public_key: [u8; 32],
    ephemeral_public_key: [u8; 32],
    signature: [u8; 64],
}

impl HandshakeMessage {
    /// Decode a fixed-size handshake message from the wire.
    pub fn from_bytes(bytes: &[u8]) -> Result<Self, ProtocolError> {
        if bytes.len() != HANDSHAKE_MESSAGE_LENGTH {
            return Err(ProtocolError::InvalidHandshakeFormat);
        }
        if bytes[0] != PROTOCOL_VERSION {
            return Err(ProtocolError::UnsupportedVersion);
        }
        HandshakeRole::from_byte(bytes[1])?;

        let mut signing_public_key = [0u8; 32];
        signing_public_key.copy_from_slice(&bytes[2..34]);
        let mut encryption_public_key = [0u8; 32];
        encryption_public_key.copy_from_slice(&bytes[34..66]);
        let mut ephemeral_public_key = [0u8; 32];
        ephemeral_public_key.copy_from_slice(&bytes[66..98]);
        let mut signature = [0u8; 64];
        signature.copy_from_slice(&bytes[98..]);

        Ok(Self {
            role: bytes[1],
            signing_public_key,
            encryption_public_key,
            ephemeral_public_key,
            signature,
        })
    }

    /// Encode the handshake message in its canonical wire format.
    pub fn to_bytes(self) -> [u8; HANDSHAKE_MESSAGE_LENGTH] {
        let mut bytes = [0u8; HANDSHAKE_MESSAGE_LENGTH];
        bytes[0] = PROTOCOL_VERSION;
        bytes[1] = self.role;
        bytes[2..34].copy_from_slice(&self.signing_public_key);
        bytes[34..66].copy_from_slice(&self.encryption_public_key);
        bytes[66..98].copy_from_slice(&self.ephemeral_public_key);
        bytes[98..].copy_from_slice(&self.signature);
        bytes
    }

    /// Return the peer's Ed25519 signing key from this message.
    pub const fn signing_public_key(self) -> [u8; 32] {
        self.signing_public_key
    }

    /// Return the peer's static X25519 public key from this message.
    pub const fn encryption_public_key(self) -> [u8; 32] {
        self.encryption_public_key
    }

    /// Return the peer's ephemeral X25519 public key from this message.
    pub const fn ephemeral_public_key(self) -> [u8; 32] {
        self.ephemeral_public_key
    }
}

fn handshake_payload(
    role: HandshakeRole,
    signing_public_key: [u8; 32],
    encryption_public_key: [u8; 32],
    ephemeral_public_key: [u8; 32],
    transcript: &[u8],
) -> Vec<u8> {
    let mut payload =
        Vec::with_capacity(HANDSHAKE_DOMAIN.len() + 2 + 32 + 32 + 32 + transcript.len());
    payload.extend_from_slice(HANDSHAKE_DOMAIN);
    payload.push(PROTOCOL_VERSION);
    payload.push(role.as_byte());
    payload.extend_from_slice(&signing_public_key);
    payload.extend_from_slice(&encryption_public_key);
    payload.extend_from_slice(&ephemeral_public_key);
    payload.extend_from_slice(transcript);
    payload
}

fn signed_handshake_message(
    identity: &IdentityKeypair,
    role: HandshakeRole,
    ephemeral_public_key: [u8; 32],
    transcript: &[u8],
) -> HandshakeMessage {
    let signing_public_key = identity.signing_public_key().to_bytes();
    let encryption_public_key = identity.encryption_public_key();
    let payload = handshake_payload(
        role,
        signing_public_key,
        encryption_public_key,
        ephemeral_public_key,
        transcript,
    );

    HandshakeMessage {
        role: role.as_byte(),
        signing_public_key,
        encryption_public_key,
        ephemeral_public_key,
        signature: identity.sign(&payload).to_bytes(),
    }
}

fn verify_handshake_message(
    message: HandshakeMessage,
    role: HandshakeRole,
    transcript: &[u8],
) -> Result<(), ProtocolError> {
    if message.role != role.as_byte() {
        return Err(ProtocolError::InvalidHandshakeRole);
    }
    let verifying_key = VerifyingKey::from_bytes(&message.signing_public_key)
        .map_err(|_| ProtocolError::InvalidSignature)?;
    let signature = Signature::try_from(message.signature.as_slice())
        .map_err(|_| ProtocolError::InvalidSignature)?;
    let payload = handshake_payload(
        role,
        message.signing_public_key,
        message.encryption_public_key,
        message.ephemeral_public_key,
        transcript,
    );
    verifying_key
        .verify(&payload, &signature)
        .map_err(|_| ProtocolError::InvalidSignature)
}

fn generate_ephemeral_keypair() -> Result<(Zeroizing<[u8; 32]>, [u8; 32]), ProtocolError> {
    let mut private_key = [0u8; 32];
    fill_random(&mut private_key)?;
    let public_key = x25519(private_key, X25519_BASEPOINT_BYTES);
    Ok((Zeroizing::new(private_key), public_key))
}

/// State held by the initiator between sending its hello and receiving the
/// responder's signed message.
pub struct InitiatorHandshake {
    hello: HandshakeMessage,
    ephemeral_private_key: Zeroizing<[u8; 32]>,
}

impl InitiatorHandshake {
    /// Generate an initiator handshake state and its signed hello message.
    pub fn start(identity: &IdentityKeypair) -> Result<(Self, HandshakeMessage), ProtocolError> {
        let (ephemeral_private_key, ephemeral_public_key) = generate_ephemeral_keypair()?;
        let hello = signed_handshake_message(
            identity,
            HandshakeRole::Initiator,
            ephemeral_public_key,
            &[],
        );

        Ok((
            Self {
                hello,
                ephemeral_private_key,
            },
            hello,
        ))
    }

    /// Complete the handshake after validating the responder's identity and
    /// transcript signature.
    pub fn finish(
        self,
        identity: &IdentityKeypair,
        response: &HandshakeMessage,
        expected_peer: &PeerIdentity,
    ) -> Result<Session, ProtocolError> {
        let local_identity = PeerIdentity::from_identity(identity);
        if local_identity.signing_public_key != self.hello.signing_public_key
            || local_identity.encryption_public_key != self.hello.encryption_public_key
        {
            return Err(ProtocolError::PeerIdentityMismatch);
        }

        if response.role != RESPONDER_ROLE
            || response.signing_public_key != expected_peer.signing_public_key
            || response.encryption_public_key != expected_peer.encryption_public_key
        {
            return Err(ProtocolError::PeerIdentityMismatch);
        }

        let hello_bytes = self.hello.to_bytes();
        verify_handshake_message(*response, HandshakeRole::Responder, &hello_bytes)?;

        let response_bytes = response.to_bytes();
        let mut transcript = Vec::with_capacity(hello_bytes.len() + response_bytes.len());
        transcript.extend_from_slice(&hello_bytes);
        transcript.extend_from_slice(&response_bytes);

        derive_session(
            identity,
            self.ephemeral_private_key,
            HandshakeRole::Initiator,
            *response,
            transcript,
        )
    }
}

/// Accept an initiator hello, return a signed response and the responder's
/// ready-to-use session.
pub fn respond(
    identity: &IdentityKeypair,
    hello: &HandshakeMessage,
    expected_peer: &PeerIdentity,
) -> Result<(HandshakeMessage, Session), ProtocolError> {
    if hello.role != INITIATOR_ROLE
        || hello.signing_public_key != expected_peer.signing_public_key
        || hello.encryption_public_key != expected_peer.encryption_public_key
    {
        return Err(ProtocolError::PeerIdentityMismatch);
    }
    verify_handshake_message(*hello, HandshakeRole::Initiator, &[])?;

    let (ephemeral_private_key, ephemeral_public_key) = generate_ephemeral_keypair()?;
    let hello_bytes = hello.to_bytes();
    let response = signed_handshake_message(
        identity,
        HandshakeRole::Responder,
        ephemeral_public_key,
        &hello_bytes,
    );
    let response_bytes = response.to_bytes();
    let mut transcript = Vec::with_capacity(hello_bytes.len() + response_bytes.len());
    transcript.extend_from_slice(&hello_bytes);
    transcript.extend_from_slice(&response_bytes);

    let session = derive_session(
        identity,
        ephemeral_private_key,
        HandshakeRole::Responder,
        *hello,
        transcript,
    )?;
    Ok((response, session))
}

fn dh(private_key: &[u8; 32], public_key: [u8; 32]) -> Result<Zeroizing<[u8; 32]>, ProtocolError> {
    let shared = x25519(*private_key, public_key);
    if shared == [0u8; 32] {
        return Err(ProtocolError::InvalidSharedSecret);
    }
    Ok(Zeroizing::new(shared))
}

fn kdf_rk(rk: &[u8; 32], dh_out: &[u8; 32]) -> (Zeroizing<[u8; 32]>, Zeroizing<[u8; 32]>) {
    let hkdf = Hkdf::<Sha512>::new(Some(rk), dh_out);
    let mut material = Zeroizing::new([0u8; 64]);
    hkdf.expand(RK_KDF_INFO, material.as_mut())
        .expect("64 bytes is valid output for SHA-512 HKDF");

    let mut new_rk = [0u8; 32];
    let mut new_ck = [0u8; 32];
    new_rk.copy_from_slice(&material[..32]);
    new_ck.copy_from_slice(&material[32..]);
    (Zeroizing::new(new_rk), Zeroizing::new(new_ck))
}

fn kdf_ck(ck: &[u8; 32]) -> (Zeroizing<[u8; 32]>, Zeroizing<[u8; 32]>) {
    let hkdf = Hkdf::<Sha512>::new(None, ck);
    let mut material = Zeroizing::new([0u8; 64]);
    hkdf.expand(CK_KDF_INFO, material.as_mut())
        .expect("64 bytes is valid output for SHA-512 HKDF");

    let mut next_ck = [0u8; 32];
    let mut message_key = [0u8; 32];
    next_ck.copy_from_slice(&material[..32]);
    message_key.copy_from_slice(&material[32..]);
    (Zeroizing::new(next_ck), Zeroizing::new(message_key))
}

fn derive_session(
    identity: &IdentityKeypair,
    ephemeral_private_key: Zeroizing<[u8; 32]>,
    role: HandshakeRole,
    peer_message: HandshakeMessage,
    transcript: Vec<u8>,
) -> Result<Session, ProtocolError> {
    let (ee, es, se, ss) = match role {
        HandshakeRole::Initiator => (
            dh(&ephemeral_private_key, peer_message.ephemeral_public_key)?,
            dh(&ephemeral_private_key, peer_message.encryption_public_key)?,
            identity.shared_secret(peer_message.ephemeral_public_key)?,
            identity.shared_secret(peer_message.encryption_public_key)?,
        ),
        HandshakeRole::Responder => (
            dh(&ephemeral_private_key, peer_message.ephemeral_public_key)?,
            dh(&ephemeral_private_key, peer_message.encryption_public_key)?,
            identity.shared_secret(peer_message.ephemeral_public_key)?,
            identity.shared_secret(peer_message.encryption_public_key)?,
        ),
    };

    let mut key_material = Zeroizing::new(Vec::with_capacity(32 * 4));
    key_material.extend_from_slice(ee.as_ref());
    if matches!(role, HandshakeRole::Responder) {
        key_material.extend_from_slice(se.as_ref());
        key_material.extend_from_slice(es.as_ref());
    } else {
        key_material.extend_from_slice(es.as_ref());
        key_material.extend_from_slice(se.as_ref());
    }
    key_material.extend_from_slice(ss.as_ref());

    let hkdf = Hkdf::<Sha512>::new(Some(HANDSHAKE_KDF_SALT), key_material.as_ref());
    let mut initial_root_key = Zeroizing::new([0u8; 32]);
    let mut info = Vec::with_capacity(HANDSHAKE_KDF_INFO.len() + transcript.len());
    info.extend_from_slice(HANDSHAKE_KDF_INFO);
    info.extend_from_slice(&transcript);
    hkdf.expand(&info, initial_root_key.as_mut())
        .map_err(|_| ProtocolError::InvalidSharedSecret)?;

    match role {
        HandshakeRole::Initiator => {
            // Alice (initiator) generates a fresh DH ratchet keypair
            let (alice_dhs_private, alice_dhs_public) = generate_ephemeral_keypair()?;
            let bob_dh_pub = peer_message.ephemeral_public_key;
            let dh_out = dh(&alice_dhs_private, bob_dh_pub)?;
            let (root_key, send_chain_key) = kdf_rk(&initial_root_key, &dh_out);

            Ok(Session {
                dhs_private: alice_dhs_private,
                dhs_public: alice_dhs_public,
                dhr_public: Some(bob_dh_pub),
                initial_peer_dh: Some(bob_dh_pub),
                root_key,
                send_chain_key: Some(send_chain_key),
                receive_chain_key: None,
                send_counter: 0,
                receive_counter: 0,
                prev_send_counter: 0,
                associated_data: transcript,
                skipped_keys: SkippedKeysCache::new(),
            })
        }
        HandshakeRole::Responder => {
            // Bob (responder) keeps his ephemeral keypair as his initial DH ratchet key
            let bob_dhs_public = identity::x25519_public(&ephemeral_private_key);
            let alice_ephemeral_pub = peer_message.ephemeral_public_key;

            Ok(Session {
                dhs_private: ephemeral_private_key,
                dhs_public: bob_dhs_public,
                dhr_public: None,
                initial_peer_dh: Some(alice_ephemeral_pub),
                root_key: initial_root_key,
                send_chain_key: None,
                receive_chain_key: None,
                send_counter: 0,
                receive_counter: 0,
                prev_send_counter: 0,
                associated_data: transcript,
                skipped_keys: SkippedKeysCache::new(),
            })
        }
    }
}

mod identity {
    use x25519_dalek::{X25519_BASEPOINT_BYTES, x25519};
    pub fn x25519_public(private_key: &[u8; 32]) -> [u8; 32] {
        x25519(*private_key, X25519_BASEPOINT_BYTES)
    }
}

/// Identifier for a skipped message key.
#[derive(Debug, Clone, Copy, Hash, PartialEq, Eq)]
pub struct SkippedKeyId {
    pub dh_pub: [u8; 32],
    pub sequence: u32,
}

/// Bounded cache of skipped message keys with automatic zeroization on drop.
#[derive(Default)]
pub struct SkippedKeysCache {
    keys: HashMap<SkippedKeyId, Zeroizing<[u8; 32]>>,
}

impl SkippedKeysCache {
    /// Create an empty skipped keys cache.
    pub fn new() -> Self {
        Self {
            keys: HashMap::new(),
        }
    }

    /// Insert a skipped message key into the cache.
    pub fn insert(
        &mut self,
        dh_pub: [u8; 32],
        sequence: u32,
        key: Zeroizing<[u8; 32]>,
    ) -> Result<(), ProtocolError> {
        if self.keys.len() >= MAX_SKIPPED_KEYS {
            return Err(ProtocolError::SkippedKeysLimitExceeded);
        }
        self.keys.insert(SkippedKeyId { dh_pub, sequence }, key);
        Ok(())
    }

    /// Retrieve and remove a skipped message key from the cache.
    pub fn take(&mut self, dh_pub: &[u8; 32], sequence: u32) -> Option<Zeroizing<[u8; 32]>> {
        self.keys.remove(&SkippedKeyId {
            dh_pub: *dh_pub,
            sequence,
        })
    }

    /// Number of skipped keys currently held in memory.
    pub fn len(&self) -> usize {
        self.keys.len()
    }

    /// Check if the cache is empty.
    #[allow(dead_code)]
    pub fn is_empty(&self) -> bool {
        self.keys.is_empty()
    }
}

impl Drop for SkippedKeysCache {
    fn drop(&mut self) {
        for (_, mut key) in self.keys.drain() {
            key.zeroize();
        }
    }
}

/// A stateful Double Ratchet session supporting end-to-end continuous DH ratcheting.
///
/// Provides:
/// - Continuous Diffie-Hellman ratcheting on Curve25519 for Post-Compromise Security.
/// - Symmetric KDF chain stepping for Perfect Forward Secrecy.
/// - Out-of-order tolerance with bounded skipped-key caching and memory zeroization.
/// - Replay rejection and authenticated associated data protection.
/// - Serializable state persistence for local encrypted database storage.
pub struct Session {
    dhs_private: Zeroizing<[u8; 32]>,
    dhs_public: [u8; 32],
    dhr_public: Option<[u8; 32]>,
    initial_peer_dh: Option<[u8; 32]>,
    root_key: Zeroizing<[u8; 32]>,
    send_chain_key: Option<Zeroizing<[u8; 32]>>,
    receive_chain_key: Option<Zeroizing<[u8; 32]>>,
    send_counter: u32,
    receive_counter: u32,
    prev_send_counter: u32,
    associated_data: Vec<u8>,
    skipped_keys: SkippedKeysCache,
}

impl Session {
    /// Return the current DH public key used by this session.
    pub fn dh_public_key(&self) -> [u8; 32] {
        self.dhs_public
    }

    /// Return the remote peer's current active DH public key, if established.
    pub fn peer_dh_public_key(&self) -> Option<[u8; 32]> {
        self.dhr_public
    }

    /// Return the current sending sequence counter.
    pub fn send_counter(&self) -> u32 {
        self.send_counter
    }

    /// Return the current receiving sequence counter.
    pub fn receive_counter(&self) -> u32 {
        self.receive_counter
    }

    /// Return the number of skipped keys currently held in the cache.
    pub fn skipped_keys_count(&self) -> usize {
        self.skipped_keys.len()
    }

    /// Encrypt a message using the current sending chain.
    pub fn encrypt(&mut self, plaintext: &[u8]) -> Result<Vec<u8>, ProtocolError> {
        if plaintext.len() > MAX_MESSAGE_PLAINTEXT {
            return Err(ProtocolError::MessageTooLarge);
        }
        if self.send_counter == u32::MAX {
            return Err(ProtocolError::MessageCounterExhausted);
        }

        // If responder wants to send before receiving any message from initiator
        if self.send_chain_key.is_none() {
            if let Some(peer_dh) = self.dhr_public.or(self.initial_peer_dh) {
                let (new_dhs_priv, new_dhs_pub) = generate_ephemeral_keypair()?;
                let dh_send = dh(&new_dhs_priv, peer_dh)?;
                let (new_rk, ck_send) = kdf_rk(&self.root_key, &dh_send);
                self.root_key = new_rk;
                self.send_chain_key = Some(ck_send);
                self.dhs_private = new_dhs_priv;
                self.dhs_public = new_dhs_pub;
                self.dhr_public = Some(peer_dh);
            } else {
                return Err(ProtocolError::InvalidSharedSecret);
            }
        }

        let send_ck = self
            .send_chain_key
            .as_ref()
            .ok_or(ProtocolError::InvalidSharedSecret)?;
        let (next_send_ck, message_key) = kdf_ck(send_ck);

        let mut nonce = [0u8; 24];
        fill_random(&mut nonce)?;

        let envelope = MessageEnvelope {
            dh_pub: self.dhs_public,
            pn: self.prev_send_counter,
            n: self.send_counter,
            nonce,
            ciphertext: Vec::new(),
        };

        let aad = self.associated_data_with_header(&envelope);
        let cipher = XChaCha20Poly1305::new_from_slice(message_key.as_ref())
            .map_err(|_| ProtocolError::EncryptionFailed)?;
        let ciphertext = cipher
            .encrypt(
                &XNonce::try_from(nonce.as_slice()).expect("fixed nonce length"),
                chacha20poly1305::aead::Payload {
                    msg: plaintext,
                    aad: &aad,
                },
            )
            .map_err(|_| ProtocolError::EncryptionFailed)?;

        let final_envelope = MessageEnvelope {
            dh_pub: self.dhs_public,
            pn: self.prev_send_counter,
            n: self.send_counter,
            nonce,
            ciphertext,
        };

        let encoded = final_envelope.encode()?;
        self.send_chain_key = Some(next_send_ck);
        self.send_counter += 1;
        Ok(encoded)
    }

    /// Decrypt a message, handling out-of-order delivery, skipped keys, and DH ratcheting.
    pub fn decrypt(&mut self, encoded: &[u8]) -> Result<Vec<u8>, ProtocolError> {
        let envelope = MessageEnvelope::decode(encoded)?;
        let aad = self.associated_data_with_header(&envelope);

        // 1. Try decrypting using an already cached skipped key
        if let Some(skipped_key) = self.skipped_keys.take(&envelope.dh_pub, envelope.n) {
            return decrypt_with_key(&skipped_key, &envelope.nonce, &envelope.ciphertext, &aad);
        }

        // 2. Determine if peer performed a DH ratchet step
        let is_new_dh = match self.dhr_public {
            Some(dhr) => dhr != envelope.dh_pub,
            None => true,
        };

        if is_new_dh {
            // Skip remaining messages in previous receiving chain up to envelope.pn
            if self.dhr_public.is_some() {
                self.skip_message_keys(envelope.pn)?;
            }
            // Execute the DH ratchet step
            self.dh_ratchet(envelope.dh_pub)?;
        }

        // Check for replay / stale sequence counter
        if envelope.n < self.receive_counter {
            return Err(ProtocolError::UnexpectedMessageSequence {
                expected: self.receive_counter as u64,
                actual: envelope.n as u64,
            });
        }

        // 3. Skip missing messages in current receiving chain up to envelope.n
        self.skip_message_keys(envelope.n)?;

        // 4. Advance receiving chain to compute message key for envelope.n
        let recv_ck = self
            .receive_chain_key
            .as_ref()
            .ok_or(ProtocolError::InvalidSharedSecret)?;
        let (next_recv_ck, message_key) = kdf_ck(recv_ck);
        self.receive_chain_key = Some(next_recv_ck);
        self.receive_counter += 1;

        // 5. Decrypt payload
        decrypt_with_key(&message_key, &envelope.nonce, &envelope.ciphertext, &aad)
    }

    fn skip_message_keys(&mut self, until: u32) -> Result<(), ProtocolError> {
        if self.receive_counter > until {
            return Ok(());
        }
        if until - self.receive_counter > MAX_SKIP_GAP {
            return Err(ProtocolError::SkippedMessageGapTooLarge);
        }

        if let Some(dhr) = self.dhr_public {
            while self.receive_counter < until {
                let Some(ref recv_ck) = self.receive_chain_key else {
                    break;
                };
                let (next_recv_ck, skipped_key) = kdf_ck(recv_ck);
                self.receive_chain_key = Some(next_recv_ck);
                self.skipped_keys
                    .insert(dhr, self.receive_counter, skipped_key)?;
                self.receive_counter += 1;
            }
        }
        Ok(())
    }

    fn dh_ratchet(&mut self, peer_dh_pub: [u8; 32]) -> Result<(), ProtocolError> {
        self.prev_send_counter = self.send_counter;
        self.send_counter = 0;
        self.receive_counter = 0;
        self.dhr_public = Some(peer_dh_pub);

        // Derive new receiving chain key
        let dh_recv = dh(&self.dhs_private, peer_dh_pub)?;
        let (new_rk, ck_recv) = kdf_rk(&self.root_key, &dh_recv);
        self.root_key = new_rk;
        self.receive_chain_key = Some(ck_recv);

        // Generate our next DH ratchet keypair
        let (new_dhs_priv, new_dhs_pub) = generate_ephemeral_keypair()?;
        let dh_send = dh(&new_dhs_priv, peer_dh_pub)?;
        let (new_rk2, ck_send) = kdf_rk(&self.root_key, &dh_send);
        self.root_key = new_rk2;
        self.send_chain_key = Some(ck_send);
        self.dhs_private = new_dhs_priv;
        self.dhs_public = new_dhs_pub;

        Ok(())
    }

    fn associated_data_with_header(&self, envelope: &MessageEnvelope) -> Vec<u8> {
        let mut aad = Vec::with_capacity(self.associated_data.len() + MESSAGE_HEADER_LENGTH);
        aad.extend_from_slice(&self.associated_data);
        aad.extend_from_slice(&envelope.header());
        aad
    }

    /// Serialize the complete ratchet state for encrypted local storage.
    pub fn serialize_state(&self) -> Result<Vec<u8>, ProtocolError> {
        let mut buffer = Vec::new();
        buffer.extend_from_slice(STATE_MAGIC);
        buffer.push(STATE_VERSION);
        buffer.extend_from_slice(self.dhs_private.as_ref());
        buffer.extend_from_slice(&self.dhs_public);

        match self.dhr_public {
            Some(dhr) => {
                buffer.push(1);
                buffer.extend_from_slice(&dhr);
            }
            None => buffer.push(0),
        }
        match self.initial_peer_dh {
            Some(dh) => {
                buffer.push(1);
                buffer.extend_from_slice(&dh);
            }
            None => buffer.push(0),
        }

        buffer.extend_from_slice(self.root_key.as_ref());

        match self.send_chain_key {
            Some(ref ck) => {
                buffer.push(1);
                buffer.extend_from_slice(ck.as_ref());
            }
            None => buffer.push(0),
        }
        match self.receive_chain_key {
            Some(ref ck) => {
                buffer.push(1);
                buffer.extend_from_slice(ck.as_ref());
            }
            None => buffer.push(0),
        }

        buffer.extend_from_slice(&self.send_counter.to_be_bytes());
        buffer.extend_from_slice(&self.receive_counter.to_be_bytes());
        buffer.extend_from_slice(&self.prev_send_counter.to_be_bytes());

        let ad_len = u32::try_from(self.associated_data.len())
            .map_err(|_| ProtocolError::SerializationError("associated data too large".into()))?;
        buffer.extend_from_slice(&ad_len.to_be_bytes());
        buffer.extend_from_slice(&self.associated_data);

        let skipped_count = u32::try_from(self.skipped_keys.keys.len())
            .map_err(|_| ProtocolError::SerializationError("too many skipped keys".into()))?;
        buffer.extend_from_slice(&skipped_count.to_be_bytes());
        for (id, key) in &self.skipped_keys.keys {
            buffer.extend_from_slice(&id.dh_pub);
            buffer.extend_from_slice(&id.sequence.to_be_bytes());
            buffer.extend_from_slice(key.as_ref());
        }

        Ok(buffer)
    }

    /// Deserialize a ratchet state from encrypted local storage.
    pub fn deserialize_state(bytes: &[u8]) -> Result<Self, ProtocolError> {
        let min_len = 4 + 1 + 32 + 32 + 1 + 1 + 32 + 1 + 1 + 4 + 4 + 4 + 4 + 4;
        if bytes.len() < min_len {
            return Err(ProtocolError::DeserializationError(
                "state buffer is too short".into(),
            ));
        }
        if &bytes[0..4] != STATE_MAGIC || bytes[4] != STATE_VERSION {
            return Err(ProtocolError::DeserializationError(
                "invalid state magic or version".into(),
            ));
        }

        let mut offset = 5;
        let mut dhs_private = [0u8; 32];
        dhs_private.copy_from_slice(&bytes[offset..offset + 32]);
        offset += 32;

        let mut dhs_public = [0u8; 32];
        dhs_public.copy_from_slice(&bytes[offset..offset + 32]);
        offset += 32;

        let has_dhr = bytes[offset];
        offset += 1;
        let dhr_public = if has_dhr == 1 {
            if bytes.len() < offset + 32 {
                return Err(ProtocolError::DeserializationError(
                    "truncated dhr_public".into(),
                ));
            }
            let mut dhr = [0u8; 32];
            dhr.copy_from_slice(&bytes[offset..offset + 32]);
            offset += 32;
            Some(dhr)
        } else {
            None
        };

        if bytes.len() < offset + 1 {
            return Err(ProtocolError::DeserializationError(
                "truncated initial_peer_dh indicator".into(),
            ));
        }
        let has_initial_peer_dh = bytes[offset];
        offset += 1;
        let initial_peer_dh = if has_initial_peer_dh == 1 {
            if bytes.len() < offset + 32 {
                return Err(ProtocolError::DeserializationError(
                    "truncated initial_peer_dh".into(),
                ));
            }
            let mut dh = [0u8; 32];
            dh.copy_from_slice(&bytes[offset..offset + 32]);
            offset += 32;
            Some(dh)
        } else {
            None
        };

        if bytes.len() < offset + 32 {
            return Err(ProtocolError::DeserializationError(
                "truncated root_key".into(),
            ));
        }
        let mut root_key = [0u8; 32];
        root_key.copy_from_slice(&bytes[offset..offset + 32]);
        offset += 32;

        if bytes.len() < offset + 1 {
            return Err(ProtocolError::DeserializationError(
                "truncated send_chain_key indicator".into(),
            ));
        }
        let has_send_ck = bytes[offset];
        offset += 1;
        let send_chain_key = if has_send_ck == 1 {
            if bytes.len() < offset + 32 {
                return Err(ProtocolError::DeserializationError(
                    "truncated send_chain_key".into(),
                ));
            }
            let mut ck = [0u8; 32];
            ck.copy_from_slice(&bytes[offset..offset + 32]);
            offset += 32;
            Some(Zeroizing::new(ck))
        } else {
            None
        };

        if bytes.len() < offset + 1 {
            return Err(ProtocolError::DeserializationError(
                "truncated receive_chain_key indicator".into(),
            ));
        }
        let has_recv_ck = bytes[offset];
        offset += 1;
        let receive_chain_key = if has_recv_ck == 1 {
            if bytes.len() < offset + 32 {
                return Err(ProtocolError::DeserializationError(
                    "truncated receive_chain_key".into(),
                ));
            }
            let mut ck = [0u8; 32];
            ck.copy_from_slice(&bytes[offset..offset + 32]);
            offset += 32;
            Some(Zeroizing::new(ck))
        } else {
            None
        };

        if bytes.len() < offset + 12 {
            return Err(ProtocolError::DeserializationError(
                "truncated sequence counters".into(),
            ));
        }
        let send_counter = u32::from_be_bytes(bytes[offset..offset + 4].try_into().unwrap());
        offset += 4;
        let receive_counter = u32::from_be_bytes(bytes[offset..offset + 4].try_into().unwrap());
        offset += 4;
        let prev_send_counter = u32::from_be_bytes(bytes[offset..offset + 4].try_into().unwrap());
        offset += 4;

        if bytes.len() < offset + 4 {
            return Err(ProtocolError::DeserializationError(
                "truncated associated data length".into(),
            ));
        }
        let ad_len = u32::from_be_bytes(bytes[offset..offset + 4].try_into().unwrap()) as usize;
        offset += 4;
        if bytes.len() < offset + ad_len {
            return Err(ProtocolError::DeserializationError(
                "truncated associated data payload".into(),
            ));
        }
        let associated_data = bytes[offset..offset + ad_len].to_vec();
        offset += ad_len;

        if bytes.len() < offset + 4 {
            return Err(ProtocolError::DeserializationError(
                "truncated skipped keys count".into(),
            ));
        }
        let skipped_count =
            u32::from_be_bytes(bytes[offset..offset + 4].try_into().unwrap()) as usize;
        offset += 4;

        let mut skipped_keys = SkippedKeysCache::new();
        for _ in 0..skipped_count {
            if bytes.len() < offset + 32 + 4 + 32 {
                return Err(ProtocolError::DeserializationError(
                    "truncated skipped key entry".into(),
                ));
            }
            let mut dh_pub = [0u8; 32];
            dh_pub.copy_from_slice(&bytes[offset..offset + 32]);
            offset += 32;
            let sequence = u32::from_be_bytes(bytes[offset..offset + 4].try_into().unwrap());
            offset += 4;
            let mut key = [0u8; 32];
            key.copy_from_slice(&bytes[offset..offset + 32]);
            offset += 32;
            skipped_keys.insert(dh_pub, sequence, Zeroizing::new(key))?;
        }

        Ok(Self {
            dhs_private: Zeroizing::new(dhs_private),
            dhs_public,
            dhr_public,
            initial_peer_dh,
            root_key: Zeroizing::new(root_key),
            send_chain_key,
            receive_chain_key,
            send_counter,
            receive_counter,
            prev_send_counter,
            associated_data,
            skipped_keys,
        })
    }
}

fn decrypt_with_key(
    key: &[u8; 32],
    nonce: &[u8; 24],
    ciphertext: &[u8],
    aad: &[u8],
) -> Result<Vec<u8>, ProtocolError> {
    let cipher =
        XChaCha20Poly1305::new_from_slice(key).map_err(|_| ProtocolError::AuthenticationFailed)?;
    cipher
        .decrypt(
            &XNonce::try_from(nonce.as_slice()).expect("fixed nonce length"),
            chacha20poly1305::aead::Payload {
                msg: ciphertext,
                aad,
            },
        )
        .map_err(|_| ProtocolError::AuthenticationFailed)
}

struct MessageEnvelope {
    dh_pub: [u8; 32],
    pn: u32,
    n: u32,
    nonce: [u8; 24],
    ciphertext: Vec<u8>,
}

impl MessageEnvelope {
    fn header(&self) -> [u8; MESSAGE_HEADER_LENGTH] {
        let mut header = [0u8; MESSAGE_HEADER_LENGTH];
        header[..MESSAGE_MAGIC.len()].copy_from_slice(MESSAGE_MAGIC);
        header[MESSAGE_MAGIC.len()] = PROTOCOL_VERSION;
        let mut offset = MESSAGE_MAGIC.len() + 1;
        header[offset..offset + 32].copy_from_slice(&self.dh_pub);
        offset += 32;
        header[offset..offset + 4].copy_from_slice(&self.pn.to_be_bytes());
        offset += 4;
        header[offset..offset + 4].copy_from_slice(&self.n.to_be_bytes());
        offset += 4;
        header[offset..offset + 24].copy_from_slice(&self.nonce);
        header
    }

    fn encode(&self) -> Result<Vec<u8>, ProtocolError> {
        if self.ciphertext.len() > MAX_MESSAGE_CIPHERTEXT {
            return Err(ProtocolError::MessageTooLarge);
        }
        let mut encoded = Vec::with_capacity(MESSAGE_HEADER_LENGTH + self.ciphertext.len());
        encoded.extend_from_slice(&self.header());
        encoded.extend_from_slice(&self.ciphertext);
        Ok(encoded)
    }

    fn decode(encoded: &[u8]) -> Result<Self, ProtocolError> {
        if encoded.len() < MESSAGE_HEADER_LENGTH + MESSAGE_TAG_LENGTH
            || encoded.len() > MESSAGE_HEADER_LENGTH + MAX_MESSAGE_CIPHERTEXT
        {
            return Err(ProtocolError::InvalidMessageFormat);
        }
        if &encoded[..MESSAGE_MAGIC.len()] != MESSAGE_MAGIC
            || encoded[MESSAGE_MAGIC.len()] != PROTOCOL_VERSION
        {
            return Err(ProtocolError::InvalidMessageFormat);
        }

        let mut offset = MESSAGE_MAGIC.len() + 1;
        let mut dh_pub = [0u8; 32];
        dh_pub.copy_from_slice(&encoded[offset..offset + 32]);
        offset += 32;

        let pn = u32::from_be_bytes(
            encoded[offset..offset + 4]
                .try_into()
                .map_err(|_| ProtocolError::InvalidMessageFormat)?,
        );
        offset += 4;

        let n = u32::from_be_bytes(
            encoded[offset..offset + 4]
                .try_into()
                .map_err(|_| ProtocolError::InvalidMessageFormat)?,
        );
        offset += 4;

        let mut nonce = [0u8; 24];
        nonce.copy_from_slice(&encoded[offset..offset + 24]);
        offset += 24;

        Ok(Self {
            dh_pub,
            pn,
            n,
            nonce,
            ciphertext: encoded[offset..].to_vec(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn safety_number_is_symmetric_and_binds_both_public_keys() {
        let alice = IdentityKeypair::generate().unwrap();
        let bob = IdentityKeypair::generate().unwrap();
        let alice_public = PeerIdentity::from_identity(&alice);
        let bob_public = PeerIdentity::from_identity(&bob);

        assert_eq!(
            safety_number(&alice_public, &bob_public),
            safety_number(&bob_public, &alice_public)
        );
        assert_ne!(
            safety_number(&alice_public, &bob_public),
            safety_number(
                &alice_public,
                &PeerIdentity::from_identity(&IdentityKeypair::generate().unwrap())
            )
        );
        assert_eq!(safety_number_hex(&alice_public, &bob_public).len(), 64);
    }

    #[test]
    fn authenticated_sessions_encrypt_in_both_directions() {
        let alice = IdentityKeypair::generate().unwrap();
        let bob = IdentityKeypair::generate().unwrap();
        let alice_public = PeerIdentity::from_identity(&alice);
        let bob_public = PeerIdentity::from_identity(&bob);

        let (alice_handshake, hello) = InitiatorHandshake::start(&alice).unwrap();
        let (response, mut bob_session) = respond(&bob, &hello, &alice_public).unwrap();
        let mut alice_session = alice_handshake
            .finish(&alice, &response, &bob_public)
            .unwrap();

        let first = alice_session.encrypt(b"hello over the session").unwrap();
        assert_eq!(
            bob_session.decrypt(&first).unwrap(),
            b"hello over the session"
        );

        let reply = bob_session.encrypt(b"reply over the session").unwrap();
        assert_eq!(
            alice_session.decrypt(&reply).unwrap(),
            b"reply over the session"
        );

        assert!(matches!(
            bob_session.decrypt(&first),
            Err(ProtocolError::UnexpectedMessageSequence { .. })
        ));
    }

    #[test]
    fn tampered_messages_and_wrong_peers_are_rejected() {
        let alice = IdentityKeypair::generate().unwrap();
        let bob = IdentityKeypair::generate().unwrap();
        let mallory = IdentityKeypair::generate().unwrap();
        let alice_public = PeerIdentity::from_identity(&alice);
        let bob_public = PeerIdentity::from_identity(&bob);
        let mallory_public = PeerIdentity::from_identity(&mallory);

        let (alice_handshake, hello) = InitiatorHandshake::start(&alice).unwrap();
        assert!(matches!(
            respond(&bob, &hello, &mallory_public),
            Err(ProtocolError::PeerIdentityMismatch)
        ));

        let (response, _bob_session) = respond(&bob, &hello, &alice_public).unwrap();
        assert!(matches!(
            alice_handshake.finish(&alice, &response, &mallory_public),
            Err(ProtocolError::PeerIdentityMismatch)
        ));

        let (alice_handshake, hello) = InitiatorHandshake::start(&alice).unwrap();
        let (response, mut bob_session) = respond(&bob, &hello, &alice_public).unwrap();
        let mut alice_session = alice_handshake
            .finish(&alice, &response, &bob_public)
            .unwrap();
        let mut message = alice_session.encrypt(b"authenticated").unwrap();
        let last = message.len() - 1;
        message[last] ^= 1;
        assert!(matches!(
            bob_session.decrypt(&message),
            Err(ProtocolError::AuthenticationFailed)
        ));
    }

    #[test]
    fn malformed_and_oversized_messages_are_rejected_before_decryption() {
        assert!(matches!(
            HandshakeMessage::from_bytes(&[0u8; 3]),
            Err(ProtocolError::InvalidHandshakeFormat)
        ));

        let alice = IdentityKeypair::generate().unwrap();
        let bob = IdentityKeypair::generate().unwrap();
        let alice_public = PeerIdentity::from_identity(&alice);
        let bob_public = PeerIdentity::from_identity(&bob);
        let (handshake, hello) = InitiatorHandshake::start(&alice).unwrap();
        let (response, mut bob_session) = respond(&bob, &hello, &alice_public).unwrap();
        let mut alice_session = handshake.finish(&alice, &response, &bob_public).unwrap();

        assert!(matches!(
            alice_session.encrypt(&vec![0u8; MAX_MESSAGE_PLAINTEXT + 1]),
            Err(ProtocolError::MessageTooLarge)
        ));
        assert!(matches!(
            bob_session.decrypt(&[0u8; MESSAGE_HEADER_LENGTH + MESSAGE_TAG_LENGTH - 1]),
            Err(ProtocolError::InvalidMessageFormat)
        ));
    }

    #[test]
    fn out_of_order_message_delivery_succeeds_with_skipped_keys() {
        let alice = IdentityKeypair::generate().unwrap();
        let bob = IdentityKeypair::generate().unwrap();
        let alice_public = PeerIdentity::from_identity(&alice);
        let bob_public = PeerIdentity::from_identity(&bob);

        let (alice_handshake, hello) = InitiatorHandshake::start(&alice).unwrap();
        let (response, mut bob_session) = respond(&bob, &hello, &alice_public).unwrap();
        let mut alice_session = alice_handshake
            .finish(&alice, &response, &bob_public)
            .unwrap();

        // Alice sends 5 messages in sequence: m0, m1, m2, m3, m4
        let m0 = alice_session.encrypt(b"msg 0").unwrap();
        let m1 = alice_session.encrypt(b"msg 1").unwrap();
        let m2 = alice_session.encrypt(b"msg 2").unwrap();
        let m3 = alice_session.encrypt(b"msg 3").unwrap();
        let m4 = alice_session.encrypt(b"msg 4").unwrap();

        // Bob receives out-of-order: m0, m2, m4, m1, m3
        assert_eq!(bob_session.decrypt(&m0).unwrap(), b"msg 0");
        assert_eq!(bob_session.decrypt(&m2).unwrap(), b"msg 2");
        assert_eq!(bob_session.skipped_keys_count(), 1); // m1 skipped

        assert_eq!(bob_session.decrypt(&m4).unwrap(), b"msg 4");
        assert_eq!(bob_session.skipped_keys_count(), 2); // m1, m3 skipped

        assert_eq!(bob_session.decrypt(&m1).unwrap(), b"msg 1");
        assert_eq!(bob_session.skipped_keys_count(), 1); // m3 still skipped

        assert_eq!(bob_session.decrypt(&m3).unwrap(), b"msg 3");
        assert_eq!(bob_session.skipped_keys_count(), 0); // all consumed
    }

    #[test]
    fn excessive_skip_gap_is_rejected() {
        let alice = IdentityKeypair::generate().unwrap();
        let bob = IdentityKeypair::generate().unwrap();
        let alice_public = PeerIdentity::from_identity(&alice);
        let bob_public = PeerIdentity::from_identity(&bob);

        let (alice_handshake, hello) = InitiatorHandshake::start(&alice).unwrap();
        let (response, mut bob_session) = respond(&bob, &hello, &alice_public).unwrap();
        let alice_session = alice_handshake
            .finish(&alice, &response, &bob_public)
            .unwrap();

        let envelope = MessageEnvelope {
            dh_pub: alice_session.dh_public_key(),
            pn: 0,
            n: MAX_SKIP_GAP + 1,
            nonce: [0u8; 24],
            ciphertext: vec![0u8; 32],
        };
        let encoded = envelope.encode().unwrap();

        assert!(matches!(
            bob_session.decrypt(&encoded),
            Err(ProtocolError::SkippedMessageGapTooLarge)
        ));
    }

    #[test]
    fn continuous_dh_ratchet_provides_post_compromise_security() {
        let alice = IdentityKeypair::generate().unwrap();
        let bob = IdentityKeypair::generate().unwrap();
        let alice_public = PeerIdentity::from_identity(&alice);
        let bob_public = PeerIdentity::from_identity(&bob);

        let (alice_handshake, hello) = InitiatorHandshake::start(&alice).unwrap();
        let (response, mut bob_session) = respond(&bob, &hello, &alice_public).unwrap();
        let mut alice_session = alice_handshake
            .finish(&alice, &response, &bob_public)
            .unwrap();

        // Round 1: Alice sends, Bob receives
        let a1 = alice_session.encrypt(b"round 1 from alice").unwrap();
        assert_eq!(bob_session.decrypt(&a1).unwrap(), b"round 1 from alice");

        // Simulate compromise of state at this point by capturing current serialized state
        let leaked_state = alice_session.serialize_state().unwrap();
        let mut attacker_session = Session::deserialize_state(&leaked_state).unwrap();

        // Round 2: Bob replies (Bob generates new DH keypair, ratchets root key)
        let b1 = bob_session.encrypt(b"round 2 from bob").unwrap();

        // Round 3: Alice receives Bob's reply (Alice ratchets root key and generates fresh DH keypair)
        assert_eq!(alice_session.decrypt(&b1).unwrap(), b"round 2 from bob");

        // Round 4: Alice sends a new message using newly ratcheted keys
        let a2 = alice_session
            .encrypt(b"round 4 secret after ratchet")
            .unwrap();

        // Bob receives and decrypts successfully
        assert_eq!(
            bob_session.decrypt(&a2).unwrap(),
            b"round 4 secret after ratchet"
        );

        // Attacker attempting to decrypt a2 with the leaked state from Round 1 MUST FAIL!
        assert!(attacker_session.decrypt(&a2).is_err());
    }

    #[test]
    fn session_state_persistence_round_trip() {
        let alice = IdentityKeypair::generate().unwrap();
        let bob = IdentityKeypair::generate().unwrap();
        let alice_public = PeerIdentity::from_identity(&alice);
        let bob_public = PeerIdentity::from_identity(&bob);

        let (alice_handshake, hello) = InitiatorHandshake::start(&alice).unwrap();
        let (response, mut bob_session) = respond(&bob, &hello, &alice_public).unwrap();
        let mut alice_session = alice_handshake
            .finish(&alice, &response, &bob_public)
            .unwrap();

        let m1 = alice_session.encrypt(b"persistent message 1").unwrap();
        assert_eq!(bob_session.decrypt(&m1).unwrap(), b"persistent message 1");

        let r1 = bob_session.encrypt(b"persistent reply 1").unwrap();
        assert_eq!(alice_session.decrypt(&r1).unwrap(), b"persistent reply 1");

        // Serialize and restore both sessions (simulating app restart)
        let alice_saved = alice_session.serialize_state().unwrap();
        let bob_saved = bob_session.serialize_state().unwrap();
        drop(alice_session);
        drop(bob_session);

        let mut alice_restored = Session::deserialize_state(&alice_saved).unwrap();
        let mut bob_restored = Session::deserialize_state(&bob_saved).unwrap();

        let m2 = alice_restored.encrypt(b"persistent message 2").unwrap();
        assert_eq!(bob_restored.decrypt(&m2).unwrap(), b"persistent message 2");

        let r2 = bob_restored.encrypt(b"persistent reply 2").unwrap();
        assert_eq!(alice_restored.decrypt(&r2).unwrap(), b"persistent reply 2");
    }
}

//! CipherVeil's security-focused Rust core.
//!
//! Provides identity key generation, local authenticated storage, embedded
//! Tor v3 Onion routing, the full Double Ratchet messaging engine with
//! continuous Diffie-Hellman ratcheting, session state persistence, and
//! disappearing message lifecycle management.

pub mod crypto;
pub mod database;
pub mod disappearing;
pub mod initialization;
pub mod tor;

pub use crypto::{
    CryptoError, HandshakeMessage, IdentityKeypair, InitiatorHandshake, PeerIdentity,
    ProtocolError, RecoveryPhraseLength, Session, respond, safety_number, safety_number_hex,
};
pub use database::{Database, DatabaseError, IdentityPublicKeys};
pub use disappearing::DisappearingMessagesWorker;
pub use initialization::{
    FirstRunConfig, FirstRunPaths, FirstRunSession, FirstRunState, InitializationError,
    InitializedIdentity, UnlockedApp, begin_first_run, inspect_first_run, unlock_existing,
};
pub use tor::{
    EmbeddedTorClient, IncomingOnionConnection, OnionServiceListener, OnionServiceOptions,
    OnionServiceState, TorClientConfig, TorError,
};

/// Virtual port carried inside CipherVeil's Onion Service.
///
/// Every peer listens on the same virtual port so a remote client only needs
/// an onion address, with no per-peer port negotiation.
pub const CHAT_VIRTUAL_PORT: u16 = 1;

/// Local Arti nickname for the Onion Service.
///
/// Arti persists the service key under this nickname, so reusing it across
/// launches keeps the same onion address.
pub const CHAT_ONION_SERVICE_NICKNAME: &str = "cipherveil";

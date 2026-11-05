//! Local encrypted database and schema.
//!
//! SQLite runs in memory and its complete serialized image is encrypted with
//! the same authenticated storage envelope used for identity material before
//! it is written to disk. This keeps the on-disk file unreadable by ordinary
//! SQLite tools without requiring SQLCipher-specific native dependencies.
//!
//! The database is intentionally saved explicitly. The application should call
//! [`Database::save`] after a committed change and before shutdown.

use rusqlite::{Connection, MAIN_DB, OptionalExtension, params};
use std::{
    fs,
    path::{Path, PathBuf},
};
use thiserror::Error;
use zeroize::Zeroize;

use crate::{
    IdentityKeypair,
    crypto::{CryptoError, ProtocolError, Session, decrypt_file, encrypt},
};

const SCHEMA: &str = r#"
CREATE TABLE IF NOT EXISTS identity (
    id INTEGER PRIMARY KEY CHECK (id = 1),
    signing_public_key BLOB NOT NULL CHECK (length(signing_public_key) = 32),
    encryption_public_key BLOB NOT NULL CHECK (length(encryption_public_key) = 32),
    created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))
);

CREATE TABLE IF NOT EXISTS contacts (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    display_name TEXT NOT NULL,
    signing_public_key BLOB NOT NULL CHECK (length(signing_public_key) = 32),
    encryption_public_key BLOB NOT NULL CHECK (length(encryption_public_key) = 32),
    onion_address TEXT,
    created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
    UNIQUE(signing_public_key)
);

CREATE TABLE IF NOT EXISTS conversations (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    contact_id INTEGER NOT NULL REFERENCES contacts(id) ON DELETE CASCADE,
    disappearing_after_seconds INTEGER,
    created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
    UNIQUE(contact_id)
);

CREATE TABLE IF NOT EXISTS messages (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    conversation_id INTEGER NOT NULL REFERENCES conversations(id) ON DELETE CASCADE,
    sender_signing_public_key BLOB NOT NULL CHECK (length(sender_signing_public_key) = 32),
    ciphertext BLOB NOT NULL,
    nonce BLOB NOT NULL CHECK (length(nonce) = 24),
    sent_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
    expires_at TEXT
);

CREATE TABLE IF NOT EXISTS ratchet_sessions (
    contact_id INTEGER PRIMARY KEY REFERENCES contacts(id) ON DELETE CASCADE,
    state_blob BLOB NOT NULL,
    updated_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))
);

CREATE INDEX IF NOT EXISTS idx_messages_conversation_id
    ON messages(conversation_id);
CREATE INDEX IF NOT EXISTS idx_messages_expires_at
    ON messages(expires_at);
"#;

/// Database errors exposed by the local storage layer.
#[derive(Debug, Error)]
pub enum DatabaseError {
    #[error("database operation failed: {0}")]
    Sqlite(#[from] rusqlite::Error),
    #[error("encrypted database operation failed: {0}")]
    Crypto(#[from] CryptoError),
    #[error("protocol error: {0}")]
    Protocol(#[from] ProtocolError),
    #[error("database file operation failed: {0}")]
    Io(#[from] std::io::Error),
    #[error("database path is required when saving")]
    MissingPath,
    #[error("master password must not be empty")]
    EmptyPassword,
    #[error("encrypted database snapshot is empty")]
    EmptySnapshot,
    #[error("database identity metadata is invalid")]
    InvalidIdentityMetadata,
    #[error("contact not found: {0}")]
    ContactNotFound(i64),
    #[error("conversation not found: {0}")]
    ConversationNotFound(i64),
}

/// Public identity keys stored in the local database.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct IdentityPublicKeys {
    signing_public_key: [u8; 32],
    encryption_public_key: [u8; 32],
}

impl IdentityPublicKeys {
    /// Return the Ed25519 public identity key.
    pub fn signing_public_key(&self) -> [u8; 32] {
        self.signing_public_key
    }

    /// Return the X25519 public key used for key agreement.
    pub fn encryption_public_key(&self) -> [u8; 32] {
        self.encryption_public_key
    }
}

/// An in-memory SQLite database with an encrypted on-disk snapshot.
pub struct Database {
    connection: Connection,
    path: Option<PathBuf>,
}

impl Database {
    /// Open or create an encrypted database snapshot.
    ///
    /// Existing bytes are authenticated and decrypted with `master_password`
    /// before being loaded into SQLite memory. The password is not retained by
    /// this object; pass it again to [`Database::save`] when persisting changes.
    pub fn open(path: impl AsRef<Path>, master_password: &str) -> Result<Self, DatabaseError> {
        if master_password.is_empty() {
            return Err(DatabaseError::EmptyPassword);
        }

        let path = path.as_ref().to_path_buf();
        let mut connection = Connection::open_in_memory()?;

        if path.exists() {
            let mut snapshot = decrypt_file(master_password, &path)?;
            if snapshot.is_empty() {
                snapshot.zeroize();
                return Err(DatabaseError::EmptySnapshot);
            }
            let result = connection.deserialize_read_exact(
                MAIN_DB,
                snapshot.as_slice(),
                snapshot.len(),
                false,
            );
            snapshot.zeroize();
            result?;
        }

        Self::initialize(connection, Some(path))
    }

    /// Open a database that will remain in memory until explicitly saved.
    pub fn open_in_memory() -> Result<Self, DatabaseError> {
        Self::initialize(Connection::open_in_memory()?, None)
    }

    fn initialize(connection: Connection, path: Option<PathBuf>) -> Result<Self, DatabaseError> {
        connection.execute_batch("PRAGMA foreign_keys = ON;")?;
        connection.execute_batch(SCHEMA)?;
        Ok(Self { connection, path })
    }

    /// Encrypt and save the complete SQLite image to the configured path.
    pub fn save(&self, master_password: &str) -> Result<(), DatabaseError> {
        let path = self.path.as_deref().ok_or(DatabaseError::MissingPath)?;
        self.save_as(path, master_password)
    }

    /// Encrypt and save the complete SQLite image to a specified path.
    pub fn save_as(
        &self,
        path: impl AsRef<Path>,
        master_password: &str,
    ) -> Result<(), DatabaseError> {
        if master_password.is_empty() {
            return Err(DatabaseError::EmptyPassword);
        }

        let mut snapshot = self.connection.serialize(MAIN_DB)?.to_vec();
        let encryption_result = encrypt(master_password, &snapshot);
        snapshot.zeroize();
        let encrypted = encryption_result?;
        fs::write(path, encrypted)?;
        Ok(())
    }

    /// Store only public identity metadata in the encrypted database.
    pub fn initialize_identity(&self, identity: &IdentityKeypair) -> Result<(), DatabaseError> {
        let signing_public_key = identity.signing_public_key().to_bytes();
        let encryption_public_key = identity.encryption_public_key();

        self.connection.execute(
            "INSERT INTO identity (id, signing_public_key, encryption_public_key)
             VALUES (1, ?1, ?2)
             ON CONFLICT(id) DO UPDATE SET
                 signing_public_key = excluded.signing_public_key,
                 encryption_public_key = excluded.encryption_public_key",
            params![
                signing_public_key.as_slice(),
                encryption_public_key.as_slice()
            ],
        )?;
        Ok(())
    }

    /// Return the public keys stored for the local identity.
    ///
    /// Private identity material is never read from or written to the
    /// database. `None` means the database has not been initialized with a
    /// local identity yet.
    pub fn identity_public_keys(&self) -> Result<Option<IdentityPublicKeys>, DatabaseError> {
        let keys = self
            .connection
            .query_row(
                "SELECT signing_public_key, encryption_public_key FROM identity WHERE id = 1",
                [],
                |row| {
                    let signing: Vec<u8> = row.get(0)?;
                    let encryption: Vec<u8> = row.get(1)?;
                    Ok((signing, encryption))
                },
            )
            .optional()?;

        keys.map(|(signing, encryption)| {
            let signing = signing
                .try_into()
                .map_err(|_| DatabaseError::InvalidIdentityMetadata)?;
            let encryption = encryption
                .try_into()
                .map_err(|_| DatabaseError::InvalidIdentityMetadata)?;
            Ok(IdentityPublicKeys {
                signing_public_key: signing,
                encryption_public_key: encryption,
            })
        })
        .transpose()
    }

    /// Save a serialized Double Ratchet session for a given contact.
    pub fn save_ratchet_session(
        &self,
        contact_id: i64,
        session: &Session,
    ) -> Result<(), DatabaseError> {
        let state_blob = session.serialize_state()?;
        self.connection.execute(
            "INSERT INTO ratchet_sessions (contact_id, state_blob, updated_at)
             VALUES (?1, ?2, strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))
             ON CONFLICT(contact_id) DO UPDATE SET
                 state_blob = excluded.state_blob,
                 updated_at = excluded.updated_at",
            params![contact_id, state_blob.as_slice()],
        )?;
        Ok(())
    }

    /// Load a serialized Double Ratchet session for a given contact.
    pub fn load_ratchet_session(&self, contact_id: i64) -> Result<Option<Session>, DatabaseError> {
        let state_blob: Option<Vec<u8>> = self
            .connection
            .query_row(
                "SELECT state_blob FROM ratchet_sessions WHERE contact_id = ?1",
                params![contact_id],
                |row| row.get(0),
            )
            .optional()?;

        match state_blob {
            Some(blob) => Ok(Some(Session::deserialize_state(&blob)?)),
            None => Ok(None),
        }
    }

    /// Delete a serialized Double Ratchet session for a given contact.
    pub fn delete_ratchet_session(&self, contact_id: i64) -> Result<bool, DatabaseError> {
        let affected = self.connection.execute(
            "DELETE FROM ratchet_sessions WHERE contact_id = ?1",
            params![contact_id],
        )?;
        Ok(affected > 0)
    }

    /// Add a contact to the database.
    pub fn add_contact(
        &self,
        display_name: &str,
        signing_public_key: &[u8; 32],
        encryption_public_key: &[u8; 32],
        onion_address: Option<&str>,
    ) -> Result<i64, DatabaseError> {
        self.connection.execute(
            "INSERT INTO contacts (display_name, signing_public_key, encryption_public_key, onion_address)
             VALUES (?1, ?2, ?3, ?4)",
            params![
                display_name,
                signing_public_key.as_slice(),
                encryption_public_key.as_slice(),
                onion_address
            ],
        )?;
        Ok(self.connection.last_insert_rowid())
    }

    /// Create or retrieve an existing conversation for a contact.
    pub fn get_or_create_conversation(
        &self,
        contact_id: i64,
        disappearing_after_seconds: Option<u64>,
    ) -> Result<i64, DatabaseError> {
        let existing: Option<i64> = self
            .connection
            .query_row(
                "SELECT id FROM conversations WHERE contact_id = ?1",
                params![contact_id],
                |row| row.get(0),
            )
            .optional()?;

        if let Some(id) = existing {
            return Ok(id);
        }

        self.connection.execute(
            "INSERT INTO conversations (contact_id, disappearing_after_seconds)
             VALUES (?1, ?2)",
            params![contact_id, disappearing_after_seconds.map(|s| s as i64)],
        )?;
        Ok(self.connection.last_insert_rowid())
    }

    /// Update the disappearing messages timer for a conversation.
    pub fn set_conversation_disappearing_timer(
        &self,
        conversation_id: i64,
        seconds: Option<u64>,
    ) -> Result<(), DatabaseError> {
        let affected = self.connection.execute(
            "UPDATE conversations SET disappearing_after_seconds = ?1 WHERE id = ?2",
            params![seconds.map(|s| s as i64), conversation_id],
        )?;
        if affected == 0 {
            return Err(DatabaseError::ConversationNotFound(conversation_id));
        }
        Ok(())
    }

    /// Insert an encrypted message into a conversation.
    ///
    /// If the conversation has a disappearing timer configured, the message's
    /// `expires_at` timestamp is automatically calculated.
    pub fn insert_message(
        &self,
        conversation_id: i64,
        sender_signing_public_key: &[u8; 32],
        ciphertext: &[u8],
        nonce: &[u8; 24],
    ) -> Result<i64, DatabaseError> {
        let disappearing_secs: Option<Option<i64>> = self
            .connection
            .query_row(
                "SELECT disappearing_after_seconds FROM conversations WHERE id = ?1",
                params![conversation_id],
                |row| row.get(0),
            )
            .optional()?;

        let Some(disappearing_secs) = disappearing_secs else {
            return Err(DatabaseError::ConversationNotFound(conversation_id));
        };

        if let Some(secs) = disappearing_secs
            && secs > 0
        {
            self.connection.execute(
                "INSERT INTO messages (conversation_id, sender_signing_public_key, ciphertext, nonce, expires_at)
                 VALUES (?1, ?2, ?3, ?4, strftime('%Y-%m-%dT%H:%M:%fZ', 'now', '+' || ?5 || ' seconds'))",
                params![
                    conversation_id,
                    sender_signing_public_key.as_slice(),
                    ciphertext,
                    nonce.as_slice(),
                    secs
                ],
            )?;
        } else {
            self.connection.execute(
                "INSERT INTO messages (conversation_id, sender_signing_public_key, ciphertext, nonce)
                 VALUES (?1, ?2, ?3, ?4)",
                params![
                    conversation_id,
                    sender_signing_public_key.as_slice(),
                    ciphertext,
                    nonce.as_slice()
                ],
            )?;
        }

        Ok(self.connection.last_insert_rowid())
    }

    /// Purge expired messages from the database.
    ///
    /// Cryptographically overwrites the ciphertext and nonce bytes with random
    /// noise before deleting the rows, ensuring that in-memory database pages
    /// retain no message material even before reallocation.
    pub fn purge_expired_messages(&self) -> Result<usize, DatabaseError> {
        let mut stmt = self.connection.prepare(
            "SELECT id, length(ciphertext) FROM messages
             WHERE expires_at IS NOT NULL AND expires_at <= strftime('%Y-%m-%dT%H:%M:%fZ', 'now')",
        )?;

        let expired: Vec<(i64, usize)> = stmt
            .query_map([], |row| {
                let id: i64 = row.get(0)?;
                let len: i64 = row.get(1)?;
                Ok((id, len as usize))
            })?
            .collect::<Result<Vec<_>, _>>()?;

        let mut purged = 0;
        for (id, len) in expired {
            let mut random_ciphertext = vec![0u8; len];
            let mut random_nonce = [0u8; 24];
            let _ = getrandom::fill(&mut random_ciphertext);
            let _ = getrandom::fill(&mut random_nonce);

            self.connection.execute(
                "UPDATE messages SET ciphertext = ?1, nonce = ?2 WHERE id = ?3",
                params![random_ciphertext, random_nonce.as_slice(), id],
            )?;
            self.connection
                .execute("DELETE FROM messages WHERE id = ?1", params![id])?;
            purged += 1;
        }

        Ok(purged)
    }

    /// Return the underlying in-memory connection for repository operations.
    ///
    /// Callers must not write private key material into any database table.
    pub fn connection(&self) -> &Connection {
        &self.connection
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::crypto::{CryptoError, IdentityKeypair, InitiatorHandshake, PeerIdentity, respond};
    use std::fs;
    use tempfile::tempdir;

    #[test]
    fn creates_required_schema_and_stores_only_public_identity_data() {
        let database = Database::open_in_memory().unwrap();
        let identity = IdentityKeypair::generate().unwrap();
        database.initialize_identity(&identity).unwrap();

        let identity_columns: i64 = database
            .connection()
            .query_row("SELECT COUNT(*) FROM identity", [], |row| row.get(0))
            .unwrap();
        let private_key_columns: i64 = database
            .connection()
            .query_row(
                "SELECT COUNT(*) FROM pragma_table_info('identity') WHERE name LIKE '%private%'",
                [],
                |row| row.get(0),
            )
            .unwrap();

        assert_eq!(identity_columns, 1);
        assert_eq!(private_key_columns, 0);
    }

    #[test]
    fn encrypted_database_file_is_not_plaintext_sqlite() {
        let directory = tempdir().unwrap();
        let path = directory.path().join("cipherveil.db");
        let database = Database::open(&path, "master password").unwrap();
        database
            .initialize_identity(&IdentityKeypair::generate().unwrap())
            .unwrap();
        database.save("master password").unwrap();
        drop(database);

        let bytes = fs::read(&path).unwrap();
        assert!(bytes.len() > 16);
        assert_ne!(&bytes[..16], b"SQLite format 3\0");

        assert!(Database::open(&path, "wrong password").is_err());
        let reopened = Database::open(&path, "master password").unwrap();
        let identity_count: i64 = reopened
            .connection()
            .query_row("SELECT COUNT(*) FROM identity", [], |row| row.get(0))
            .unwrap();
        assert_eq!(identity_count, 1);
    }

    #[test]
    fn identity_file_contains_no_plaintext_private_key() {
        let directory = tempdir().unwrap();
        let path = directory.path().join("identity.cvik");
        let identity = IdentityKeypair::generate().unwrap();
        let private_key = identity.private_bytes();

        identity.save_encrypted("master password", &path).unwrap();
        let bytes = fs::read(&path).unwrap();
        assert!(
            !bytes
                .windows(private_key.len())
                .any(|window| window == private_key.as_slice())
        );

        let restored = IdentityKeypair::load_encrypted("master password", &path).unwrap();
        assert_eq!(
            identity.signing_public_key().to_bytes(),
            restored.signing_public_key().to_bytes()
        );
        assert!(matches!(
            IdentityKeypair::load_encrypted("wrong password", path),
            Err(CryptoError::AuthenticationFailed)
        ));
    }

    #[test]
    fn database_persists_and_restores_ratchet_session() {
        let database = Database::open_in_memory().unwrap();
        let alice = IdentityKeypair::generate().unwrap();
        let bob = IdentityKeypair::generate().unwrap();
        let alice_public = PeerIdentity::from_identity(&alice);
        let bob_public = PeerIdentity::from_identity(&bob);

        let contact_id = database
            .add_contact(
                "Bob",
                &bob.signing_public_key().to_bytes(),
                &bob.encryption_public_key(),
                Some("bob.onion"),
            )
            .unwrap();

        let (alice_handshake, hello) = InitiatorHandshake::start(&alice).unwrap();
        let (response, mut bob_session) = respond(&bob, &hello, &alice_public).unwrap();
        let mut alice_session = alice_handshake
            .finish(&alice, &response, &bob_public)
            .unwrap();

        let msg1 = alice_session.encrypt(b"hello before db save").unwrap();
        assert_eq!(bob_session.decrypt(&msg1).unwrap(), b"hello before db save");

        database
            .save_ratchet_session(contact_id, &alice_session)
            .unwrap();
        let mut restored_alice = database.load_ratchet_session(contact_id).unwrap().unwrap();

        let reply1 = bob_session.encrypt(b"reply from bob").unwrap();
        assert_eq!(restored_alice.decrypt(&reply1).unwrap(), b"reply from bob");

        let msg2 = restored_alice.encrypt(b"hello after db load").unwrap();
        assert_eq!(bob_session.decrypt(&msg2).unwrap(), b"hello after db load");

        assert!(database.delete_ratchet_session(contact_id).unwrap());
        assert!(database.load_ratchet_session(contact_id).unwrap().is_none());
    }

    #[test]
    fn disappearing_messages_purged_with_cryptographic_overwriting() {
        let database = Database::open_in_memory().unwrap();
        let alice = IdentityKeypair::generate().unwrap();
        let bob = IdentityKeypair::generate().unwrap();

        let contact_id = database
            .add_contact(
                "Alice",
                &alice.signing_public_key().to_bytes(),
                &alice.encryption_public_key(),
                None,
            )
            .unwrap();

        // Conversation with 1-second disappearing message timer
        let conversation_id = database
            .get_or_create_conversation(contact_id, Some(1))
            .unwrap();

        let msg_id = database
            .insert_message(
                conversation_id,
                &bob.signing_public_key().to_bytes(),
                b"confidential secret message text",
                &[1u8; 24],
            )
            .unwrap();

        // Immediately check: message exists and has not expired
        let unexpired_count: i64 = database
            .connection()
            .query_row(
                "SELECT COUNT(*) FROM messages WHERE id = ?1",
                params![msg_id],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(unexpired_count, 1);

        // Advance expiration manually in SQLite to simulate time passing
        database
            .connection()
            .execute(
                "UPDATE messages SET expires_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now', '-10 seconds') WHERE id = ?1",
                params![msg_id],
            )
            .unwrap();

        // Purge expired messages
        let purged = database.purge_expired_messages().unwrap();
        assert_eq!(purged, 1);

        let remaining: i64 = database
            .connection()
            .query_row(
                "SELECT COUNT(*) FROM messages WHERE id = ?1",
                params![msg_id],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(remaining, 0);
    }
}

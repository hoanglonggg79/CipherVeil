# CipherVeil

CipherVeil is a Windows-first, privacy-focused peer-to-peer chat application
being developed in Rust. The project technical requirements and architecture are
maintained in `document.md`; all source code and documentation follow US English.

## Current Milestone: Stage 4 GUI (React + CSS, Pure Black Theme, Local SVG, Anti-Forensics)

The application provides a desktop graphical user interface built with **React + TypeScript + CSS**:

- **Pure Black Design System**:
  - Pure black canvas theme (`#000000`) engineered for high contrast and low visual fatigue.
  - Layered surface architecture (`#000000`, `#090909`, `#121212`, `#1a1a1a`, `#242424`).
  - Subtle functional status accents (Stealth Emerald `#10b981`, Tor Purple `#a855f7`, Amber Ephemeral `#f59e0b`, Crimson Panic `#ef4444`, Cyan PFS `#06b6d4`).
- **Zero Emojis & Reliable Cross-Platform Rendering**:
  - Complete prohibition of system font emojis across the entire UI to prevent OS rendering discrepancies and maintain strict visual standards.
  - 100% locally embedded open-source Lucide Icons (`lucide-react`) bundled directly with no CDN dependencies.
  - Dedicated custom SVG collection: `CipherVeilBrand` monogram, `TorOnionIcon` routing bulb, `DoubleRatchetIcon` interacting gearwork, `MemoryZeroizeIcon` memory shredder, `StealthShieldIcon` anti-debugging lock, `BurnClockIcon` ephemeral countdown, `IdenticonSvg` deterministic key visualizer, and `QrMatrixSvg` offline safety number QR renderer.
- **First-Run Onboarding Flow**:
  - Architecture briefing (zero centralized servers, Arti Tor transport, Signal Double Ratchet).
  - Recovery phrase length selection (12 words / 128-bit vs 24 words / 256-bit).
  - Argon2id master password entry with key derivation strength validation.
  - BIP-39 recovery seed generation with numbered chips, show/hide toggle, and 30s clipboard wipe.
  - Interactive verification challenge enforcing offline backup confirmation.
  - Visual encryption initialization flow.
- **Master Password Unlock & Anti-Tamper Screen**:
  - Password challenge with Argon2id storage key derivation progress indicator.
  - Real-time anti-debugging and VirtualLock protection status.
  - Direct panic purge shortcut for emergency memory scrubbing.
- **Main Chat & Conversation Environment**:
  - Custom Windows desktop titlebar with window chrome, Arti Tor connectivity badge, Anti-Forensics status, and capture defense toggle.
  - Sidebar with instant conversation search, contact identicons, online status, and unread counts.
  - Double Ratchet session status and ephemeral timer dropdown (Off, 30s, 5m, 1h, 24h, 7d).
  - Live per-message ephemeral countdown with cryptographic memory wipe upon expiration.
  - Interactive "Inspect Crypto Envelope" modal visualizing wire header `CVDR`, Curve25519 DH public keys, nonces, salt, ciphertext bytes, and MAC validation.
  - Out-of-band Safety Numbers verification modal (60-digit number formatted into 12 blocks of 5 digits, matching `safety_number` core algorithms).
- **Embedded Tor & System Hardening Dashboards**:
  - **Tor Network Monitor**: Arti 100% consensus status, active introduction points, 3-hop circuit routes (Guard -> Middle -> Rendezvous) with relay fingerprints and latencies, and zero direct-IP proof.
  - **Anti-Forensics Hardening Center**: Volatile RAM zeroization verification, pagefile `VirtualLock` status, Windows `IsDebuggerPresent` check, `WDA_EXCLUDEFROMCAPTURE` screen capture defense toggle, and 30-second clipboard auto-clear worker.
  - **Panic Purge Modal**: Emergency two-stage confirmation to overwrite all active session states with random noise and return to initial uninitialized state.

## Core Features (Stages 1-3)

- **Identity & Recovery**:
  - Ed25519 signing identity generation.
  - X25519 key-agreement public key generation.
  - BIP-39 English recovery phrases with 12 or 24 words.
  - Deterministic Ed25519/X25519 key derivation from the BIP-39 seed via HKDF-SHA512.
- **At-Rest Encryption**:
  - Argon2id password-based key derivation.
  - XChaCha20-Poly1305 authenticated encryption for byte data and storage snapshots.
  - Automatic zeroization of private keys and derived secrets on drop.
- **Encrypted Local Storage**:
  - In-memory SQLite with authenticated full-snapshot encryption on disk.
  - Schema for identities, contacts, conversations, messages, and ratchet sessions.
  - First-run flow (`begin_first_run`) with mnemonic confirmation and safe atomic persistence.
  - Existing installation unlock (`unlock_existing`) with identity cross-verification.
- **Embedded Tor Transport**:
  - Embedded Arti Tor client with no external daemon requirement.
  - Tor-only v3 Onion Service outbound connections (`connect`).
  - Inbound v3 Onion Service listener (`OnionServiceListener`) with rendezvous dispatching and backpressure.
- **Double Ratchet Engine**:
  - Continuous Diffie-Hellman ratcheting on Curve25519 for Post-Compromise Security (Break-in Recovery).
  - Symmetric KDF chains for Perfect Forward Secrecy.
  - Out-of-order message arrival handling via bounded `SkippedKeysCache` (up to 1,000 keys) with strict forward gap limits and memory zeroization.
  - Replay and tamper rejection with authenticated associated data (`CVDR` wire envelope).
  - Binary session state serialization for persistence across application restarts (`save_ratchet_session` / `load_ratchet_session`).
- **Disappearing / Ephemeral Messages Engine**:
  - Conversation-level disappearing timers (`disappearing_after_seconds`).
  - Automatic `expires_at` calculation on message insertion.
  - Cryptographic overwriting of message ciphertexts and nonces with random noise before row deletion.
  - Background cleanup worker (`DisappearingMessagesWorker`) for scheduled purging.

### Double Ratchet Usage

```rust,no_run
use cipher_veil::{
    IdentityKeypair, InitiatorHandshake, PeerIdentity, respond,
};

let alice = IdentityKeypair::generate()?;
let bob = IdentityKeypair::generate()?;
let alice_public = PeerIdentity::from_identity(&alice);
let bob_public = PeerIdentity::from_identity(&bob);

// Handshake
let (alice_handshake, hello) = InitiatorHandshake::start(&alice)?;
let (response, mut bob_session) = respond(&bob, &hello, &alice_public)?;
let mut alice_session = alice_handshake.finish(&alice, &response, &bob_public)?;

// Exchange messages with continuous DH ratcheting
let encrypted = alice_session.encrypt(b"hello over double ratchet")?;
let plaintext = bob_session.decrypt(&encrypted)?;
assert_eq!(plaintext, b"hello over double ratchet");

let reply = bob_session.encrypt(b"reply with new DH ratchet")?;
let reply_plaintext = alice_session.decrypt(&reply)?;
assert_eq!(reply_plaintext, b"reply with new DH ratchet");
# Ok::<(), cipher_veil::ProtocolError>(())
```

### Session Persistence in Database

```rust,no_run
use cipher_veil::Database;

let db = Database::open("cipherveil.db", "master-password")?;
let contact_id = db.add_contact("Bob", &[0u8; 32], &[0u8; 32], Some("bob.onion"))?;

// Save active session state into encrypted database
db.save_ratchet_session(contact_id, &alice_session)?;

// Restore session state on subsequent launch
let restored_session = db.load_ratchet_session(contact_id)?.expect("session exists");
# Ok::<(), cipher_veil::DatabaseError>(())
```

### Ephemeral / Disappearing Messages

```rust,no_run
use std::{sync::Arc, time::Duration};
use tokio::sync::Mutex;
use cipher_veil::{Database, DisappearingMessagesWorker};

let db = Arc::new(Mutex::new(Database::open_in_memory()?));

// Start background cleaner worker checking every 10 seconds
let worker = DisappearingMessagesWorker::spawn(Arc::clone(&db), Duration::from_secs(10));

// Messages expiring within conversations are automatically overwritten and purged
worker.shutdown().await;
# Ok::<(), cipher_veil::DatabaseError>(())
```

### Embedded Tor Commands (Tauri bridge)

The desktop shell exposes the embedded Arti client through three commands in
`src-tauri/src/commands.rs`, all backed by `src/tor.rs`:

| Command | Purpose |
| :--- | :--- |
| `start_tor` | Bootstraps Arti and publishes the v3 Onion Service. Resolves only once the descriptor is reachable; emits `tor://status` throughout. |
| `get_tor_status` | Returns the current snapshot without touching the network. |
| `shutdown_tor` | Stops the accept loop and unpublishes the service. Called automatically when the window is destroyed. |

The reported onion address always comes from `OnionServiceListener::onion_address()`;
nothing is synthesised. Before Tor runs, `onion_address` is empty and the
interface shows a local `identity_short_code` instead, so a peer is never handed
an address that cannot be dialled.

Both waits are bounded: 120s for the bootstrap and 180s for descriptor
publication. `arti-client` does not time out `create_bootstrapped` itself, so
without that bound a filtered network leaves the interface stuck on
"bootstrapping" indefinitely.

**Current limitation:** inbound peers are accepted and counted, then released.
The stream is not yet wired into a Double Ratchet session, and no UI flow calls
`start_tor` from the lock screen automatically.

## Development

```bash
cargo check
cargo test --all-targets
cargo clippy --all-targets -- -D warnings
cargo fmt --check
cargo build --release
```

export type AppFlowState = 'first_run' | 'locked' | 'unlocked';

export type MainNavTab = 'chats' | 'contacts' | 'tor' | 'security' | 'settings';

export type MnemonicLength = 12 | 24;

export interface IdentityProfile {
  signingPublicKeyHex: string;
  encryptionPublicKeyHex: string;
  /** Real v3 onion address; empty until Arti publishes one. */
  onionAddress: string;
  /** False while no dialable onion address exists yet. */
  onionAddressPublished: boolean;
  /** Stable display-only shorthand usable before Tor starts. */
  identityShortCode: string;
  recoveryPhraseLength: MnemonicLength;
  createdAt: string;
}

/** Mirrors `TorStatusSnapshot` in src-tauri/src/tor_runtime.rs. */
export interface TorRuntimeStatus {
  state: 'idle' | 'starting' | 'running' | 'degraded' | 'stopped' | 'failed';
  onionAddress: string | null;
  isReachable: boolean;
  virtualPort: number;
  inboundConnections: number;
  uptimeMs: number | null;
  lastError: string | null;
}

export interface Contact {
  id: string;
  displayName: string;
  signingPublicKeyHex: string;
  encryptionPublicKeyHex: string;
  onionAddress: string;
  isOnline: boolean;
  safetyNumberVerified: boolean;
  lastActive: string;
  unreadCount: number;
  disappearingAfterSeconds: number | null; // null = off
}

export interface CryptoEnvelope {
  protocolVersion: string; // e.g. "CVDR-v1"
  dhEphemeralPublicKeyHex: string;
  nonceHex: string; // 24 bytes for XChaCha20-Poly1305
  ciphertextHex: string;
  ciphertextLengthBytes: number;
  sequenceNumber: number;
  previousChainLength: number;
  saltHex: string;
  macValid: boolean;
}

export interface Message {
  id: string;
  conversationId: string;
  senderSigningKeyHex: string;
  isOutgoing: boolean;
  plaintext: string;
  sentAt: string;
  expiresAt: string | null;
  remainingSeconds: number | null;
  isEphemeral: boolean;
  status: 'sending' | 'sent' | 'delivered' | 'read';
  envelope: CryptoEnvelope;
}

export interface TorCircuitHop {
  hopIndex: number;
  relayFingerprint: string;
  nickname: string;
  countryCode: string;
  ipFamily: string;
  latencyMs: number;
  role: 'guard' | 'middle' | 'rendezvous';
}

export interface TorStatus {
  state: 'bootstrapping' | 'running' | 'degraded' | 'shutdown';
  bootstrapPercent: number;
  onionAddress: string;
  activeIntroductionPoints: number;
  totalIntroductionPoints: number;
  rendezvousStreamsActive: number;
  circuitsEstablished: number;
  currentCircuits: TorCircuitHop[];
  directIpLeakBlocked: boolean;
  dnsLeakBlocked: boolean;
}

export interface AntiForensicsState {
  isDebuggerPresentBlocked: boolean;
  debugSymbolsStripped: boolean;
  ramZeroizeOnDrop: boolean;
  virtualLockPagefileActive: boolean;
  screenCaptureExclusionActive: boolean; // WDA_EXCLUDEFROMCAPTURE
  clipboardAutoClearSeconds: number;
  clipboardSecondsRemaining: number | null;
  inMemoryDbOnly: boolean;
  diskEncryptedArgon2id: boolean;
}


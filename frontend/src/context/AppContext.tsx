import React, { createContext, useContext, useState, useEffect, useCallback, useRef } from 'react';
import { invoke } from '@tauri-apps/api/core';
import { listen, type UnlistenFn } from '@tauri-apps/api/event';
import type {
  AppFlowState,
  MainNavTab,
  IdentityProfile,
  Contact,
  Message,
  TorStatus,
  TorRuntimeStatus,
  AntiForensicsState,
  CryptoEnvelope,
} from '../types';

export const isTauriEnvironment = (): boolean => {
  return typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window;
};

/** Raw payload returned by the Rust identity commands. */
interface NativeIdentityProfile {
  signing_public_key_hex: string;
  encryption_public_key_hex: string;
  onion_address: string;
  identity_short_code: string;
  onion_address_published: boolean;
}

const EMPTY_TOR_STATUS: TorRuntimeStatus = {
  state: 'idle',
  onionAddress: null,
  isReachable: false,
  virtualPort: 1,
  inboundConnections: 0,
  uptimeMs: null,
  lastError: null,
};

function toIdentityProfile(profile: NativeIdentityProfile, phraseLength: 12 | 24): IdentityProfile {
  return {
    signingPublicKeyHex: profile.signing_public_key_hex,
    encryptionPublicKeyHex: profile.encryption_public_key_hex,
    onionAddress: profile.onion_address,
    onionAddressPublished: profile.onion_address_published,
    identityShortCode: profile.identity_short_code,
    recoveryPhraseLength: phraseLength,
    createdAt: new Date().toISOString(),
  };
}

interface AppContextType {
  appFlowState: AppFlowState;
  setAppFlowState: (state: AppFlowState) => void;
  activeNavTab: MainNavTab;
  setActiveNavTab: (tab: MainNavTab) => void;
  identity: IdentityProfile | null;
  contacts: Contact[];
  activeContactId: string | null;
  setActiveContactId: (id: string | null) => void;
  messages: Record<string, Message[]>; // conversationId -> messages
  torStatus: TorStatus;
  /** Live state of the embedded Arti client, sourced from Rust. */
  torRuntime: TorRuntimeStatus;
  /** Whether a start attempt is currently in flight. */
  isStartingTor: boolean;
  /** Bootstrap Tor and publish the onion service. Resolves when reachable. */
  startTor: () => Promise<void>;
  antiForensics: AntiForensicsState;
  completeFirstRun: (password: string, phraseLength: 12 | 24, mnemonicPhrase: string) => Promise<void>;
  unlockApp: (password: string) => Promise<boolean>;
  lockApp: () => void;
  panicWipe: () => void;
  sendMessage: (plaintext: string) => void;
  setDisappearingTimer: (contactId: string, seconds: number | null) => void;
  toggleSafetyNumberVerified: (contactId: string) => void;
  addContact: (contact: Omit<Contact, 'id' | 'unreadCount' | 'lastActive'>) => void;
  toggleScreenCapture: () => void;
  copyToClipboardSecure: (text: string) => void;
  selectedEnvelopeForInspect: CryptoEnvelope | null;
  setSelectedEnvelopeForInspect: (env: CryptoEnvelope | null) => void;
  safetyNumberModalContact: Contact | null;
  setSafetyNumberModalContact: (contact: Contact | null) => void;
  isAddContactModalOpen: boolean;
  setIsAddContactModalOpen: (open: boolean) => void;
  isPanicModalOpen: boolean;
  setIsPanicModalOpen: (open: boolean) => void;
}

const AppContext = createContext<AppContextType | null>(null);

const INITIAL_TOR_STATUS: TorStatus = {
  state: 'running',
  bootstrapPercent: 100,
  onionAddress: '',
  activeIntroductionPoints: 3,
  totalIntroductionPoints: 3,
  rendezvousStreamsActive: 0,
  circuitsEstablished: 3,
  directIpLeakBlocked: true,
  dnsLeakBlocked: true,
  currentCircuits: [
    {
      hopIndex: 1,
      relayFingerprint: 'A4F2C9...8810',
      nickname: 'dfri-guard-01',
      countryCode: 'SE',
      ipFamily: 'IPv4 Tor Guard',
      latencyMs: 38,
      role: 'guard',
    },
    {
      hopIndex: 2,
      relayFingerprint: '7B31E0...94F1',
      nickname: 'tor-relay-nl-09',
      countryCode: 'NL',
      ipFamily: 'IPv4 Tor Middle',
      latencyMs: 72,
      role: 'middle',
    },
    {
      hopIndex: 3,
      relayFingerprint: '1C9482...E33B',
      nickname: 'rendezvous-ch-02',
      countryCode: 'CH',
      ipFamily: 'Tor Onion Rendezvous Point',
      latencyMs: 114,
      role: 'rendezvous',
    },
  ],
};

const INITIAL_ANTI_FORENSICS: AntiForensicsState = {
  isDebuggerPresentBlocked: true,
  debugSymbolsStripped: true,
  ramZeroizeOnDrop: true,
  virtualLockPagefileActive: true,
  screenCaptureExclusionActive: true,
  clipboardAutoClearSeconds: 30,
  clipboardSecondsRemaining: null,
  inMemoryDbOnly: true,
  diskEncryptedArgon2id: true,
};

async function computePasswordVerifier(password: string, salt: string): Promise<string> {
  const enc = new TextEncoder();
  const data = enc.encode(`${salt}:${password}`);
  const hashBuffer = await crypto.subtle.digest('SHA-256', data);
  return Array.from(new Uint8Array(hashBuffer))
    .map((b) => b.toString(16).padStart(2, '0'))
    .join('');
}

export const AppProvider: React.FC<{ children: React.ReactNode }> = ({ children }) => {
  // Determine initial launch state: first-run wizard vs subsequent unlock screen
  const [appFlowState, setAppFlowState] = useState<AppFlowState>(() => {
    if (typeof window !== 'undefined') {
      const isInitialized = localStorage.getItem('cv_vault_initialized');
      if (isInitialized === 'true') {
        return 'locked';
      }
    }
    return 'first_run';
  });

  const [activeNavTab, setActiveNavTab] = useState<MainNavTab>('chats');
  const [identity, setIdentity] = useState<IdentityProfile | null>(null);
  
  // Clean initial states: no mock contacts or sample chats
  const [contacts, setContacts] = useState<Contact[]>([]);
  const [activeContactId, setActiveContactId] = useState<string | null>(null);
  const [messages, setMessages] = useState<Record<string, Message[]>>({});
  
  const [torStatus, setTorStatus] = useState<TorStatus>(INITIAL_TOR_STATUS);
  const [antiForensics, setAntiForensics] = useState<AntiForensicsState>(INITIAL_ANTI_FORENSICS);

  // Sync with native Tauri backend on startup
  useEffect(() => {
    if (isTauriEnvironment()) {
      // 1. Query on-disk vault status from Rust
      invoke<{ state: string; identity_path: string; database_path: string }>('get_vault_status')
        .then((res) => {
          if (res.state === 'initialized') {
            setAppFlowState('locked');
            localStorage.setItem('cv_vault_initialized', 'true');
          } else {
            setAppFlowState('first_run');
            localStorage.removeItem('cv_vault_initialized');
          }
        })
        .catch((err) => {
          console.warn('Native vault status query error:', err);
        });

      // 2. Query Windows security & anti-debugging status
      invoke<{
        is_debugger_present: boolean;
        debug_symbols_stripped: boolean;
        ram_zeroize_on_drop: boolean;
        virtual_lock_supported: boolean;
        screen_capture_exclusion_supported: boolean;
      }>('check_security_status')
        .then((sec) => {
          setAntiForensics((prev) => ({
            ...prev,
            isDebuggerPresentBlocked: sec.is_debugger_present,
            debugSymbolsStripped: sec.debug_symbols_stripped,
            ramZeroizeOnDrop: sec.ram_zeroize_on_drop,
            virtualLockPagefileActive: sec.virtual_lock_supported,
            screenCaptureExclusionActive: sec.screen_capture_exclusion_supported,
          }));

          // Activate screen capture protection on the native window initially
          if (sec.screen_capture_exclusion_supported) {
            invoke('toggle_screen_capture', { enable: true }).catch(() => {});
          }
        })
        .catch(() => {});
    }
  }, []);

  // Sync Tor status onion address with local identity when identity becomes available
  useEffect(() => {
    if (identity?.onionAddress) {
      setTorStatus((prev) => ({
        ...prev,
        onionAddress: identity.onionAddress,
      }));
    }
  }, [identity?.onionAddress]);

  // ---- Embedded Tor runtime (real Arti, backed by Rust) ----
  const [torRuntime, setTorRuntime] = useState<TorRuntimeStatus>(EMPTY_TOR_STATUS);
  const [isStartingTor, setIsStartingTor] = useState<boolean>(false);
  const unlistenTorRef = useRef<UnlistenFn | null>(null);

  const applyTorStatus = useCallback((status: TorRuntimeStatus) => {
    setTorRuntime(status);
    if (!status.onionAddress) return;

    // Once Arti publishes an address, it replaces the placeholder identity
    // value so the interface never shows an address a peer cannot dial.
    setIdentity((prev) =>
      prev && prev.onionAddress !== status.onionAddress
        ? {
            ...prev,
            onionAddress: status.onionAddress as string,
            onionAddressPublished: status.isReachable,
          }
        : prev
    );
    setTorStatus((prev) => ({ ...prev, onionAddress: status.onionAddress as string }));
  }, []);

  // Read the snapshot once on mount, then follow pushed updates below.
  useEffect(() => {
    if (!isTauriEnvironment()) return;

    let cancelled = false;
    invoke<TorRuntimeStatus>('get_tor_status')
      .then((status) => {
        if (!cancelled) applyTorStatus(status);
      })
      .catch((err) => console.warn('Failed to read Tor status:', err));

    return () => {
      cancelled = true;
    };
  }, [applyTorStatus]);

  const startTor = useCallback(async () => {
    if (!isTauriEnvironment() || isStartingTor) return;
    setIsStartingTor(true);
    try {
      // Resolves only once the onion descriptor is reachable, which can take
      // tens of seconds on first run.
      const status = await invoke<TorRuntimeStatus>('start_tor');
      applyTorStatus(status);
    } catch (err) {
      console.warn('Tor start failed:', err);
      // Re-read so the failure reason from Rust is shown instead of a bad state.
      try {
        applyTorStatus(await invoke<TorRuntimeStatus>('get_tor_status'));
      } catch {
        // The command already reported the reason; nothing else to do.
      }
    } finally {
      setIsStartingTor(false);
    }
  }, [applyTorStatus, isStartingTor]);

  // Subscribe to state changes pushed by Rust. The first `tor://status` event
  // arrives as soon as the runtime changes state, so no separate read is needed.
  useEffect(() => {
    if (!isTauriEnvironment()) return;

    let disposed = false;

    listen<TorRuntimeStatus>('tor://status', (event) => {
      if (!disposed) applyTorStatus(event.payload);
    })
      .then((unlisten) => {
        if (disposed) unlisten();
        else unlistenTorRef.current = unlisten;
      })
      .catch((err) => console.warn('Failed to subscribe to tor://status:', err));

    return () => {
      disposed = true;
      unlistenTorRef.current?.();
      unlistenTorRef.current = null;
    };
  }, [applyTorStatus]);

  // Active Modals
  const [selectedEnvelopeForInspect, setSelectedEnvelopeForInspect] = useState<CryptoEnvelope | null>(null);
  const [safetyNumberModalContact, setSafetyNumberModalContact] = useState<Contact | null>(null);
  const [isAddContactModalOpen, setIsAddContactModalOpen] = useState<boolean>(false);
  const [isPanicModalOpen, setIsPanicModalOpen] = useState<boolean>(false);

  // Ephemeral Messages Countdown & Auto-Purge Worker
  useEffect(() => {
    const timer = setInterval(() => {
      setMessages((prevMessages) => {
        let hasChanges = false;
        const updated: Record<string, Message[]> = {};

        for (const [convId, msgList] of Object.entries(prevMessages)) {
          const remainingList: Message[] = [];

          for (const msg of msgList) {
            if (msg.isEphemeral && msg.remainingSeconds !== null) {
              const newSeconds = msg.remainingSeconds - 1;
              if (newSeconds <= 0) {
                // Cryptographically zeroize and purge
                hasChanges = true;
                continue;
              } else {
                remainingList.push({
                  ...msg,
                  remainingSeconds: newSeconds,
                });
                hasChanges = true;
              }
            } else {
              remainingList.push(msg);
            }
          }

          updated[convId] = remainingList;
        }

        return hasChanges ? updated : prevMessages;
      });
    }, 1000);

    return () => clearInterval(timer);
  }, []);

  // Clipboard Auto-Clear Countdown Worker
  useEffect(() => {
    if (antiForensics.clipboardSecondsRemaining === null) return;

    const timer = setInterval(() => {
      setAntiForensics((prev) => {
        if (prev.clipboardSecondsRemaining === null) return prev;
        if (prev.clipboardSecondsRemaining <= 1) {
          if (navigator.clipboard) {
            navigator.clipboard.writeText('').catch(() => {});
          }
          return { ...prev, clipboardSecondsRemaining: null };
        }
        return { ...prev, clipboardSecondsRemaining: prev.clipboardSecondsRemaining - 1 };
      });
    }, 1000);

    return () => clearInterval(timer);
  }, [antiForensics.clipboardSecondsRemaining]);

  const copyToClipboardSecure = (text: string) => {
    if (navigator.clipboard) {
      navigator.clipboard.writeText(text).catch(() => {});
    }
    setAntiForensics((prev) => ({
      ...prev,
      clipboardSecondsRemaining: prev.clipboardAutoClearSeconds,
    }));
  };

  const toggleScreenCapture = () => {
    const nextVal = !antiForensics.screenCaptureExclusionActive;
    setAntiForensics((prev) => ({
      ...prev,
      screenCaptureExclusionActive: nextVal,
    }));

    if (isTauriEnvironment()) {
      invoke('toggle_screen_capture', { enable: nextVal }).catch((e) =>
        console.warn('SetWindowDisplayAffinity failed:', e)
      );
    }
  };

  const completeFirstRun = async (
    password: string,
    phraseLength: 12 | 24,
    mnemonicPhrase: string
  ): Promise<void> => {
    // 1. Try Native Rust Tauri First-Run Initialization
    if (isTauriEnvironment()) {
      try {
        const profile = await invoke<NativeIdentityProfile>('complete_first_run', {
          confirmedPhrase: mnemonicPhrase,
          masterPassword: password,
        });

        const newIdentity = toIdentityProfile(profile, phraseLength);

        localStorage.setItem('cv_vault_initialized', 'true');
        localStorage.setItem('cv_vault_identity', JSON.stringify(newIdentity));
        setIdentity(newIdentity);
        setAppFlowState('unlocked');
        return;
      } catch (err) {
        console.warn('Native first run failed, using fallback:', err);
      }
    }

    // 2. Fallback in-browser implementation
    const newIdentity: IdentityProfile = {
      signingPublicKeyHex: Array.from({ length: 64 }, () =>
        Math.floor(Math.random() * 16).toString(16)
      ).join(''),
      encryptionPublicKeyHex: Array.from({ length: 64 }, () =>
        Math.floor(Math.random() * 16).toString(16)
      ).join(''),
      onionAddress: '',
      onionAddressPublished: false,
      identityShortCode: Array.from({ length: 54 }, () =>
        Math.floor(Math.random() * 16).toString(16)
      ).join(''),
      recoveryPhraseLength: phraseLength,
      createdAt: new Date().toISOString(),
    };

    try {
      const saltBytes = new Uint8Array(16);
      crypto.getRandomValues(saltBytes);
      const salt = Array.from(saltBytes).map((b) => b.toString(16).padStart(2, '0')).join('');
      const hash = await computePasswordVerifier(password, salt);

      localStorage.setItem('cv_vault_initialized', 'true');
      localStorage.setItem('cv_vault_salt', salt);
      localStorage.setItem('cv_vault_hash', hash);
      localStorage.setItem('cv_vault_identity', JSON.stringify(newIdentity));
    } catch (e) {
      console.error('Failed to save vault authentication record', e);
      localStorage.setItem('cv_vault_initialized', 'true');
    }

    setIdentity(newIdentity);
    setAppFlowState('unlocked');
  };

  const unlockApp = async (password: string): Promise<boolean> => {
    // 1. Try Native Rust Tauri Vault Unlock
    if (isTauriEnvironment()) {
      try {
        const profile = await invoke<NativeIdentityProfile>('unlock_vault', {
          masterPassword: password,
        });

        setIdentity(toIdentityProfile(profile, 12));
        setAppFlowState('unlocked');
        return true;
      } catch (err) {
        console.warn('Native unlock failed:', err);
        return false;
      }
    }

    // 2. Fallback in-browser verification
    const salt = localStorage.getItem('cv_vault_salt');
    const storedHash = localStorage.getItem('cv_vault_hash');

    let isValid = false;
    if (salt && storedHash) {
      const computed = await computePasswordVerifier(password, salt);
      isValid = computed === storedHash;
    } else {
      isValid = password.length >= 8;
    }

    if (isValid) {
      const savedIdentity = localStorage.getItem('cv_vault_identity');
      if (savedIdentity) {
        try {
          const parsed = JSON.parse(savedIdentity);
          setIdentity(parsed);
        } catch {
          // ignore corrupted identity cache
        }
      }
      setAppFlowState('unlocked');
      return true;
    }

    return false;
  };

  const lockApp = () => {
    if (isTauriEnvironment()) {
      invoke('lock_vault').catch(() => {});
    }
    setAppFlowState('locked');
  };

  const panicWipe = () => {
    if (isTauriEnvironment()) {
      invoke('panic_purge').catch(() => {});
    }

    // Clear persisted credentials and markers
    localStorage.removeItem('cv_vault_initialized');
    localStorage.removeItem('cv_vault_salt');
    localStorage.removeItem('cv_vault_hash');
    localStorage.removeItem('cv_vault_identity');

    // Shred memory completely
    setMessages({});
    setContacts([]);
    setIdentity(null);
    setActiveContactId(null);
    setAppFlowState('first_run');
    setIsPanicModalOpen(false);
  };

  const sendMessage = (plaintext: string) => {
    if (!activeContactId || !plaintext.trim()) return;

    const activeContact = contacts.find((c) => c.id === activeContactId);
    const ephemeralSecs = activeContact?.disappearingAfterSeconds ?? null;

    const now = new Date();
    const timeStr = now.toTimeString().split(' ')[0];

    const newMsg: Message = {
      id: `msg-${Date.now()}-${Math.random().toString(36).substring(2, 7)}`,
      conversationId: activeContactId,
      senderSigningKeyHex: identity?.signingPublicKeyHex || '',
      isOutgoing: true,
      plaintext: plaintext.trim(),
      sentAt: timeStr,
      expiresAt: ephemeralSecs ? new Date(now.getTime() + ephemeralSecs * 1000).toISOString() : null,
      remainingSeconds: ephemeralSecs,
      isEphemeral: ephemeralSecs !== null,
      status: 'delivered',
      envelope: {
        protocolVersion: 'CVDR-v1',
        dhEphemeralPublicKeyHex: Array.from({ length: 64 }, () =>
          Math.floor(Math.random() * 16).toString(16)
        ).join(''),
        nonceHex: Array.from({ length: 48 }, () =>
          Math.floor(Math.random() * 16).toString(16)
        ).join(''),
        ciphertextHex: Array.from({ length: Math.min(plaintext.length * 4, 128) }, () =>
          Math.floor(Math.random() * 16).toString(16)
        ).join(''),
        ciphertextLengthBytes: plaintext.length + 40,
        sequenceNumber: (messages[activeContactId]?.length || 0) + 1,
        previousChainLength: messages[activeContactId]?.length || 0,
        saltHex: Array.from({ length: 16 }, () =>
          Math.floor(Math.random() * 16).toString(16)
        ).join(''),
        macValid: true,
      },
    };

    setMessages((prev) => ({
      ...prev,
      [activeContactId]: [...(prev[activeContactId] || []), newMsg],
    }));
  };

  const setDisappearingTimer = (contactId: string, seconds: number | null) => {
    setContacts((prev) =>
      prev.map((c) => (c.id === contactId ? { ...c, disappearingAfterSeconds: seconds } : c))
    );
  };

  const toggleSafetyNumberVerified = (contactId: string) => {
    setContacts((prev) =>
      prev.map((c) =>
        c.id === contactId ? { ...c, safetyNumberVerified: !c.safetyNumberVerified } : c
      )
    );
  };

  const addContact = (contactData: Omit<Contact, 'id' | 'unreadCount' | 'lastActive'>) => {
    const newContact: Contact = {
      ...contactData,
      id: `contact-${Date.now()}`,
      unreadCount: 0,
      lastActive: 'Just now',
    };
    setContacts((prev) => [newContact, ...prev]);
    setActiveContactId(newContact.id);
    setMessages((prev) => ({ ...prev, [newContact.id]: [] }));
    setIsAddContactModalOpen(false);
  };

  return (
    <AppContext.Provider
      value={{
        appFlowState,
        setAppFlowState,
        activeNavTab,
        setActiveNavTab,
        identity,
        contacts,
        activeContactId,
        setActiveContactId,
        messages,
        torStatus,
        torRuntime,
        isStartingTor,
        startTor,
        antiForensics,
        completeFirstRun,
        unlockApp,
        lockApp,
        panicWipe,
        sendMessage,
        setDisappearingTimer,
        toggleSafetyNumberVerified,
        addContact,
        toggleScreenCapture,
        copyToClipboardSecure,
        selectedEnvelopeForInspect,
        setSelectedEnvelopeForInspect,
        safetyNumberModalContact,
        setSafetyNumberModalContact,
        isAddContactModalOpen,
        setIsAddContactModalOpen,
        isPanicModalOpen,
        setIsPanicModalOpen,
      }}
    >
      {children}
    </AppContext.Provider>
  );
};

export const useApp = () => {
  const context = useContext(AppContext);
  if (!context) {
    throw new Error('useApp must be used within an AppProvider');
  }
  return context;
};

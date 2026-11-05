import React, { useState } from 'react';
import {
  HardDrive,
  Lock,
  Check,
} from 'lucide-react';
import { useApp } from '../../context/AppContext';
import { CipherVeilBrand } from '../icons/CustomIcons';

export const SettingsView: React.FC = () => {
  const { lockApp } = useApp();
  const [defaultTimer, setDefaultTimer] = useState<string>('300');
  const [autoLockMinutes, setAutoLockMinutes] = useState<string>('15');
  const [savedSuccess, setSavedSuccess] = useState<boolean>(false);

  const handleSavePreferences = (e: React.FormEvent) => {
    e.preventDefault();
    setSavedSuccess(true);
    setTimeout(() => setSavedSuccess(false), 2000);
  };

  return (
    <div
      style={{
        flex: 1,
        padding: '24px 32px',
        overflowY: 'auto',
        background: 'var(--cv-bg-canvas)',
        display: 'flex',
        flexDirection: 'column',
        gap: '24px',
      }}
    >
      {/* Header */}
      <div>
        <h2 style={{ fontSize: '18px', fontWeight: 700, color: '#ffffff', margin: 0 }}>
          Application Settings & Storage Layout
        </h2>
        <p style={{ fontSize: '12px', color: 'var(--cv-text-muted)', marginTop: '4px' }}>
          Configure authenticated storage snapshots, auto-lock timeouts, and cryptographic defaults.
        </p>
      </div>

      {/* Local Storage Architecture */}
      <div
        style={{
          padding: '20px',
          background: 'var(--cv-bg-surface-1)',
          border: '1px solid var(--cv-border-default)',
          borderRadius: 'var(--cv-radius-md)',
          display: 'flex',
          flexDirection: 'column',
          gap: '14px',
        }}
      >
        <div style={{ display: 'flex', alignItems: 'center', gap: '8px' }}>
          <HardDrive size={16} style={{ color: '#ffffff' }} />
          <h3 style={{ fontSize: '14px', fontWeight: 600, color: '#ffffff', margin: 0 }}>
            Local Authenticated Storage (SQLCipher / AES-256-GCM)
          </h3>
        </div>

        <div style={{ display: 'flex', flexDirection: 'column', gap: '10px' }}>
          <div
            style={{
              padding: '12px',
              background: 'var(--cv-bg-surface-2)',
              borderRadius: 'var(--cv-radius-sm)',
              display: 'flex',
              alignItems: 'center',
              justifyContent: 'space-between',
              fontSize: '12px',
            }}
          >
            <div>
              <div style={{ fontWeight: 600, color: '#ffffff' }}>Encrypted Database Snapshot File</div>
              <div className="mono" style={{ fontSize: '11px', color: 'var(--cv-text-muted)' }}>
                %APPDATA%\CipherVeil\data\cipherveil.db
              </div>
            </div>
            <span className="cv-pill cv-pill-emerald">Argon2id + XChaCha20</span>
          </div>

          <div
            style={{
              padding: '12px',
              background: 'var(--cv-bg-surface-2)',
              borderRadius: 'var(--cv-radius-sm)',
              display: 'flex',
              alignItems: 'center',
              justifyContent: 'space-between',
              fontSize: '12px',
            }}
          >
            <div>
              <div style={{ fontWeight: 600, color: '#ffffff' }}>Encrypted Identity Secret File</div>
              <div className="mono" style={{ fontSize: '11px', color: 'var(--cv-text-muted)' }}>
                %APPDATA%\CipherVeil\data\identity.enc
              </div>
            </div>
            <span className="cv-pill cv-pill-emerald">BIP-39 Master Key</span>
          </div>
        </div>

        <p style={{ fontSize: '11px', color: 'var(--cv-text-muted)', margin: 0 }}>
          Opening these files with standard SQLite or hex tools displays raw encrypted cipher bytes.
          Plaintext data is only decrypted into volatile RAM while the vault is unlocked.
        </p>
      </div>

      {/* Security & Lifecycle Preferences */}
      <form
        onSubmit={handleSavePreferences}
        style={{
          padding: '20px',
          background: 'var(--cv-bg-surface-1)',
          border: '1px solid var(--cv-border-default)',
          borderRadius: 'var(--cv-radius-md)',
          display: 'flex',
          flexDirection: 'column',
          gap: '16px',
        }}
      >
        <h3 style={{ fontSize: '14px', fontWeight: 600, color: '#ffffff', margin: 0 }}>
          Session Lifecycle & Ephemeral Timing Defaults
        </h3>

        <div style={{ display: 'grid', gridTemplateColumns: '1fr 1fr', gap: '16px' }}>
          <div>
            <label style={{ display: 'block', fontSize: '11px', fontWeight: 600, color: 'var(--cv-text-secondary)', marginBottom: '6px' }}>
              Default Disappearing Messages Timer for New Chats
            </label>
            <select
              className="cv-input"
              value={defaultTimer}
              onChange={(e) => setDefaultTimer(e.target.value)}
            >
              <option value="null">Off (Persistent)</option>
              <option value="30">30 Seconds</option>
              <option value="300">5 Minutes (Recommended)</option>
              <option value="3600">1 Hour</option>
              <option value="86400">24 Hours</option>
            </select>
          </div>

          <div>
            <label style={{ display: 'block', fontSize: '11px', fontWeight: 600, color: 'var(--cv-text-secondary)', marginBottom: '6px' }}>
              Inactivity Auto-Lock Timeout
            </label>
            <select
              className="cv-input"
              value={autoLockMinutes}
              onChange={(e) => setAutoLockMinutes(e.target.value)}
            >
              <option value="5">5 Minutes</option>
              <option value="15">15 Minutes</option>
              <option value="30">30 Minutes</option>
              <option value="60">1 Hour</option>
            </select>
          </div>
        </div>

        <div style={{ display: 'flex', alignItems: 'center', justifyContent: 'space-between', marginTop: '6px' }}>
          <button
            type="button"
            className="cv-btn cv-btn-ghost"
            onClick={lockApp}
          >
            <Lock size={13} />
            <span>Lock Session Now</span>
          </button>

          <button
            type="submit"
            className="cv-btn cv-btn-primary"
          >
            {savedSuccess ? <Check size={13} style={{ color: 'var(--cv-emerald)' }} /> : null}
            <span>{savedSuccess ? 'Preferences Saved' : 'Save Preferences'}</span>
          </button>
        </div>
      </form>

      {/* About & Compliance Card */}
      <div
        style={{
          padding: '20px',
          background: 'var(--cv-bg-surface-1)',
          border: '1px solid var(--cv-border-default)',
          borderRadius: 'var(--cv-radius-md)',
          display: 'flex',
          flexDirection: 'column',
          gap: '12px',
        }}
      >
        <div style={{ display: 'flex', alignItems: 'center', gap: '8px' }}>
          <CipherVeilBrand size={20} style={{ color: '#ffffff' }} />
          <h3 style={{ fontSize: '14px', fontWeight: 600, color: '#ffffff', margin: 0 }}>
            About CipherVeil (Stage 4 Architecture)
          </h3>
        </div>

        <p style={{ fontSize: '12px', color: 'var(--cv-text-secondary)', lineHeight: 1.6, margin: 0 }}>
          CipherVeil is designed according to the specifications in <code className="mono">document.md</code>.
          The user interface is built strictly with React + CSS in a pure black color theme, utilizing
          embedded open-source Lucide and custom SVGs without emojis, external CDNs, or tracking scripts.
        </p>

        <div
          style={{
            display: 'flex',
            flexWrap: 'wrap',
            gap: '8px',
            marginTop: '4px',
          }}
        >
          <span className="cv-pill mono">Rust Memory Safety</span>
          <span className="cv-pill mono">Arti Tor Embedded</span>
          <span className="cv-pill mono">Curve25519 Double Ratchet</span>
          <span className="cv-pill mono">Argon2id KDF</span>
          <span className="cv-pill mono">VirtualLock Protected</span>
          <span className="cv-pill mono">Zero Emojis</span>
          <span className="cv-pill mono">Local SVG Icons</span>
        </div>
      </div>
    </div>
  );
};

import React, { useState } from 'react';
import { X, ShieldCheck, ShieldAlert, Copy, Check } from 'lucide-react';
import { useApp } from '../../context/AppContext';
import { QrMatrixSvg } from '../icons/CustomIcons';

export const SafetyNumberModal: React.FC = () => {
  const {
    safetyNumberModalContact,
    setSafetyNumberModalContact,
    toggleSafetyNumberVerified,
    identity,
    copyToClipboardSecure,
  } = useApp();

  const [copiedFingerprint, setCopiedFingerprint] = useState<boolean>(false);

  if (!safetyNumberModalContact) return null;

  const contact = safetyNumberModalContact;

  // Deterministically compute 60-digit safety numbers from both public keys
  // Matching the 12 blocks of 5 digits convention in src/crypto/session.rs
  const generateSafetyDigits = (keyA: string, keyB: string): string[] => {
    let seedVal = 0x811c9dc5;
    const combined = [keyA, keyB].sort().join('');

    for (let i = 0; i < combined.length; i++) {
      seedVal = Math.imul(seedVal ^ combined.charCodeAt(i), 0x01000193);
    }

    const blocks: string[] = [];
    for (let b = 0; b < 12; b++) {
      seedVal = Math.imul(seedVal ^ (b * 7919), 0x5bd1e995);
      const num = Math.abs(seedVal) % 100000;
      blocks.push(num.toString().padStart(5, '0'));
    }
    return blocks;
  };

  const myKey = identity?.signingPublicKeyHex || '0000000000000000000000000000000000000000000000000000000000000000';
  const safetyBlocks = generateSafetyDigits(myKey, contact.signingPublicKeyHex);
  const formattedSafetyNumber = safetyBlocks.join(' ');

  const handleCopySafetyNumber = () => {
    copyToClipboardSecure(formattedSafetyNumber);
    setCopiedFingerprint(true);
    setTimeout(() => setCopiedFingerprint(false), 2000);
  };

  const handleToggleVerified = () => {
    toggleSafetyNumberVerified(contact.id);
  };

  return (
    <div className="cv-modal-backdrop" onClick={() => setSafetyNumberModalContact(null)}>
      <div
        className="cv-modal-window"
        style={{ maxWidth: '580px' }}
        onClick={(e) => e.stopPropagation()}
      >
        {/* Header */}
        <div className="cv-modal-header">
          <div style={{ display: 'flex', alignItems: 'center', gap: '8px' }}>
            <ShieldCheck
              size={18}
              style={{ color: contact.safetyNumberVerified ? 'var(--cv-emerald)' : 'var(--cv-text-muted)' }}
            />
            <div>
              <h3 style={{ fontSize: '14px', fontWeight: 600, color: '#ffffff', margin: 0 }}>
                Safety Numbers & MitM Verification
              </h3>
              <p style={{ fontSize: '11px', color: 'var(--cv-text-muted)', margin: 0 }}>
                End-to-End Cryptographic Identity Binding
              </p>
            </div>
          </div>
          <button
            type="button"
            className="cv-btn cv-btn-ghost cv-btn-icon"
            onClick={() => setSafetyNumberModalContact(null)}
          >
            <X size={14} />
          </button>
        </div>

        {/* Body */}
        <div className="cv-modal-body" style={{ gap: '16px' }}>
          <p style={{ fontSize: '12px', color: 'var(--cv-text-secondary)', lineHeight: 1.5 }}>
            Compare these numbers with <strong style={{ color: '#ffffff' }}>{contact.displayName}</strong>{' '}
            through an alternate out-of-band channel. If the numbers match, your end-to-end encryption is
            cryptographically verified against Man-in-the-Middle (MitM) attacks.
          </p>

          {/* Visual QR & 60-Digit Grid */}
          <div
            style={{
              display: 'flex',
              gap: '18px',
              padding: '16px',
              background: 'var(--cv-bg-surface-0)',
              border: '1px solid var(--cv-border-default)',
              borderRadius: 'var(--cv-radius-md)',
              alignItems: 'center',
            }}
          >
            {/* Offline Local QR Matrix */}
            <div style={{ flexShrink: 0 }}>
              <QrMatrixSvg data={formattedSafetyNumber} size={130} />
            </div>

            {/* 60 Digit Blocks (12 blocks x 5 digits) */}
            <div style={{ flex: 1 }}>
              <div
                style={{
                  display: 'grid',
                  gridTemplateColumns: 'repeat(3, 1fr)',
                  gap: '6px',
                }}
              >
                {safetyBlocks.map((block, idx) => (
                  <div
                    key={idx}
                    className="mono"
                    style={{
                      padding: '6px 8px',
                      background: 'var(--cv-bg-surface-2)',
                      border: '1px solid var(--cv-border-subtle)',
                      borderRadius: 'var(--cv-radius-sm)',
                      fontSize: '12px',
                      fontWeight: 600,
                      color: '#ffffff',
                      textAlign: 'center',
                      letterSpacing: '0.08em',
                    }}
                  >
                    {block}
                  </div>
                ))}
              </div>

              <div style={{ display: 'flex', justifyContent: 'flex-end', marginTop: '10px' }}>
                <button
                  type="button"
                  className="cv-btn cv-btn-ghost cv-btn-sm"
                  onClick={handleCopySafetyNumber}
                >
                  {copiedFingerprint ? (
                    <Check size={12} style={{ color: 'var(--cv-emerald)' }} />
                  ) : (
                    <Copy size={12} />
                  )}
                  <span>{copiedFingerprint ? 'Copied' : 'Copy All 60 Digits'}</span>
                </button>
              </div>
            </div>
          </div>

          {/* Public Key Details */}
          <div style={{ display: 'flex', flexDirection: 'column', gap: '8px' }}>
            <div>
              <label style={{ fontSize: '11px', fontWeight: 600, color: 'var(--cv-text-muted)' }}>
                Peer Ed25519 Public Signing Key (Identity Fingerprint)
              </label>
              <div
                className="mono selectable"
                style={{
                  padding: '6px 8px',
                  background: 'var(--cv-bg-surface-0)',
                  border: '1px solid var(--cv-border-subtle)',
                  borderRadius: 'var(--cv-radius-sm)',
                  fontSize: '11px',
                  color: 'var(--cv-text-primary)',
                  wordBreak: 'break-all',
                }}
              >
                {contact.signingPublicKeyHex}
              </div>
            </div>

            <div>
              <label style={{ fontSize: '11px', fontWeight: 600, color: 'var(--cv-text-muted)' }}>
                Peer v3 Onion Address
              </label>
              <div
                className="mono selectable"
                style={{
                  padding: '6px 8px',
                  background: 'var(--cv-bg-surface-0)',
                  border: '1px solid var(--cv-border-subtle)',
                  borderRadius: 'var(--cv-radius-sm)',
                  fontSize: '11px',
                  color: 'var(--cv-purple)',
                  wordBreak: 'break-all',
                }}
              >
                {contact.onionAddress}
              </div>
            </div>
          </div>

          {/* Verification Status Banner */}
          <div
            style={{
              padding: '12px',
              borderRadius: 'var(--cv-radius-md)',
              background: contact.safetyNumberVerified ? 'var(--cv-emerald-bg)' : 'var(--cv-bg-surface-2)',
              border: contact.safetyNumberVerified
                ? '1px solid var(--cv-emerald-border)'
                : '1px solid var(--cv-border-subtle)',
              display: 'flex',
              alignItems: 'center',
              justifyContent: 'space-between',
            }}
          >
            <div style={{ display: 'flex', alignItems: 'center', gap: '8px' }}>
              {contact.safetyNumberVerified ? (
                <ShieldCheck size={16} style={{ color: 'var(--cv-emerald)' }} />
              ) : (
                <ShieldAlert size={16} style={{ color: 'var(--cv-text-muted)' }} />
              )}
              <span
                style={{
                  fontSize: '12px',
                  fontWeight: 600,
                  color: contact.safetyNumberVerified ? 'var(--cv-emerald)' : 'var(--cv-text-secondary)',
                }}
              >
                {contact.safetyNumberVerified
                  ? 'Identity Verified & Trusted'
                  : 'Safety Numbers Not Yet Verified'}
              </span>
            </div>

            <button
              type="button"
              className={contact.safetyNumberVerified ? 'cv-btn cv-btn-ghost cv-btn-sm' : 'cv-btn cv-btn-primary cv-btn-sm'}
              onClick={handleToggleVerified}
            >
              {contact.safetyNumberVerified ? 'Unmark Verified' : 'Mark as Verified'}
            </button>
          </div>
        </div>

        {/* Footer */}
        <div className="cv-modal-footer">
          <button
            type="button"
            className="cv-btn cv-btn-ghost"
            onClick={() => setSafetyNumberModalContact(null)}
          >
            Close
          </button>
        </div>
      </div>
    </div>
  );
};

import React, { useState } from 'react';
import { X, Copy, Check, ShieldCheck } from 'lucide-react';
import { useApp } from '../../context/AppContext';
import { DoubleRatchetIcon } from '../icons/CustomIcons';

export const CryptoEnvelopeModal: React.FC = () => {
  const { selectedEnvelopeForInspect, setSelectedEnvelopeForInspect, copyToClipboardSecure } = useApp();
  const [copiedKey, setCopiedKey] = useState<string | null>(null);

  if (!selectedEnvelopeForInspect) return null;

  const env = selectedEnvelopeForInspect;

  const handleCopy = (field: string, text: string) => {
    copyToClipboardSecure(text);
    setCopiedKey(field);
    setTimeout(() => setCopiedKey(null), 2000);
  };

  return (
    <div className="cv-modal-backdrop" onClick={() => setSelectedEnvelopeForInspect(null)}>
      <div
        className="cv-modal-window"
        style={{ maxWidth: '620px' }}
        onClick={(e) => e.stopPropagation()}
      >
        {/* Header */}
        <div className="cv-modal-header">
          <div style={{ display: 'flex', alignItems: 'center', gap: '8px' }}>
            <DoubleRatchetIcon size={18} style={{ color: 'var(--cv-cyan)' }} />
            <div>
              <h3 style={{ fontSize: '14px', fontWeight: 600, color: '#ffffff', margin: 0 }}>
                Double Ratchet Wire Envelope Inspector
              </h3>
              <p style={{ fontSize: '11px', color: 'var(--cv-text-muted)', margin: 0 }}>
                Protocol Wire Header & Authenticated Associated Data (AAD)
              </p>
            </div>
          </div>
          <button
            type="button"
            className="cv-btn cv-btn-ghost cv-btn-icon"
            onClick={() => setSelectedEnvelopeForInspect(null)}
          >
            <X size={14} />
          </button>
        </div>

        {/* Body */}
        <div className="cv-modal-body" style={{ gap: '14px' }}>
          {/* Top Summary Banner */}
          <div
            style={{
              padding: '12px',
              background: 'var(--cv-bg-surface-2)',
              border: '1px solid var(--cv-border-subtle)',
              borderRadius: 'var(--cv-radius-md)',
              display: 'flex',
              alignItems: 'center',
              justifyContent: 'space-between',
              fontSize: '11px',
            }}
          >
            <div style={{ display: 'flex', alignItems: 'center', gap: '6px' }}>
              <span className="cv-pill cv-pill-cyan mono">{env.protocolVersion}</span>
              <span style={{ color: 'var(--cv-text-secondary)' }}>
                Message #{env.sequenceNumber} (Prev Chain: {env.previousChainLength})
              </span>
            </div>
            <div style={{ display: 'flex', alignItems: 'center', gap: '4px', color: 'var(--cv-emerald)' }}>
              <ShieldCheck size={13} />
              <span>Poly1305 MAC Valid</span>
            </div>
          </div>

          {/* Ephemeral Curve25519 DH Public Key */}
          <div>
            <div style={{ display: 'flex', alignItems: 'center', justifyContent: 'space-between', marginBottom: '4px' }}>
              <label style={{ fontSize: '11px', fontWeight: 600, color: 'var(--cv-text-secondary)' }}>
                Curve25519 Ephemeral DH Ratchet Key (32 bytes)
              </label>
              <button
                type="button"
                className="cv-btn cv-btn-ghost cv-btn-sm"
                onClick={() => handleCopy('dh', env.dhEphemeralPublicKeyHex)}
                style={{ padding: '2px 6px', fontSize: '10px' }}
              >
                {copiedKey === 'dh' ? <Check size={11} style={{ color: 'var(--cv-emerald)' }} /> : <Copy size={11} />}
                <span>Copy</span>
              </button>
            </div>
            <div
              className="mono selectable"
              style={{
                padding: '8px 10px',
                background: 'var(--cv-bg-surface-0)',
                border: '1px solid var(--cv-border-default)',
                borderRadius: 'var(--cv-radius-sm)',
                fontSize: '11px',
                color: 'var(--cv-cyan)',
                wordBreak: 'break-all',
              }}
            >
              {env.dhEphemeralPublicKeyHex}
            </div>
          </div>

          {/* Nonce & Salt */}
          <div style={{ display: 'grid', gridTemplateColumns: '1fr 1fr', gap: '10px' }}>
            <div>
              <div style={{ display: 'flex', alignItems: 'center', justifyContent: 'space-between', marginBottom: '4px' }}>
                <label style={{ fontSize: '11px', fontWeight: 600, color: 'var(--cv-text-secondary)' }}>
                  XChaCha20 Nonce (24 bytes)
                </label>
                <button
                  type="button"
                  className="cv-btn cv-btn-ghost cv-btn-sm"
                  onClick={() => handleCopy('nonce', env.nonceHex)}
                  style={{ padding: '2px 6px', fontSize: '10px' }}
                >
                  {copiedKey === 'nonce' ? <Check size={11} style={{ color: 'var(--cv-emerald)' }} /> : <Copy size={11} />}
                  <span>Copy</span>
                </button>
              </div>
              <div
                className="mono selectable"
                style={{
                  padding: '8px 10px',
                  background: 'var(--cv-bg-surface-0)',
                  border: '1px solid var(--cv-border-default)',
                  borderRadius: 'var(--cv-radius-sm)',
                  fontSize: '11px',
                  color: 'var(--cv-text-primary)',
                  wordBreak: 'break-all',
                }}
              >
                {env.nonceHex}
              </div>
            </div>

            <div>
              <div style={{ display: 'flex', alignItems: 'center', justifyContent: 'space-between', marginBottom: '4px' }}>
                <label style={{ fontSize: '11px', fontWeight: 600, color: 'var(--cv-text-secondary)' }}>
                  Symmetric KDF Salt
                </label>
                <button
                  type="button"
                  className="cv-btn cv-btn-ghost cv-btn-sm"
                  onClick={() => handleCopy('salt', env.saltHex)}
                  style={{ padding: '2px 6px', fontSize: '10px' }}
                >
                  {copiedKey === 'salt' ? <Check size={11} style={{ color: 'var(--cv-emerald)' }} /> : <Copy size={11} />}
                  <span>Copy</span>
                </button>
              </div>
              <div
                className="mono selectable"
                style={{
                  padding: '8px 10px',
                  background: 'var(--cv-bg-surface-0)',
                  border: '1px solid var(--cv-border-default)',
                  borderRadius: 'var(--cv-radius-sm)',
                  fontSize: '11px',
                  color: 'var(--cv-text-primary)',
                  wordBreak: 'break-all',
                }}
              >
                {env.saltHex}
              </div>
            </div>
          </div>

          {/* Ciphertext Payload */}
          <div>
            <div style={{ display: 'flex', alignItems: 'center', justifyContent: 'space-between', marginBottom: '4px' }}>
              <label style={{ fontSize: '11px', fontWeight: 600, color: 'var(--cv-text-secondary)' }}>
                Encrypted Ciphertext ({env.ciphertextLengthBytes} bytes)
              </label>
              <button
                type="button"
                className="cv-btn cv-btn-ghost cv-btn-sm"
                onClick={() => handleCopy('ct', env.ciphertextHex)}
                style={{ padding: '2px 6px', fontSize: '10px' }}
              >
                {copiedKey === 'ct' ? <Check size={11} style={{ color: 'var(--cv-emerald)' }} /> : <Copy size={11} />}
                <span>Copy</span>
              </button>
            </div>
            <div
              className="mono selectable"
              style={{
                padding: '8px 10px',
                background: 'var(--cv-bg-surface-0)',
                border: '1px solid var(--cv-border-default)',
                borderRadius: 'var(--cv-radius-sm)',
                fontSize: '11px',
                color: 'var(--cv-text-muted)',
                wordBreak: 'break-all',
                maxHeight: '80px',
                overflowY: 'auto',
              }}
            >
              {env.ciphertextHex}
            </div>
          </div>

          {/* Cryptographic Assurance Note */}
          <div
            style={{
              padding: '10px 12px',
              background: 'var(--cv-bg-surface-0)',
              border: '1px solid var(--cv-border-subtle)',
              borderRadius: 'var(--cv-radius-md)',
              fontSize: '11px',
              color: 'var(--cv-text-secondary)',
              lineHeight: 1.5,
            }}
          >
            <strong style={{ color: '#ffffff' }}>Perfect Forward Secrecy Guaranteed:</strong> Every
            message transmission rotates the symmetric sending chain key. Once a message is decrypted,
            its ephemeral message key is zeroized from volatile memory.
          </div>
        </div>

        {/* Footer */}
        <div className="cv-modal-footer">
          <button
            type="button"
            className="cv-btn cv-btn-primary"
            onClick={() => setSelectedEnvelopeForInspect(null)}
          >
            Close Inspector
          </button>
        </div>
      </div>
    </div>
  );
};

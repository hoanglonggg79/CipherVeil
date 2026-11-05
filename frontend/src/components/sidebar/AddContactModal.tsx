import React, { useState } from 'react';
import { X, UserPlus, AlertCircle, Sparkles } from 'lucide-react';
import { useApp } from '../../context/AppContext';

export const AddContactModal: React.FC = () => {
  const { isAddContactModalOpen, setIsAddContactModalOpen, addContact } = useApp();

  const [displayName, setDisplayName] = useState<string>('');
  const [signingKey, setSigningKey] = useState<string>('');
  const [encryptionKey, setEncryptionKey] = useState<string>('');
  const [onionAddress, setOnionAddress] = useState<string>('');
  const [disappearingSecs, setDisappearingSecs] = useState<number | null>(300);
  const [error, setError] = useState<string>('');

  if (!isAddContactModalOpen) return null;

  const handleFillSample = () => {
    setDisplayName('Cipher-Peer-Beta');
    setSigningKey('d820491827364501928374650192837465019283746501928374650192837465');
    setEncryptionKey('7192837465019283746501928374650192837465019283746501928374650192');
    setOnionAddress('betaroute8qow920194kd82ms92jdlsl92zk294jfpw2910djs82nvlzo.onion');
    setError('');
  };

  const handleSave = (e: React.FormEvent) => {
    e.preventDefault();
    setError('');

    if (!displayName.trim()) {
      setError('Please provide a contact display name.');
      return;
    }

    const cleanSigning = signingKey.trim().toLowerCase();
    const cleanEncryption = encryptionKey.trim().toLowerCase();
    const cleanOnion = onionAddress.trim().toLowerCase();

    if (cleanSigning.length !== 64 || !/^[0-9a-f]+$/.test(cleanSigning)) {
      setError('Ed25519 signing key must be exactly 64 hexadecimal characters (32 bytes).');
      return;
    }

    if (cleanEncryption.length !== 64 || !/^[0-9a-f]+$/.test(cleanEncryption)) {
      setError('X25519 encryption key must be exactly 64 hexadecimal characters (32 bytes).');
      return;
    }

    if (!cleanOnion.endsWith('.onion') || cleanOnion.length < 20) {
      setError('Valid Tor v3 Onion address required (*.onion).');
      return;
    }

    addContact({
      displayName: displayName.trim(),
      signingPublicKeyHex: cleanSigning,
      encryptionPublicKeyHex: cleanEncryption,
      onionAddress: cleanOnion,
      isOnline: true,
      safetyNumberVerified: false,
      disappearingAfterSeconds: disappearingSecs,
    });
  };

  return (
    <div className="cv-modal-backdrop" onClick={() => setIsAddContactModalOpen(false)}>
      <div
        className="cv-modal-window"
        style={{ maxWidth: '520px' }}
        onClick={(e) => e.stopPropagation()}
      >
        {/* Header */}
        <div className="cv-modal-header">
          <div style={{ display: 'flex', alignItems: 'center', gap: '8px' }}>
            <UserPlus size={18} style={{ color: '#ffffff' }} />
            <div>
              <h3 style={{ fontSize: '14px', fontWeight: 600, color: '#ffffff', margin: 0 }}>
                Add New Peer Identity
              </h3>
              <p style={{ fontSize: '11px', color: 'var(--cv-text-muted)', margin: 0 }}>
                Bind Contact via Ed25519 Public Key and Tor v3 Address
              </p>
            </div>
          </div>
          <button
            type="button"
            className="cv-btn cv-btn-ghost cv-btn-icon"
            onClick={() => setIsAddContactModalOpen(false)}
          >
            <X size={14} />
          </button>
        </div>

        {/* Body */}
        <form onSubmit={handleSave} className="cv-modal-body" style={{ gap: '14px' }}>
          <div>
            <label style={{ display: 'block', fontSize: '11px', fontWeight: 600, color: 'var(--cv-text-secondary)', marginBottom: '4px' }}>
              Contact Display Name (Local Alias)
            </label>
            <input
              type="text"
              className="cv-input"
              placeholder="e.g. Alice / Node-7"
              value={displayName}
              onChange={(e) => setDisplayName(e.target.value)}
              autoFocus
            />
          </div>

          <div>
            <label style={{ display: 'block', fontSize: '11px', fontWeight: 600, color: 'var(--cv-text-secondary)', marginBottom: '4px' }}>
              Ed25519 Signing Public Key (64-char Hex)
            </label>
            <input
              type="text"
              className="cv-input mono"
              placeholder="32 bytes hex public key"
              value={signingKey}
              onChange={(e) => setSigningKey(e.target.value)}
            />
          </div>

          <div>
            <label style={{ display: 'block', fontSize: '11px', fontWeight: 600, color: 'var(--cv-text-secondary)', marginBottom: '4px' }}>
              X25519 Key-Agreement Public Key (64-char Hex)
            </label>
            <input
              type="text"
              className="cv-input mono"
              placeholder="32 bytes hex curve25519 public key"
              value={encryptionKey}
              onChange={(e) => setEncryptionKey(e.target.value)}
            />
          </div>

          <div>
            <label style={{ display: 'block', fontSize: '11px', fontWeight: 600, color: 'var(--cv-text-secondary)', marginBottom: '4px' }}>
              Tor v3 Onion Address (*.onion)
            </label>
            <input
              type="text"
              className="cv-input mono"
              placeholder="56-character base32 v3 onion address"
              value={onionAddress}
              onChange={(e) => setOnionAddress(e.target.value)}
            />
          </div>

          <div>
            <label style={{ display: 'block', fontSize: '11px', fontWeight: 600, color: 'var(--cv-text-secondary)', marginBottom: '4px' }}>
              Initial Disappearing Messages Timer
            </label>
            <select
              className="cv-input"
              value={disappearingSecs === null ? 'null' : disappearingSecs}
              onChange={(e) => {
                const val = e.target.value;
                setDisappearingSecs(val === 'null' ? null : Number(val));
              }}
            >
              <option value="null">Off (Persistent Messages)</option>
              <option value="30">30 Seconds</option>
              <option value="300">5 Minutes</option>
              <option value="3600">1 Hour</option>
              <option value="86400">24 Hours</option>
            </select>
          </div>

          {error && (
            <div
              style={{
                padding: '8px 12px',
                background: 'var(--cv-crimson-bg)',
                border: '1px solid var(--cv-crimson-border)',
                borderRadius: 'var(--cv-radius-md)',
                color: 'var(--cv-crimson)',
                fontSize: '11px',
                display: 'flex',
                alignItems: 'center',
                gap: '6px',
              }}
            >
              <AlertCircle size={13} />
              <span>{error}</span>
            </div>
          )}

          <div style={{ display: 'flex', justifyContent: 'flex-start' }}>
            <button
              type="button"
              className="cv-btn cv-btn-ghost cv-btn-sm"
              onClick={handleFillSample}
            >
              <Sparkles size={12} />
              <span>Fill Sample Test Peer</span>
            </button>
          </div>
        </form>

        {/* Footer */}
        <div className="cv-modal-footer">
          <button
            type="button"
            className="cv-btn cv-btn-ghost"
            onClick={() => setIsAddContactModalOpen(false)}
          >
            Cancel
          </button>
          <button
            type="button"
            className="cv-btn cv-btn-primary"
            onClick={handleSave}
          >
            Add Peer to Database
          </button>
        </div>
      </div>
    </div>
  );
};

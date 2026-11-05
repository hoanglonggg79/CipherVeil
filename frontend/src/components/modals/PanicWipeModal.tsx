import React, { useState } from 'react';
import { X, Flame } from 'lucide-react';
import { useApp } from '../../context/AppContext';
import { MemoryZeroizeIcon } from '../icons/CustomIcons';

export const PanicWipeModal: React.FC = () => {
  const { isPanicModalOpen, setIsPanicModalOpen, panicWipe } = useApp();
  const [confirmed, setConfirmed] = useState<boolean>(false);
  const [isWiping, setIsWiping] = useState<boolean>(false);

  if (!isPanicModalOpen) return null;

  const handleExecuteWipe = () => {
    setIsWiping(true);
    setTimeout(() => {
      setIsWiping(false);
      panicWipe();
    }, 1000);
  };

  return (
    <div className="cv-modal-backdrop" onClick={() => setIsPanicModalOpen(false)}>
      <div
        className="cv-modal-window"
        style={{ maxWidth: '480px', border: '1px solid var(--cv-crimson-border)' }}
        onClick={(e) => e.stopPropagation()}
      >
        {/* Header */}
        <div
          className="cv-modal-header"
          style={{ background: 'var(--cv-crimson-bg)', borderBottom: '1px solid var(--cv-crimson-border)' }}
        >
          <div style={{ display: 'flex', alignItems: 'center', gap: '8px' }}>
            <Flame size={18} style={{ color: 'var(--cv-crimson)' }} />
            <div>
              <h3 style={{ fontSize: '14px', fontWeight: 700, color: '#ffffff', margin: 0 }}>
                Emergency Panic Purge
              </h3>
              <p style={{ fontSize: '11px', color: 'var(--cv-crimson)', margin: 0 }}>
                Volatile Memory Zeroization & Session Termination
              </p>
            </div>
          </div>
          <button
            type="button"
            className="cv-btn cv-btn-ghost cv-btn-icon"
            onClick={() => setIsPanicModalOpen(false)}
          >
            <X size={14} />
          </button>
        </div>

        {/* Body */}
        <div className="cv-modal-body" style={{ gap: '14px' }}>
          <div
            style={{
              padding: '12px',
              background: 'var(--cv-bg-surface-0)',
              border: '1px solid var(--cv-border-default)',
              borderRadius: 'var(--cv-radius-md)',
              display: 'flex',
              alignItems: 'flex-start',
              gap: '10px',
            }}
          >
            <MemoryZeroizeIcon size={22} style={{ color: 'var(--cv-crimson)', flexShrink: 0, marginTop: '2px' }} />
            <div style={{ fontSize: '12px', color: 'var(--cv-text-secondary)', lineHeight: 1.5 }}>
              Executing a panic purge immediately overwrites all in-memory cryptographic private keys,
              Diffie-Hellman ratchet chains, and active SQLite pages with random noise before releasing
              memory.
            </div>
          </div>

          <label
            style={{
              display: 'flex',
              alignItems: 'flex-start',
              gap: '10px',
              padding: '12px',
              background: 'var(--cv-bg-surface-2)',
              border: '1px solid var(--cv-border-subtle)',
              borderRadius: 'var(--cv-radius-md)',
              cursor: 'pointer',
              fontSize: '12px',
              color: '#ffffff',
            }}
          >
            <input
              type="checkbox"
              checked={confirmed}
              onChange={(e) => setConfirmed(e.target.checked)}
              style={{ marginTop: '2px' }}
            />
            <span>
              I understand that all decrypted in-memory session states will be instantly obliterated.
            </span>
          </label>
        </div>

        {/* Footer */}
        <div className="cv-modal-footer">
          <button
            type="button"
            className="cv-btn cv-btn-ghost"
            onClick={() => setIsPanicModalOpen(false)}
            disabled={isWiping}
          >
            Cancel
          </button>

          <button
            type="button"
            className="cv-btn cv-btn-danger"
            disabled={!confirmed || isWiping}
            onClick={handleExecuteWipe}
          >
            <Flame size={14} />
            <span>{isWiping ? 'Zeroizing Memory Pool...' : 'Confirm Emergency Purge'}</span>
          </button>
        </div>
      </div>
    </div>
  );
};

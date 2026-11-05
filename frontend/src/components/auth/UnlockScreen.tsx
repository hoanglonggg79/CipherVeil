import React, { useState } from 'react';
import {
  Unlock,
  Eye,
  EyeOff,
  Flame,
  Lock,
  AlertTriangle,
  RotateCcw,
} from 'lucide-react';
import { useApp } from '../../context/AppContext';
import { CipherVeilBrand, StealthShieldIcon } from '../icons/CustomIcons';

export const UnlockScreen: React.FC = () => {
  const { unlockApp, setIsPanicModalOpen, setAppFlowState } = useApp();

  const [password, setPassword] = useState<string>('');
  const [showPassword, setShowPassword] = useState<boolean>(false);
  const [error, setError] = useState<string>('');
  const [isUnlocking, setIsUnlocking] = useState<boolean>(false);

  const handleUnlock = (e: React.FormEvent) => {
    e.preventDefault();
    setError('');

    if (!password) {
      setError('Please enter your master password.');
      return;
    }

    setIsUnlocking(true);

    // Simulate Argon2id key derivation & authenticated snapshot decryption
    setTimeout(async () => {
      try {
        const success = await unlockApp(password);
        setIsUnlocking(false);

        if (!success) {
          setError('Authentication failed: Invalid master password or corrupted snapshot.');
        }
      } catch {
        setIsUnlocking(false);
        setError('Authentication failed: An error occurred during credential verification.');
      }
    }, 600);
  };

  return (
    <div
      style={{
        flex: 1,
        display: 'flex',
        alignItems: 'center',
        justifyContent: 'center',
        padding: '20px',
        background: 'radial-gradient(circle at 50% 30%, #0d0d0d 0%, #000000 85%)',
      }}
    >
      <div
        style={{
          width: '100%',
          maxWidth: '440px',
          background: 'var(--cv-bg-surface-1)',
          border: '1px solid var(--cv-border-default)',
          borderRadius: 'var(--cv-radius-lg)',
          boxShadow: '0 24px 60px rgba(0, 0, 0, 0.95)',
          overflow: 'hidden',
          display: 'flex',
          flexDirection: 'column',
        }}
      >
        {/* Header */}
        <div
          style={{
            padding: '28px 24px 20px',
            textAlign: 'center',
            display: 'flex',
            flexDirection: 'column',
            alignItems: 'center',
            gap: '12px',
          }}
        >
          <div
            style={{
              width: '54px',
              height: '54px',
              borderRadius: '12px',
              background: 'var(--cv-bg-surface-2)',
              border: '1px solid var(--cv-border-default)',
              display: 'flex',
              alignItems: 'center',
              justifyContent: 'center',
            }}
          >
            <CipherVeilBrand size={32} style={{ color: '#ffffff' }} />
          </div>

          <div>
            <h1
              style={{
                fontSize: '18px',
                fontWeight: 700,
                letterSpacing: '0.04em',
                color: '#ffffff',
                margin: 0,
              }}
            >
              VAULT LOCKED
            </h1>
            <p
              style={{
                fontSize: '12px',
                color: 'var(--cv-text-muted)',
                marginTop: '4px',
              }}
            >
              Enter master password to decrypt in-memory database
            </p>
          </div>
        </div>

        {/* Form Body */}
        <form onSubmit={handleUnlock} style={{ padding: '0 24px 24px', display: 'flex', flexDirection: 'column', gap: '16px' }}>
          <div>
            <div style={{ position: 'relative' }}>
              <input
                type={showPassword ? 'text' : 'password'}
                className="cv-input"
                placeholder="Master Password"
                value={password}
                onChange={(e) => setPassword(e.target.value)}
                autoFocus
                style={{ paddingRight: '40px' }}
              />
              <button
                type="button"
                className="cv-btn cv-btn-ghost cv-btn-icon"
                onClick={() => setShowPassword(!showPassword)}
                style={{
                  position: 'absolute',
                  right: '6px',
                  top: '50%',
                  transform: 'translateY(-50%)',
                }}
              >
                {showPassword ? <EyeOff size={14} /> : <Eye size={14} />}
              </button>
            </div>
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
              <AlertTriangle size={13} />
              <span>{error}</span>
            </div>
          )}

          <button
            type="submit"
            className="cv-btn cv-btn-primary"
            disabled={isUnlocking}
            style={{ width: '100%', padding: '9px', fontSize: '13px' }}
          >
            {isUnlocking ? (
              <span>Deriving Storage Key (Argon2id)...</span>
            ) : (
              <>
                <Unlock size={14} />
                <span>Unlock Vault</span>
              </>
            )}
          </button>

          {/* Hardening Status Pills */}
          <div
            style={{
              padding: '12px',
              background: 'var(--cv-bg-surface-2)',
              border: '1px solid var(--cv-border-subtle)',
              borderRadius: 'var(--cv-radius-md)',
              display: 'flex',
              flexDirection: 'column',
              gap: '6px',
            }}
          >
            <div
              style={{
                display: 'flex',
                alignItems: 'center',
                justifyContent: 'space-between',
                fontSize: '11px',
                color: 'var(--cv-text-muted)',
              }}
            >
              <span style={{ display: 'flex', alignItems: 'center', gap: '5px' }}>
                <StealthShieldIcon size={12} />
                <span>Anti-Debugging Protection</span>
              </span>
              <span style={{ color: 'var(--cv-emerald)' }}>Active</span>
            </div>
            <div
              style={{
                display: 'flex',
                alignItems: 'center',
                justifyContent: 'space-between',
                fontSize: '11px',
                color: 'var(--cv-text-muted)',
              }}
            >
              <span style={{ display: 'flex', alignItems: 'center', gap: '5px' }}>
                <Lock size={12} />
                <span>Argon2id At-Rest Encryption</span>
              </span>
              <span style={{ color: 'var(--cv-emerald)' }}>Enforced</span>
            </div>
          </div>

          {/* Footer Emergency Links */}
          <div
            style={{
              display: 'flex',
              alignItems: 'center',
              justifyContent: 'space-between',
              paddingTop: '6px',
              borderTop: '1px solid var(--cv-border-subtle)',
            }}
          >
            <button
              type="button"
              className="cv-btn cv-btn-ghost cv-btn-sm"
              onClick={() => setAppFlowState('first_run')}
              style={{ fontSize: '11px' }}
            >
              <RotateCcw size={12} />
              <span>Restore from Mnemonic</span>
            </button>

            <button
              type="button"
              className="cv-btn cv-btn-danger cv-btn-sm"
              onClick={() => setIsPanicModalOpen(true)}
              style={{ fontSize: '11px' }}
            >
              <Flame size={12} />
              <span>Panic Purge</span>
            </button>
          </div>
        </form>
      </div>
    </div>
  );
};

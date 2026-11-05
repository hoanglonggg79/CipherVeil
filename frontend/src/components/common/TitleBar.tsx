import React from 'react';
import {
  Minus,
  Square,
  X,
  Lock,
  EyeOff,
  Eye,
  Flame,
  ShieldCheck,
} from 'lucide-react';
import { useApp } from '../../context/AppContext';
import { CipherVeilBrand, TorOnionIcon } from '../icons/CustomIcons';

export const TitleBar: React.FC = () => {
  const {
    appFlowState,
    lockApp,
    setIsPanicModalOpen,
    torStatus,
    antiForensics,
    toggleScreenCapture,
    setActiveNavTab,
  } = useApp();

  return (
    <header className="cv-titlebar">
      {/* Brand & Identity */}
      <div className="cv-titlebar-no-drag" style={{ display: 'flex', alignItems: 'center', gap: '8px' }}>
        <CipherVeilBrand size={20} style={{ color: '#ffffff' }} />
        <span style={{ fontWeight: 700, letterSpacing: '0.08em', fontSize: '11px', color: '#ffffff' }}>
          CIPHERVEIL
        </span>
        <span
          className="mono"
          style={{
            fontSize: '10px',
            color: 'var(--cv-text-muted)',
            padding: '1px 5px',
            background: 'var(--cv-bg-surface-2)',
            borderRadius: '3px',
            border: '1px solid var(--cv-border-subtle)',
          }}
        >
          v0.1.0-sec
        </span>
      </div>

      {/* Middle Status Indicators (Only when unlocked) */}
      {appFlowState === 'unlocked' && (
        <div
          className="cv-titlebar-no-drag"
          style={{ display: 'flex', alignItems: 'center', gap: '8px' }}
        >
          {/* Tor Arti Status */}
          <button
            type="button"
            className="cv-pill cv-pill-purple cv-titlebar-no-drag"
            onClick={() => setActiveNavTab('tor')}
            title="Embedded Arti Tor status - Click to view circuits"
            style={{ cursor: 'pointer', border: '1px solid var(--cv-purple-border)' }}
          >
            <span
              style={{
                width: '6px',
                height: '6px',
                borderRadius: '50%',
                background: 'var(--cv-purple)',
                display: 'inline-block',
              }}
              className="cv-pulse"
            />
            <TorOnionIcon size={12} />
            <span style={{ fontWeight: 600 }}>Tor Arti: 100%</span>
            <span className="mono" style={{ opacity: 0.8 }}>({torStatus.activeIntroductionPoints}/3 IP)</span>
          </button>

          {/* Anti-Forensics / Hardening Status */}
          <button
            type="button"
            className="cv-pill cv-pill-emerald cv-titlebar-no-drag"
            onClick={() => setActiveNavTab('security')}
            title="System Hardening: RAM Zeroize, VirtualLock & Anti-Debug active"
            style={{ cursor: 'pointer', border: '1px solid var(--cv-emerald-border)' }}
          >
            <ShieldCheck size={12} />
            <span>Anti-Forensics: Guard Active</span>
          </button>

          {/* Screen Capture Defense Toggle */}
          <button
            type="button"
            className={`cv-btn cv-btn-ghost cv-btn-sm cv-titlebar-no-drag ${
              antiForensics.screenCaptureExclusionActive ? 'cv-pill-cyan' : ''
            }`}
            onClick={toggleScreenCapture}
            title={
              antiForensics.screenCaptureExclusionActive
                ? 'Screenshot Defense Active (WDA_EXCLUDEFROMCAPTURE)'
                : 'Screenshot Defense Disabled'
            }
            style={{ height: '24px', padding: '0 8px', fontSize: '11px' }}
          >
            {antiForensics.screenCaptureExclusionActive ? (
              <>
                <EyeOff size={12} style={{ color: 'var(--cv-cyan)' }} />
                <span style={{ color: 'var(--cv-cyan)' }}>Capture Shielded</span>
              </>
            ) : (
              <>
                <Eye size={12} />
                <span>Capture Unshielded</span>
              </>
            )}
          </button>

          {/* Clipboard Auto-Clear Countdown */}
          {antiForensics.clipboardSecondsRemaining !== null && (
            <span
              className="cv-pill cv-pill-amber mono"
              title="Clipboard will be automatically cleared"
              style={{ fontSize: '10px' }}
            >
              Clip wipe: {antiForensics.clipboardSecondsRemaining}s
            </span>
          )}
        </div>
      )}

      {/* Right Controls */}
      <div className="cv-titlebar-no-drag" style={{ display: 'flex', alignItems: 'center', gap: '6px' }}>
        {appFlowState === 'unlocked' && (
          <>
            {/* Lock Session */}
            <button
              type="button"
              className="cv-btn cv-btn-ghost cv-btn-icon cv-titlebar-no-drag"
              onClick={lockApp}
              title="Lock database into encrypted state"
              style={{ width: '26px', height: '26px' }}
            >
              <Lock size={13} />
            </button>

            {/* Panic Wipe Button */}
            <button
              type="button"
              className="cv-btn cv-btn-danger cv-btn-sm cv-titlebar-no-drag"
              onClick={() => setIsPanicModalOpen(true)}
              title="Emergency Panic Wipe: Shred memory and wipe active state"
              style={{ height: '24px', padding: '0 8px', gap: '4px' }}
            >
              <Flame size={12} />
              <span>Panic Purge</span>
            </button>
          </>
        )}

        {/* Window Chrome Controls */}
        <div style={{ display: 'flex', alignItems: 'center', marginLeft: '6px' }}>
          <button
            type="button"
            className="cv-btn cv-btn-ghost cv-btn-icon"
            style={{ width: '28px', height: '26px', borderRadius: '3px' }}
            title="Minimize"
          >
            <Minus size={13} />
          </button>
          <button
            type="button"
            className="cv-btn cv-btn-ghost cv-btn-icon"
            style={{ width: '28px', height: '26px', borderRadius: '3px' }}
            title="Maximize"
          >
            <Square size={11} />
          </button>
          <button
            type="button"
            className="cv-btn cv-btn-ghost cv-btn-icon"
            style={{ width: '28px', height: '26px', borderRadius: '3px' }}
            title="Close"
            onClick={() => {
              if (appFlowState === 'unlocked') {
                lockApp();
              }
            }}
          >
            <X size={13} />
          </button>
        </div>
      </div>
    </header>
  );
};


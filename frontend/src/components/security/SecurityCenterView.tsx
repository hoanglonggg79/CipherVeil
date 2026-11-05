import React from 'react';
import {
  EyeOff,
  Eye,
  Cpu,
  Flame,
} from 'lucide-react';
import { useApp } from '../../context/AppContext';
import {
  StealthShieldIcon,
  MemoryZeroizeIcon,
} from '../icons/CustomIcons';

export const SecurityCenterView: React.FC = () => {
  const {
    antiForensics,
    toggleScreenCapture,
    setIsPanicModalOpen,
  } = useApp();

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
      <div style={{ display: 'flex', alignItems: 'center', justifyContent: 'space-between' }}>
        <div>
          <h2 style={{ fontSize: '18px', fontWeight: 700, color: '#ffffff', margin: 0 }}>
            Security Hardening & Anti-Forensics Center
          </h2>
          <p style={{ fontSize: '12px', color: 'var(--cv-text-muted)', marginTop: '4px' }}>
            Windows-specific countermeasures protecting ephemeral memory and preventing digital forensics.
          </p>
        </div>

        <button
          type="button"
          className="cv-btn cv-btn-danger"
          onClick={() => setIsPanicModalOpen(true)}
        >
          <Flame size={14} />
          <span>Execute Panic Wipe</span>
        </button>
      </div>

      {/* 4 Pillars Status Cards */}
      <div style={{ display: 'grid', gridTemplateColumns: 'repeat(4, 1fr)', gap: '12px' }}>
        <div
          style={{
            padding: '16px',
            background: 'var(--cv-bg-surface-1)',
            border: '1px solid var(--cv-border-default)',
            borderRadius: 'var(--cv-radius-md)',
            display: 'flex',
            flexDirection: 'column',
            gap: '8px',
          }}
        >
          <div style={{ display: 'flex', alignItems: 'center', gap: '8px' }}>
            <MemoryZeroizeIcon size={18} style={{ color: 'var(--cv-amber)' }} />
            <span style={{ fontSize: '12px', fontWeight: 600, color: '#ffffff' }}>
              Volatile RAM Zeroization
            </span>
          </div>
          <span style={{ fontSize: '14px', fontWeight: 700, color: 'var(--cv-emerald)' }}>
            Active (zeroize crate)
          </span>
          <span style={{ fontSize: '11px', color: 'var(--cv-text-muted)' }}>
            Keys wiped on drop
          </span>
        </div>

        <div
          style={{
            padding: '16px',
            background: 'var(--cv-bg-surface-1)',
            border: '1px solid var(--cv-border-default)',
            borderRadius: 'var(--cv-radius-md)',
            display: 'flex',
            flexDirection: 'column',
            gap: '8px',
          }}
        >
          <div style={{ display: 'flex', alignItems: 'center', gap: '8px' }}>
            <Cpu size={18} style={{ color: 'var(--cv-cyan)' }} />
            <span style={{ fontSize: '12px', fontWeight: 600, color: '#ffffff' }}>
              Pagefile VirtualLock
            </span>
          </div>
          <span style={{ fontSize: '14px', fontWeight: 700, color: 'var(--cv-emerald)' }}>
            Locked Memory
          </span>
          <span style={{ fontSize: '11px', color: 'var(--cv-text-muted)' }}>
            No swap to pagefile.sys
          </span>
        </div>

        <div
          style={{
            padding: '16px',
            background: 'var(--cv-bg-surface-1)',
            border: '1px solid var(--cv-border-default)',
            borderRadius: 'var(--cv-radius-md)',
            display: 'flex',
            flexDirection: 'column',
            gap: '8px',
          }}
        >
          <div style={{ display: 'flex', alignItems: 'center', gap: '8px' }}>
            <StealthShieldIcon size={18} style={{ color: 'var(--cv-purple)' }} />
            <span style={{ fontSize: '12px', fontWeight: 600, color: '#ffffff' }}>
              Anti-Debugging Guard
            </span>
          </div>
          <span style={{ fontSize: '14px', fontWeight: 700, color: 'var(--cv-emerald)' }}>
            PE Hook Monitored
          </span>
          <span style={{ fontSize: '11px', color: 'var(--cv-text-muted)' }}>
            IsDebuggerPresent active
          </span>
        </div>

        <div
          style={{
            padding: '16px',
            background: 'var(--cv-bg-surface-1)',
            border: '1px solid var(--cv-border-default)',
            borderRadius: 'var(--cv-radius-md)',
            display: 'flex',
            flexDirection: 'column',
            gap: '8px',
          }}
        >
          <div style={{ display: 'flex', alignItems: 'center', gap: '8px' }}>
            <EyeOff size={18} style={{ color: 'var(--cv-emerald)' }} />
            <span style={{ fontSize: '12px', fontWeight: 600, color: '#ffffff' }}>
              Screen Shield
            </span>
          </div>
          <span
            style={{
              fontSize: '14px',
              fontWeight: 700,
              color: antiForensics.screenCaptureExclusionActive ? 'var(--cv-emerald)' : 'var(--cv-text-muted)',
            }}
          >
            {antiForensics.screenCaptureExclusionActive ? 'Capture Excluded' : 'Shield Disabled'}
          </span>
          <span style={{ fontSize: '11px', color: 'var(--cv-text-muted)' }}>
            WDA_EXCLUDEFROMCAPTURE
          </span>
        </div>
      </div>

      {/* Screen Capture Defense Control Panel */}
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
        <div style={{ display: 'flex', alignItems: 'center', justifyContent: 'space-between' }}>
          <div>
            <h3 style={{ fontSize: '14px', fontWeight: 600, color: '#ffffff', margin: 0 }}>
              Windows Screen Capture Defense (WDA_EXCLUDEFROMCAPTURE)
            </h3>
            <p style={{ fontSize: '12px', color: 'var(--cv-text-muted)', marginTop: '4px' }}>
              Instructs the Windows Desktop Window Manager (DWM) to render black frames to any screen
              recording, snipping tool, or screen sharing application.
            </p>
          </div>

          <button
            type="button"
            className={
              antiForensics.screenCaptureExclusionActive
                ? 'cv-btn cv-btn-primary'
                : 'cv-btn cv-btn-ghost'
            }
            onClick={toggleScreenCapture}
          >
            {antiForensics.screenCaptureExclusionActive ? (
              <>
                <EyeOff size={14} />
                <span>Screen Capture Excluded</span>
              </>
            ) : (
              <>
                <Eye size={14} />
                <span>Enable Screen Shield</span>
              </>
            )}
          </button>
        </div>

        <div
          style={{
            padding: '12px',
            background: 'var(--cv-bg-surface-2)',
            border: '1px solid var(--cv-border-subtle)',
            borderRadius: 'var(--cv-radius-sm)',
            fontSize: '11px',
            color: 'var(--cv-text-secondary)',
            lineHeight: 1.5,
          }}
        >
          <strong style={{ color: '#ffffff' }}>Technical Implementation:</strong> Calls Win32 API{' '}
          <code className="mono">SetWindowDisplayAffinity(hwnd, WDA_EXCLUDEFROMCAPTURE)</code>.
          Prevents surveillance utilities from harvesting chat plaintext through background desktop capture.
        </div>
      </div>

      {/* Clipboard Guardian & Data Leak Prevention */}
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
        <h3 style={{ fontSize: '14px', fontWeight: 600, color: '#ffffff', margin: 0 }}>
          Data Leak Prevention & Anti-Analysis Checklist
        </h3>

        <div style={{ display: 'flex', flexDirection: 'column', gap: '8px' }}>
          <div
            style={{
              padding: '12px 14px',
              background: 'var(--cv-bg-surface-2)',
              borderRadius: 'var(--cv-radius-sm)',
              display: 'flex',
              alignItems: 'center',
              justifyContent: 'space-between',
            }}
          >
            <div>
              <div style={{ fontWeight: 600, color: '#ffffff', fontSize: '12px' }}>
                Clipboard Auto-Clear Timer
              </div>
              <div style={{ fontSize: '11px', color: 'var(--cv-text-muted)' }}>
                Automatically zeroizes the Windows clipboard 30 seconds after copying any key or phrase.
              </div>
            </div>
            <span className="cv-pill cv-pill-amber mono">30 Seconds</span>
          </div>

          <div
            style={{
              padding: '12px 14px',
              background: 'var(--cv-bg-surface-2)',
              borderRadius: 'var(--cv-radius-sm)',
              display: 'flex',
              alignItems: 'center',
              justifyContent: 'space-between',
            }}
          >
            <div>
              <div style={{ fontWeight: 600, color: '#ffffff', fontSize: '12px' }}>
                Crash Dump Suppression
              </div>
              <div style={{ fontSize: '11px', color: 'var(--cv-text-muted)' }}>
                Prevents Windows Error Reporting from writing minidump files containing sensitive keys to disk.
              </div>
            </div>
            <span className="cv-pill cv-pill-emerald">Enforced</span>
          </div>

          <div
            style={{
              padding: '12px 14px',
              background: 'var(--cv-bg-surface-2)',
              borderRadius: 'var(--cv-radius-sm)',
              display: 'flex',
              alignItems: 'center',
              justifyContent: 'space-between',
            }}
          >
            <div>
              <div style={{ fontWeight: 600, color: '#ffffff', fontSize: '12px' }}>
                PE Debug Symbols Stripping
              </div>
              <div style={{ fontSize: '11px', color: 'var(--cv-text-muted)' }}>
                Compiled with Cargo <code className="mono">strip = true</code> to deter reverse engineering.
              </div>
            </div>
            <span className="cv-pill cv-pill-emerald">Verified</span>
          </div>
        </div>
      </div>
    </div>
  );
};

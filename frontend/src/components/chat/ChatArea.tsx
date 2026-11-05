import React, { useState, useRef, useEffect } from 'react';
import {
  Send,
  ShieldCheck,
  ShieldAlert,
  Key,
  Check,
  CheckCheck,
  ChevronDown,
} from 'lucide-react';
import { useApp } from '../../context/AppContext';
import {
  IdenticonSvg,
  DoubleRatchetIcon,
  BurnClockIcon,
  TorOnionIcon,
} from '../icons/CustomIcons';

export const ChatArea: React.FC = () => {
  const {
    contacts,
    activeContactId,
    messages,
    sendMessage,
    setDisappearingTimer,
    setSelectedEnvelopeForInspect,
    setSafetyNumberModalContact,
  } = useApp();

  const [inputText, setInputText] = useState<string>('');
  const [isTimerDropdownOpen, setIsTimerDropdownOpen] = useState<boolean>(false);
  const messagesEndRef = useRef<HTMLDivElement>(null);

  const contact = contacts.find((c) => c.id === activeContactId);
  const currentMessages = activeContactId ? messages[activeContactId] || [] : [];

  // Scroll to bottom on new messages
  useEffect(() => {
    messagesEndRef.current?.scrollIntoView({ behavior: 'smooth' });
  }, [currentMessages.length]);

  if (!contact) {
    return (
      <div
        style={{
          flex: 1,
          display: 'flex',
          flexDirection: 'column',
          alignItems: 'center',
          justifyContent: 'center',
          background: 'var(--cv-bg-canvas)',
          color: 'var(--cv-text-muted)',
          gap: '12px',
        }}
      >
        <DoubleRatchetIcon size={36} style={{ color: 'var(--cv-border-default)' }} />
        <span style={{ fontSize: '13px' }}>Select a conversation to start encrypted messaging.</span>
      </div>
    );
  }

  const handleSendMessage = (e: React.FormEvent) => {
    e.preventDefault();
    if (!inputText.trim()) return;
    sendMessage(inputText);
    setInputText('');
  };

  const handleKeyDown = (e: React.KeyboardEvent<HTMLTextAreaElement>) => {
    if (e.key === 'Enter' && !e.shiftKey) {
      e.preventDefault();
      handleSendMessage(e);
    }
  };

  const timerOptions: { label: string; seconds: number | null }[] = [
    { label: 'Off (Persistent)', seconds: null },
    { label: '30 Seconds', seconds: 30 },
    { label: '5 Minutes', seconds: 300 },
    { label: '1 Hour', seconds: 3600 },
    { label: '24 Hours', seconds: 86400 },
    { label: '7 Days', seconds: 604800 },
  ];

  const currentTimerLabel =
    timerOptions.find((t) => t.seconds === contact.disappearingAfterSeconds)?.label || 'Off';

  return (
    <main
      style={{
        flex: 1,
        display: 'flex',
        flexDirection: 'column',
        height: '100%',
        background: 'var(--cv-bg-canvas)',
        minWidth: 0,
      }}
    >
      {/* Chat Top Header */}
      <header
        style={{
          height: '52px',
          padding: '0 16px',
          background: 'var(--cv-bg-surface-0)',
          borderBottom: '1px solid var(--cv-border-subtle)',
          display: 'flex',
          alignItems: 'center',
          justifyContent: 'space-between',
          flexShrink: 0,
        }}
      >
        {/* Contact Info */}
        <div style={{ display: 'flex', alignItems: 'center', gap: '10px', minWidth: 0 }}>
          <IdenticonSvg seed={contact.signingPublicKeyHex} size={32} />
          <div style={{ minWidth: 0 }}>
            <div style={{ display: 'flex', alignItems: 'center', gap: '6px' }}>
              <span
                style={{
                  fontWeight: 600,
                  fontSize: '13px',
                  color: '#ffffff',
                  whiteSpace: 'nowrap',
                  overflow: 'hidden',
                  textOverflow: 'ellipsis',
                }}
              >
                {contact.displayName}
              </span>
              <span className="cv-pill cv-pill-cyan mono" style={{ fontSize: '10px', padding: '1px 5px' }}>
                Double Ratchet Active
              </span>
            </div>

            <div
              className="mono"
              style={{
                fontSize: '10px',
                color: 'var(--cv-text-muted)',
                whiteSpace: 'nowrap',
                overflow: 'hidden',
                textOverflow: 'ellipsis',
                maxWidth: '380px',
              }}
            >
              {contact.onionAddress}
            </div>
          </div>
        </div>

        {/* Header Action Tools */}
        <div style={{ display: 'flex', alignItems: 'center', gap: '8px' }}>
          {/* Disappearing Timer Selector */}
          <div style={{ position: 'relative' }}>
            <button
              type="button"
              className={`cv-btn cv-btn-sm ${
                contact.disappearingAfterSeconds !== null ? 'cv-pill-amber' : 'cv-btn-ghost'
              }`}
              onClick={() => setIsTimerDropdownOpen(!isTimerDropdownOpen)}
              title="Disappearing message timer"
              style={{ gap: '5px' }}
            >
              <BurnClockIcon size={13} />
              <span>{currentTimerLabel}</span>
              <ChevronDown size={12} />
            </button>

            {isTimerDropdownOpen && (
              <div
                style={{
                  position: 'absolute',
                  right: 0,
                  top: '100%',
                  marginTop: '4px',
                  width: '160px',
                  background: 'var(--cv-bg-surface-1)',
                  border: '1px solid var(--cv-border-default)',
                  borderRadius: 'var(--cv-radius-md)',
                  boxShadow: '0 8px 24px rgba(0,0,0,0.85)',
                  zIndex: 200,
                  padding: '4px',
                  display: 'flex',
                  flexDirection: 'column',
                  gap: '2px',
                }}
              >
                {timerOptions.map((opt) => (
                  <button
                    key={String(opt.seconds)}
                    type="button"
                    className="cv-btn cv-btn-ghost cv-btn-sm"
                    onClick={() => {
                      setDisappearingTimer(contact.id, opt.seconds);
                      setIsTimerDropdownOpen(false);
                    }}
                    style={{
                      justifyContent: 'space-between',
                      fontSize: '11px',
                      fontWeight: contact.disappearingAfterSeconds === opt.seconds ? 600 : 400,
                    }}
                  >
                    <span>{opt.label}</span>
                    {contact.disappearingAfterSeconds === opt.seconds && (
                      <Check size={12} style={{ color: 'var(--cv-emerald)' }} />
                    )}
                  </button>
                ))}
              </div>
            )}
          </div>

          {/* Safety Numbers Verification Button */}
          <button
            type="button"
            className={`cv-btn cv-btn-sm ${
              contact.safetyNumberVerified ? 'cv-pill-emerald' : 'cv-btn-ghost'
            }`}
            onClick={() => setSafetyNumberModalContact(contact)}
            title="Inspect safety numbers for MitM verification"
          >
            {contact.safetyNumberVerified ? (
              <>
                <ShieldCheck size={13} style={{ color: 'var(--cv-emerald)' }} />
                <span>Verified</span>
              </>
            ) : (
              <>
                <ShieldAlert size={13} />
                <span>Verify Keys</span>
              </>
            )}
          </button>
        </div>
      </header>

      {/* Disappearing Messages Active Banner */}
      {contact.disappearingAfterSeconds !== null && (
        <div
          style={{
            padding: '6px 16px',
            background: 'var(--cv-amber-bg)',
            borderBottom: '1px solid var(--cv-amber-border)',
            display: 'flex',
            alignItems: 'center',
            justifyContent: 'center',
            gap: '8px',
            fontSize: '11px',
            color: 'var(--cv-amber)',
          }}
        >
          <BurnClockIcon size={13} />
          <span>
            Disappearing messages enabled: Sent and received messages are cryptographically overwritten and
            purged {contact.disappearingAfterSeconds >= 3600
              ? `after ${contact.disappearingAfterSeconds / 3600} hour(s)`
              : `after ${contact.disappearingAfterSeconds / 60} minute(s)`}
          </span>
        </div>
      )}

      {/* Message Stream Area */}
      <div
        style={{
          flex: 1,
          overflowY: 'auto',
          padding: '16px 20px',
          display: 'flex',
          flexDirection: 'column',
          gap: '12px',
        }}
      >
        {currentMessages.length === 0 ? (
          <div
            style={{
              margin: 'auto',
              textAlign: 'center',
              color: 'var(--cv-text-muted)',
              fontSize: '12px',
              display: 'flex',
              flexDirection: 'column',
              gap: '6px',
            }}
          >
            <TorOnionIcon size={28} style={{ margin: '0 auto', color: 'var(--cv-border-default)' }} />
            <span>Encrypted Tor session established with {contact.displayName}.</span>
            <span style={{ fontSize: '11px' }}>All communication is end-to-end encrypted in memory.</span>
          </div>
        ) : (
          currentMessages.map((msg) => {
            const isOut = msg.isOutgoing;

            return (
              <div
                key={msg.id}
                style={{
                  display: 'flex',
                  flexDirection: 'column',
                  alignItems: isOut ? 'flex-end' : 'flex-start',
                  gap: '4px',
                }}
              >
                {/* Bubble Container */}
                <div
                  style={{
                    maxWidth: '75%',
                    padding: '10px 14px',
                    borderRadius: isOut ? '12px 12px 2px 12px' : '12px 12px 12px 2px',
                    background: isOut ? '#1a1a1a' : '#0d0d0d',
                    border: isOut ? '1px solid #333333' : '1px solid #1f1f1f',
                    color: '#ffffff',
                    fontSize: '13px',
                    lineHeight: 1.5,
                    boxShadow: '0 2px 8px rgba(0,0,0,0.4)',
                    position: 'relative',
                  }}
                >
                  <p className="selectable" style={{ margin: 0, wordBreak: 'break-word' }}>
                    {msg.plaintext}
                  </p>

                  {/* Metadata Row */}
                  <div
                    style={{
                      display: 'flex',
                      alignItems: 'center',
                      justifyContent: 'flex-end',
                      gap: '8px',
                      marginTop: '6px',
                      fontSize: '10px',
                      color: 'var(--cv-text-muted)',
                    }}
                  >
                    {/* Ephemeral Countdown Timer */}
                    {msg.isEphemeral && msg.remainingSeconds !== null && (
                      <span
                        className="mono cv-pill cv-pill-amber"
                        style={{ padding: '0 5px', fontSize: '9px', gap: '3px' }}
                        title="Time until cryptographic RAM purge"
                      >
                        <BurnClockIcon size={9} />
                        <span>{msg.remainingSeconds}s</span>
                      </span>
                    )}

                    {/* Timestamp */}
                    <span className="mono">{msg.sentAt}</span>

                    {/* Delivery Status */}
                    {isOut && (
                      <span>
                        {msg.status === 'read' ? (
                          <CheckCheck size={12} style={{ color: 'var(--cv-cyan)' }} />
                        ) : (
                          <Check size={12} />
                        )}
                      </span>
                    )}

                    {/* Wire Envelope Inspector Trigger */}
                    <button
                      type="button"
                      className="cv-btn cv-btn-ghost cv-btn-icon"
                      onClick={() => setSelectedEnvelopeForInspect(msg.envelope)}
                      title="Inspect Double Ratchet envelope & nonce"
                      style={{ width: '16px', height: '16px', padding: 0 }}
                    >
                      <Key size={10} style={{ color: 'var(--cv-text-muted)' }} />
                    </button>
                  </div>
                </div>
              </div>
            );
          })
        )}
        <div ref={messagesEndRef} />
      </div>

      {/* Message Composer Area */}
      <footer
        style={{
          padding: '12px 16px',
          background: 'var(--cv-bg-surface-0)',
          borderTop: '1px solid var(--cv-border-subtle)',
          display: 'flex',
          flexDirection: 'column',
          gap: '8px',
        }}
      >
        <form onSubmit={handleSendMessage} style={{ display: 'flex', alignItems: 'flex-end', gap: '8px' }}>
          <textarea
            className="cv-input selectable"
            placeholder={`Message ${contact.displayName}... (Enter to send, Shift+Enter for newline)`}
            value={inputText}
            onChange={(e) => setInputText(e.target.value)}
            onKeyDown={handleKeyDown}
            rows={2}
            style={{
              resize: 'none',
              padding: '8px 12px',
              fontSize: '12px',
              minHeight: '44px',
              maxHeight: '120px',
              lineHeight: 1.4,
            }}
          />

          <button
            type="submit"
            className="cv-btn cv-btn-primary"
            disabled={!inputText.trim()}
            style={{ height: '44px', width: '48px', padding: 0 }}
            title="Send Encrypted Message"
          >
            <Send size={15} />
          </button>
        </form>

        {/* Security Guarantee Notice */}
        <div
          style={{
            display: 'flex',
            alignItems: 'center',
            justifyContent: 'space-between',
            fontSize: '10px',
            color: 'var(--cv-text-muted)',
          }}
        >
          <span style={{ display: 'flex', alignItems: 'center', gap: '4px' }}>
            <DoubleRatchetIcon size={11} style={{ color: 'var(--cv-cyan)' }} />
            <span>Post-Compromise Security (Break-in Recovery) Active</span>
          </span>
          <span style={{ display: 'flex', alignItems: 'center', gap: '4px' }}>
            <TorOnionIcon size={11} style={{ color: 'var(--cv-purple)' }} />
            <span>Zero Central Servers | In-Memory SQLite</span>
          </span>
        </div>
      </footer>
    </main>
  );
};

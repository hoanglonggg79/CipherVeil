import React, { useState } from 'react';
import {
  UserPlus,
  ShieldCheck,
  ShieldAlert,
  MessageSquare,
  Copy,
  Check,
  Search,
} from 'lucide-react';
import { useApp } from '../../context/AppContext';
import { IdenticonSvg, BurnClockIcon } from '../icons/CustomIcons';

export const ContactsView: React.FC = () => {
  const {
    contacts,
    setActiveContactId,
    setActiveNavTab,
    setIsAddContactModalOpen,
    setSafetyNumberModalContact,
    copyToClipboardSecure,
  } = useApp();

  const [searchQuery, setSearchQuery] = useState<string>('');
  const [copiedId, setCopiedId] = useState<string | null>(null);

  const filtered = contacts.filter((c) =>
    c.displayName.toLowerCase().includes(searchQuery.toLowerCase()) ||
    c.onionAddress.toLowerCase().includes(searchQuery.toLowerCase()) ||
    c.signingPublicKeyHex.toLowerCase().includes(searchQuery.toLowerCase())
  );

  const handleCopy = (id: string, text: string) => {
    copyToClipboardSecure(text);
    setCopiedId(id);
    setTimeout(() => setCopiedId(null), 2000);
  };

  const handleStartChat = (contactId: string) => {
    setActiveContactId(contactId);
    setActiveNavTab('chats');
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
        gap: '20px',
      }}
    >
      {/* Header */}
      <div style={{ display: 'flex', alignItems: 'center', justifyContent: 'space-between' }}>
        <div>
          <h2 style={{ fontSize: '18px', fontWeight: 700, color: '#ffffff', margin: 0 }}>
            Known Peer Identities
          </h2>
          <p style={{ fontSize: '12px', color: 'var(--cv-text-muted)', marginTop: '4px' }}>
            Local contact directory bound to Ed25519 public keys and v3 Tor Onion addresses.
          </p>
        </div>

        <button
          type="button"
          className="cv-btn cv-btn-primary"
          onClick={() => setIsAddContactModalOpen(true)}
        >
          <UserPlus size={14} />
          <span>Add Peer Identity</span>
        </button>
      </div>

      {/* Search Bar */}
      <div style={{ position: 'relative', maxWidth: '400px' }}>
        <input
          type="text"
          className="cv-input"
          placeholder="Filter by name, key, or onion address..."
          value={searchQuery}
          onChange={(e) => setSearchQuery(e.target.value)}
          style={{ paddingLeft: '32px' }}
        />
        <Search
          size={14}
          style={{
            position: 'absolute',
            left: '10px',
            top: '50%',
            transform: 'translateY(-50%)',
            color: 'var(--cv-text-muted)',
          }}
        />
      </div>

      {/* Contacts List Grid */}
      <div style={{ display: 'flex', flexDirection: 'column', gap: '10px' }}>
        {filtered.length === 0 ? (
          <div
            style={{
              padding: '40px',
              textAlign: 'center',
              color: 'var(--cv-text-muted)',
              fontSize: '13px',
            }}
          >
            No peer contacts found matching search criteria.
          </div>
        ) : (
          filtered.map((contact) => (
            <div
              key={contact.id}
              style={{
                padding: '16px 20px',
                background: 'var(--cv-bg-surface-1)',
                border: '1px solid var(--cv-border-default)',
                borderRadius: 'var(--cv-radius-md)',
                display: 'flex',
                alignItems: 'center',
                justifyContent: 'space-between',
                gap: '16px',
              }}
            >
              {/* Left Identity Column */}
              <div style={{ display: 'flex', alignItems: 'center', gap: '14px', minWidth: 0, flex: 1 }}>
                <IdenticonSvg seed={contact.signingPublicKeyHex} size={42} />

                <div style={{ minWidth: 0, flex: 1 }}>
                  <div style={{ display: 'flex', alignItems: 'center', gap: '8px', marginBottom: '4px' }}>
                    <span style={{ fontWeight: 600, fontSize: '13px', color: '#ffffff' }}>
                      {contact.displayName}
                    </span>

                    {contact.safetyNumberVerified ? (
                      <span className="cv-pill cv-pill-emerald" style={{ fontSize: '10px' }}>
                        <ShieldCheck size={11} />
                        <span>Safety Verified</span>
                      </span>
                    ) : (
                      <span className="cv-pill" style={{ fontSize: '10px' }}>
                        <ShieldAlert size={11} />
                        <span>Unverified</span>
                      </span>
                    )}

                    {contact.disappearingAfterSeconds !== null && (
                      <span className="cv-pill cv-pill-amber mono" style={{ fontSize: '10px' }}>
                        <BurnClockIcon size={10} />
                        <span>
                          {contact.disappearingAfterSeconds >= 3600
                            ? `${contact.disappearingAfterSeconds / 3600}h`
                            : `${contact.disappearingAfterSeconds / 60}m`}
                        </span>
                      </span>
                    )}
                  </div>

                  {/* Onion Address */}
                  <div
                    className="mono selectable"
                    style={{
                      fontSize: '11px',
                      color: 'var(--cv-purple)',
                      whiteSpace: 'nowrap',
                      overflow: 'hidden',
                      textOverflow: 'ellipsis',
                    }}
                  >
                    {contact.onionAddress}
                  </div>

                  {/* Public Key Fingerprint */}
                  <div
                    className="mono selectable"
                    style={{
                      fontSize: '10px',
                      color: 'var(--cv-text-muted)',
                      whiteSpace: 'nowrap',
                      overflow: 'hidden',
                      textOverflow: 'ellipsis',
                      marginTop: '2px',
                    }}
                  >
                    Ed25519: {contact.signingPublicKeyHex}
                  </div>
                </div>
              </div>

              {/* Right Action Buttons */}
              <div style={{ display: 'flex', alignItems: 'center', gap: '8px', flexShrink: 0 }}>
                <button
                  type="button"
                  className="cv-btn cv-btn-ghost cv-btn-sm"
                  onClick={() => handleCopy(contact.id, contact.onionAddress)}
                  title="Copy Onion Address"
                >
                  {copiedId === contact.id ? (
                    <Check size={12} style={{ color: 'var(--cv-emerald)' }} />
                  ) : (
                    <Copy size={12} />
                  )}
                  <span>{copiedId === contact.id ? 'Copied' : 'Copy Onion'}</span>
                </button>

                <button
                  type="button"
                  className="cv-btn cv-btn-ghost cv-btn-sm"
                  onClick={() => setSafetyNumberModalContact(contact)}
                >
                  <ShieldCheck size={12} />
                  <span>Safety Numbers</span>
                </button>

                <button
                  type="button"
                  className="cv-btn cv-btn-primary cv-btn-sm"
                  onClick={() => handleStartChat(contact.id)}
                >
                  <MessageSquare size={12} />
                  <span>Open Chat</span>
                </button>
              </div>
            </div>
          ))
        )}
      </div>
    </div>
  );
};

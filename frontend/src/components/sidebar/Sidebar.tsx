import React, { useState } from 'react';
import {
  MessageSquare,
  Users,
  Shield,
  Settings,
  Plus,
  Search,
  Check,
  ShieldCheck,
  Copy,
} from 'lucide-react';
import { useApp } from '../../context/AppContext';
import {
  TorOnionIcon,
  IdenticonSvg,
  BurnClockIcon,
} from '../icons/CustomIcons';
import type { MainNavTab } from '../../types';

export const Sidebar: React.FC = () => {
  const {
    activeNavTab,
    setActiveNavTab,
    contacts,
    activeContactId,
    setActiveContactId,
    messages,
    identity,
    setIsAddContactModalOpen,
    copyToClipboardSecure,
  } = useApp();

  const [searchQuery, setSearchQuery] = useState<string>('');
  const [copiedOnion, setCopiedOnion] = useState<boolean>(false);

  const filteredContacts = contacts.filter((c) =>
    c.displayName.toLowerCase().includes(searchQuery.toLowerCase()) ||
    c.onionAddress.toLowerCase().includes(searchQuery.toLowerCase())
  );

  const handleCopyMyOnion = () => {
    if (!identity) return;
    copyToClipboardSecure(identity.onionAddress);
    setCopiedOnion(true);
    setTimeout(() => setCopiedOnion(false), 2000);
  };

  const navItems: { id: MainNavTab; label: string; icon: React.ReactNode }[] = [
    { id: 'chats', label: 'Chats', icon: <MessageSquare size={14} /> },
    { id: 'contacts', label: 'Contacts', icon: <Users size={14} /> },
    { id: 'tor', label: 'Tor Arti', icon: <TorOnionIcon size={14} /> },
    { id: 'security', label: 'Security', icon: <Shield size={14} /> },
    { id: 'settings', label: 'Settings', icon: <Settings size={14} /> },
  ];

  return (
    <aside
      style={{
        width: 'var(--cv-sidebar-width)',
        background: 'var(--cv-bg-surface-1)',
        borderRight: '1px solid var(--cv-border-subtle)',
        display: 'flex',
        flexDirection: 'column',
        height: '100%',
        flexShrink: 0,
      }}
    >
      {/* Navigation Switcher Tabs */}
      <div
        style={{
          display: 'grid',
          gridTemplateColumns: 'repeat(5, 1fr)',
          borderBottom: '1px solid var(--cv-border-subtle)',
          background: 'var(--cv-bg-surface-0)',
          padding: '4px',
          gap: '2px',
        }}
      >
        {navItems.map((item) => {
          const isActive = activeNavTab === item.id;
          return (
            <button
              key={item.id}
              type="button"
              className="cv-btn cv-btn-ghost"
              onClick={() => setActiveNavTab(item.id)}
              title={item.label}
              style={{
                flexDirection: 'column',
                gap: '3px',
                padding: '6px 2px',
                fontSize: '10px',
                borderRadius: 'var(--cv-radius-sm)',
                background: isActive ? 'var(--cv-bg-surface-3)' : 'transparent',
                color: isActive ? 'var(--cv-text-primary)' : 'var(--cv-text-muted)',
                border: isActive ? '1px solid var(--cv-border-default)' : '1px solid transparent',
              }}
            >
              {item.icon}
              <span style={{ fontWeight: isActive ? 600 : 400 }}>{item.label}</span>
            </button>
          );
        })}
      </div>

      {/* Main Chats Sub-View */}
      {activeNavTab === 'chats' && (
        <div style={{ display: 'flex', flexDirection: 'column', flex: 1, minHeight: 0 }}>
          {/* Search & Add Peer Bar */}
          <div
            style={{
              padding: '12px',
              display: 'flex',
              alignItems: 'center',
              gap: '8px',
              borderBottom: '1px solid var(--cv-border-subtle)',
            }}
          >
            <div style={{ position: 'relative', flex: 1 }}>
              <input
                type="text"
                className="cv-input"
                placeholder="Search conversations..."
                value={searchQuery}
                onChange={(e) => setSearchQuery(e.target.value)}
                style={{ paddingLeft: '30px', height: '30px', fontSize: '12px' }}
              />
              <Search
                size={13}
                style={{
                  position: 'absolute',
                  left: '10px',
                  top: '50%',
                  transform: 'translateY(-50%)',
                  color: 'var(--cv-text-muted)',
                }}
              />
            </div>

            <button
              type="button"
              className="cv-btn cv-btn-icon"
              onClick={() => setIsAddContactModalOpen(true)}
              title="Add Peer / Onion Contact"
              style={{ width: '30px', height: '30px', flexShrink: 0 }}
            >
              <Plus size={14} />
            </button>
          </div>

          {/* Conversations List */}
          <div
            style={{
              flex: 1,
              overflowY: 'auto',
              padding: '6px',
              display: 'flex',
              flexDirection: 'column',
              gap: '3px',
            }}
          >
            {filteredContacts.length === 0 ? (
              <div
                style={{
                  padding: '30px 16px',
                  textAlign: 'center',
                  color: 'var(--cv-text-muted)',
                  fontSize: '12px',
                }}
              >
                No conversations found.
              </div>
            ) : (
              filteredContacts.map((contact) => {
                const isSelected = activeContactId === contact.id;
                const contactMsgs = messages[contact.id] || [];
                const lastMsg = contactMsgs[contactMsgs.length - 1];

                return (
                  <div
                    key={contact.id}
                    onClick={() => setActiveContactId(contact.id)}
                    style={{
                      padding: '10px',
                      borderRadius: 'var(--cv-radius-md)',
                      background: isSelected ? 'var(--cv-bg-surface-3)' : 'transparent',
                      border: isSelected ? '1px solid var(--cv-border-default)' : '1px solid transparent',
                      cursor: 'pointer',
                      display: 'flex',
                      alignItems: 'center',
                      gap: '10px',
                      transition: 'background 0.12s ease',
                    }}
                    onMouseEnter={(e) => {
                      if (!isSelected) e.currentTarget.style.background = 'var(--cv-bg-surface-2)';
                    }}
                    onMouseLeave={(e) => {
                      if (!isSelected) e.currentTarget.style.background = 'transparent';
                    }}
                  >
                    {/* Avatar with Tor Online Indicator */}
                    <div style={{ position: 'relative' }}>
                      <IdenticonSvg seed={contact.signingPublicKeyHex} size={36} />
                      {contact.isOnline && (
                        <span
                          style={{
                            position: 'absolute',
                            bottom: '-2px',
                            right: '-2px',
                            width: '8px',
                            height: '8px',
                            borderRadius: '50%',
                            background: 'var(--cv-emerald)',
                            border: '1.5px solid var(--cv-bg-surface-1)',
                          }}
                        />
                      )}
                    </div>

                    {/* Contact Details & Last Message */}
                    <div style={{ flex: 1, minWidth: 0 }}>
                      <div
                        style={{
                          display: 'flex',
                          alignItems: 'center',
                          justifyContent: 'space-between',
                          marginBottom: '2px',
                        }}
                      >
                        <span
                          style={{
                            fontWeight: 600,
                            fontSize: '12px',
                            color: isSelected ? '#ffffff' : 'var(--cv-text-primary)',
                            whiteSpace: 'nowrap',
                            overflow: 'hidden',
                            textOverflow: 'ellipsis',
                          }}
                        >
                          {contact.displayName}
                        </span>

                        <span
                          className="mono"
                          style={{ fontSize: '10px', color: 'var(--cv-text-muted)' }}
                        >
                          {lastMsg ? lastMsg.sentAt : contact.lastActive}
                        </span>
                      </div>

                      <div
                        style={{
                          display: 'flex',
                          alignItems: 'center',
                          justifyContent: 'space-between',
                          gap: '6px',
                        }}
                      >
                        <span
                          style={{
                            fontSize: '11px',
                            color: 'var(--cv-text-secondary)',
                            whiteSpace: 'nowrap',
                            overflow: 'hidden',
                            textOverflow: 'ellipsis',
                            maxWidth: '170px',
                          }}
                        >
                          {lastMsg ? lastMsg.plaintext : 'No messages yet'}
                        </span>

                        <div style={{ display: 'flex', alignItems: 'center', gap: '4px' }}>
                          {/* Ephemeral Timer Indicator */}
                          {contact.disappearingAfterSeconds !== null && (
                            <span
                              title={`Disappearing messages active: ${
                                contact.disappearingAfterSeconds >= 3600
                                  ? `${contact.disappearingAfterSeconds / 3600}h`
                                  : `${contact.disappearingAfterSeconds / 60}m`
                              }`}
                              style={{ color: 'var(--cv-amber)', display: 'inline-flex' }}
                            >
                              <BurnClockIcon size={12} />
                            </span>
                          )}

                          {/* Verified Safety Badge */}
                          {contact.safetyNumberVerified && (
                            <span
                              title="Cryptographic Safety Numbers Verified"
                              style={{ color: 'var(--cv-emerald)', display: 'inline-flex' }}
                            >
                              <ShieldCheck size={12} />
                            </span>
                          )}
                        </div>
                      </div>
                    </div>
                  </div>
                );
              })
            )}
          </div>
        </div>
      )}

      {/* Alternative View Selectors When on Non-Chats Tabs */}
      {activeNavTab !== 'chats' && (
        <div
          style={{
            flex: 1,
            padding: '20px 16px',
            color: 'var(--cv-text-secondary)',
            fontSize: '12px',
            display: 'flex',
            flexDirection: 'column',
            gap: '12px',
          }}
        >
          <div style={{ fontWeight: 600, color: '#ffffff', fontSize: '13px' }}>
            {activeNavTab === 'contacts' && 'Known Peer Identities'}
            {activeNavTab === 'tor' && 'Tor Onion Routing'}
            {activeNavTab === 'security' && 'Hardening Center'}
            {activeNavTab === 'settings' && 'App Configuration'}
          </div>
          <p style={{ color: 'var(--cv-text-muted)', lineHeight: 1.5 }}>
            {activeNavTab === 'contacts' &&
              'Manage authorized peers, verify public signing keys, and adjust peer disappearing timers.'}
            {activeNavTab === 'tor' &&
              'Embedded Arti client metrics, introduction points, and 3-hop circuit routes.'}
            {activeNavTab === 'security' &&
              'RAM anti-dump protection, zeroization status, and screen capture prevention controls.'}
            {activeNavTab === 'settings' &&
              'Encrypted storage snapshots and application security preferences.'}
          </p>

          <button
            type="button"
            className="cv-btn cv-btn-primary"
            onClick={() => setActiveNavTab('chats')}
            style={{ marginTop: 'auto' }}
          >
            <MessageSquare size={13} />
            <span>Return to Chats</span>
          </button>
        </div>
      )}

      {/* Local User Profile Footer */}
      {identity && (
        <div
          style={{
            padding: '12px',
            borderTop: '1px solid var(--cv-border-subtle)',
            background: 'var(--cv-bg-surface-0)',
            display: 'flex',
            alignItems: 'center',
            gap: '10px',
          }}
        >
          <IdenticonSvg seed={identity.signingPublicKeyHex} size={32} />
          <div style={{ flex: 1, minWidth: 0 }}>
            <div style={{ display: 'flex', alignItems: 'center', gap: '4px' }}>
              <span style={{ fontWeight: 600, fontSize: '11px', color: '#ffffff' }}>
                Local Onion Node
              </span>
              <span
                style={{
                  width: '6px',
                  height: '6px',
                  borderRadius: '50%',
                  background: 'var(--cv-emerald)',
                }}
              />
            </div>
            <div
              className="mono"
              style={{
                fontSize: '10px',
                color: 'var(--cv-text-muted)',
                whiteSpace: 'nowrap',
                overflow: 'hidden',
                textOverflow: 'ellipsis',
              }}
              title={identity.onionAddress}
            >
              {identity.onionAddress}
            </div>
          </div>

          <button
            type="button"
            className="cv-btn cv-btn-ghost cv-btn-icon"
            onClick={handleCopyMyOnion}
            title="Copy local v3 Onion Address"
            style={{ width: '26px', height: '26px' }}
          >
            {copiedOnion ? <Check size={12} style={{ color: 'var(--cv-emerald)' }} /> : <Copy size={12} />}
          </button>
        </div>
      )}
    </aside>
  );
};

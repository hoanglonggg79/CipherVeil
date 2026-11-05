import React from 'react';
import { AppProvider, useApp } from './context/AppContext';
import { TitleBar } from './components/common/TitleBar';
import { FirstRunWizard } from './components/auth/FirstRunWizard';
import { UnlockScreen } from './components/auth/UnlockScreen';
import { Sidebar } from './components/sidebar/Sidebar';
import { ChatArea } from './components/chat/ChatArea';
import { ContactsView } from './components/contacts/ContactsView';
import { TorView } from './components/tor/TorView';
import { SecurityCenterView } from './components/security/SecurityCenterView';
import { SettingsView } from './components/settings/SettingsView';
import { CryptoEnvelopeModal } from './components/chat/CryptoEnvelopeModal';
import { SafetyNumberModal } from './components/chat/SafetyNumberModal';
import { AddContactModal } from './components/sidebar/AddContactModal';
import { PanicWipeModal } from './components/modals/PanicWipeModal';

const AppContent: React.FC = () => {
  const { appFlowState, activeNavTab } = useApp();

  return (
    <div
      style={{
        display: 'flex',
        flexDirection: 'column',
        width: '100vw',
        height: '100vh',
        overflow: 'hidden',
        background: 'var(--cv-bg-canvas)',
      }}
    >
      {/* Windows Titlebar */}
      <TitleBar />

      {/* Main Flow Controller */}
      {appFlowState === 'first_run' && <FirstRunWizard />}

      {appFlowState === 'locked' && <UnlockScreen />}

      {appFlowState === 'unlocked' && (
        <div style={{ display: 'flex', flex: 1, overflow: 'hidden', minHeight: 0 }}>
          {/* Left Navigation & Conversations Sidebar */}
          <Sidebar />

          {/* Right Main Active View */}
          <div style={{ display: 'flex', flex: 1, overflow: 'hidden', minWidth: 0 }}>
            {activeNavTab === 'chats' && <ChatArea />}
            {activeNavTab === 'contacts' && <ContactsView />}
            {activeNavTab === 'tor' && <TorView />}
            {activeNavTab === 'security' && <SecurityCenterView />}
            {activeNavTab === 'settings' && <SettingsView />}
          </div>
        </div>
      )}

      {/* Modals & Overlays */}
      <CryptoEnvelopeModal />
      <SafetyNumberModal />
      <AddContactModal />
      <PanicWipeModal />
    </div>
  );
};

export default function App() {
  return (
    <AppProvider>
      <AppContent />
    </AppProvider>
  );
}

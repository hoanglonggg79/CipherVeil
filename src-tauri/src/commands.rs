use serde::Serialize;
use std::{fs, sync::Mutex};
use tauri::{AppHandle, Manager, State, Window};

use cipher_veil::{
    FirstRunConfig, FirstRunPaths, FirstRunSession, FirstRunState, RecoveryPhraseLength,
    UnlockedApp, begin_first_run, inspect_first_run, unlock_existing,
};

use crate::security;
use crate::tor_runtime::{TorRuntime, TorStatusSnapshot};

/// The single embedded Tor runtime shared by every command.
pub static TOR_RUNTIME: std::sync::LazyLock<std::sync::Arc<TorRuntime>> =
    std::sync::LazyLock::new(|| std::sync::Arc::new(TorRuntime::new()));

pub struct AppState {
    pub pending_first_run: Mutex<Option<(FirstRunPaths, FirstRunSession)>>,
    pub unlocked_app: Mutex<Option<UnlockedApp>>,
}

impl AppState {
    pub fn new() -> Self {
        Self {
            pending_first_run: Mutex::new(None),
            unlocked_app: Mutex::new(None),
        }
    }
}

fn get_vault_paths(app: &AppHandle) -> Result<FirstRunPaths, String> {
    let vault_dir = app_data_dir(app)?.join("vault");
    if let Err(e) = fs::create_dir_all(&vault_dir) {
        return Err(format!("Failed to create vault directory: {}", e));
    }

    let identity_path = vault_dir.join("identity.key");
    let database_path = vault_dir.join("cipherveil.db");

    FirstRunPaths::new(identity_path, database_path)
        .map_err(|e| format!("Invalid vault paths: {}", e))
}

fn app_data_dir(app: &AppHandle) -> Result<std::path::PathBuf, String> {
    app.path()
        .app_data_dir()
        .map_err(|e| format!("Failed to resolve app data directory: {}", e))
}

/// Directory that holds Arti's state and cache for this installation.
///
/// It deliberately sits outside `vault/` and is never encrypted: it contains
/// the Onion Service secret key, which must survive restarts to keep the same
/// onion address, guarded by the ACLs Arti applies to its own state directory.
fn get_tor_directory(app: &AppHandle) -> Result<std::path::PathBuf, String> {
    let tor_dir = app_data_dir(app)?.join("tor");
    fs::create_dir_all(&tor_dir).map_err(|e| format!("Failed to create Tor directory: {}", e))?;
    Ok(tor_dir)
}

#[derive(Serialize)]
pub struct VaultStatusResponse {
    pub state: String,
    pub identity_path: String,
    pub database_path: String,
}

#[derive(Serialize)]
pub struct SecurityStatusResponse {
    pub is_debugger_present: bool,
    pub debug_symbols_stripped: bool,
    pub ram_zeroize_on_drop: bool,
    pub virtual_lock_supported: bool,
    pub screen_capture_exclusion_supported: bool,
}

#[derive(Serialize)]
pub struct IdentityPublicProfile {
    pub signing_public_key_hex: String,
    pub encryption_public_key_hex: String,
    pub onion_address: String,
    /// Stable display-only shorthand for this device, usable before Tor starts.
    pub identity_short_code: String,
    /// True once `onion_address` is a real, dialable v3 address from Arti.
    pub onion_address_published: bool,
}

#[tauri::command]
pub fn check_security_status() -> SecurityStatusResponse {
    let debug_present = security::is_debugger_present();
    SecurityStatusResponse {
        is_debugger_present: debug_present,
        debug_symbols_stripped: !cfg!(debug_assertions),
        ram_zeroize_on_drop: true,
        virtual_lock_supported: cfg!(windows),
        screen_capture_exclusion_supported: cfg!(windows),
    }
}

#[tauri::command]
pub fn toggle_screen_capture(window: Window, enable: bool) -> Result<(), String> {
    #[cfg(windows)]
    {
        let hwnd = window.hwnd().map_err(|e| e.to_string())?;
        security::set_screen_capture_protection(hwnd.0 as isize, enable)
    }
    #[cfg(not(windows))]
    {
        let _ = (window, enable);
        Ok(())
    }
}

#[tauri::command]
pub fn get_vault_status(app: AppHandle) -> Result<VaultStatusResponse, String> {
    let paths = get_vault_paths(&app)?;
    let state = inspect_first_run(&paths).map_err(|e| e.to_string())?;

    let state_str = match state {
        FirstRunState::NotInitialized => "not_initialized",
        FirstRunState::Initialized => "initialized",
        FirstRunState::Incomplete => "incomplete",
    };

    Ok(VaultStatusResponse {
        state: state_str.into(),
        identity_path: paths.identity_path().to_string_lossy().into(),
        database_path: paths.database_path().to_string_lossy().into(),
    })
}

#[tauri::command]
pub fn start_first_run(
    app: AppHandle,
    state: State<AppState>,
    phrase_length_words: usize,
) -> Result<String, String> {
    let paths = get_vault_paths(&app)?;

    let length = match phrase_length_words {
        24 => RecoveryPhraseLength::Words24,
        _ => RecoveryPhraseLength::Words12,
    };

    let config = FirstRunConfig::new(paths.clone()).with_phrase_length(length);
    let session = begin_first_run(config).map_err(|e| e.to_string())?;
    let mnemonic = session.recovery_phrase().to_string();

    let mut lock = state.pending_first_run.lock().map_err(|e| e.to_string())?;
    *lock = Some((paths, session));

    Ok(mnemonic)
}

#[tauri::command]
pub async fn complete_first_run(
    state: State<'_, AppState>,
    confirmed_phrase: String,
    master_password: String,
) -> Result<IdentityPublicProfile, String> {
    let (paths, mut session) = {
        let mut lock = state.pending_first_run.lock().map_err(|e| e.to_string())?;
        lock.take()
            .ok_or_else(|| "No active first-run session".to_string())?
    };

    session
        .confirm_recovery_phrase(&confirmed_phrase)
        .map_err(|e| format!("Recovery phrase mismatch: {}", e))?;

    let initialized = session
        .complete(&master_password, &master_password)
        .map_err(|e| format!("Failed to commit vault files: {}", e))?;

    // Now unlock into active state
    let unlocked = unlock_existing(paths, &master_password)
        .map_err(|e| format!("Failed to unlock newly initialized vault: {}", e))?;

    let signing_hex = hex::encode(initialized.signing_public_key());
    let profile = {
        // Tor may already be running if the user started it from the lock
        // screen, so prefer the live address when there is one.
        let tor = TOR_RUNTIME.status().await;
        let onion_address = tor.onion_address.unwrap_or_default();
        IdentityPublicProfile {
            onion_address_published: !onion_address.is_empty(),
            onion_address,
            identity_short_code: signing_hex[..54].to_string(),
            encryption_public_key_hex: hex::encode(initialized.encryption_public_key()),
            signing_public_key_hex: signing_hex,
        }
    };

    let mut app_lock = state.unlocked_app.lock().map_err(|e| e.to_string())?;
    *app_lock = Some(unlocked);

    Ok(profile)
}

#[tauri::command]
pub async fn unlock_vault(
    app: AppHandle,
    state: State<'_, AppState>,
    master_password: String,
) -> Result<IdentityPublicProfile, String> {
    let paths = get_vault_paths(&app)?;
    let unlocked = unlock_existing(paths, &master_password)
        .map_err(|e| format!("Authentication failed: {}", e))?;

    let signing_public_key_hex = hex::encode(unlocked.identity().signing_public_key().to_bytes());
    let encryption_public_key_hex = hex::encode(unlocked.identity().encryption_public_key());
    let identity_short_code = unlocked.identity().identity_short_code();

    {
        let mut lock = state.unlocked_app.lock().map_err(|e| e.to_string())?;
        *lock = Some(unlocked);
    }

    // Read the Tor state only after the vault guard has been released.
    let tor = TOR_RUNTIME.status().await;
    let onion_address = tor.onion_address.unwrap_or_default();

    Ok(IdentityPublicProfile {
        signing_public_key_hex,
        encryption_public_key_hex,
        identity_short_code,
        onion_address_published: !onion_address.is_empty(),
        onion_address,
    })
}

/// Return the current identity profile, including the live onion address.
#[tauri::command]
pub async fn get_identity_profile(
    state: State<'_, AppState>,
) -> Result<IdentityPublicProfile, String> {
    // The guard is dropped before the first await so the future stays `Send`.
    let identity = {
        let guard = state.unlocked_app.lock().map_err(|e| e.to_string())?;
        let unlocked = guard
            .as_ref()
            .ok_or_else(|| "The vault is locked".to_string())?;
        let signing_public_key_hex =
            hex::encode(unlocked.identity().signing_public_key().to_bytes());
        let encryption_public_key_hex = hex::encode(unlocked.identity().encryption_public_key());
        let identity_short_code = unlocked.identity().identity_short_code();
        (
            signing_public_key_hex,
            encryption_public_key_hex,
            identity_short_code,
        )
    };

    let tor = TOR_RUNTIME.status().await;
    let onion_address = tor.onion_address.unwrap_or_default();

    Ok(IdentityPublicProfile {
        signing_public_key_hex: identity.0,
        encryption_public_key_hex: identity.1,
        identity_short_code: identity.2,
        onion_address_published: !onion_address.is_empty(),
        onion_address,
    })
}

/// Bootstrap the embedded Tor client and publish the local Onion Service.
///
/// Returns once the onion descriptor is reachable, which can take tens of
/// seconds on first run. Progress is reported through the `tor://status` event.
#[tauri::command]
pub async fn start_tor(app: AppHandle) -> Result<TorStatusSnapshot, String> {
    let tor_dir = get_tor_directory(&app)?;
    TOR_RUNTIME.start(tor_dir).await
}

/// Return the latest Tor snapshot without waiting on network activity.
#[tauri::command]
pub async fn get_tor_status() -> Result<TorStatusSnapshot, String> {
    Ok(TOR_RUNTIME.status().await)
}

/// Stop publishing the Onion Service and release the Tor client.
#[tauri::command]
pub async fn shutdown_tor() -> Result<TorStatusSnapshot, String> {
    TOR_RUNTIME.shutdown().await
}

#[tauri::command]
pub fn lock_vault(state: State<AppState>) -> Result<(), String> {
    let mut lock = state.unlocked_app.lock().map_err(|e| e.to_string())?;
    // Dropping UnlockedApp automatically zeroizes private keys in memory
    *lock = None;
    Ok(())
}

#[tauri::command]
pub fn panic_purge(app: AppHandle, state: State<AppState>) -> Result<(), String> {
    // 1. Drop active RAM sessions
    if let Ok(mut lock) = state.unlocked_app.lock() {
        *lock = None;
    }
    if let Ok(mut lock) = state.pending_first_run.lock() {
        *lock = None;
    }

    // 2. Overwrite on-disk files with zeroes and remove
    if let Ok(paths) = get_vault_paths(&app) {
        if paths.identity_path().exists() {
            let _ = fs::write(paths.identity_path(), vec![0u8; 1024]);
            let _ = fs::remove_file(paths.identity_path());
        }
        if paths.database_path().exists() {
            let _ = fs::write(paths.database_path(), vec![0u8; 4096]);
            let _ = fs::remove_file(paths.database_path());
        }
    }

    Ok(())
}

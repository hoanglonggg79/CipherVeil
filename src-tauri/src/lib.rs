mod commands;
mod security;
mod tor_runtime;

use commands::AppState;
use serde::Serialize;
use tauri::Emitter;

/// Publish a serialisable payload to every open window.
///
/// Called from background Tor tasks and commands. If setup has not run yet
/// there is no window to notify and nothing to do; a send failure only means
/// no window is listening, so it is logged rather than propagated.
pub(crate) fn emit_to_frontend<S: Serialize + Clone>(event: &str, payload: &S) {
    let Some(handle) = APP_HANDLE.get() else {
        log::debug!("Dropped {event}: the app handle is not ready yet");
        return;
    };

    if let Err(error) = handle.emit(event, payload.clone()) {
        log::debug!("Failed to emit {event}: {error}");
    }
}

/// The application handle, stored once the Tauri builder runs setup.
static APP_HANDLE: std::sync::OnceLock<tauri::AppHandle> = std::sync::OnceLock::new();

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    // 1. Initial Anti-Debugging check on Windows
    if security::is_debugger_present() {
        eprintln!("[FATAL] Security violation: Debugger detected. Terminating process.");
        std::process::exit(0x29A); // Abort execution immediately
    }

    tauri::Builder::default()
        .manage(AppState::new())
        .invoke_handler(tauri::generate_handler![
            commands::check_security_status,
            commands::toggle_screen_capture,
            commands::get_vault_status,
            commands::start_first_run,
            commands::complete_first_run,
            commands::unlock_vault,
            commands::get_identity_profile,
            commands::lock_vault,
            commands::panic_purge,
            commands::start_tor,
            commands::get_tor_status,
            commands::shutdown_tor,
        ])
        .setup(|app| {
            let _ = APP_HANDLE.set(app.handle().clone());

            if cfg!(debug_assertions) {
                app.handle().plugin(
                    tauri_plugin_log::Builder::default()
                        .level(log::LevelFilter::Info)
                        .build(),
                )?;
            }
            Ok(())
        })
        .on_window_event(|_window, event| {
            if let tauri::WindowEvent::Destroyed = event {
                // Stop publishing the onion service before the process exits so the
                // Tor client does not outlive its owning window.
                let runtime = std::sync::Arc::clone(&commands::TOR_RUNTIME);
                tauri::async_runtime::spawn(async move {
                    let _ = runtime.shutdown().await;
                });
            }
        })
        .run(tauri::generate_context!())
        .expect("error while building tauri application");
}

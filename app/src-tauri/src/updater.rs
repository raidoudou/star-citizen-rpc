//! App updates (Tauri updater plugin), driven from Rust.
//!
//! At startup, one silent check: on failure (network, key not
//! configured...) it only logs. If an update exists, the `update-available`
//! event (version) is emitted; the UI offers "Install / Later".

use std::sync::Mutex;

use tauri::{AppHandle, Emitter, Manager, State};
use tauri_plugin_updater::{Update, UpdaterExt};

/// Update found at startup, waiting for the user's decision.
#[derive(Default)]
pub struct PendingUpdate(Mutex<Option<Update>>);

/// Checks once; never returns an error to the caller.
pub async fn check(app: AppHandle) {
    let found = match app.updater() {
        Ok(updater) => updater.check().await,
        Err(e) => Err(e),
    };
    match found {
        Ok(Some(update)) => {
            let version = update.version.clone();
            if let Some(state) = app.try_state::<PendingUpdate>() {
                *state.0.lock().unwrap_or_else(|e| e.into_inner()) = Some(update);
            }
            let _ = app.emit("update-available", version);
        }
        Ok(None) => {}
        Err(e) => eprintln!("update check failed: {e}"),
    }
}

/// Version of the pending update (the UI may open after the event).
#[tauri::command]
pub fn pending_update(state: State<'_, PendingUpdate>) -> Option<String> {
    let g = state.0.lock().unwrap_or_else(|e| e.into_inner());
    g.as_ref().map(|u| u.version.clone())
}

/// Downloads, installs, then restarts the app.
#[tauri::command]
pub async fn install_update(app: AppHandle, state: State<'_, PendingUpdate>) -> Result<(), String> {
    let update = state
        .0
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .take()
        .ok_or_else(|| "no pending update".to_string())?;
    update
        .download_and_install(|_, _| {}, || {})
        .await
        .map_err(|e| e.to_string())?;
    app.restart();
}

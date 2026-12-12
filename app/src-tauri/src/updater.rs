//! App updates (Tauri updater plugin), driven from Rust.
//!
//! A silent check at startup, then every 6 hours while the app runs: on
//! failure (network, key not configured...) it only logs. The user can also
//! check from the settings. When an update exists, the `update-available`
//! event (version) is emitted; the UI offers "Install / Later".

use std::sync::Mutex;
use std::time::Duration;

use tauri::{AppHandle, Emitter, Manager, State};
use tauri_plugin_updater::{Update, UpdaterExt};

use crate::commands::CmdError;

/// Time between two background checks.
const CHECK_EVERY: Duration = Duration::from_secs(6 * 60 * 60);

/// Update found, waiting for the user's decision.
#[derive(Default)]
pub struct PendingUpdate(Mutex<Option<Update>>);

/// Looks for an update; when there is one, keeps it and tells the UI.
async fn find(app: &AppHandle) -> Result<Option<String>, tauri_plugin_updater::Error> {
    let update = match app.updater()?.check().await {
        Ok(Some(update)) => update,
        Ok(None) => return Ok(None),
        // The server answered without a manifest (no release published
        // yet): nothing to install. A network failure is another error.
        Err(tauri_plugin_updater::Error::ReleaseNotFound) => return Ok(None),
        Err(e) => return Err(e),
    };
    let version = update.version.clone();
    if let Some(state) = app.try_state::<PendingUpdate>() {
        *state.0.lock().unwrap_or_else(|e| e.into_inner()) = Some(update);
    }
    let _ = app.emit("update-available", version.clone());
    Ok(Some(version))
}

/// Background checks, now then every [`CHECK_EVERY`]; never fails.
pub async fn check_periodically(app: AppHandle) {
    loop {
        if let Err(e) = find(&app).await {
            eprintln!("update check failed: {e}");
        }
        tokio::time::sleep(CHECK_EVERY).await;
    }
}

/// Check asked from the settings: the new version, or `None` when up to date.
#[tauri::command]
pub async fn check_update(app: AppHandle) -> Result<Option<String>, CmdError> {
    find(&app)
        .await
        .map_err(|e| CmdError::with("update.check_failed", e))
}

/// Version of the pending update (the UI may open after the event).
#[tauri::command]
pub fn pending_update(state: State<'_, PendingUpdate>) -> Option<String> {
    let g = state.0.lock().unwrap_or_else(|e| e.into_inner());
    g.as_ref().map(|u| u.version.clone())
}

/// Downloads, installs, then restarts the app.
#[tauri::command]
pub async fn install_update(
    app: AppHandle,
    state: State<'_, PendingUpdate>,
) -> Result<(), CmdError> {
    let update = state
        .0
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .take()
        .ok_or_else(|| CmdError::key("update.none"))?;
    update
        .download_and_install(|_, _| {}, || {})
        .await
        .map_err(|e| CmdError::with("update.install_failed", e))?;
    app.restart();
}

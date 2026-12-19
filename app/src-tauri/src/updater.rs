//! App updates (Tauri updater plugin), driven from Rust.
//!
//! A silent check at startup, then every 6 hours while the app runs: on
//! failure (network, key not configured...) it only logs. The user can also
//! check from the settings. When an update exists, the `update-available`
//! event (version) is emitted; the UI offers "Install / Later". Depending on
//! the `update_mode` setting, a background check may also install it on its
//! own: right away, or once Star Citizen is closed.

use std::sync::Mutex;
use std::time::Duration;

use sc_rpc_core::settings::UpdateMode;
use tauri::{AppHandle, Emitter, Manager, State};
use tauri_plugin_updater::{Update, UpdaterExt};

use crate::app_state::AppState;
use crate::commands::CmdError;

/// Time between two background checks.
const CHECK_EVERY: Duration = Duration::from_secs(6 * 60 * 60);
/// Time between two looks at the game while an install waits for it to close.
const GAME_POLL: Duration = Duration::from_secs(30);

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

fn update_mode(app: &AppHandle) -> UpdateMode {
    app.try_state::<AppState>()
        .map(|s| s.settings().update_mode)
        .unwrap_or_default()
}

/// Star Citizen is running (no game is reported while paused: nothing
/// would be cut then).
fn game_running(app: &AppHandle) -> bool {
    app.try_state::<AppState>()
        .is_some_and(|s| s.status().game.is_some())
}

/// Installs the update just found when the setting says so. With
/// "when the game is closed", waits for it; switching back to "ask"
/// meanwhile cancels.
async fn auto_install(app: &AppHandle) {
    loop {
        match update_mode(app) {
            UpdateMode::Ask => return,
            UpdateMode::Immediate => break,
            UpdateMode::WhenGameClosed if !game_running(app) => break,
            UpdateMode::WhenGameClosed => tokio::time::sleep(GAME_POLL).await,
        }
    }
    let Some(state) = app.try_state::<PendingUpdate>() else {
        return;
    };
    // Already taken: the user clicked "Install" meanwhile.
    if let Err(e) = install(app, &state).await {
        eprintln!("automatic update failed: {e:?}");
    }
}

/// Background checks, now then every [`CHECK_EVERY`]; never fails.
pub async fn check_periodically(app: AppHandle) {
    loop {
        match find(&app).await {
            Ok(Some(_)) => auto_install(&app).await,
            Ok(None) => {}
            Err(e) => eprintln!("update check failed: {e}"),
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

/// Downloads and installs the pending update, then restarts the app.
async fn install(app: &AppHandle, state: &PendingUpdate) -> Result<(), CmdError> {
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

/// "Install" clicked in the UI.
#[tauri::command]
pub async fn install_update(
    app: AppHandle,
    state: State<'_, PendingUpdate>,
) -> Result<(), CmdError> {
    install(&app, &state).await
}

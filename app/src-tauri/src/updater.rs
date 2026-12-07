//! Mise à jour de l'application (plugin updater de Tauri), pilotée côté Rust.
//!
//! Au démarrage, une vérification silencieuse : en cas d'échec (réseau, clé non
//! configurée...) on journalise seulement. Si une mise à jour existe, l'événement
//! `update-available` (version) est émis ; l'interface propose « Installer / Plus tard ».

use std::sync::Mutex;

use tauri::{AppHandle, Emitter, Manager, State};
use tauri_plugin_updater::{Update, UpdaterExt};

/// Mise à jour trouvée au démarrage, en attente de la décision de l'utilisateur.
#[derive(Default)]
pub struct PendingUpdate(Mutex<Option<Update>>);

/// Vérifie une fois ; ne renvoie jamais d'erreur à l'appelant.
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

/// Version de la mise à jour en attente (l'interface peut s'ouvrir après l'événement).
#[tauri::command]
pub fn pending_update(state: State<'_, PendingUpdate>) -> Option<String> {
    let g = state.0.lock().unwrap_or_else(|e| e.into_inner());
    g.as_ref().map(|u| u.version.clone())
}

/// Télécharge, installe puis redémarre l'application.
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

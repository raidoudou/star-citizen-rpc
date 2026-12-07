//! Commandes Tauri exposées à l'interface Svelte.
//!
//! Les erreurs renvoyées à l'UI sont des clés i18n ; le texte d'erreur système
//! n'est joint que dans `details` (affiché dans une section repliable).

use sc_rpc_core::engine::EngineStatus;
use sc_rpc_core::process::paths_from_dir;
use sc_rpc_core::settings::Settings;
use sc_rpc_core::setup::{self, SetupReport, SetupStatus};
use serde::Serialize;
use tauri::{AppHandle, State};
use tauri_plugin_autostart::ManagerExt;
use tauri_plugin_dialog::DialogExt;

use crate::app_state::AppState;
use crate::game_paths;
use crate::tray;

#[derive(Debug, Serialize)]
pub struct CmdError {
    pub key: String,
    pub details: Option<String>,
}

impl CmdError {
    fn key(key: &str) -> CmdError {
        CmdError {
            key: key.into(),
            details: None,
        }
    }

    fn with(key: &str, details: impl ToString) -> CmdError {
        CmdError {
            key: key.into(),
            details: Some(details.to_string()),
        }
    }
}

#[derive(Debug, Serialize)]
pub struct TelemetryStatus {
    pub cfg_enabled: bool,
    pub env_enabled: bool,
    pub port: Option<u16>,
}

impl From<SetupStatus> for TelemetryStatus {
    fn from(s: SetupStatus) -> Self {
        TelemetryStatus {
            cfg_enabled: s.cfg_enabled,
            env_enabled: s.env_enabled,
            port: s.port,
        }
    }
}

#[derive(Debug, Serialize)]
pub struct TelemetryReport {
    pub needs_launcher_restart: bool,
}

impl From<SetupReport> for TelemetryReport {
    fn from(r: SetupReport) -> Self {
        TelemetryReport {
            needs_launcher_restart: r.needs_launcher_restart,
        }
    }
}

#[derive(Debug, Serialize)]
pub struct PlatformInfo {
    /// `std::env::consts::OS` : `windows`, `linux`, ...
    pub os: &'static str,
    pub demo: bool,
    pub version: &'static str,
}

#[cfg(windows)]
fn user_env() -> sc_rpc_core::setup::WindowsUserEnv {
    sc_rpc_core::setup::WindowsUserEnv
}

/// Hors Windows, seul `user.cfg` est modifié ; l'UI affiche les variables à exporter.
#[cfg(not(windows))]
fn user_env() -> sc_rpc_core::setup::MemEnv {
    sc_rpc_core::setup::MemEnv::default()
}

#[tauri::command]
pub fn get_settings(state: State<'_, AppState>) -> Settings {
    state.settings()
}

#[tauri::command(async)]
pub fn save_settings(
    app: AppHandle,
    state: State<'_, AppState>,
    mut s: Settings,
) -> Result<(), CmdError> {
    s.org_url = s
        .org_url
        .take()
        .map(|u| u.trim().to_string())
        .filter(|u| !u.is_empty());

    let saved = s.save(&state.settings_path());
    state.apply_settings(&app, s.clone());
    tray::refresh(&app, s.lang, state.paused());
    saved.map_err(|e| CmdError::with("settings.save_failed", e))?;

    // L'autostart est géré par le plugin ; en cas d'échec, on rétablit l'état réel.
    let manager = app.autolaunch();
    let enabled = manager.is_enabled().unwrap_or(false);
    if s.autostart != enabled {
        let res = if s.autostart {
            manager.enable()
        } else {
            manager.disable()
        };
        if let Err(e) = res {
            let mut actual = s.clone();
            actual.autostart = manager.is_enabled().unwrap_or(false);
            let _ = actual.save(&state.settings_path());
            state.apply_settings(&app, actual);
            return Err(CmdError::with("settings.autostart_failed", e));
        }
    }
    Ok(())
}

#[tauri::command]
pub fn get_status(state: State<'_, AppState>) -> EngineStatus {
    state.status()
}

#[tauri::command]
pub fn platform_info(state: State<'_, AppState>) -> PlatformInfo {
    PlatformInfo {
        os: std::env::consts::OS,
        demo: state.demo,
        version: env!("CARGO_PKG_VERSION"),
    }
}

#[tauri::command(async)]
pub fn telemetry_status(state: State<'_, AppState>) -> Option<TelemetryStatus> {
    let paths = game_paths::resolve(&state.settings())?;
    Some(setup::status(&paths, &user_env()).into())
}

#[tauri::command(async)]
pub fn enable_telemetry(state: State<'_, AppState>) -> Result<TelemetryReport, CmdError> {
    let paths =
        game_paths::resolve(&state.settings()).ok_or(CmdError::key("setup.game_not_found"))?;
    setup::enable(&paths, &mut user_env(), &state.record_path())
        .map(Into::into)
        .map_err(|e| CmdError::with("setup.failed", e))
}

#[tauri::command(async)]
pub fn disable_telemetry(state: State<'_, AppState>) -> Result<(), CmdError> {
    let paths =
        game_paths::resolve(&state.settings()).ok_or(CmdError::key("setup.game_not_found"))?;
    setup::disable(&paths, &mut user_env(), &state.record_path())
        .map_err(|e| CmdError::with("setup.failed", e))
}

/// Ouvre le sélecteur de dossier ; `None` si annulé, erreur si le dossier n'est pas un canal valide.
#[tauri::command(async)]
pub fn pick_game_dir(app: AppHandle) -> Result<Option<String>, CmdError> {
    let Some(picked) = app.dialog().file().blocking_pick_folder() else {
        return Ok(None);
    };
    let dir = picked
        .into_path()
        .map_err(|e| CmdError::with("setup.invalid_game_dir", e))?;
    if paths_from_dir(&dir).is_none() {
        return Err(CmdError::key("setup.invalid_game_dir"));
    }
    Ok(Some(dir.to_string_lossy().into_owned()))
}

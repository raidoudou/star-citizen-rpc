//! Tauri commands exposed to the Svelte UI.
//!
//! Errors returned to the UI are i18n keys; the system error text
//! is only attached in `details` (shown in a collapsible section).

use sc_rpc_core::engine::EngineStatus;
use sc_rpc_core::presence::Presence;
use sc_rpc_core::process::{channels_in, root_of};
use sc_rpc_core::settings::{Settings, Theme};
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
    pub(crate) fn key(key: &str) -> CmdError {
        CmdError {
            key: key.into(),
            details: None,
        }
    }

    pub(crate) fn with(key: &str, details: impl ToString) -> CmdError {
        CmdError {
            key: key.into(),
            details: Some(details.to_string()),
        }
    }
}

#[derive(Debug, Serialize)]
pub struct TelemetryStatus {
    /// Channel (`LIVE`, `PTU`, ...), as the folder is named.
    pub channel: String,
    pub cfg_enabled: bool,
    /// Only some of the keys (older app version, hand edit).
    pub cfg_partial: bool,
    pub port: Option<u16>,
}

impl TelemetryStatus {
    fn new(channel: String, s: SetupStatus) -> Self {
        TelemetryStatus {
            channel,
            cfg_enabled: s.cfg_enabled,
            cfg_partial: s.cfg_partial,
            port: s.port,
        }
    }
}

/// Star Citizen root folder and the telemetry state of each installed channel.
#[derive(Debug, Serialize)]
pub struct TelemetryOverview {
    pub root: Option<String>,
    pub channels: Vec<TelemetryStatus>,
}

#[derive(Debug, Serialize)]
pub struct TelemetryReport {
    pub needs_game_restart: bool,
}

impl From<SetupReport> for TelemetryReport {
    fn from(r: SetupReport) -> Self {
        TelemetryReport {
            needs_game_restart: r.needs_game_restart,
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

/// Environment variables set by older versions: restored on disable.
#[cfg(not(windows))]
fn user_env() -> sc_rpc_core::setup::MemEnv {
    sc_rpc_core::setup::MemEnv::default()
}

#[tauri::command]
pub fn get_settings(state: State<'_, AppState>) -> Settings {
    state.settings()
}

/// Title bar and dialogs; the page picks its own colours from the settings.
pub fn apply_theme(app: &AppHandle, theme: Theme) {
    app.set_theme(match theme {
        Theme::Auto => None,
        Theme::Light => Some(tauri::Theme::Light),
        Theme::Dark => Some(tauri::Theme::Dark),
    });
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
    state.apply_settings(s.clone());
    tray::refresh(&app, s.lang, state.paused());
    apply_theme(&app, s.theme);
    saved.map_err(|e| CmdError::with("settings.save_failed", e))?;

    // Autostart is handled by the plugin; on failure, the actual state is restored.
    let manager = app.autolaunch();
    let enabled = manager.is_enabled().unwrap_or(false);
    if s.autostart != enabled {
        // A dev build loads its UI from the Vite dev server, which is not
        // running at Windows startup: it would open on a connection error.
        // Disabling stays allowed, to remove an entry a dev build left.
        let res = if s.autostart && cfg!(debug_assertions) {
            Err(CmdError::key("settings.autostart_dev"))
        } else if s.autostart {
            manager
                .enable()
                .map_err(|e| CmdError::with("settings.autostart_failed", e))
        } else {
            manager
                .disable()
                .map_err(|e| CmdError::with("settings.autostart_failed", e))
        };
        if let Err(e) = res {
            let mut actual = s.clone();
            actual.autostart = manager.is_enabled().unwrap_or(false);
            let _ = actual.save(&state.settings_path());
            state.apply_settings(actual);
            return Err(e);
        }
    }
    Ok(())
}

#[tauri::command]
pub fn get_status(state: State<'_, AppState>) -> EngineStatus {
    state.status()
}

#[tauri::command]
pub fn sample_presence(
    state: State<'_, AppState>,
    s: Settings,
    telemetry: bool,
) -> Option<Presence> {
    state.sample_presence(&s, telemetry)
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
pub fn telemetry_overview(state: State<'_, AppState>) -> TelemetryOverview {
    let (root, channels) = game_paths::resolve(&state.settings());
    TelemetryOverview {
        root: root.map(|r| r.to_string_lossy().into_owned()),
        channels: channels
            .into_iter()
            .map(|p| {
                let status = setup::status(&p);
                TelemetryStatus::new(p.channel, status)
            })
            .collect(),
    }
}

#[tauri::command(async)]
pub fn enable_telemetry(
    state: State<'_, AppState>,
    channel: String,
) -> Result<TelemetryReport, CmdError> {
    let paths = game_paths::find_channel(&state.settings(), &channel)
        .ok_or(CmdError::key("setup.game_not_found"))?;
    setup::enable(&paths, &state.record_path())
        .map(Into::into)
        .map_err(|e| CmdError::with("setup.failed", e))
}

#[tauri::command(async)]
pub fn disable_telemetry(state: State<'_, AppState>, channel: String) -> Result<(), CmdError> {
    let paths = game_paths::find_channel(&state.settings(), &channel)
        .ok_or(CmdError::key("setup.game_not_found"))?;
    setup::disable(&paths, &mut user_env(), &state.record_path())
        .map_err(|e| CmdError::with("setup.failed", e))
}

/// Remembers the root folder of the running game when none is set.
/// Returns the updated settings when they changed.
#[tauri::command(async)]
pub fn remember_game_root(state: State<'_, AppState>) -> Option<Settings> {
    let mut s = state.settings();
    if s.game_dir.is_some() {
        return None;
    }
    s.game_dir = Some(game_paths::running_root()?);
    s.save(&state.settings_path()).ok()?;
    state.apply_settings(s.clone());
    Some(s)
}

/// Opens the folder picker; `None` if cancelled. Accepts the Star Citizen
/// root folder or a channel folder, and returns the root.
#[tauri::command(async)]
pub fn pick_game_dir(app: AppHandle) -> Result<Option<String>, CmdError> {
    let Some(picked) = app.dialog().file().blocking_pick_folder() else {
        return Ok(None);
    };
    let dir = picked
        .into_path()
        .map_err(|e| CmdError::with("setup.invalid_game_dir", e))?;
    let root = root_of(&dir);
    if channels_in(&root).is_empty() {
        return Err(CmdError::key("setup.invalid_game_dir"));
    }
    Ok(Some(root.to_string_lossy().into_owned()))
}

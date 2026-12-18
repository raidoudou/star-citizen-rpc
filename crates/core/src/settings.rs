//! User settings, persisted as JSON.

use std::io;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Lang {
    Fr,
    En,
}

impl Lang {
    /// OS language: `fr*` → French, otherwise English.
    pub fn from_os() -> Lang {
        match sys_locale::get_locale() {
            Some(l) if l.to_lowercase().starts_with("fr") => Lang::Fr,
            _ => Lang::En,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub lang: Lang,
    pub show_activity: bool,
    pub show_ship: bool,
    pub show_role: bool,
    pub show_system: bool,
    pub show_zone: bool,
    pub show_quantum: bool,
    pub show_session_time: bool,
    pub show_region: bool,
    pub show_handle: bool,
    pub show_profile_button: bool,
    pub show_uec: bool,
    /// Space, atmosphere, landing, landed (after the ship).
    pub show_flight: bool,
    /// Downed or dead.
    pub show_life: bool,
    pub show_contract: bool,
    /// The tracked contract's title, objectives and deadline (5.0+).
    pub show_contract_details: bool,
    /// CrimeStat, when above 0 (5.0+).
    pub show_crime_stat: bool,
    /// Master mode, speed, fuel, hull and shields in the ship image's tooltip (5.0+).
    pub show_vehicle_stats: bool,
    pub show_prison: bool,
    /// Session kills and deaths.
    pub show_kills: bool,
    /// Channels (`LIVE`, `PTU`, `EPTU`, `TECH-PREVIEW`) whose name is shown.
    pub show_channel: Vec<String>,
    pub org_url: Option<String>,
    pub autostart: bool,
    pub game_dir: Option<PathBuf>,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            lang: Lang::from_os(),
            show_activity: true,
            show_ship: true,
            show_role: true,
            show_system: true,
            show_zone: false,
            show_quantum: true,
            show_session_time: true,
            show_region: false,
            show_handle: false,
            show_profile_button: false,
            show_uec: false,
            show_flight: true,
            show_life: true,
            show_contract: true,
            show_contract_details: false,
            show_crime_stat: false,
            show_vehicle_stats: true,
            show_prison: true,
            show_kills: false,
            show_channel: ["PTU", "EPTU", "TECH-PREVIEW"].map(String::from).to_vec(),
            org_url: None,
            autostart: false,
            game_dir: None,
        }
    }
}

impl Settings {
    /// Default settings in French (tests).
    pub fn default_fr() -> Settings {
        Settings {
            lang: Lang::Fr,
            ..Settings::default()
        }
    }

    /// Loads the settings; `Default` if the file is missing or invalid.
    pub fn load(path: &Path) -> Settings {
        std::fs::read_to_string(path)
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default()
    }

    pub fn save(&self, path: &Path) -> io::Result<()> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let json = serde_json::to_string_pretty(self).map_err(io::Error::other)?;
        std::fs::write(path, json)
    }
}

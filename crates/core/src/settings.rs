//! User settings, persisted as JSON.

use std::collections::BTreeMap;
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

/// What the app does when it finds an update.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum UpdateMode {
    /// Offers "Install / Later".
    #[default]
    Ask,
    /// Installs on its own once Star Citizen is closed.
    WhenGameClosed,
    /// Installs on its own as soon as it is found.
    Immediate,
}

/// Where the "Join the 'Verse!" button leads. A referral code is only ever
/// used when the player picks it.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EnlistLink {
    /// The game's sign-up page, without any referral.
    #[default]
    Official,
    /// The player's own referral code.
    Own,
    /// The app author's referral code.
    Support,
    /// No button.
    Hidden,
}

/// Light or dark version of the app's colours.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Theme {
    /// Follows the system.
    #[default]
    Auto,
    Light,
    Dark,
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
    /// Intoxicated, in the menu for a while (5.0+).
    pub show_mood: bool,
    /// Session kills and deaths.
    pub show_kills: bool,
    /// The app shows the switches one by one, instead of a ready-made profile.
    pub custom_profile: bool,
    /// The player's own switches, put back when they return to "custom".
    pub custom_switches: BTreeMap<String, bool>,
    /// Channels (`LIVE`, `PTU`, `EPTU`, `TECH-PREVIEW`) whose name is shown.
    pub show_channel: Vec<String>,
    pub org_url: Option<String>,
    pub enlist: EnlistLink,
    /// The player's referral code, `STAR-XXXX-XXXX`.
    pub referral_code: Option<String>,
    pub autostart: bool,
    pub game_dir: Option<PathBuf>,
    pub update_mode: UpdateMode,
    pub theme: Theme,
    /// The player's answer about sending the game's telemetry to Discord.
    /// `None` until they answer; telemetry is only read after a yes.
    pub telemetry_consent: Option<bool>,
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
            show_mood: true,
            show_kills: false,
            custom_profile: false,
            custom_switches: BTreeMap::new(),
            show_channel: ["PTU", "EPTU", "TECH-PREVIEW"].map(String::from).to_vec(),
            org_url: None,
            enlist: EnlistLink::Official,
            referral_code: None,
            autostart: false,
            game_dir: None,
            update_mode: UpdateMode::Ask,
            theme: Theme::Auto,
            telemetry_consent: None,
        }
    }
}

impl Settings {
    pub fn telemetry_allowed(&self) -> bool {
        self.telemetry_consent == Some(true)
    }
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn telemetry_needs_an_explicit_yes() {
        let old: Settings = serde_json::from_str(r#"{"lang":"fr"}"#).unwrap();
        assert_eq!(old.telemetry_consent, None);
        assert!(!old.telemetry_allowed());
        for answer in [true, false] {
            let s = Settings {
                telemetry_consent: Some(answer),
                ..Settings::default_fr()
            };
            let back: Settings = serde_json::from_str(&serde_json::to_string(&s).unwrap()).unwrap();
            assert_eq!(back.telemetry_allowed(), answer);
            assert_eq!(back, s);
        }
    }

    #[test]
    fn theme_follows_the_system_by_default_and_round_trips() {
        let old: Settings = serde_json::from_str(r#"{"lang":"fr"}"#).unwrap();
        assert_eq!(old.theme, Theme::Auto);
        let s: Settings = serde_json::from_str(r#"{"theme":"dark"}"#).unwrap();
        assert_eq!(s.theme, Theme::Dark);
        assert!(serde_json::to_string(&s)
            .unwrap()
            .contains(r#""theme":"dark""#));
    }

    #[test]
    fn update_mode_defaults_to_ask_and_round_trips() {
        // Settings saved before the option existed.
        let old: Settings = serde_json::from_str(r#"{"lang":"fr"}"#).unwrap();
        assert_eq!(old.update_mode, UpdateMode::Ask);

        let s = Settings {
            update_mode: UpdateMode::WhenGameClosed,
            ..Settings::default_fr()
        };
        let json = serde_json::to_string(&s).unwrap();
        assert!(json.contains(r#""update_mode":"when_game_closed""#));
        assert_eq!(serde_json::from_str::<Settings>(&json).unwrap(), s);
    }
}

//! Bundle de données remplaçable (règles de log, chemins de télémétrie,
//! vaisseaux, systèmes, régions) et sa validation.

use std::collections::HashMap;

use regex::Regex;
use serde::{Deserialize, Serialize};

#[derive(Debug, thiserror::Error)]
pub enum DataError {
    #[error("invalid JSON: {0}")]
    Json(#[from] serde_json::Error),
    #[error("data version must be >= 1")]
    BadVersion,
    #[error("rule '{rule}': invalid regex: {source}")]
    BadRegex { rule: String, source: regex::Error },
    #[error("rule '{rule}': missing named group '{group}'")]
    MissingGroup { rule: String, group: &'static str },
    #[error("telemetry path '{field}' must not reference uec_balance")]
    ForbiddenPath { field: &'static str },
    #[error("signature verification failed")]
    BadSignature,
    #[error("data update failed: {0}")]
    Update(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LogEventKind {
    LoadingScreenOpened,
    LoadingScreenClosed,
    JoinPu,
    ArmisticeEnter,
    ArmisticeLeave,
    JurisdictionEnter,
    QuantumArrived,
    TelemetryPort,
    Handle,
    VehicleControlReleased,
    /// Mort d'un personnage : la victime et le tueur (comparés au pseudo).
    ActorDeath,
    /// Le personnage du joueur local meurt.
    LocalDeath,
    /// Un personnage passe à l'état mort (comparé au pseudo).
    ActorDead,
    ContractAccepted,
    /// Contrat terminé, échoué ou abandonné.
    ContractEnded,
    /// Règles de jeu du niveau chargé (`SC_Default`, `SC_Frontend`, modes EA).
    GameRules,
    /// Lieu dont le joueur ouvre l'inventaire local.
    InventoryLocation,
    /// Le joueur local est à terre (incapacité).
    LocalDowned,
    /// Les secours sont en route : le joueur mort va réapparaître.
    LocalRespawning,
    /// Le joueur local apparaît (connexion ou respawn).
    LocalSpawned,
    /// Soins complets (lit médical) : fin de l'incapacité.
    LocalHealed,
}

/// Groupes nommés que le motif d'un événement doit contenir.
pub fn required_groups(kind: LogEventKind) -> &'static [&'static str] {
    match kind {
        LogEventKind::LoadingScreenClosed => &["map"],
        LogEventKind::JoinPu => &["shard"],
        LogEventKind::JurisdictionEnter => &["name"],
        LogEventKind::TelemetryPort => &["port"],
        LogEventKind::Handle => &["handle"],
        LogEventKind::VehicleControlReleased => &["class"],
        LogEventKind::ActorDeath => &["victim", "killer"],
        LogEventKind::ActorDead => &["victim"],
        LogEventKind::ContractAccepted | LogEventKind::ContractEnded => &["mission"],
        LogEventKind::GameRules => &["rules"],
        LogEventKind::InventoryLocation => &["location"],
        LogEventKind::LoadingScreenOpened
        | LogEventKind::ArmisticeEnter
        | LogEventKind::ArmisticeLeave
        | LogEventKind::QuantumArrived
        | LogEventKind::LocalDeath
        | LogEventKind::LocalDowned
        | LogEventKind::LocalRespawning
        | LogEventKind::LocalSpawned
        | LogEventKind::LocalHealed => &[],
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RuleDef {
    pub id: String,
    pub pattern: String,
    pub event: LogEventKind,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct TelemetryPaths {
    pub locomotion: Option<String>,
    pub crew_role: Option<String>,
    pub vehicle_class: Option<String>,
    pub vehicle_type: Option<String>,
    pub is_landed: Option<String>,
    pub quantum_destination: Option<String>,
    pub quantum_eta_seconds: Option<String>,
    /// Saut quantique déduit d'une signature: vrai si toutes les conditions
    /// tiennent (la télémétrie n'a pas de champ « en quantum »). Vide = jamais.
    #[serde(default)]
    pub quantum_when: Vec<PathCondition>,
    /// État du saut quantique (5.0+). S'il est lisible, il fait foi : seul
    /// `*_TRAVELING` compte comme saut, la signature n'est plus consultée.
    #[serde(default)]
    pub quantum_state: Option<String>,
    /// Nom du siège occupé (repère les tourelles et le copilote).
    #[serde(default)]
    pub seat_name: Option<String>,
    /// Densité de l'atmosphère autour du vaisseau : 0 dans l'espace.
    #[serde(default)]
    pub atmospheric_density: Option<String>,
    /// État du train d'atterrissage.
    #[serde(default)]
    pub landing_gear: Option<String>,
    /// Liste des événements de jeu de la trame (mort, à terre, réapparition).
    #[serde(default)]
    pub events: Option<String>,
    pub uec_balance: Option<String>,
}

/// Le champ `path` vaut `is` (nom d'enum, `true`/`false`, texte ou nombre).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PathCondition {
    pub path: String,
    pub is: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ShipInfo {
    pub name: String,
    pub manufacturer: String,
    pub mfr_code: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RegionName {
    pub fr: String,
    pub en: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DataBundle {
    pub version: u32,
    pub log_rules: Vec<RuleDef>,
    pub telemetry_paths: TelemetryPaths,
    pub ships: HashMap<String, ShipInfo>,
    pub systems: HashMap<String, String>,
    pub regions: HashMap<String, RegionName>,
    /// Juridiction → système, pour le LIVE dont l'écran de chargement ne
    /// nomme pas le système (`pu`). Absent des anciens bundles.
    #[serde(default)]
    pub jurisdiction_systems: HashMap<String, String>,
    /// Règles de jeu (`gamerules`) hors univers → nom du mode affiché.
    #[serde(default)]
    pub game_modes: HashMap<String, String>,
    /// Code de carte de simulation (`EA_<carte>_<mode>`) → nom affiché.
    #[serde(default)]
    pub game_maps: HashMap<String, String>,
    /// Fragments (casse ignorée) des lieux d'inventaire situés en prison.
    #[serde(default)]
    pub prison_locations: Vec<String>,
    /// Code de lieu d'inventaire (`Stanton4_NewBabbage`) → nom affiché, quand
    /// le nom lisible déduit du code ne convient pas.
    #[serde(default)]
    pub location_names: HashMap<String, String>,
}

impl DataBundle {
    /// Parse et valide un bundle JSON.
    pub fn parse(json: &str) -> Result<DataBundle, DataError> {
        let bundle: DataBundle = serde_json::from_str(json)?;
        bundle.validate()?;
        Ok(bundle)
    }

    /// Bundle embarqué dans le binaire (toujours valide, vérifié par test).
    pub fn embedded() -> DataBundle {
        DataBundle::parse(include_str!("../../../data/sc-rpc-data.json"))
            .expect("embedded data bundle is valid")
    }

    fn validate(&self) -> Result<(), DataError> {
        if self.version < 1 {
            return Err(DataError::BadVersion);
        }
        for rule in &self.log_rules {
            let re = Regex::new(&rule.pattern).map_err(|source| DataError::BadRegex {
                rule: rule.id.clone(),
                source,
            })?;
            for &group in required_groups(rule.event) {
                if !re.capture_names().flatten().any(|n| n == group) {
                    return Err(DataError::MissingGroup {
                        rule: rule.id.clone(),
                        group,
                    });
                }
            }
        }
        let p = &self.telemetry_paths;
        let others = [
            ("locomotion", &p.locomotion),
            ("crew_role", &p.crew_role),
            ("vehicle_class", &p.vehicle_class),
            ("vehicle_type", &p.vehicle_type),
            ("is_landed", &p.is_landed),
            ("quantum_destination", &p.quantum_destination),
            ("quantum_eta_seconds", &p.quantum_eta_seconds),
            ("quantum_state", &p.quantum_state),
            ("seat_name", &p.seat_name),
            ("atmospheric_density", &p.atmospheric_density),
            ("landing_gear", &p.landing_gear),
            ("events", &p.events),
        ];
        for (field, path) in others {
            if path.as_deref().is_some_and(|s| s.contains("uec_balance")) {
                return Err(DataError::ForbiddenPath { field });
            }
        }
        if p.quantum_when
            .iter()
            .any(|c| c.path.contains("uec_balance"))
        {
            return Err(DataError::ForbiddenPath {
                field: "quantum_when",
            });
        }
        Ok(())
    }

    /// Nom affichable d'un vaisseau à partir de sa classe en jeu
    /// (suffixe d'entité `_\d{9,}$` ignoré). Repli : préfixe constructeur
    /// retiré, `_` remplacé par des espaces.
    pub fn ship_display(&self, class_name: &str) -> (String, Option<&ShipInfo>) {
        let base = strip_entity_id(class_name);
        if let Some(info) = self.ships.get(base) {
            return (info.name.clone(), Some(info));
        }
        let mut parts: Vec<&str> = base.split('_').collect();
        if parts.len() > 1 {
            parts.remove(0);
        }
        (parts.join(" "), None)
    }
}

/// Retire un suffixe `_` + au moins 9 chiffres.
fn strip_entity_id(s: &str) -> &str {
    match s.rfind('_') {
        Some(i) => {
            let digits = &s[i + 1..];
            if digits.len() >= 9 && digits.bytes().all(|b| b.is_ascii_digit()) {
                &s[..i]
            } else {
                s
            }
        }
        None => s,
    }
}
#[cfg(test)]
mod tests {
    use super::*;

    fn embedded_json() -> serde_json::Value {
        serde_json::from_str(include_str!("../../../data/sc-rpc-data.json")).unwrap()
    }

    #[test]
    fn embedded_bundle_is_valid() {
        DataBundle::parse(include_str!("../../../data/sc-rpc-data.json")).unwrap();
        assert_eq!(DataBundle::embedded().version, 1);
    }

    #[test]
    fn rejects_uec_balance_path_outside_its_field() {
        let mut v = embedded_json();
        v["telemetry_paths"]["locomotion"] = "actor.state.uec_balance".into();
        let err = DataBundle::parse(&v.to_string()).unwrap_err();
        assert!(matches!(err, DataError::ForbiddenPath { .. }));

        let mut v = embedded_json();
        v["telemetry_paths"]["uec_balance"] = "actor.state.uec_balance".into();
        assert!(DataBundle::parse(&v.to_string()).is_ok());

        let mut v = embedded_json();
        v["telemetry_paths"]["quantum_when"] =
            serde_json::json!([{ "path": "actor.state.uec_balance", "is": "0" }]);
        let err = DataBundle::parse(&v.to_string()).unwrap_err();
        assert!(matches!(
            err,
            DataError::ForbiddenPath {
                field: "quantum_when"
            }
        ));
    }

    #[test]
    fn quantum_when_is_optional_and_shipped() {
        let mut v = embedded_json();
        v["telemetry_paths"]
            .as_object_mut()
            .unwrap()
            .remove("quantum_when");
        let old = DataBundle::parse(&v.to_string()).unwrap();
        assert!(old.telemetry_paths.quantum_when.is_empty());
        assert_eq!(DataBundle::embedded().telemetry_paths.quantum_when.len(), 3);
    }

    #[test]
    fn rejects_rule_missing_named_group() {
        let mut v = embedded_json();
        let join = v["log_rules"]
            .as_array_mut()
            .unwrap()
            .iter_mut()
            .find(|r| r["id"] == "join_pu")
            .unwrap();
        join["pattern"] = "<Join PU> .*shard\\[([^\\]]+)\\]".into();
        let err = DataBundle::parse(&v.to_string()).unwrap_err();
        assert!(matches!(
            err,
            DataError::MissingGroup { group: "shard", .. }
        ));
    }

    #[test]
    fn rejects_bad_regex() {
        let mut v = embedded_json();
        v["log_rules"][0]["pattern"] = "(".into();
        let err = DataBundle::parse(&v.to_string()).unwrap_err();
        assert!(matches!(err, DataError::BadRegex { .. }));
    }

    #[test]
    fn rejects_version_zero_and_bad_json() {
        let mut v = embedded_json();
        v["version"] = 0.into();
        assert!(matches!(
            DataBundle::parse(&v.to_string()).unwrap_err(),
            DataError::BadVersion
        ));
        assert!(matches!(
            DataBundle::parse("{").unwrap_err(),
            DataError::Json(_)
        ));
    }

    #[test]
    fn required_groups_per_event() {
        assert_eq!(required_groups(LogEventKind::JoinPu), &["shard"]);
        assert!(required_groups(LogEventKind::QuantumArrived).is_empty());
    }

    #[test]
    fn ship_display_strips_entity_id_and_falls_back() {
        let d = DataBundle::embedded();
        let (name, info) = d.ship_display("RSI_Perseus_000000000123");
        assert_eq!(name, "Perseus");
        assert_eq!(info.unwrap().mfr_code, "rsi");
        let (name, info) = d.ship_display("XNAA_Unknown_Ship");
        assert_eq!(name, "Unknown Ship");
        assert!(info.is_none());
        assert_eq!(d.ship_display("Solo_123456789").0, "Solo");
    }
}

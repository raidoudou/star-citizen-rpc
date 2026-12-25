//! Replaceable data bundle (log rules, telemetry paths,
//! ships, systems, regions) and its validation.

use std::collections::{BTreeSet, HashMap};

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
    #[error("images.base_url must start with https:// and end with /")]
    BadImageUrl,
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
    /// A character dies: the victim and the killer (compared with the handle).
    ActorDeath,
    /// The local player's character dies.
    LocalDeath,
    /// A character enters the dead state (compared with the handle).
    ActorDead,
    ContractAccepted,
    /// Contract completed, failed or abandoned.
    ContractEnded,
    /// Game rules of the loaded level (`SC_Default`, `SC_Frontend`, EA modes).
    GameRules,
    /// Location whose local inventory the player opens.
    InventoryLocation,
    /// The city or station the player is at changes (0: none).
    LandingChanged,
    /// The local player is downed (incapacitated).
    LocalDowned,
    /// Emergency services are en route: the dead player is about to respawn.
    LocalRespawning,
    /// The local player spawns (connection or respawn).
    LocalSpawned,
    /// Full heal (medical bed): end of incapacitation.
    LocalHealed,
    /// The game starts no telemetry server: this build does not offer it.
    TelemetryUnavailable,
    /// The player boards a ship: the game joins them to its channel
    /// (`Drake Corsair : <owner>`).
    ShipChannelJoined,
    /// The player leaves the ship, and its channel.
    ShipChannelLeft,
    /// An event type of a newer app: its rules are skipped, so a newer data
    /// bundle stays usable.
    #[serde(other)]
    Unknown,
}

/// Named groups an event's pattern must contain.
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
        LogEventKind::LandingChanged => &["from", "to"],
        LogEventKind::ShipChannelJoined | LogEventKind::ShipChannelLeft => &["ship"],
        LogEventKind::Unknown
        | LogEventKind::LoadingScreenOpened
        | LogEventKind::ArmisticeEnter
        | LogEventKind::ArmisticeLeave
        | LogEventKind::QuantumArrived
        | LogEventKind::LocalDeath
        | LogEventKind::LocalDowned
        | LogEventKind::LocalRespawning
        | LogEventKind::LocalSpawned
        | LogEventKind::LocalHealed
        | LogEventKind::TelemetryUnavailable => &[],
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
    /// Quantum travel inferred from a signature: true if every condition
    /// holds (telemetry has no "in quantum" field). Empty = never.
    #[serde(default)]
    pub quantum_when: Vec<PathCondition>,
    /// Quantum travel state (5.0+). When readable it is authoritative: only
    /// `*_TRAVELING` counts as travel, and the signature is no longer checked.
    #[serde(default)]
    pub quantum_state: Option<String>,
    /// Name of the occupied seat (spots turrets and the copilot).
    #[serde(default)]
    pub seat_name: Option<String>,
    /// Atmosphere density around the ship: 0 in space.
    #[serde(default)]
    pub atmospheric_density: Option<String>,
    /// Landing gear state.
    #[serde(default)]
    pub landing_gear: Option<String>,
    /// The frame's list of game events (death, downed, respawn).
    #[serde(default)]
    pub events: Option<String>,
    /// The actor's health gauge (`current`, `max`): at 0, the player is dead,
    /// even when the game sends no death event.
    #[serde(default)]
    pub health: Option<String>,
    /// The actor's place, from the system down (5.0+): a list of messages
    /// with a `display_name` (`Nyx System`, `Nyx`, `Nyx I`).
    #[serde(default)]
    pub location: Option<String>,
    /// Display name of the jurisdiction the player is in (5.0+).
    #[serde(default)]
    pub jurisdiction: Option<String>,
    /// Whether the player is in an armistice zone (5.0+).
    #[serde(default)]
    pub armistice: Option<String>,
    /// Front end, loading or in game (5.0+).
    #[serde(default)]
    pub game_state: Option<String>,
    /// Game rules of the session (`SC_Default`, `EA_FreeFlight`...), when sent.
    #[serde(default)]
    pub game_mode: Option<String>,
    /// What the player operates: mining, salvage, combat... (5.0+).
    #[serde(default)]
    pub operator_mode: Option<String>,
    /// Details of the tracked contract: `title`, `objectives_completed`,
    /// `objectives_total`, `ends_at_unix_ms` (5.0+).
    #[serde(default)]
    pub contract: Option<String>,
    #[serde(default)]
    pub crime_stat: Option<String>,
    /// How drunk or drugged the actor is, 0 to 3 (5.0+).
    #[serde(default)]
    pub intoxication: Option<String>,
    /// Whether the pause menu is open (5.0+).
    #[serde(default)]
    pub menu_open: Option<String>,
    #[serde(default)]
    pub player_name: Option<String>,
    /// The actor's oxygen gauge (`current`, `max`): empty at death, the cause.
    #[serde(default)]
    pub oxygen: Option<String>,
    /// Air around the actor (5.0+), in atmospheres and °C: tells the inside
    /// of a ship from the outside.
    #[serde(default)]
    pub pressure: Option<String>,
    #[serde(default)]
    pub temperature: Option<String>,
    #[serde(default)]
    pub master_mode: Option<String>,
    #[serde(default)]
    pub vtol: Option<String>,
    #[serde(default)]
    pub speed: Option<String>,
    #[serde(default)]
    pub radar_altitude: Option<String>,
    /// Fuel and condition, as fractions from 0 to 1.
    #[serde(default)]
    pub hydrogen_fuel: Option<String>,
    #[serde(default)]
    pub quantum_fuel: Option<String>,
    #[serde(default)]
    pub hull: Option<String>,
    #[serde(default)]
    pub shields: Option<String>,
    /// Annunciators: lit when the ship is hit or a missile comes.
    #[serde(default)]
    pub hit_warning: Option<String>,
    #[serde(default)]
    pub missile_warning: Option<String>,
    /// Distance left in a quantum jump, in metres.
    #[serde(default)]
    pub quantum_distance: Option<String>,
    pub uec_balance: Option<String>,
}

/// The `path` field equals `is` (enum name, `true`/`false`, text or number).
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

/// Images hosted in the repository (`assets/game/`), sent to Discord as
/// URLs. Each list holds the lowercase keys that have a file: a key
/// missing from its list falls back to the Discord asset key. Photos
/// (`ships/`) are JPEG, the others PNG (transparency).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Images {
    /// `https://` URL of the folder, ending with `/`.
    pub base_url: String,
    /// Ship keys (`anvl_carrack`), in `ships/`; more photos of the same
    /// ship as `anvl_carrack-2`, `anvl_carrack-3`...
    #[serde(default)]
    pub ships: BTreeSet<String>,
    /// Manufacturer codes (`anvl`), in `manufacturers/`.
    #[serde(default)]
    pub manufacturers: BTreeSet<String>,
    /// Planets and moons (`hurston`, `nyx_i`), in `planets/`.
    #[serde(default)]
    pub planets: BTreeSet<String>,
    /// Generic images (`ship`, `onfoot`, `menu`, `logo`...), in `icons/`.
    #[serde(default)]
    pub icons: BTreeSet<String>,
    /// Cities and stations (`levski`, `pyro_gateway_nyx`), in `locations/`.
    #[serde(default)]
    pub locations: BTreeSet<String>,
    /// Jurisdiction logos (`peoples_alliance`, `hurston`), in `jurisdictions/`.
    #[serde(default)]
    pub jurisdictions: BTreeSet<String>,
}

impl Images {
    /// URL of `<folder>/<key>.<ext>` if the key is listed in that folder
    /// (`.jpg` for the photos of `ships/`, `.png` elsewhere).
    pub fn url(&self, folder: &str, key: &str) -> Option<String> {
        let (list, ext) = match folder {
            "ships" => (&self.ships, "jpg"),
            "manufacturers" => (&self.manufacturers, "png"),
            "planets" => (&self.planets, "png"),
            "icons" => (&self.icons, "png"),
            "locations" => (&self.locations, "jpg"),
            "jurisdictions" => (&self.jurisdictions, "png"),
            _ => return None,
        };
        list.contains(key)
            .then(|| format!("{}{folder}/{key}.{ext}", self.base_url))
    }

    /// Photo of a ship from its key, else of its base ship: the last
    /// `_part` is dropped until a listed key is found
    /// (`drak_cutlass_black_exec_military` → `drak_cutlass_black`).
    ///
    /// A ship may have more photos, listed as `<key>-2`, `<key>-3`... (a
    /// class name never gives a `-`): `pick` chooses one of them, the same
    /// one for the same `pick`.
    pub fn ship_url(&self, key: &str, pick: u64) -> Option<String> {
        let mut k = key;
        loop {
            if self.ships.contains(k) {
                let prefix = format!("{k}-");
                let extra: Vec<&String> = self
                    .ships
                    .range(prefix.clone()..)
                    .take_while(|v| v.starts_with(&prefix))
                    .filter(|v| {
                        let n = &v[prefix.len()..];
                        !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit())
                    })
                    .collect();
                let chosen = match (pick % (extra.len() as u64 + 1)) as usize {
                    0 => k,
                    n => extra[n - 1],
                };
                return self.url("ships", chosen);
            }
            k = &k[..k.rfind('_')?];
        }
    }
}

impl Images {
    /// Picture of a place shown by the game (`Levski`, `HUR-L1 Green Glade
    /// Station`, `Daymar`): a city or station photo, else a planet or moon.
    /// A gateway's photo carries its system (`pyro_gateway_nyx`); a numbered
    /// place falls back to its family (`People's Service Station Delta` →
    /// `peoples_service_station`).
    pub fn place_url(&self, name: &str, system: Option<&str>) -> Option<String> {
        let key = place_key(name);
        if key.is_empty() {
            return None;
        }
        if let Some(url) = system
            .map(place_key)
            .and_then(|s| self.url("locations", &format!("{key}_{s}")))
        {
            return Some(url);
        }
        if let Some(url) = self.url("planets", &key) {
            return Some(url);
        }
        let mut k = key.as_str();
        loop {
            if let Some(url) = self.url("locations", k) {
                return Some(url);
            }
            k = &k[..k.rfind('_')?];
        }
    }

    /// Logo of a jurisdiction as the game names it, the company's last
    /// words dropped until one is found (`Hurston Dynamics` → `hurston`).
    /// None for Ungoverned space, which has no logo.
    pub fn jurisdiction_url(&self, name: &str) -> Option<String> {
        let key = place_key(name);
        let mut k = key.as_str();
        loop {
            if k.is_empty() {
                return None;
            }
            if let Some(url) = self.url("jurisdictions", k) {
                return Some(url);
            }
            k = &k[..k.rfind('_')?];
        }
    }
}

/// Image key of a name: lowercase, spaces and dashes as `_`.
pub fn image_key(name: &str) -> String {
    name.trim().to_lowercase().replace([' ', '-'], "_")
}

/// Image key of a place name: lowercase, apostrophes dropped, any other
/// run of characters that is not a letter or digit as one `_`.
pub fn place_key(name: &str) -> String {
    let mut out = String::new();
    for c in name
        .to_lowercase()
        .chars()
        .filter(|c| !matches!(c, '\'' | '’'))
    {
        if c.is_ascii_alphanumeric() {
            out.push(c);
        } else if !out.is_empty() && !out.ends_with('_') {
            out.push('_');
        }
    }
    out.trim_end_matches('_').to_string()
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
    /// Jurisdiction → system, for LIVE, whose loading screen does not
    /// name the system (`pu`). Missing from older bundles.
    #[serde(default)]
    pub jurisdiction_systems: HashMap<String, String>,
    /// Game rules (`gamerules`) outside the universe → displayed mode name.
    #[serde(default)]
    pub game_modes: HashMap<String, String>,
    /// Simulation map code (`EA_<map>_<mode>`) → displayed name.
    #[serde(default)]
    pub game_maps: HashMap<String, String>,
    /// Fragments (case-insensitive) of inventory locations that are in prison.
    #[serde(default)]
    pub prison_locations: Vec<String>,
    /// Ground vehicles, as the start of their image key (`rsi_ursa`, or
    /// `grin` for the whole brand). The game sends no vehicle frame for them,
    /// and a pilot's seat alone does not tell them from a ship.
    #[serde(default)]
    pub ground_vehicles: Vec<String>,
    /// Inventory location code (`Stanton4_NewBabbage`) → displayed name, when
    /// the readable name derived from the code does not fit.
    #[serde(default)]
    pub location_names: HashMap<String, String>,
    /// Hosted images. Missing from older bundles: Discord asset keys only.
    #[serde(default)]
    pub images: Option<Images>,
}

impl DataBundle {
    /// Parses and validates a JSON bundle.
    pub fn parse(json: &str) -> Result<DataBundle, DataError> {
        let bundle: DataBundle = serde_json::from_str(json)?;
        bundle.validate()?;
        Ok(bundle)
    }

    /// Bundle embedded in the binary (always valid, checked by a test).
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
            ("health", &p.health),
            ("location", &p.location),
            ("jurisdiction", &p.jurisdiction),
            ("armistice", &p.armistice),
            ("game_state", &p.game_state),
            ("game_mode", &p.game_mode),
            ("operator_mode", &p.operator_mode),
            ("contract", &p.contract),
            ("crime_stat", &p.crime_stat),
            ("player_name", &p.player_name),
            ("intoxication", &p.intoxication),
            ("menu_open", &p.menu_open),
            ("oxygen", &p.oxygen),
            ("pressure", &p.pressure),
            ("temperature", &p.temperature),
            ("master_mode", &p.master_mode),
            ("vtol", &p.vtol),
            ("speed", &p.speed),
            ("radar_altitude", &p.radar_altitude),
            ("hydrogen_fuel", &p.hydrogen_fuel),
            ("quantum_fuel", &p.quantum_fuel),
            ("hull", &p.hull),
            ("shields", &p.shields),
            ("hit_warning", &p.hit_warning),
            ("missile_warning", &p.missile_warning),
            ("quantum_distance", &p.quantum_distance),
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
        if let Some(i) = &self.images {
            if !i.base_url.starts_with("https://") || !i.base_url.ends_with('/') {
                return Err(DataError::BadImageUrl);
            }
        }
        Ok(())
    }

    /// Display name of a ship from its in-game class
    /// (entity suffix `_\d{9,}$` ignored). Fallback: manufacturer prefix
    /// removed, `_` replaced with spaces.
    pub fn ship_display(&self, class_name: &str) -> (String, Option<&ShipInfo>) {
        let base = strip_entity_id(class_name);
        if let Some(info) = self.ships.get(base) {
            return (info.name.clone(), Some(info));
        }
        // `_SCItem` marks the game's item class (`ARGO_ATLS_PowerSuit_SCItem`).
        let mut parts: Vec<&str> = base
            .split('_')
            .filter(|p| !p.eq_ignore_ascii_case("SCItem"))
            .collect();
        // Seat names can be in capitals (`RSI_URSA_ROVER_SCITEM_SEAT_PILOT`).
        let class = parts.join("_");
        if let Some((_, info)) = self
            .ships
            .iter()
            .find(|(k, _)| k.eq_ignore_ascii_case(&class))
        {
            return (info.name.clone(), Some(info));
        }
        if parts.len() > 1 {
            parts.remove(0);
        }
        (parts.join(" "), None)
    }

    /// Whether a class is a known ground vehicle.
    pub fn is_ground_vehicle(&self, class_name: &str) -> bool {
        let key = DataBundle::ship_key(class_name);
        self.ground_vehicles.iter().any(|g| {
            key.strip_prefix(g.as_str())
                .is_some_and(|rest| rest.is_empty() || rest.starts_with('_'))
        })
    }

    /// Class of the ship a channel is named after (`Drake Corsair` →
    /// `DRAK_Corsair`): its name, after its manufacturer's first word or
    /// code. Variants sharing a name give their shortest class.
    pub fn ship_by_channel(&self, channel: &str) -> Option<&str> {
        self.ships
            .iter()
            .filter(|(_, info)| {
                channel
                    .strip_suffix(info.name.as_str())
                    .and_then(|p| p.strip_suffix(' '))
                    .is_some_and(|maker| {
                        let first = info.manufacturer.split(' ').next().unwrap_or_default();
                        // `C.O.` for Consolidated Outland.
                        let initials: String = info
                            .manufacturer
                            .split(' ')
                            .filter_map(|w| w.chars().next())
                            .flat_map(|c| [c, '.'])
                            .collect();
                        maker.eq_ignore_ascii_case(first)
                            || maker.eq_ignore_ascii_case(&initials)
                            || maker.eq_ignore_ascii_case(&info.mfr_code)
                            || maker.eq_ignore_ascii_case(&info.manufacturer)
                    })
            })
            .map(|(class, _)| class.as_str())
            .min_by_key(|class| (class.len(), *class))
    }

    /// Image key of a ship from its in-game class: entity suffix removed,
    /// lowercase (`ANVL_Carrack_000000000123` → `anvl_carrack`).
    pub fn ship_key(class_name: &str) -> String {
        image_key(strip_entity_id(class_name))
    }
}

/// Removes a suffix of `_` plus at least 9 digits.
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
    fn place_pictures() {
        assert_eq!(
            place_key("People's Service Station Delta"),
            "peoples_service_station_delta"
        );
        assert_eq!(place_key("Shubin SAL-2 "), "shubin_sal_2");
        let images = DataBundle::embedded().images.unwrap();
        let base = images.base_url.clone();
        let url = |n: &str, s: Option<&str>| images.place_url(n, s);
        assert_eq!(
            url("Pyro Gateway", Some("Nyx")),
            Some(format!("{base}locations/pyro_gateway_nyx.jpg"))
        );
        assert_eq!(
            url("Daymar", Some("Stanton")),
            Some(format!("{base}planets/daymar.png"))
        );
        assert_eq!(
            url("People's Service Station Delta", None),
            Some(format!("{base}locations/peoples_service_station.jpg"))
        );
        assert_eq!(url("Nowhere", None), None);
    }

    #[test]
    fn jurisdiction_logos() {
        let images = DataBundle::embedded().images.unwrap();
        let base = images.base_url.clone();
        let url = |n: &str| images.jurisdiction_url(n);
        let logo = |k: &str| Some(format!("{base}jurisdictions/{k}.png"));
        assert_eq!(url("People's Alliance"), logo("peoples_alliance"));
        assert_eq!(url("Hurston Dynamics"), logo("hurston"));
        assert_eq!(url("Crusader Industries"), logo("crusader"));
        assert_eq!(url("microTech"), logo("microtech"));
        assert_eq!(url("ArcCorp"), logo("arccorp"));
        assert_eq!(
            url("United Empire of Earth"),
            logo("united_empire_of_earth")
        );
        assert_eq!(url("Ungoverned"), None);
        assert_eq!(url("Green Imperial"), None);
        assert_eq!(url(""), None);
    }

    #[test]
    fn listed_images_exist() {
        let images = DataBundle::embedded().images.unwrap();
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/game");
        let folders = [
            ("ships", &images.ships, "jpg"),
            ("manufacturers", &images.manufacturers, "png"),
            ("planets", &images.planets, "png"),
            ("icons", &images.icons, "png"),
            ("locations", &images.locations, "jpg"),
            ("jurisdictions", &images.jurisdictions, "png"),
        ];
        for (folder, keys, ext) in folders {
            for k in keys {
                let f = dir.join(folder).join(format!("{k}.{ext}"));
                assert!(f.is_file(), "missing {}", f.display());
            }
        }
        // One more photo of a ship (`<key>-2`) needs the ship's first one.
        for k in &images.ships {
            if let Some((ship, n)) = k.split_once('-') {
                assert!(images.ships.contains(ship), "{k} without {ship}");
                assert!(n.parse::<u32>().is_ok_and(|n| n >= 2), "{k}");
            }
        }
    }

    #[test]
    fn embedded_bundle_is_valid() {
        DataBundle::parse(include_str!("../../../data/sc-rpc-data.json")).unwrap();
        assert_eq!(DataBundle::embedded().version, 18);
    }

    #[test]
    fn ursa_from_its_seat_name() {
        let d = DataBundle::embedded();
        // Seat name reported to CIG (starcitizen-sdk issue 21).
        let class = "RSI_URSA_ROVER_SCITEM";
        assert!(d.is_ground_vehicle(class));
        assert_eq!(d.ship_display(class).0, "Ursa");
        let photo = d.images.as_ref().unwrap();
        assert!(photo
            .ship_url(&DataBundle::ship_key(class), 0)
            .unwrap()
            .ends_with("/rsi_ursa_rover.jpg"));
        assert!(d.is_ground_vehicle("GRIN_MXC"));
        for ship in ["DRAK_Corsair", "ORIG_m60", "RSI_Perseus", "GRINX_Ship"] {
            assert!(!d.is_ground_vehicle(ship), "{ship}");
        }
        // Every entry names at least one vehicle of the table.
        for g in &d.ground_vehicles {
            let one = DataBundle {
                ground_vehicles: vec![g.clone()],
                ..d.clone()
            };
            assert!(d.ships.keys().any(|c| one.is_ground_vehicle(c)), "{g}");
        }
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
    fn ship_without_photo_falls_back_to_its_base_ship() {
        let images = DataBundle::embedded().images.unwrap();
        let base = &images.base_url;
        assert_eq!(
            images.ship_url("argo_atls_geo_collector_grad01", 0),
            Some(format!("{base}ships/argo_atls_geo.jpg"))
        );
        // Its own photo first.
        assert_eq!(
            images.ship_url("drak_cutlass_black_exec_stealth", 0),
            Some(format!("{base}ships/drak_cutlass_black_exec_stealth.jpg"))
        );
        assert_eq!(images.ship_url("drak_unknown_ship", 0), None);
        assert_eq!(images.ship_url("", 0), None);
    }

    #[test]
    fn ship_with_several_photos_shows_one_of_them() {
        let mut images = DataBundle::embedded().images.unwrap();
        let base = images.base_url.clone();
        // The last two are not photos of the Corsair: no number, another ship.
        for k in [
            "drak_corsair-2",
            "drak_corsair-3",
            "drak_corsair-old",
            "drak_corsair_x-2",
        ] {
            images.ships.insert(k.into());
        }
        let url = |pick| images.ship_url("drak_corsair", pick).unwrap();
        assert_eq!(url(0), format!("{base}ships/drak_corsair.jpg"));
        assert_eq!(url(1), format!("{base}ships/drak_corsair-2.jpg"));
        assert_eq!(url(2), format!("{base}ships/drak_corsair-3.jpg"));
        assert_eq!(url(3), url(0));
        // A variant without photo picks among its base ship's.
        assert_eq!(
            images.ship_url("drak_corsair_collector_military", 4),
            Some(format!("{base}ships/drak_corsair-2.jpg"))
        );
        // A ship with one photo always shows it.
        assert_eq!(
            images.ship_url("rsi_perseus", 7),
            Some(format!("{base}ships/rsi_perseus.jpg"))
        );
    }

    #[test]
    fn images_are_optional_and_need_https_folder() {
        let mut v = embedded_json();
        v.as_object_mut().unwrap().remove("images");
        assert!(DataBundle::parse(&v.to_string()).unwrap().images.is_none());

        for bad in ["http://example.com/", "https://example.com/assets"] {
            let mut v = embedded_json();
            v["images"]["base_url"] = bad.into();
            assert!(matches!(
                DataBundle::parse(&v.to_string()).unwrap_err(),
                DataError::BadImageUrl
            ));
        }
        assert_eq!(
            DataBundle::ship_key("ANVL_Carrack_000000000123"),
            "anvl_carrack"
        );
        assert_eq!(image_key("Port Tressler"), "port_tressler");
    }

    #[test]
    fn required_groups_per_event() {
        assert_eq!(required_groups(LogEventKind::JoinPu), &["shard"]);
        assert!(required_groups(LogEventKind::QuantumArrived).is_empty());
    }

    #[test]
    fn ship_from_its_channel_name() {
        let d = DataBundle::embedded();
        assert_eq!(d.ship_by_channel("Drake Corsair"), Some("DRAK_Corsair"));
        // Channels seen in game (LIVE 5.0).
        for channel in [
            "Aegis Sabre Raven EX",
            "Anvil HM6 Auxilia",
            "C.O. Mustang Alpha",
            "Drake Clipper",
            "Drake Cutter Rambler",
            "Drake Golem OX",
            "Drake Marauder",
            "Gatac Hyun",
            "Kruger L-22 Alpha Wolf",
            "Kruger S-65 Stingray",
            "Origin 85X Limited",
            "Origin M60",
            "RSI Galaxy",
            "RSI Skylark",
        ] {
            assert!(d.ship_by_channel(channel).is_some(), "{channel}");
        }
        assert_eq!(
            d.ship_by_channel("Drake Cutlass Black"),
            Some("DRAK_Cutlass_Black")
        );
        // Wrong maker, unknown ship, or a channel of another kind.
        assert_eq!(d.ship_by_channel("Anvil Corsair"), None);
        assert_eq!(d.ship_by_channel("Drake Nonexistent"), None);
        assert_eq!(d.ship_by_channel("Corsair"), None);
        assert_eq!(d.ship_by_channel("Party"), None);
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
        assert_eq!(
            d.ship_display("ARGO_ATLS_PowerSuit_SCItem_000000000123").0,
            "ATLS PowerSuit"
        );
    }
}

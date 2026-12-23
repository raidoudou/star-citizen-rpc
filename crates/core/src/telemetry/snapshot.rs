//! Telemetry snapshot, read through configurable paths in a dynamic message.

use std::borrow::Cow;
use std::time::{Duration, SystemTime};

use prost_reflect::{DynamicMessage, Kind, ReflectMessage, Value};

use crate::data::{PathCondition, TelemetryPaths};
use crate::state::{
    Activity, Air, Contract, CrewRole, FlightPhase, Location, MasterMode, OperatorMode, Quantum,
    VehicleKind, VehicleStatus,
};

/// Density above which we are in an atmosphere. Measured in game:
/// ~2e-10 in space (not 0), 0.028 when entering microTech's.
const ATMOSPHERE_MIN_DENSITY: f64 = 0.001;

/// One-off player event, carried by a single frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GameSignal {
    /// Spawn or respawn.
    Spawned,
    Downed,
    Dead,
}

/// Life read from the health gauge: steady while it holds, unlike a signal.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Vitals {
    Alive,
    /// Health at 0: the game does not always send a death event.
    Dead,
}

/// Where the game is (5.0+).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GameState {
    FrontEnd,
    Loading,
    InGame,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct TelemetrySnapshot {
    pub game_state: Option<GameState>,
    /// Game rules of the session, as sent (`SC_Default`, `EA_FreeFlight`...).
    pub game_mode: Option<String>,
    pub location: Option<Location>,
    pub air: Option<Air>,
    pub operator: Option<OperatorMode>,
    pub contract: Option<Contract>,
    pub crime_stat: Option<u32>,
    pub intoxication: Option<u32>,
    pub menu_open: bool,
    pub player_name: Option<String>,
    /// The oxygen gauge is empty.
    pub out_of_oxygen: bool,
    pub vehicle_status: Option<VehicleStatus>,
    pub vitals: Option<Vitals>,
    pub activity: Option<Activity>,
    pub crew_role: Option<CrewRole>,
    pub vehicle_class: Option<String>,
    pub vehicle_kind: Option<VehicleKind>,
    pub quantum: Option<Quantum>,
    pub flight: Option<FlightPhase>,
    pub signals: Vec<GameSignal>,
    /// Planet (or other body) the player is at, from the 5.0 location.
    pub body: Option<String>,
    pub uec_balance: Option<i64>,
}

/// Walks down to the parent message of the last segment; `None` if a hop is missing.
fn resolve<'a, 'p>(
    msg: &'a DynamicMessage,
    dotted: &'p str,
) -> Option<(&'a DynamicMessage, &'p str)> {
    let mut parts = dotted.split('.');
    let mut last = parts.next()?;
    let mut cur = msg;
    for next in parts {
        if !cur.has_field_by_name(last) {
            return None;
        }
        cur = match cur.get_field_by_name(last)? {
            Cow::Borrowed(Value::Message(m)) => m,
            _ => return None,
        };
        last = next;
    }
    Some((cur, last))
}

/// Value at the given path; `None` if the path is unknown or the field is unset.
pub fn get_path<'a>(msg: &'a DynamicMessage, dotted: &str) -> Option<Cow<'a, Value>> {
    let (parent, name) = resolve(msg, dotted)?;
    if !parent.has_field_by_name(name) {
        return None;
    }
    parent.get_field_by_name(name)
}

/// Name of the enum value at the given path.
fn enum_name_at(msg: &DynamicMessage, dotted: &str) -> Option<String> {
    let (parent, name) = resolve(msg, dotted)?;
    let field = parent.descriptor().get_field_by_name(name)?;
    let Kind::Enum(ed) = field.kind() else {
        return None;
    };
    let value = get_path(msg, dotted)?;
    let Value::EnumNumber(n) = value.as_ref() else {
        return None;
    };
    ed.get_value(*n).map(|v| v.name().to_owned())
}

fn path_of(opt: &Option<String>) -> Option<&str> {
    opt.as_deref().filter(|p| !p.is_empty())
}

fn string_at(msg: &DynamicMessage, path: &Option<String>) -> Option<String> {
    let value = get_path(msg, path_of(path)?)?;
    match value.as_ref() {
        Value::String(s) if !s.is_empty() => Some(s.clone()),
        _ => None,
    }
}

fn bool_at(msg: &DynamicMessage, path: &Option<String>) -> Option<bool> {
    match get_path(msg, path_of(path)?)?.as_ref() {
        Value::Bool(b) => Some(*b),
        _ => None,
    }
}

fn number_at(msg: &DynamicMessage, path: &Option<String>) -> Option<f64> {
    let value = get_path(msg, path_of(path)?)?;
    match value.as_ref() {
        Value::F64(f) => Some(*f),
        Value::F32(f) => Some(f64::from(*f)),
        Value::I32(i) => Some(f64::from(*i)),
        Value::I64(i) => Some(*i as f64),
        Value::U32(i) => Some(f64::from(*i)),
        Value::U64(i) => Some(*i as f64),
        _ => None,
    }
}

/// Truncates to the second: the arrival time does not move on every frame.
fn whole_seconds(t: SystemTime) -> SystemTime {
    t.duration_since(SystemTime::UNIX_EPOCH)
        .map(|d| SystemTime::UNIX_EPOCH + Duration::from_secs(d.as_secs()))
        .unwrap_or(t)
}

/// Whether the message's schema has a field at this path, sent or not.
fn in_schema(msg: &DynamicMessage, dotted: &str) -> bool {
    let mut desc = msg.descriptor();
    let mut parts = dotted.split('.').peekable();
    while let Some(part) = parts.next() {
        let Some(field) = desc.get_field_by_name(part) else {
            return false;
        };
        if parts.peek().is_none() {
            return true;
        }
        let Kind::Message(next) = field.kind() else {
            return false;
        };
        desc = next;
    }
    false
}

fn enum_at(msg: &DynamicMessage, path: &Option<String>) -> Option<String> {
    enum_name_at(msg, path_of(path)?)
}

/// Field value as text, default value included (proto3 does not send
/// `false` or `0`). `None` if an intermediate message is missing.
fn text_at(msg: &DynamicMessage, dotted: &str) -> Option<String> {
    let (parent, name) = resolve(msg, dotted)?;
    let field = parent.descriptor().get_field_by_name(name)?;
    let value = parent.get_field_by_name(name)?;
    Some(match (value.as_ref(), field.kind()) {
        (Value::EnumNumber(n), Kind::Enum(ed)) => ed.get_value(*n)?.name().to_owned(),
        (Value::Bool(b), _) => b.to_string(),
        (Value::String(s), _) => s.clone(),
        (Value::I32(i), _) => i.to_string(),
        (Value::I64(i), _) => i.to_string(),
        (Value::U32(i), _) => i.to_string(),
        (Value::U64(i), _) => i.to_string(),
        (Value::F32(f), _) => f.to_string(),
        (Value::F64(f), _) => f.to_string(),
        _ => return None,
    })
}

/// Number at the given path, 0 included when the field is not sent;
/// `None` if an intermediate message is missing.
fn number_or_default(msg: &DynamicMessage, path: &Option<String>) -> Option<f64> {
    text_at(msg, path_of(path)?)?.parse().ok()
}

/// Alive or dead from the health gauge (`current` is not sent at 0).
/// `None` without a gauge or a maximum (menu, loading).
fn vitals_at(msg: &DynamicMessage, path: &Option<String>) -> Option<Vitals> {
    let gauge = path_of(path)?;
    number_at(msg, &Some(format!("{gauge}.max"))).filter(|m| *m > 0.0)?;
    let current = number_or_default(msg, &Some(format!("{gauge}.current")))?;
    Some(if current > 0.0 {
        Vitals::Alive
    } else {
        Vitals::Dead
    })
}

/// Air around the actor. A value at 0 is not sent: read as 0 as long as its
/// message is there.
fn air_at(msg: &DynamicMessage, paths: &TelemetryPaths) -> Option<Air> {
    Some(Air {
        pressure: number_or_default(msg, &paths.pressure)?,
        temperature: number_or_default(msg, &paths.temperature)?,
    })
}

fn signals_at(msg: &DynamicMessage, path: &Option<String>) -> Vec<GameSignal> {
    let Some(list) = path_of(path).and_then(|p| get_path(msg, p)) else {
        return Vec::new();
    };
    let Value::List(items) = list.as_ref() else {
        return Vec::new();
    };
    items
        .iter()
        .filter_map(|item| {
            let Value::Message(ev) = item else {
                return None;
            };
            let name = text_at(ev, "type")?;
            if name.ends_with("_ACTOR_DEAD") {
                Some(GameSignal::Dead)
            } else if name.ends_with("_ACTOR_DOWNED") {
                Some(GameSignal::Downed)
            } else if name.ends_with("_ACTOR_SPAWN") || name.ends_with("_ACTOR_RESPAWN") {
                Some(GameSignal::Spawned)
            } else {
                None
            }
        })
        .collect()
}

/// The body orbiting the star (planet, its moons and stations included):
/// the first level of the location below the system and the star. Seen in
/// game on 5.0: `NyxSolarSystem` › `NyxStar` › `Nyx1` (display `Nyx I`).
fn body_at(msg: &DynamicMessage, path: &Option<String>) -> Option<String> {
    let list = get_path(msg, path_of(path)?)?;
    let Value::List(items) = list.as_ref() else {
        return None;
    };
    items.iter().find_map(|item| {
        let Value::Message(level) = item else {
            return None;
        };
        let id = text_at(level, "id").unwrap_or_default();
        if id.ends_with("SolarSystem") || id.ends_with("Star") {
            return None;
        }
        text_at(level, "display_name").filter(|n| !n.trim().is_empty())
    })
}

/// The location from the system down: the star level is left out and the
/// system loses its " System" (`Nyx System` › `Nyx` › `Nyx I` → `Nyx`, `Nyx I`).
fn location_at(msg: &DynamicMessage, paths: &TelemetryPaths) -> Option<Location> {
    let list = get_path(msg, path_of(&paths.location)?)?;
    let Value::List(items) = list.as_ref() else {
        return None;
    };
    let chain: Vec<String> = items
        .iter()
        .filter_map(|item| {
            let Value::Message(level) = item else {
                return None;
            };
            let id = text_at(level, "id").unwrap_or_default();
            if id.ends_with("Star") {
                return None;
            }
            let name = text_at(level, "display_name")?;
            let name = name.trim();
            let name = name.strip_suffix(" System").unwrap_or(name).trim();
            (!name.is_empty()).then(|| name.to_string())
        })
        .collect();
    if chain.is_empty() {
        return None;
    }
    Some(Location {
        chain,
        jurisdiction: string_at(msg, &paths.jurisdiction).filter(|j| !j.trim().is_empty()),
        armistice: path_of(&paths.armistice)
            .and_then(|p| text_at(msg, p))
            .is_some_and(|v| v == "true"),
    })
}

fn game_state_at(msg: &DynamicMessage, path: &Option<String>) -> Option<GameState> {
    let name = enum_at(msg, path)?;
    if name.ends_with("_FRONT_END") {
        Some(GameState::FrontEnd)
    } else if name.ends_with("_LOADING") {
        Some(GameState::Loading)
    } else if name.ends_with("_IN_GAME") {
        Some(GameState::InGame)
    } else {
        None
    }
}

fn operator_at(msg: &DynamicMessage, path: &Option<String>) -> Option<OperatorMode> {
    let name = enum_at(msg, path)?;
    let modes = [
        ("_COMBAT", OperatorMode::Combat),
        ("_TURRET", OperatorMode::Turret),
        ("_MISSILE", OperatorMode::Missile),
        ("_SCANNING", OperatorMode::Scanning),
        ("_MINING", OperatorMode::Mining),
        ("_SALVAGE", OperatorMode::Salvage),
        ("_REFUEL", OperatorMode::Refuel),
    ];
    modes
        .into_iter()
        .find_map(|(suffix, mode)| name.ends_with(suffix).then_some(mode))
}

/// The tracked contract, from its `details` message.
fn contract_at(msg: &DynamicMessage, path: &Option<String>) -> Option<Contract> {
    let details = get_path(msg, path_of(path)?)?;
    let Value::Message(d) = details.as_ref() else {
        return None;
    };
    let title = text_at(d, "title").filter(|t| !t.trim().is_empty())?;
    let count = |field: &str| text_at(d, field).and_then(|v| v.parse().ok()).unwrap_or(0);
    let ends_at = get_path(d, "ends_at_unix_ms")
        .and_then(|v| match v.as_ref() {
            Value::I64(ms) => u64::try_from(*ms).ok().filter(|ms| *ms > 0),
            _ => None,
        })
        .map(|ms| SystemTime::UNIX_EPOCH + Duration::from_millis(ms));
    Some(Contract {
        title: title.trim().to_string(),
        giver: text_at(d, "giver_name")
            .map(|g| g.trim().to_string())
            .filter(|g| !g.is_empty()),
        objectives_done: count("objectives_completed"),
        objectives_total: count("objectives_total"),
        ends_at,
    })
}

/// The tracked contract kept between frames: the game sends its details only
/// once per revision, then just the revision while it stays tracked.
#[derive(Debug, Default)]
pub struct ContractLatch {
    held: Option<Contract>,
}

impl ContractLatch {
    /// The contract to show after this frame. `sent` is what the frame itself
    /// carried. A frame that tracks nothing forgets it; a new revision keeps
    /// the old details until its own arrive.
    pub fn absorb(
        &mut self,
        msg: &DynamicMessage,
        paths: &TelemetryPaths,
        sent: Option<Contract>,
    ) -> Option<Contract> {
        let path = path_of(&paths.contract)?;
        let tracked = path
            .rsplit_once('.')
            .and_then(|(parent, _)| get_path(msg, parent))
            .is_some_and(|v| match v.as_ref() {
                // Revision 0: no contract.
                Value::Message(m) => text_at(m, "revision").is_none_or(|r| r != "0"),
                _ => false,
            });
        if !tracked {
            self.held = None;
        } else if get_path(msg, path).is_some() {
            self.held = sent;
        }
        self.held.clone()
    }
}

/// The gauge has a maximum and its current value (not sent at 0) is 0.
fn gauge_empty(msg: &DynamicMessage, path: &Option<String>) -> bool {
    let Some(gauge) = path_of(path) else {
        return false;
    };
    number_at(msg, &Some(format!("{gauge}.max"))).is_some_and(|m| m > 0.0)
        && number_or_default(msg, &Some(format!("{gauge}.current"))).is_some_and(|c| c <= 0.0)
}

/// Rounded to the nearest `step`. A value too large for a `u32` is no reading:
/// the radar altitude is the largest `float` (3.4e38) with no ground below.
fn rounded(v: f64, step: f64) -> Option<u32> {
    let r = (v.abs() / step).round() * step;
    (r < f64::from(u32::MAX)).then_some(r as u32)
}

/// A fraction from 0 to 1 as a percentage rounded to 5. Any other value is
/// not a fraction: its scale is unknown, so it is left out.
fn percent(v: Option<f64>) -> Option<u8> {
    v.filter(|v| (0.0..=1.0).contains(v))
        .map(|v| ((v * 20.0).round() * 5.0) as u8)
}

fn lit(msg: &DynamicMessage, path: &Option<String>) -> bool {
    enum_at(msg, path).is_some_and(|n| n.contains("_MINOR_") || n.contains("_MAJOR_"))
}

fn vehicle_status_at(msg: &DynamicMessage, paths: &TelemetryPaths) -> VehicleStatus {
    let master_mode = enum_at(msg, &paths.master_mode).and_then(|n| {
        if n.ends_with("_NAVIGATION") {
            Some(MasterMode::Nav)
        } else if n.ends_with("_SCM") {
            Some(MasterMode::Scm)
        } else if n.ends_with("_STEALTH") {
            Some(MasterMode::Stealth)
        } else {
            None
        }
    });
    let vtol = enum_at(msg, &paths.vtol)
        .is_some_and(|n| n.ends_with("_DEPLOYING") || n.ends_with("_DEPLOYED"));
    VehicleStatus {
        master_mode,
        vtol,
        under_fire: lit(msg, &paths.hit_warning) || lit(msg, &paths.missile_warning),
        speed: number_or_default(msg, &paths.speed).and_then(|v| rounded(v, 10.0)),
        altitude: number_or_default(msg, &paths.radar_altitude).and_then(|v| rounded(v, 50.0)),
        hydrogen: percent(number_at(msg, &paths.hydrogen_fuel)),
        quantum_fuel: percent(number_at(msg, &paths.quantum_fuel)),
        hull: percent(number_at(msg, &paths.hull)),
        shields: percent(number_at(msg, &paths.shields)),
    }
}

/// The seat name refines the role reported by the game.
fn refine_role(role: CrewRole, seat: Option<&str>) -> CrewRole {
    let seat = seat.unwrap_or_default().to_ascii_lowercase();
    if seat.contains("turret") {
        CrewRole::Turret
    } else if seat.contains("copilot") || seat.contains("co_pilot") {
        CrewRole::Copilot
    } else {
        role
    }
}

/// Vehicle class from a seat name: `GRIN_UTV_Seat_Driver_<id>` → `GRIN_UTV`.
fn vehicle_of_seat(seat: &str) -> Option<String> {
    let at = seat.to_ascii_lowercase().find("_seat_")?;
    (at > 0).then(|| seat[..at].to_string())
}

/// Post from a seat name, when the game reports no crew role.
fn role_of_seat(seat: Option<&str>) -> CrewRole {
    let seat = seat.unwrap_or_default().to_ascii_lowercase();
    if seat.contains("driver") || seat.contains("pilot") {
        CrewRole::Pilot
    } else {
        CrewRole::Crew
    }
}

fn signature_matches(msg: &DynamicMessage, when: &[PathCondition]) -> bool {
    !when.is_empty()
        && when
            .iter()
            .all(|c| text_at(msg, &c.path).is_some_and(|v| v == c.is))
}

pub fn snapshot(msg: &DynamicMessage, paths: &TelemetryPaths, read_uec: bool) -> TelemetrySnapshot {
    let locomotion = enum_at(msg, &paths.locomotion);
    let crew_role = enum_at(msg, &paths.crew_role).and_then(|n| {
        if n.ends_with("_PILOT") {
            Some(CrewRole::Pilot)
        } else if n.ends_with("_GUNNER") {
            Some(CrewRole::Gunner)
        } else if n.ends_with("_CREW") {
            Some(CrewRole::Crew)
        } else {
            None
        }
    });
    let seat = string_at(msg, &paths.seat_name);
    let seated = locomotion
        .as_deref()
        .is_some_and(|n| n.ends_with("_SEATED"));
    let vehicle_class = string_at(msg, &paths.vehicle_class);
    // Readings only come with the vehicle frame.
    let vehicle_status = vehicle_class
        .as_ref()
        .map(|_| vehicle_status_at(msg, paths));
    // Ground vehicles send no vehicle frame at all (seen with the Greycat UTV):
    // the seat name, `GRIN_UTV_Seat_Driver_<id>`, still gives the class and post.
    let seat_vehicle = seat
        .as_deref()
        .filter(|_| seated && vehicle_class.is_none())
        .and_then(vehicle_of_seat);
    let crew_role = crew_role
        .or_else(|| seat_vehicle.as_ref().map(|_| role_of_seat(seat.as_deref())))
        .map(|r| refine_role(r, seat.as_deref()));
    let vehicle_kind = enum_at(msg, &paths.vehicle_type).and_then(|n| {
        if n.ends_with("_SPACESHIP") {
            Some(VehicleKind::Spaceship)
        } else if n.ends_with("_GROUND") {
            Some(VehicleKind::Ground)
        } else if n.ends_with("_GRAVLEV") {
            Some(VehicleKind::Gravlev)
        } else if n.ends_with("_BOAT") {
            Some(VehicleKind::Boat)
        } else {
            None
        }
    });
    // Ground vehicles have drivers: a pilot's seat is a ship's, whose
    // vehicle frame comes a moment later ("Drives a Corsair" meanwhile).
    let pilot_seat = seat
        .as_deref()
        .is_some_and(|s| s.to_ascii_lowercase().contains("pilot"));
    let vehicle_kind = vehicle_kind.or(seat_vehicle
        .as_ref()
        .filter(|_| !pilot_seat)
        .map(|_| VehicleKind::Ground));
    let vehicle_class = vehicle_class.or(seat_vehicle);
    let landed = bool_at(msg, &paths.is_landed).unwrap_or(false);

    let activity = locomotion.and_then(|n| {
        if n.ends_with("_ON_FOOT") {
            Some(Activity::OnFoot)
        } else if n.ends_with("_EVA") {
            Some(Activity::Eva)
        } else if n.ends_with("_SEATED") {
            match vehicle_kind? {
                VehicleKind::Spaceship if landed => Some(Activity::Landed),
                VehicleKind::Spaceship => Some(Activity::Flying),
                _ => Some(Activity::InGroundVehicle),
            }
        } else {
            None
        }
    });

    let destination = string_at(msg, &paths.quantum_destination).filter(|d| !d.trim().is_empty());
    let eta = number_at(msg, &paths.quantum_eta_seconds)
        .filter(|s| s.is_finite() && *s >= 0.0)
        .and_then(|s| Duration::try_from_secs_f64(s.round()).ok())
        .map(|d| whole_seconds(SystemTime::now()) + d);
    // When the schema has the jump state (5.0+), it is authoritative: a chosen
    // destination or a spool is not a jump. The state counts even when it is not
    // sent (proto3 default, or no `quantum_travel` block): the destination stays
    // set after arrival or an aborted jump, so it must not revive the trip.
    // Without that field in the schema (4.x), the annunciator signature.
    let in_quantum = match path_of(&paths.quantum_state).filter(|p| in_schema(msg, p)) {
        Some(state) => text_at(msg, state).is_some_and(|s| s.ends_with("_TRAVELING")),
        None => {
            destination.is_some() || eta.is_some() || signature_matches(msg, &paths.quantum_when)
        }
    };
    let quantum = in_quantum.then(|| Quantum {
        destination,
        eta,
        since: None,
        distance_m: number_at(msg, &paths.quantum_distance)
            .filter(|d| d.is_finite() && *d > 0.0)
            .map(|d| d as u64),
    });

    let flight = if activity == Some(Activity::Flying) {
        let gear = enum_at(msg, &paths.landing_gear).unwrap_or_default();
        if gear.ends_with("_DEPLOYING") || gear.ends_with("_DEPLOYED") {
            Some(FlightPhase::Landing)
        } else {
            number_or_default(msg, &paths.atmospheric_density).map(|d| {
                if d > ATMOSPHERE_MIN_DENSITY {
                    FlightPhase::Atmosphere
                } else {
                    FlightPhase::Space
                }
            })
        }
    } else {
        None
    };

    let uec_balance = if read_uec {
        path_of(&paths.uec_balance)
            .and_then(|p| get_path(msg, p))
            .and_then(|v| match v.as_ref() {
                Value::I64(i) => Some(*i),
                Value::I32(i) => Some(i64::from(*i)),
                Value::U32(i) => Some(i64::from(*i)),
                Value::U64(i) => i64::try_from(*i).ok(),
                _ => None,
            })
    } else {
        None
    };

    TelemetrySnapshot {
        game_state: game_state_at(msg, &paths.game_state),
        game_mode: string_at(msg, &paths.game_mode),
        location: location_at(msg, paths),
        air: air_at(msg, paths),
        operator: operator_at(msg, &paths.operator_mode),
        contract: contract_at(msg, &paths.contract),
        crime_stat: number_or_default(msg, &paths.crime_stat).map(|n| n as u32),
        intoxication: number_or_default(msg, &paths.intoxication).map(|n| n as u32),
        menu_open: bool_at(msg, &paths.menu_open).unwrap_or(false),
        player_name: string_at(msg, &paths.player_name).filter(|n| !n.trim().is_empty()),
        out_of_oxygen: gauge_empty(msg, &paths.oxygen),
        vehicle_status,
        vitals: vitals_at(msg, &paths.health),
        activity,
        crew_role,
        vehicle_class,
        vehicle_kind,
        quantum,
        flight,
        signals: signals_at(msg, &paths.events),
        body: body_at(msg, &paths.location),
        uec_balance,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::{PathCondition, TelemetryPaths};
    use crate::telemetry::schema::STREAM_RESPONSE;
    use prost_reflect::DescriptorPool;

    fn pool() -> DescriptorPool {
        let root = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/proto");
        let set =
            protox::compile(["sc/game/telemetry/v1/telemetry_fixture.proto"], [root]).unwrap();
        DescriptorPool::from_file_descriptor_set(set).unwrap()
    }

    fn paths() -> TelemetryPaths {
        TelemetryPaths {
            locomotion: Some("actor.state.locomotion".into()),
            crew_role: Some("actor.state.crew_role".into()),
            vehicle_class: Some("vehicle.state.class_name".into()),
            vehicle_type: Some("vehicle.state.type".into()),
            is_landed: Some("vehicle.state.flight.state.is_landed".into()),
            quantum_destination: Some(QT_DEST.into()),
            quantum_eta_seconds: Some(QT_ETA.into()),
            quantum_state: Some(QT_STATE.into()),
            quantum_when: vec![
                cond(
                    "vehicle.state.annunciators.thr",
                    "ANNUNCIATOR_STATE_MAJOR_ON",
                ),
                cond("vehicle.state.flight.settings.ifcs_esp.active", "false"),
                cond("vehicle.state.flight.settings.ifcs_g_safe.active", "false"),
            ],
            seat_name: Some("actor.state.seat_name".into()),
            atmospheric_density: Some(
                "vehicle.state.flight.instruments.atmospheric_density".into(),
            ),
            landing_gear: Some("vehicle.state.flight.state.gear".into()),
            events: Some("events.events".into()),
            health: Some("actor.vitals.health".into()),
            location: Some("actor.state.location.hierarchy".into()),
            uec_balance: Some("actor.state.uec_balance".into()),
            ..TelemetryPaths::default()
        }
    }

    /// Sets `value` at the given path, creating intermediate messages.
    fn set_path(msg: &mut DynamicMessage, dotted: &str, value: Value) {
        let parts: Vec<&str> = dotted.split('.').collect();
        let mut cur = msg;
        for p in &parts[..parts.len() - 1] {
            let field = cur.descriptor().get_field_by_name(p).unwrap();
            let Kind::Message(md) = field.kind() else {
                panic!("{p} is not a message")
            };
            if !cur.has_field_by_name(p) {
                cur.set_field_by_name(p, Value::Message(DynamicMessage::new(md)));
            }
            let Some(Value::Message(next)) = cur.get_field_by_name_mut(p) else {
                panic!()
            };
            cur = next;
        }
        cur.set_field_by_name(parts[parts.len() - 1], value);
    }

    /// Enum value by name, for the field at the given path.
    fn enum_value(msg: &DynamicMessage, dotted: &str, name: &str) -> Value {
        let (parent, field) = dotted.rsplit_once('.').unwrap();
        let mut d = msg.descriptor();
        for p in parent.split('.') {
            let Kind::Message(md) = d.get_field_by_name(p).unwrap().kind() else {
                panic!()
            };
            d = md;
        }
        let Kind::Enum(ed) = d.get_field_by_name(field).unwrap().kind() else {
            panic!()
        };
        Value::EnumNumber(ed.get_value_by_name(name).unwrap().number())
    }

    fn flying() -> DynamicMessage {
        build(
            SEATED,
            PILOT,
            Some((
                "DRAK_Cutter_Rambler_975294510560",
                "VEHICLE_TYPE_SPACESHIP",
                false,
            )),
            0,
        )
    }

    const DENSITY: &str = "vehicle.state.flight.instruments.atmospheric_density";
    const GEAR: &str = "vehicle.state.flight.state.gear";

    #[test]
    fn flight_phase_from_atmosphere_and_gear() {
        // Instruments absents : phase inconnue.
        assert_eq!(snapshot(&flying(), &paths(), false).flight, None);

        // In space, density is 0 (not sent by proto3).
        let mut space = flying();
        set_path(&mut space, DENSITY, Value::F32(0.0));
        assert_eq!(
            snapshot(&space, &paths(), false).flight,
            Some(FlightPhase::Space)
        );

        // Residual density measured in game in space (not exactly 0).
        let mut residual = flying();
        set_path(&mut residual, DENSITY, Value::F32(2.36e-10));
        assert_eq!(
            snapshot(&residual, &paths(), false).flight,
            Some(FlightPhase::Space)
        );

        let mut atmo = flying();
        set_path(&mut atmo, DENSITY, Value::F32(0.05));
        assert_eq!(
            snapshot(&atmo, &paths(), false).flight,
            Some(FlightPhase::Atmosphere)
        );

        for gear in [
            "VEHICLE_COMPONENT_DEPLOYMENT_STATE_DEPLOYING",
            "VEHICLE_COMPONENT_DEPLOYMENT_STATE_DEPLOYED",
        ] {
            let mut landing = atmo.clone();
            let v = enum_value(&landing, GEAR, gear);
            set_path(&mut landing, GEAR, v);
            assert_eq!(
                snapshot(&landing, &paths(), false).flight,
                Some(FlightPhase::Landing),
                "{gear}"
            );
        }
        let mut up = atmo.clone();
        let v = enum_value(&up, GEAR, "VEHICLE_COMPONENT_DEPLOYMENT_STATE_RETRACTED");
        set_path(&mut up, GEAR, v);
        assert_eq!(
            snapshot(&up, &paths(), false).flight,
            Some(FlightPhase::Atmosphere)
        );
    }

    #[test]
    fn no_flight_phase_once_landed_or_on_foot() {
        let mut landed = build(
            SEATED,
            PILOT,
            Some(("ANVL_Carrack", "VEHICLE_TYPE_SPACESHIP", true)),
            0,
        );
        set_path(&mut landed, DENSITY, Value::F32(0.9));
        let s = snapshot(&landed, &paths(), false);
        assert_eq!(s.activity, Some(Activity::Landed));
        assert_eq!(s.flight, None);
    }

    #[test]
    fn game_events_become_signals() {
        let mut msg = flying();
        let pool = pool();
        let ev = |name: &str| {
            let desc = pool
                .get_message_by_name("sc.game.telemetry.v1.GameEvent")
                .unwrap();
            let mut e = DynamicMessage::new(desc.clone());
            let Kind::Enum(ed) = desc.get_field_by_name("type").unwrap().kind() else {
                panic!()
            };
            e.set_field_by_name(
                "type",
                Value::EnumNumber(ed.get_value_by_name(name).unwrap().number()),
            );
            Value::Message(e)
        };
        set_path(
            &mut msg,
            "events.events",
            Value::List(vec![
                ev("GAME_EVENT_TYPE_ACTOR_DOWNED"),
                ev("GAME_EVENT_TYPE_ACTOR_ENTER_SEAT"),
                ev("GAME_EVENT_TYPE_ACTOR_DEAD"),
                ev("GAME_EVENT_TYPE_ACTOR_RESPAWN"),
                ev("GAME_EVENT_TYPE_ACTOR_SPAWN"),
            ]),
        );
        assert_eq!(
            snapshot(&msg, &paths(), false).signals,
            vec![
                GameSignal::Downed,
                GameSignal::Dead,
                GameSignal::Spawned,
                GameSignal::Spawned
            ]
        );
        assert!(snapshot(&flying(), &paths(), false).signals.is_empty());
    }

    #[test]
    fn seat_name_refines_the_role() {
        let with_seat = |role: &str, seat: &str| {
            let mut m = build(
                SEATED,
                role,
                Some((
                    "RSI_Constellation_Andromeda",
                    "VEHICLE_TYPE_SPACESHIP",
                    false,
                )),
                0,
            );
            set_path(&mut m, "actor.state.seat_name", Value::String(seat.into()));
            snapshot(&m, &paths(), false).crew_role
        };
        assert_eq!(
            with_seat(
                "ACTOR_CREW_ROLE_GUNNER",
                "RSI_Constellation_Turret_Top_Seat_1"
            ),
            Some(CrewRole::Turret)
        );
        assert_eq!(
            with_seat("ACTOR_CREW_ROLE_CREW", "RSI_Constellation_Seat_CoPilot_1"),
            Some(CrewRole::Copilot)
        );
        // Seat seen in game on the Cutter.
        assert_eq!(
            with_seat(PILOT, "DRAK_Cutter_SCItem_Seat_Pilot_975294510601"),
            Some(CrewRole::Pilot)
        );
    }

    fn cond(path: &str, is: &str) -> PathCondition {
        PathCondition {
            path: path.into(),
            is: is.into(),
        }
    }

    /// Pilot in flight, with the signals seen in game during a quantum jump.
    fn flying_with(thr: &str, esp_active: bool, g_safe_active: bool) -> DynamicMessage {
        let mut msg = build(
            SEATED,
            PILOT,
            Some((
                "DRAK_Cutter_Rambler_975294510560",
                "VEHICLE_TYPE_SPACESHIP",
                false,
            )),
            0,
        );
        let pool = pool();
        let get = |n: &str| {
            pool.get_message_by_name(&format!("sc.game.telemetry.v1.{n}"))
                .unwrap()
        };
        let availability = |active: bool| {
            let mut a = DynamicMessage::new(get("Availability"));
            a.set_field_by_name("enabled", Value::Bool(true));
            a.set_field_by_name("active", Value::Bool(active));
            Value::Message(a)
        };
        let mut settings = DynamicMessage::new(get("VehicleFlightSettings"));
        settings.set_field_by_name("ifcs_esp", availability(esp_active));
        settings.set_field_by_name("ifcs_g_safe", availability(g_safe_active));
        let mut ann = DynamicMessage::new(get("VehicleAnnunciator"));
        let thr_enum = get("VehicleAnnunciator")
            .get_field_by_name("thr")
            .unwrap()
            .kind();
        let Kind::Enum(ed) = thr_enum else { panic!() };
        ann.set_field_by_name(
            "thr",
            Value::EnumNumber(ed.get_value_by_name(thr).unwrap().number()),
        );

        let Some(Value::Message(vf)) = msg.get_field_by_name_mut("vehicle") else {
            panic!()
        };
        let Some(Value::Message(vs)) = vf.get_field_by_name_mut("state") else {
            panic!()
        };
        vs.set_field_by_name("annunciators", Value::Message(ann));
        let Some(Value::Message(fl)) = vs.get_field_by_name_mut("flight") else {
            panic!()
        };
        fl.set_field_by_name("settings", Value::Message(settings));
        msg
    }

    const MAJOR_ON: &str = "ANNUNCIATOR_STATE_MAJOR_ON";
    const NOMINAL: &str = "ANNUNCIATOR_STATE_NOMINAL";

    /// Paths of a 4.x game: no jump state.
    fn paths_4x() -> TelemetryPaths {
        TelemetryPaths {
            quantum_state: None,
            ..paths()
        }
    }

    #[test]
    fn quantum_signature_means_quantum_travel() {
        let s = snapshot(&flying_with(MAJOR_ON, false, false), &paths_4x(), false);
        assert_eq!(
            s.quantum,
            Some(Quantum {
                destination: None,
                eta: None,
                since: None,
                distance_m: None,
            })
        );
        assert_eq!(s.activity, Some(Activity::Flying));
    }

    const QT_STATE: &str = "vehicle.state.quantum_travel.state";
    const QT_DEST: &str = "vehicle.state.quantum_travel.destination.display_name";
    const QT_ETA: &str = "vehicle.state.quantum_travel.eta_seconds";

    /// The 5.0 `quantum_travel` block: state, destination, time left.
    fn with_quantum_travel(
        mut msg: DynamicMessage,
        state: &str,
        dest: Option<&str>,
        eta: Option<f32>,
    ) -> DynamicMessage {
        let v = enum_value(&msg, QT_STATE, state);
        set_path(&mut msg, QT_STATE, v);
        if let Some(d) = dest {
            set_path(&mut msg, QT_DEST, Value::String(d.into()));
        }
        if let Some(e) = eta {
            set_path(&mut msg, QT_ETA, Value::F32(e));
        }
        msg
    }

    #[test]
    fn quantum_travel_state_gives_destination_and_eta() {
        let before = SystemTime::now();
        let msg = with_quantum_travel(
            flying(),
            "QUANTUM_TRAVEL_STATE_TRAVELING",
            Some("Hurston"),
            Some(42.4),
        );
        let q = snapshot(&msg, &paths(), false).quantum.unwrap();
        assert_eq!(q.destination.as_deref(), Some("Hurston"));
        let eta = q.eta.unwrap();
        // Rounded to the second: 42 s from now, to the second.
        let ahead = eta.duration_since(before).unwrap_or_default().as_secs();
        assert!((40..=43).contains(&ahead), "{ahead}");
        assert_eq!(
            eta.duration_since(SystemTime::UNIX_EPOCH)
                .unwrap()
                .subsec_nanos(),
            0
        );
    }

    #[test]
    fn quantum_travel_state_overrides_the_signature() {
        // Destination chosen, drive spooling: not a jump yet, even if
        // the annunciators look like the signature.
        for state in [
            "QUANTUM_TRAVEL_STATE_IDLE",
            "QUANTUM_TRAVEL_STATE_ALIGNING",
            "QUANTUM_TRAVEL_STATE_COOLDOWN",
            "QUANTUM_TRAVEL_STATE_OFF",
        ] {
            let msg = with_quantum_travel(
                flying_with(MAJOR_ON, false, false),
                state,
                Some("Hurston"),
                Some(30.0),
            );
            assert_eq!(snapshot(&msg, &paths(), false).quantum, None, "{state}");
        }
        // Arrived or aborted: the state falls back to its default (not sent by
        // proto3) while the destination and the ETA stay. Not a jump any more.
        let mut arrived = flying_with(MAJOR_ON, false, false);
        set_path(&mut arrived, QT_DEST, Value::String("Hurston".into()));
        set_path(&mut arrived, QT_ETA, Value::F32(12.0));
        assert_eq!(snapshot(&arrived, &paths(), false).quantum, None);
        // No `quantum_travel` block at all, on a 5.0 schema: not a jump either.
        assert_eq!(
            snapshot(&flying_with(MAJOR_ON, false, false), &paths(), false).quantum,
            None
        );
        // In quantum with no ETA or destination: still a jump.
        let msg = with_quantum_travel(flying(), "QUANTUM_TRAVEL_STATE_TRAVELING", None, None);
        assert_eq!(
            snapshot(&msg, &paths(), false).quantum,
            Some(Quantum::default())
        );
    }

    #[test]
    fn boost_is_not_quantum_travel() {
        // Seen in game: boost cuts G-safe, nothing else.
        let s = snapshot(&flying_with(NOMINAL, true, false), &paths_4x(), false);
        assert_eq!(s.quantum, None);
    }

    #[test]
    fn partial_signature_is_not_quantum_travel() {
        for (thr, esp, g_safe) in [
            (MAJOR_ON, true, false),
            (MAJOR_ON, false, true),
            (NOMINAL, false, false),
        ] {
            let s = snapshot(&flying_with(thr, esp, g_safe), &paths_4x(), false);
            assert_eq!(s.quantum, None, "{thr} esp={esp} g_safe={g_safe}");
        }
    }

    #[test]
    fn no_vehicle_is_not_quantum_travel() {
        // Absent fields default to false: with no ship, the
        // missing path must make the condition fail.
        let msg = build(
            "ACTOR_LOCOMOTION_STATE_ON_FOOT",
            "ACTOR_CREW_ROLE_UNSPECIFIED",
            None,
            0,
        );
        assert_eq!(snapshot(&msg, &paths(), false).quantum, None);
    }

    #[test]
    fn no_conditions_never_means_quantum_travel() {
        let mut p = paths_4x();
        p.quantum_when.clear();
        let s = snapshot(&flying_with(MAJOR_ON, false, false), &p, false);
        assert_eq!(s.quantum, None);
    }

    fn build(
        loco: &str,
        role: &str,
        vehicle: Option<(&str, &str, bool)>,
        uec: i64,
    ) -> DynamicMessage {
        let pool = pool();
        let desc = pool.get_message_by_name(STREAM_RESPONSE).unwrap();
        let mut msg = DynamicMessage::new(desc.clone());
        let enum_val = |m: &DynamicMessage, path: &[&str], v: &str| -> Value {
            let mut d = m.descriptor();
            for p in &path[..path.len() - 1] {
                let Kind::Message(md) = d.get_field_by_name(p).unwrap().kind() else {
                    panic!()
                };
                d = md;
            }
            let Kind::Enum(ed) = d.get_field_by_name(path[path.len() - 1]).unwrap().kind() else {
                panic!()
            };
            Value::EnumNumber(ed.get_value_by_name(v).unwrap().number())
        };
        let mut actor_state = DynamicMessage::new(
            pool.get_message_by_name("sc.game.telemetry.v1.ActorState")
                .unwrap(),
        );
        actor_state.set_field_by_name(
            "locomotion",
            enum_val(&msg, &["actor", "state", "locomotion"], loco),
        );
        actor_state.set_field_by_name(
            "crew_role",
            enum_val(&msg, &["actor", "state", "crew_role"], role),
        );
        actor_state.set_field_by_name("uec_balance", Value::I64(uec));
        let mut actor = DynamicMessage::new(
            pool.get_message_by_name("sc.game.telemetry.v1.ActorFrame")
                .unwrap(),
        );
        actor.set_field_by_name("state", Value::Message(actor_state));
        msg.set_field_by_name("actor", Value::Message(actor));

        if let Some((class, kind, landed)) = vehicle {
            let get = |n: &str| {
                pool.get_message_by_name(&format!("sc.game.telemetry.v1.{n}"))
                    .unwrap()
            };
            let mut fs = DynamicMessage::new(get("VehicleFlightState"));
            fs.set_field_by_name("is_landed", Value::Bool(landed));
            let mut fl = DynamicMessage::new(get("VehicleFlight"));
            fl.set_field_by_name("state", Value::Message(fs));
            let mut vs = DynamicMessage::new(get("VehicleState"));
            vs.set_field_by_name("class_name", Value::String(class.into()));
            vs.set_field_by_name("type", enum_val(&msg, &["vehicle", "state", "type"], kind));
            vs.set_field_by_name("flight", Value::Message(fl));
            let mut vf = DynamicMessage::new(get("VehicleFrame"));
            vf.set_field_by_name("state", Value::Message(vs));
            msg.set_field_by_name("vehicle", Value::Message(vf));
        }
        msg
    }

    const SEATED: &str = "ACTOR_LOCOMOTION_STATE_SEATED";
    const PILOT: &str = "ACTOR_CREW_ROLE_PILOT";

    #[test]
    fn pilot_flying_perseus() {
        let msg = build(
            SEATED,
            PILOT,
            Some(("RSI_Perseus_000000000001", "VEHICLE_TYPE_SPACESHIP", false)),
            0,
        );
        let s = snapshot(&msg, &paths(), false);
        assert_eq!(s.activity, Some(Activity::Flying));
        assert_eq!(s.crew_role, Some(CrewRole::Pilot));
        assert_eq!(s.vehicle_class.as_deref(), Some("RSI_Perseus_000000000001"));
        assert_eq!(s.vehicle_kind, Some(VehicleKind::Spaceship));
        assert_eq!(s.quantum, None);
    }

    #[test]
    fn landed_and_ground_vehicle() {
        let landed = build(
            SEATED,
            PILOT,
            Some(("ANVL_Carrack", "VEHICLE_TYPE_SPACESHIP", true)),
            0,
        );
        assert_eq!(
            snapshot(&landed, &paths(), false).activity,
            Some(Activity::Landed)
        );
        for kind in [
            "VEHICLE_TYPE_GROUND",
            "VEHICLE_TYPE_GRAVLEV",
            "VEHICLE_TYPE_BOAT",
        ] {
            let m = build(SEATED, PILOT, Some(("TMBL_Cyclone", kind, false)), 0);
            assert_eq!(
                snapshot(&m, &paths(), false).activity,
                Some(Activity::InGroundVehicle)
            );
        }
    }

    #[test]
    fn health_at_zero_is_death_even_without_event() {
        let on_foot = || {
            build(
                "ACTOR_LOCOMOTION_STATE_ON_FOOT",
                "ACTOR_CREW_ROLE_UNSPECIFIED",
                None,
                0,
            )
        };
        // No gauge (menu): nothing is known.
        assert_eq!(snapshot(&on_foot(), &paths(), false).vitals, None);
        // Arena Commander, 2026-12-09: `health{max:100.0}` with no current.
        let mut dead = on_foot();
        set_path(&mut dead, "actor.vitals.health.max", Value::F32(100.0));
        assert_eq!(snapshot(&dead, &paths(), false).vitals, Some(Vitals::Dead));
        let mut alive = dead.clone();
        set_path(&mut alive, "actor.vitals.health.current", Value::F32(100.0));
        assert_eq!(
            snapshot(&alive, &paths(), false).vitals,
            Some(Vitals::Alive)
        );
        // An empty gauge (no maximum) says nothing.
        let mut empty = on_foot();
        set_path(&mut empty, "actor.vitals.health.current", Value::F32(0.0));
        assert_eq!(snapshot(&empty, &paths(), false).vitals, None);
    }

    #[test]
    fn ground_vehicle_from_seat_name_without_vehicle_frame() {
        // What the game sent from the Greycat UTV's driver seat (2026-12-09).
        let seated = |seat: &str| {
            let mut m = build(SEATED, "ACTOR_CREW_ROLE_UNSPECIFIED", None, 0);
            set_path(&mut m, "actor.state.seat_name", Value::String(seat.into()));
            snapshot(&m, &paths(), false)
        };
        let s = seated("GRIN_UTV_Seat_Driver_200000001969");
        assert_eq!(s.activity, Some(Activity::InGroundVehicle));
        assert_eq!(s.vehicle_class.as_deref(), Some("GRIN_UTV"));
        assert_eq!(s.vehicle_kind, Some(VehicleKind::Ground));
        assert_eq!(s.crew_role, Some(CrewRole::Pilot));
        assert_eq!(
            seated("TMBL_Cyclone_Seat_Passenger_200000000001").crew_role,
            Some(CrewRole::Crew)
        );
        assert_eq!(
            seated("TMBL_Cyclone_MT_Seat_Turret_200000000001").crew_role,
            Some(CrewRole::Turret)
        );
        // A ship's pilot seat before its vehicle frame (Corsair, 2026-12-19):
        // the ship and the post, but not taken for a ground vehicle.
        let s = seated("DRAK_Corsair_Seat_Pilot_902046063249");
        assert_eq!(s.vehicle_class.as_deref(), Some("DRAK_Corsair"));
        assert_eq!(s.vehicle_kind, None);
        assert_eq!(s.crew_role, Some(CrewRole::Pilot));
        assert_ne!(s.activity, Some(Activity::InGroundVehicle));
        // A seat name that names no vehicle: nothing is made up.
        let s = seated("Bench_01");
        assert_eq!(s.activity, None);
        assert_eq!(s.vehicle_class, None);

        // The vehicle frame, when sent, wins over the seat name.
        let mut m = build(
            SEATED,
            PILOT,
            Some(("RSI_Perseus_000000000001", "VEHICLE_TYPE_SPACESHIP", false)),
            0,
        );
        set_path(
            &mut m,
            "actor.state.seat_name",
            Value::String("RSI_Perseus_Seat_Pilot".into()),
        );
        let s = snapshot(&m, &paths(), false);
        assert_eq!(s.vehicle_class.as_deref(), Some("RSI_Perseus_000000000001"));
        assert_eq!(s.vehicle_kind, Some(VehicleKind::Spaceship));

        // On foot, the last seat name is not a vehicle.
        let mut m = build(
            "ACTOR_LOCOMOTION_STATE_ON_FOOT",
            "ACTOR_CREW_ROLE_UNSPECIFIED",
            None,
            0,
        );
        set_path(
            &mut m,
            "actor.state.seat_name",
            Value::String("GRIN_UTV_Seat_Driver_200000001969".into()),
        );
        assert_eq!(snapshot(&m, &paths(), false).vehicle_class, None);
    }

    #[test]
    fn on_foot_has_no_vehicle() {
        let msg = build(
            "ACTOR_LOCOMOTION_STATE_ON_FOOT",
            "ACTOR_CREW_ROLE_UNSPECIFIED",
            None,
            0,
        );
        let s = snapshot(&msg, &paths(), false);
        assert_eq!(s.activity, Some(Activity::OnFoot));
        assert_eq!(s.vehicle_class, None);
        assert_eq!(s.vehicle_kind, None);
        assert_eq!(s.crew_role, None);
        let eva = build(
            "ACTOR_LOCOMOTION_STATE_EVA",
            "ACTOR_CREW_ROLE_UNSPECIFIED",
            None,
            0,
        );
        assert_eq!(
            snapshot(&eva, &paths(), false).activity,
            Some(Activity::Eva)
        );
    }

    #[test]
    fn unknown_path_is_none_not_error() {
        let msg = build(SEATED, PILOT, None, 0);
        assert!(get_path(&msg, "actor.nope.x").is_none());
        assert!(get_path(&msg, "vehicle.state.class_name").is_none());
        assert!(get_path(&msg, "actor.state.seat_name.x").is_none());
        assert!(get_path(&msg, "actor.state.locomotion").is_some());
    }

    #[test]
    fn body_from_the_location_hierarchy() {
        let pool = pool();
        let level = |id: &str, name: &str| {
            let mut l = DynamicMessage::new(
                pool.get_message_by_name("sc.game.telemetry.v1.LocationName")
                    .unwrap(),
            );
            l.set_field_by_name("id", Value::String(id.into()));
            l.set_field_by_name("display_name", Value::String(name.into()));
            Value::Message(l)
        };
        let at = |levels: Vec<Value>| {
            let mut m = build(
                "ACTOR_LOCOMOTION_STATE_ON_FOOT",
                "ACTOR_CREW_ROLE_UNSPECIFIED",
                None,
                0,
            );
            set_path(
                &mut m,
                "actor.state.location.hierarchy",
                Value::List(levels),
            );
            snapshot(&m, &paths(), false).body
        };
        // What the game sent on Nyx I (5.0 PTU, 2026-12-18).
        assert_eq!(
            at(vec![
                level("NyxSolarSystem", "Nyx System"),
                level("NyxStar", "Nyx"),
                level("Nyx1", "Nyx I"),
            ]),
            Some("Nyx I".into())
        );
        // Deeper levels: the body stays the planet.
        assert_eq!(
            at(vec![
                level("NyxSolarSystem", "Nyx System"),
                level("NyxStar", "Nyx"),
                level("Delamar", "Delamar"),
                level("Levski", "Levski"),
            ]),
            Some("Delamar".into())
        );
        // In open space, around the star only: no body.
        assert_eq!(
            at(vec![
                level("NyxSolarSystem", "Nyx System"),
                level("NyxStar", "Nyx")
            ]),
            None
        );
        assert_eq!(snapshot(&flying(), &paths(), false).body, None);
    }

    #[test]
    fn uec_balance_only_read_when_enabled() {
        let msg = build(SEATED, PILOT, None, 123456);
        let off = snapshot(&msg, &paths(), false);
        assert_eq!(off.uec_balance, None);
        assert!(!format!("{off:?}").contains("123456"));
        assert_eq!(snapshot(&msg, &paths(), true).uec_balance, Some(123456));
    }

    fn level(msg: &DynamicMessage, id: &str, name: &str) -> Value {
        let md = msg
            .descriptor()
            .parent_pool()
            .get_message_by_name("sc.game.telemetry.v1.LocationName")
            .unwrap();
        let mut l = DynamicMessage::new(md);
        l.set_field_by_name("id", Value::String(id.into()));
        l.set_field_by_name("display_name", Value::String(name.into()));
        Value::Message(l)
    }

    /// Every 5.0 field, read through the paths the data bundle ships.
    #[test]
    fn reads_the_50_fields_with_the_shipped_paths() {
        let p = crate::data::DataBundle::embedded().telemetry_paths;
        let mut msg = flying();
        let hierarchy = vec![
            level(&msg, "Stanton_Star", "Stanton"),
            level(&msg, "Stanton", "Stanton System"),
            level(&msg, "Hurston", "Hurston"),
            level(&msg, "Lorville", "Lorville"),
        ];
        set_path(
            &mut msg,
            "actor.state.location.hierarchy",
            Value::List(hierarchy),
        );
        set_path(
            &mut msg,
            "actor.state.location.jurisdiction.display_name",
            Value::String("Hurston Dynamics".into()),
        );
        set_path(
            &mut msg,
            "actor.state.location.armistice_zone",
            Value::Bool(true),
        );
        let v = enum_value(&msg, "game.state", "GAME_STATE_IN_GAME");
        set_path(&mut msg, "game.state", v);
        set_path(
            &mut msg,
            "game.game_mode",
            Value::String("SC_Default".into()),
        );
        let v = enum_value(
            &msg,
            "actor.state.operator_mode",
            "ACTOR_OPERATOR_MODE_MINING",
        );
        set_path(&mut msg, "actor.state.operator_mode", v);
        let d = "actor.state.tracked_contract.details";
        set_path(
            &mut msg,
            &format!("{d}.title"),
            Value::String("Delivery".into()),
        );
        set_path(
            &mut msg,
            &format!("{d}.objectives_completed"),
            Value::U32(1),
        );
        set_path(&mut msg, &format!("{d}.objectives_total"), Value::U32(4));
        set_path(
            &mut msg,
            &format!("{d}.ends_at_unix_ms"),
            Value::I64(2_000_000_000_000),
        );
        set_path(
            &mut msg,
            &format!("{d}.giver_name"),
            Value::String("Covalex".into()),
        );
        set_path(&mut msg, "actor.vitals.intoxication_level", Value::I32(2));
        set_path(&mut msg, "game.menu_open", Value::Bool(true));
        set_path(&mut msg, "actor.state.crime_stat", Value::U32(3));
        set_path(
            &mut msg,
            "actor.state.player_name",
            Value::String("raidstone".into()),
        );
        let v = enum_value(
            &msg,
            "vehicle.state.master_mode.mode",
            "VEHICLE_MASTER_MODE_SCM",
        );
        set_path(&mut msg, "vehicle.state.master_mode.mode", v);
        let v = enum_value(
            &msg,
            "vehicle.state.flight.state.vtol",
            "VEHICLE_COMPONENT_DEPLOYMENT_STATE_DEPLOYED",
        );
        set_path(&mut msg, "vehicle.state.flight.state.vtol", v);
        let i = "vehicle.state.flight.instruments";
        set_path(&mut msg, &format!("{i}.speed"), Value::F32(213.0));
        set_path(&mut msg, &format!("{i}.radar_altitude"), Value::F32(1234.0));
        set_path(&mut msg, &format!("{i}.hydrogen_fuel"), Value::F32(0.71));
        set_path(&mut msg, &format!("{i}.quantum_fuel"), Value::F32(42.0));
        set_path(&mut msg, "vehicle.state.health", Value::F32(1.0));
        set_path(&mut msg, "vehicle.state.shields.level", Value::F32(0.5));
        let v = enum_value(
            &msg,
            "vehicle.state.annunciators.hit",
            "ANNUNCIATOR_STATE_MAJOR_ON",
        );
        set_path(&mut msg, "vehicle.state.annunciators.hit", v);
        set_path(
            &mut msg,
            "vehicle.state.quantum_travel.remaining_distance_m",
            Value::F64(12.4e9),
        );

        let s = snapshot(&msg, &p, false);
        let loc = s.location.unwrap();
        assert_eq!(loc.chain, ["Stanton", "Hurston", "Lorville"]);
        assert_eq!(loc.jurisdiction.as_deref(), Some("Hurston Dynamics"));
        assert!(loc.armistice);
        assert_eq!(s.game_state, Some(GameState::InGame));
        assert_eq!(s.game_mode.as_deref(), Some("SC_Default"));
        assert_eq!(s.operator, Some(OperatorMode::Mining));
        let c = s.contract.unwrap();
        assert_eq!(
            (c.title.as_str(), c.objectives_done, c.objectives_total),
            ("Delivery", 1, 4)
        );
        assert!(c.ends_at.is_some());
        assert_eq!(c.giver.as_deref(), Some("Covalex"));
        assert_eq!((s.intoxication, s.menu_open), (Some(2), true));
        assert_eq!(s.crime_stat, Some(3));
        assert_eq!(s.player_name.as_deref(), Some("raidstone"));
        let v = s.vehicle_status.unwrap();
        assert_eq!(v.master_mode, Some(MasterMode::Scm));
        assert!(v.vtol && v.under_fire);
        assert_eq!((v.speed, v.altitude), (Some(210), Some(1250)));
        // Fractions as percentages; a value out of 0..1 has no known scale.
        assert_eq!((v.hydrogen, v.quantum_fuel), (Some(70), None));
        assert_eq!((v.hull, v.shields), (Some(100), Some(50)));
        assert_eq!(s.quantum.and_then(|q| q.distance_m), None);
    }

    /// A frame tracking revision `revision`, with details if there is a title.
    fn tracking(revision: u32, title: Option<&str>) -> DynamicMessage {
        let mut m = flying();
        let c = "actor.state.tracked_contract";
        set_path(&mut m, &format!("{c}.revision"), Value::U32(revision));
        if let Some(t) = title {
            set_path(
                &mut m,
                &format!("{c}.details.title"),
                Value::String(t.into()),
            );
        }
        m
    }

    #[test]
    fn contract_is_kept_while_only_its_revision_is_sent() {
        let p = crate::data::DataBundle::embedded().telemetry_paths;
        let mut latch = ContractLatch::default();
        let mut title = |m: &DynamicMessage| {
            let sent = snapshot(m, &p, false).contract;
            latch.absorb(m, &p, sent).map(|c| c.title)
        };
        // Tracked, details not there yet.
        assert_eq!(title(&tracking(3, None)), None);
        assert_eq!(title(&tracking(3, Some("Haul"))).as_deref(), Some("Haul"));
        assert_eq!(title(&tracking(3, None)).as_deref(), Some("Haul"));
        // New revision: the old details until its own arrive.
        assert_eq!(title(&tracking(4, None)).as_deref(), Some("Haul"));
        assert_eq!(title(&tracking(4, Some("Hunt"))).as_deref(), Some("Hunt"));
        // No longer tracked, by either form.
        assert_eq!(title(&flying()), None);
        assert_eq!(title(&tracking(5, Some("Hunt"))).as_deref(), Some("Hunt"));
        assert_eq!(title(&tracking(0, None)), None);
        assert_eq!(title(&tracking(5, None)), None);
    }

    #[test]
    fn readings_the_game_does_not_have_are_left_out() {
        let p = crate::data::DataBundle::embedded().telemetry_paths;
        let i = "vehicle.state.flight.instruments";
        let mut m = flying();
        // Corsair in space, 2026-12-19: no ground below.
        set_path(&mut m, &format!("{i}.radar_altitude"), Value::F32(f32::MAX));
        // Engines off, the hydrogen reads 0 whatever the tank holds.
        set_path(&mut m, &format!("{i}.hydrogen_fuel"), Value::F32(0.0));
        let v = snapshot(&m, &p, false).vehicle_status.unwrap();
        assert_eq!((v.altitude, v.hydrogen), (None, None));
        assert_eq!(rounded(f64::NAN, 50.0), None);
        assert_eq!(rounded(f64::INFINITY, 50.0), None);
    }

    #[test]
    fn air_around_the_actor() {
        let p = crate::data::DataBundle::embedded().telemetry_paths;
        let mut msg = flying();
        assert_eq!(snapshot(&msg, &p, false).air, None);
        set_path(&mut msg, "actor.vitals.pressure", Value::F32(1.0));
        set_path(
            &mut msg,
            "actor.environment.external_temperature",
            Value::F32(21.0),
        );
        let air = snapshot(&msg, &p, false).air.unwrap();
        assert_eq!((air.pressure, air.temperature), (1.0, 21.0));
        assert!(air.pressurised());
        // In a vacuum the pressure is 0, not sent.
        set_path(&mut msg, "actor.vitals.pressure", Value::F32(0.0));
        assert!(!snapshot(&msg, &p, false).air.unwrap().pressurised());
    }

    #[test]
    fn empty_oxygen_gauge() {
        let p = crate::data::DataBundle::embedded().telemetry_paths;
        let mut msg = flying();
        set_path(&mut msg, "actor.vitals.oxygen.max", Value::F32(100.0));
        assert!(snapshot(&msg, &p, false).out_of_oxygen);
        set_path(&mut msg, "actor.vitals.oxygen.current", Value::F32(40.0));
        assert!(!snapshot(&msg, &p, false).out_of_oxygen);
    }
}

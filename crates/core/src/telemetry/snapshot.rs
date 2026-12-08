//! Instantané de télémétrie, lu via des chemins configurables dans un message dynamique.

use std::borrow::Cow;
use std::time::{Duration, SystemTime};

use prost_reflect::{DynamicMessage, Kind, ReflectMessage, Value};

use crate::data::{PathCondition, TelemetryPaths};
use crate::state::{Activity, CrewRole, Quantum, VehicleKind};

#[derive(Debug, Clone, PartialEq, Default)]
pub struct TelemetrySnapshot {
    pub activity: Option<Activity>,
    pub crew_role: Option<CrewRole>,
    pub vehicle_class: Option<String>,
    pub vehicle_kind: Option<VehicleKind>,
    pub quantum: Option<Quantum>,
    pub uec_balance: Option<i64>,
}

/// Descend jusqu'au message parent du dernier segment; `None` si un saut est absent.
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

/// Valeur au chemin pointé; `None` si le chemin est inconnu ou le champ non défini.
pub fn get_path<'a>(msg: &'a DynamicMessage, dotted: &str) -> Option<Cow<'a, Value>> {
    let (parent, name) = resolve(msg, dotted)?;
    if !parent.has_field_by_name(name) {
        return None;
    }
    parent.get_field_by_name(name)
}

/// Nom de la valeur d'enum au chemin pointé.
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

fn enum_at(msg: &DynamicMessage, path: &Option<String>) -> Option<String> {
    enum_name_at(msg, path_of(path)?)
}

/// Valeur du champ en texte, valeur par défaut comprise (proto3 ne transmet
/// pas `false` ni `0`). `None` si un message intermédiaire manque.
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

    let destination = string_at(msg, &paths.quantum_destination);
    let eta = number_at(msg, &paths.quantum_eta_seconds)
        .filter(|s| s.is_finite() && *s >= 0.0)
        .and_then(|s| Duration::try_from_secs_f64(s).ok())
        .map(|d| SystemTime::now() + d);
    let in_quantum =
        destination.is_some() || eta.is_some() || signature_matches(msg, &paths.quantum_when);
    let quantum = in_quantum.then_some(Quantum { destination, eta });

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
        activity,
        crew_role,
        vehicle_class: string_at(msg, &paths.vehicle_class),
        vehicle_kind,
        quantum,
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
            quantum_destination: None,
            quantum_eta_seconds: None,
            quantum_when: vec![
                cond(
                    "vehicle.state.annunciators.thr",
                    "ANNUNCIATOR_STATE_MAJOR_ON",
                ),
                cond("vehicle.state.flight.settings.ifcs_esp.active", "false"),
                cond("vehicle.state.flight.settings.ifcs_g_safe.active", "false"),
            ],
            uec_balance: Some("actor.state.uec_balance".into()),
        }
    }

    fn cond(path: &str, is: &str) -> PathCondition {
        PathCondition {
            path: path.into(),
            is: is.into(),
        }
    }

    /// Pilote en vol, avec les signaux observés en jeu pendant un saut quantique.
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

    #[test]
    fn quantum_signature_means_quantum_travel() {
        let s = snapshot(&flying_with(MAJOR_ON, false, false), &paths(), false);
        assert_eq!(
            s.quantum,
            Some(Quantum {
                destination: None,
                eta: None
            })
        );
        assert_eq!(s.activity, Some(Activity::Flying));
    }

    #[test]
    fn boost_is_not_quantum_travel() {
        // Observé en jeu: le boost coupe le G-safe, rien d'autre.
        let s = snapshot(&flying_with(NOMINAL, true, false), &paths(), false);
        assert_eq!(s.quantum, None);
    }

    #[test]
    fn partial_signature_is_not_quantum_travel() {
        for (thr, esp, g_safe) in [
            (MAJOR_ON, true, false),
            (MAJOR_ON, false, true),
            (NOMINAL, false, false),
        ] {
            let s = snapshot(&flying_with(thr, esp, g_safe), &paths(), false);
            assert_eq!(s.quantum, None, "{thr} esp={esp} g_safe={g_safe}");
        }
    }

    #[test]
    fn no_vehicle_is_not_quantum_travel() {
        // Les champs absents valent false par défaut: sans vaisseau, le
        // chemin manquant doit faire échouer la condition.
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
        let mut p = paths();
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
    fn uec_balance_only_read_when_enabled() {
        let msg = build(SEATED, PILOT, None, 123456);
        let off = snapshot(&msg, &paths(), false);
        assert_eq!(off.uec_balance, None);
        assert!(!format!("{off:?}").contains("123456"));
        assert_eq!(snapshot(&msg, &paths(), true).uec_balance, Some(123456));
    }
}

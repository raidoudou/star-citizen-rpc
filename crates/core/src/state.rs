//! État unifié du joueur, alimenté par le process, `Game.log` et la télémétrie.

use std::time::{Duration, Instant, SystemTime};

/// Une valeur télémétrie récente est prioritaire sur `Game.log` pendant cette durée.
pub const TELEMETRY_PRIORITY_WINDOW: Duration = Duration::from_secs(10);

/// Délai de grâce après l'ETA avant d'effacer un trajet quantique.
const QUANTUM_GRACE: Duration = Duration::from_secs(30);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Source {
    Process,
    Log,
    Telemetry,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Sourced<T> {
    pub value: T,
    pub source: Source,
    pub at: Instant,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GameMode {
    MainMenu,
    Universe,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Activity {
    OnFoot,
    Eva,
    Flying,
    Landed,
    InGroundVehicle,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CrewRole {
    Pilot,
    Gunner,
    Crew,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VehicleKind {
    Spaceship,
    Ground,
    Gravlev,
    Boat,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Zone {
    Armistice,
    Jurisdiction(String),
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Quantum {
    pub destination: Option<String>,
    pub eta: Option<SystemTime>,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct PlayerState {
    pub game_running: bool,
    pub session_start: Option<SystemTime>,
    pub channel: Option<String>,
    pub mode: Option<Sourced<GameMode>>,
    pub activity: Option<Sourced<Activity>>,
    pub crew_role: Option<Sourced<CrewRole>>,
    pub vehicle_class: Option<Sourced<String>>,
    pub vehicle_kind: Option<Sourced<VehicleKind>>,
    pub system: Option<Sourced<String>>,
    pub zone: Option<Sourced<Zone>>,
    /// Dernière juridiction annoncée : le jeu ne la répète pas en sortant
    /// d'une zone d'armistice, on la restaure donc à partir d'ici.
    pub last_jurisdiction: Option<String>,
    pub quantum: Option<Sourced<Quantum>>,
    pub region: Option<Sourced<String>>,
    pub handle: Option<Sourced<String>>,
    /// Solde aUEC : reste `None` tant que l'option `show_uec` est décochée.
    pub uec: Option<Sourced<i64>>,
}

/// Met à jour `slot`. Une valeur `Log` n'écrase pas une valeur `Telemetry`
/// de moins de [`TELEMETRY_PRIORITY_WINDOW`]. `value = None` efface le slot.
pub fn set<T>(slot: &mut Option<Sourced<T>>, value: Option<T>, source: Source, now: Instant) {
    if source == Source::Log {
        if let Some(cur) = slot {
            if cur.source == Source::Telemetry
                && now.saturating_duration_since(cur.at) < TELEMETRY_PRIORITY_WINDOW
            {
                return;
            }
        }
    }
    *slot = value.map(|value| Sourced {
        value,
        source,
        at: now,
    });
}

fn clear_if<T>(slot: &mut Option<Sourced<T>>, source: Source) {
    if slot.as_ref().is_some_and(|s| s.source == source) {
        *slot = None;
    }
}

impl PlayerState {
    /// Efface tous les champs issus de `source`.
    pub fn clear_source(&mut self, source: Source) {
        clear_if(&mut self.mode, source);
        clear_if(&mut self.activity, source);
        clear_if(&mut self.crew_role, source);
        clear_if(&mut self.vehicle_class, source);
        clear_if(&mut self.vehicle_kind, source);
        clear_if(&mut self.system, source);
        clear_if(&mut self.zone, source);
        clear_if(&mut self.quantum, source);
        clear_if(&mut self.region, source);
        clear_if(&mut self.handle, source);
        clear_if(&mut self.uec, source);
    }

    /// Remet l'état à zéro (fin de session de jeu).
    pub fn reset_session(&mut self) {
        *self = Self::default();
    }

    /// Efface le trajet quantique dont l'ETA est dépassée de plus de 30 s.
    pub fn expire(&mut self, now: SystemTime) {
        let expired = self
            .quantum
            .as_ref()
            .and_then(|q| q.value.eta)
            .is_some_and(|eta| now.duration_since(eta).is_ok_and(|d| d > QUANTUM_GRACE));
        if expired {
            self.quantum = None;
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn log_does_not_override_fresh_telemetry() {
        let t0 = Instant::now();
        let mut s: Option<Sourced<String>> = None;
        set(&mut s, Some("RSI_Perseus".into()), Source::Telemetry, t0);
        set(
            &mut s,
            Some("AEGS_Gladius".into()),
            Source::Log,
            t0 + Duration::from_secs(5),
        );
        assert_eq!(s.unwrap().value, "RSI_Perseus");
    }

    #[test]
    fn log_overrides_stale_telemetry() {
        let t0 = Instant::now();
        let mut s: Option<Sourced<String>> = None;
        set(&mut s, Some("RSI_Perseus".into()), Source::Telemetry, t0);
        set(
            &mut s,
            Some("AEGS_Gladius".into()),
            Source::Log,
            t0 + Duration::from_secs(11),
        );
        let s = s.unwrap();
        assert_eq!(s.value, "AEGS_Gladius");
        assert_eq!(s.source, Source::Log);
    }

    #[test]
    fn telemetry_overrides_log_and_none_clears() {
        let t0 = Instant::now();
        let mut s: Option<Sourced<u8>> = None;
        set(&mut s, Some(1), Source::Log, t0);
        set(&mut s, Some(2), Source::Telemetry, t0);
        assert_eq!(s.as_ref().unwrap().value, 2);
        set(&mut s, None, Source::Telemetry, t0);
        assert!(s.is_none());
    }

    #[test]
    fn clear_source_only_clears_that_source() {
        let t0 = Instant::now();
        let mut st = PlayerState::default();
        set(
            &mut st.activity,
            Some(Activity::Flying),
            Source::Telemetry,
            t0,
        );
        set(&mut st.system, Some("Stanton".to_string()), Source::Log, t0);
        st.clear_source(Source::Telemetry);
        assert!(st.activity.is_none());
        assert!(st.system.is_some());
    }

    #[test]
    fn reset_session_clears_everything() {
        let t0 = Instant::now();
        let mut st = PlayerState {
            game_running: true,
            session_start: Some(SystemTime::now()),
            channel: Some("LIVE".into()),
            ..Default::default()
        };
        set(&mut st.handle, Some("Pilot".to_string()), Source::Log, t0);
        st.reset_session();
        assert_eq!(st, PlayerState::default());
    }

    #[test]
    fn quantum_expires_30s_after_eta() {
        let t0 = Instant::now();
        let eta = SystemTime::now();
        let mut st = PlayerState::default();
        let q = Quantum {
            destination: Some("Lorville".into()),
            eta: Some(eta),
        };
        set(&mut st.quantum, Some(q), Source::Telemetry, t0);
        st.expire(eta + Duration::from_secs(29));
        assert!(st.quantum.is_some());
        st.expire(eta + Duration::from_secs(31));
        assert!(st.quantum.is_none());
    }
}

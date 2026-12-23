//! Unified player state, fed by the process, `Game.log` and telemetry.

use std::collections::BTreeSet;
use std::time::{Duration, Instant, SystemTime};

/// A recent telemetry value takes priority over `Game.log` for this long.
pub const TELEMETRY_PRIORITY_WINDOW: Duration = Duration::from_secs(10);

/// Grace period after the ETA before clearing a quantum trip.
const QUANTUM_GRACE: Duration = Duration::from_secs(30);

/// Safety nets if no respawn is reported.
const DOWNED_MAX: Duration = Duration::from_secs(5 * 60);
const DEAD_MAX: Duration = Duration::from_secs(10 * 60);
const RESPAWNING_MAX: Duration = Duration::from_secs(5 * 60);
const LOADING_MAX: Duration = Duration::from_secs(10 * 60);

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
    Copilot,
    Gunner,
    /// Gunner in a turret (from the seat name).
    Turret,
    Crew,
}

/// Flight phase of a piloted or occupied ship (landed and quantum excluded).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FlightPhase {
    Space,
    Atmosphere,
    /// Landing gear down, not landed yet.
    Landing,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Life {
    Downed,
    Dead,
    /// Dead, emergency services (respawn) are en route.
    Respawning,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LifeState {
    pub kind: Life,
    pub since: SystemTime,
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

/// What the player operates from their seat (5.0+), when it says more than flying.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OperatorMode {
    Combat,
    Turret,
    Missile,
    Scanning,
    Mining,
    Salvage,
    Refuel,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MasterMode {
    Nav,
    Scm,
    Stealth,
}

/// What the player died of, when telemetry tells it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeathCause {
    /// The oxygen gauge was empty.
    Suffocation,
}

/// Readings of the occupied vehicle (5.0+), already rounded so that small
/// moves do not change the state: speed to 10 m/s, altitude to 50 m,
/// percentages to 5.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VehicleStatus {
    pub master_mode: Option<MasterMode>,
    /// VTOL deploying or deployed.
    pub vtol: bool,
    /// Hit or missile warning lit.
    pub under_fire: bool,
    pub speed: Option<u32>,
    /// Above the ground (radar altitude).
    pub altitude: Option<u32>,
    pub hydrogen: Option<u8>,
    pub quantum_fuel: Option<u8>,
    pub hull: Option<u8>,
    pub shields: Option<u8>,
}

/// Where the player is, from telemetry (5.0+).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Location {
    /// From the system down, star left out: `Stanton`, `Crusader`, `Daymar`.
    pub chain: Vec<String>,
    pub jurisdiction: Option<String>,
    pub armistice: bool,
}

impl Location {
    /// The most precise level, below the system.
    pub fn spot(&self) -> Option<&str> {
        self.chain.iter().skip(1).last().map(String::as_str)
    }
}

/// Air around the player, from telemetry (5.0+).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Air {
    /// In atmospheres.
    pub pressure: f64,
    /// In °C.
    pub temperature: f64,
}

impl Air {
    /// Below this, there is no ship's air around.
    const MIN_PRESSURE: f64 = 0.1;

    pub fn pressurised(&self) -> bool {
        self.pressure > Self::MIN_PRESSURE
    }

    /// Close enough to be the same room.
    pub fn is_like(&self, other: &Air) -> bool {
        (self.pressure - other.pressure).abs() < 0.1
            && (self.temperature - other.temperature).abs() < 3.0
    }
}

/// The contract the player tracks (5.0+).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Contract {
    pub title: String,
    pub giver: Option<String>,
    pub objectives_done: u32,
    pub objectives_total: u32,
    pub ends_at: Option<SystemTime>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Quantum {
    pub destination: Option<String>,
    pub eta: Option<SystemTime>,
    /// Start of the jump, set by the engine when it begins.
    pub since: Option<SystemTime>,
    /// Length of the jump in metres, read when it starts: the distance left
    /// would change on every frame.
    pub distance_m: Option<u64>,
}

/// ETA change below which the arrival time already shown is kept.
const ETA_JITTER: Duration = Duration::from_secs(3);

impl Quantum {
    /// Continuation of the jump `prev` (same jump if `prev` exists): keeps the
    /// departure time, and the arrival time as long as it only moves by a few
    /// seconds, so the presence is not resent on every frame.
    pub fn continued(mut self, prev: Option<&Quantum>, now: SystemTime) -> Quantum {
        self.since = prev.and_then(|p| p.since).or(Some(now));
        if let Some(d) = prev.and_then(|p| p.distance_m) {
            self.distance_m = Some(d);
        }
        if let (Some(new), Some(old)) = (self.eta, prev.and_then(|p| p.eta)) {
            let gap = new
                .duration_since(old)
                .or_else(|_| old.duration_since(new))
                .unwrap_or_default();
            if gap < ETA_JITTER {
                self.eta = Some(old);
            }
        }
        self
    }
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct PlayerState {
    pub game_running: bool,
    pub session_start: Option<SystemTime>,
    pub channel: Option<String>,
    /// Game version of the channel (`5.0.0`...), from `build_manifest.id`.
    pub game_version: Option<String>,
    /// Class of the ship the player is aboard (`DRAK_Corsair`), from its
    /// channel: known even off a seat, where telemetry sends no vehicle.
    pub aboard: Option<String>,
    /// Ship whose channel the player is in: it stays joined while near it,
    /// even after walking out.
    pub ship_channel: Option<String>,
    /// Telemetry place on leaving the seat, still inside the ship: on foot,
    /// another place means the player walked out (the log says nothing).
    pub aboard_place: Option<Vec<String>>,
    /// The next on-foot place is inside the ship (just off a seat, or the
    /// channel just joined), to keep as `aboard_place`.
    pub take_aboard_place: bool,
    /// Air read at a post in the ship: other air on foot is outside, even
    /// where the place is the same (seen on Nyx I, in space).
    pub aboard_air: Option<Air>,
    pub mode: Option<Sourced<GameMode>>,
    pub activity: Option<Sourced<Activity>>,
    pub crew_role: Option<Sourced<CrewRole>>,
    pub vehicle_class: Option<Sourced<String>>,
    pub vehicle_kind: Option<Sourced<VehicleKind>>,
    pub system: Option<Sourced<String>>,
    pub zone: Option<Sourced<Zone>>,
    /// Last announced jurisdiction: the game does not repeat it when leaving
    /// an armistice zone, so it is restored from here.
    pub last_jurisdiction: Option<String>,
    pub quantum: Option<Sourced<Quantum>>,
    /// Planet (or other body) the player is at, from telemetry (5.0+).
    pub body: Option<Sourced<String>>,
    pub region: Option<Sourced<String>>,
    pub handle: Option<Sourced<String>>,
    /// aUEC balance: stays `None` while the `show_uec` option is unticked.
    pub uec: Option<Sourced<i64>>,
    pub flight: Option<Sourced<FlightPhase>>,
    pub operator: Option<Sourced<OperatorMode>>,
    pub vehicle_status: Option<Sourced<VehicleStatus>>,
    pub location: Option<Sourced<Location>>,
    pub contract: Option<Sourced<Contract>>,
    pub crime_stat: Option<Sourced<u32>>,
    /// 0 sober, 1 mildly intoxicated, 2 intoxicated, 3 overdosed (5.0+).
    pub intoxication: Option<Sourced<u32>>,
    /// The pause menu is open since this instant (5.0+).
    pub menu_since: Option<SystemTime>,
    pub life: Option<LifeState>,
    /// Cause of the current death, when known.
    pub death_cause: Option<DeathCause>,
    /// Game session counters (since the game was launched).
    pub kills: u32,
    pub deaths: u32,
    /// IDs of the active contracts.
    pub contracts: BTreeSet<String>,
    /// Mode hors univers persistant (Arena Commander, Star Marine...).
    pub sim_mode: Option<String>,
    /// Map of the current simulation.
    pub sim_map: Option<String>,
    pub in_prison: bool,
    /// City or station the player is in (location of their local inventory),
    /// forgotten when leaving the armistice zone.
    pub place: Option<String>,
    /// Loading screen shown since this instant.
    pub loading_since: Option<SystemTime>,
}

/// Updates `slot`. A `Log` value does not overwrite a `Telemetry` value
/// younger than [`TELEMETRY_PRIORITY_WINDOW`]. `value = None` clears the slot.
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
    /// Clears every field that came from `source`.
    pub fn clear_source(&mut self, source: Source) {
        clear_if(&mut self.mode, source);
        clear_if(&mut self.activity, source);
        clear_if(&mut self.crew_role, source);
        clear_if(&mut self.vehicle_class, source);
        clear_if(&mut self.vehicle_kind, source);
        clear_if(&mut self.system, source);
        clear_if(&mut self.zone, source);
        clear_if(&mut self.quantum, source);
        clear_if(&mut self.body, source);
        clear_if(&mut self.region, source);
        clear_if(&mut self.handle, source);
        clear_if(&mut self.uec, source);
        clear_if(&mut self.flight, source);
        clear_if(&mut self.operator, source);
        clear_if(&mut self.vehicle_status, source);
        clear_if(&mut self.location, source);
        clear_if(&mut self.contract, source);
        clear_if(&mut self.crime_stat, source);
        clear_if(&mut self.intoxication, source);
        if source == Source::Telemetry {
            self.menu_since = None;
        }
    }

    /// The player dies; a death already reported by the other source does not count twice.
    pub fn mark_dead(&mut self, now: SystemTime) {
        if !self.is_dead() {
            self.deaths += 1;
            self.death_cause = None;
            self.life = Some(LifeState {
                kind: Life::Dead,
                since: now,
            });
        }
    }

    /// Emergency services are en route: respawn is imminent. Counts the death if
    /// it was not seen.
    pub fn mark_respawning(&mut self, now: SystemTime) {
        if !self.is_dead() {
            self.deaths += 1;
        }
        self.life = Some(LifeState {
            kind: Life::Respawning,
            since: now,
        });
    }

    /// Health is back: a death (or a wait for respawn) is over. A downed
    /// player still has health, so that state stays.
    pub fn mark_alive(&mut self) {
        if self.is_dead() {
            self.life = None;
        }
    }

    pub fn is_dead(&self) -> bool {
        matches!(
            self.life.map(|l| l.kind),
            Some(Life::Dead | Life::Respawning)
        )
    }

    /// The player is downed (no effect if already dead).
    pub fn mark_downed(&mut self, now: SystemTime) {
        if self.life.is_none() {
            self.life = Some(LifeState {
                kind: Life::Downed,
                since: now,
            });
        }
    }

    /// Resets the state (end of the game session).
    pub fn reset_session(&mut self) {
        *self = Self::default();
    }

    /// Clears the quantum trip whose ETA is more than 30 s past.
    pub fn expire(&mut self, now: SystemTime) {
        let expired = self
            .quantum
            .as_ref()
            .and_then(|q| q.value.eta)
            .is_some_and(|eta| now.duration_since(eta).is_ok_and(|d| d > QUANTUM_GRACE));
        if expired {
            self.quantum = None;
        }
        // End of loading never seen (crash, disconnect): do not stay there.
        if self
            .loading_since
            .is_some_and(|t| now.duration_since(t).is_ok_and(|d| d > LOADING_MAX))
        {
            self.loading_since = None;
        }
        if let Some(l) = self.life {
            let max = match l.kind {
                Life::Downed => DOWNED_MAX,
                Life::Dead => DEAD_MAX,
                Life::Respawning => RESPAWNING_MAX,
            };
            if now.duration_since(l.since).is_ok_and(|d| d > max) {
                self.life = None;
            }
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
        st.mark_dead(SystemTime::now());
        st.kills = 3;
        st.contracts.insert("m".into());
        st.sim_mode = Some("Arena Commander".into());
        st.in_prison = true;
        st.reset_session();
        assert_eq!(st, PlayerState::default());
    }

    #[test]
    fn a_death_counts_once_whatever_reports_it() {
        let t0 = SystemTime::now();
        let mut st = PlayerState::default();
        st.mark_downed(t0);
        assert_eq!(st.life.unwrap().kind, Life::Downed);
        assert_eq!(st.deaths, 0);
        st.mark_dead(t0);
        st.mark_dead(t0 + Duration::from_secs(1)); // the other source, same death
        assert_eq!(st.deaths, 1);
        st.mark_downed(t0); // already dead: stays dead
        assert_eq!(st.life.unwrap().kind, Life::Dead);
        st.life = None; // respawn
        st.mark_dead(t0 + Duration::from_secs(60));
        assert_eq!(st.deaths, 2);
        // Emergency services en route after a seen death: same death.
        st.mark_respawning(t0 + Duration::from_secs(70));
        assert_eq!(st.life.unwrap().kind, Life::Respawning);
        st.mark_dead(t0 + Duration::from_secs(71)); // repeated death signal
        assert_eq!(st.life.unwrap().kind, Life::Respawning);
        assert_eq!(st.deaths, 2);
        // Death never seen (telemetry off): emergency services count it.
        st.life = None;
        st.mark_respawning(t0 + Duration::from_secs(200));
        assert_eq!(st.deaths, 3);
    }

    #[test]
    fn downed_and_dead_expire_without_respawn() {
        let t0 = SystemTime::now();
        let mut st = PlayerState::default();
        st.mark_dead(t0);
        st.expire(t0 + Duration::from_secs(599));
        assert!(st.life.is_some());
        st.expire(t0 + Duration::from_secs(601));
        assert!(st.life.is_none());
        assert_eq!(st.deaths, 1);

        st.mark_downed(t0);
        st.expire(t0 + Duration::from_secs(299));
        assert!(st.life.is_some());
        st.expire(t0 + Duration::from_secs(301));
        assert!(st.life.is_none());
    }

    #[test]
    fn alive_again_ends_death_but_not_downed() {
        let t0 = SystemTime::now();
        let mut st = PlayerState::default();
        st.mark_dead(t0);
        st.mark_alive();
        assert!(st.life.is_none());
        st.mark_respawning(t0);
        st.mark_alive();
        assert!(st.life.is_none());
        // Downed with some health left: still downed.
        st.mark_downed(t0);
        st.mark_alive();
        assert_eq!(st.life.unwrap().kind, Life::Downed);
    }

    #[test]
    fn quantum_keeps_its_start_and_a_steady_eta() {
        let t0 = SystemTime::UNIX_EPOCH + Duration::from_secs(1_000);
        let first = Quantum {
            eta: Some(t0 + Duration::from_secs(60)),
            ..Quantum::default()
        }
        .continued(None, t0);
        assert_eq!(first.since, Some(t0));

        let later = t0 + Duration::from_secs(5);
        let jitter = Quantum {
            eta: Some(t0 + Duration::from_secs(62)),
            ..Quantum::default()
        }
        .continued(Some(&first), later);
        assert_eq!(jitter.since, Some(t0));
        assert_eq!(jitter.eta, Some(t0 + Duration::from_secs(60)));

        let rerouted = Quantum {
            eta: Some(t0 + Duration::from_secs(90)),
            ..Quantum::default()
        }
        .continued(Some(&jitter), later);
        assert_eq!(rerouted.eta, Some(t0 + Duration::from_secs(90)));
        assert_eq!(rerouted.since, Some(t0));
    }

    #[test]
    fn quantum_expires_30s_after_eta() {
        let t0 = Instant::now();
        let eta = SystemTime::now();
        let mut st = PlayerState::default();
        let q = Quantum {
            destination: Some("Lorville".into()),
            eta: Some(eta),
            since: None,
            distance_m: None,
        };
        set(&mut st.quantum, Some(q), Source::Telemetry, t0);
        st.expire(eta + Duration::from_secs(29));
        assert!(st.quantum.is_some());
        st.expire(eta + Duration::from_secs(31));
        assert!(st.quantum.is_none());
    }
}

//! État unifié du joueur, alimenté par le process, `Game.log` et la télémétrie.

use std::collections::BTreeSet;
use std::time::{Duration, Instant, SystemTime};

/// Une valeur télémétrie récente est prioritaire sur `Game.log` pendant cette durée.
pub const TELEMETRY_PRIORITY_WINDOW: Duration = Duration::from_secs(10);

/// Délai de grâce après l'ETA avant d'effacer un trajet quantique.
const QUANTUM_GRACE: Duration = Duration::from_secs(30);

/// Filets de sécurité si aucune réapparition n'est signalée.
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
    /// Artilleur dans une tourelle (d'après le nom du siège).
    Turret,
    Crew,
}

/// Phase de vol d'un vaisseau piloté ou occupé (hors posé et quantum).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FlightPhase {
    Space,
    Atmosphere,
    /// Train d'atterrissage sorti, pas encore posé.
    Landing,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Life {
    Downed,
    Dead,
    /// Mort, les secours (réapparition) sont en route.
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

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Quantum {
    pub destination: Option<String>,
    pub eta: Option<SystemTime>,
    /// Début du saut, posé par le moteur quand il commence.
    pub since: Option<SystemTime>,
}

/// Écart d'ETA en dessous duquel on garde l'heure d'arrivée déjà affichée.
const ETA_JITTER: Duration = Duration::from_secs(3);

impl Quantum {
    /// Suite du saut `prev` (même saut si `prev` existe) : garde l'instant de
    /// départ, et l'heure d'arrivée tant qu'elle ne bouge que de quelques
    /// secondes, pour ne pas renvoyer la présence à chaque trame.
    pub fn continued(mut self, prev: Option<&Quantum>, now: SystemTime) -> Quantum {
        self.since = prev.and_then(|p| p.since).or(Some(now));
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
    pub flight: Option<Sourced<FlightPhase>>,
    pub life: Option<LifeState>,
    /// Compteurs de la session de jeu (depuis le lancement du jeu).
    pub kills: u32,
    pub deaths: u32,
    /// Identifiants des contrats en cours.
    pub contracts: BTreeSet<String>,
    /// Mode hors univers persistant (Arena Commander, Star Marine...).
    pub sim_mode: Option<String>,
    /// Carte de la simulation en cours.
    pub sim_map: Option<String>,
    pub in_prison: bool,
    /// Ville ou station où le joueur se trouve (lieu de son inventaire local),
    /// oubliée en quittant la zone d'armistice.
    pub place: Option<String>,
    /// Écran de chargement affiché depuis cet instant.
    pub loading_since: Option<SystemTime>,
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
        clear_if(&mut self.flight, source);
    }

    /// Le joueur meurt ; une mort déjà signalée par l'autre source ne compte pas deux fois.
    pub fn mark_dead(&mut self, now: SystemTime) {
        if !self.is_dead() {
            self.deaths += 1;
            self.life = Some(LifeState {
                kind: Life::Dead,
                since: now,
            });
        }
    }

    /// Les secours sont en route : réapparition imminente. Compte la mort si
    /// elle n'avait pas été vue.
    pub fn mark_respawning(&mut self, now: SystemTime) {
        if !self.is_dead() {
            self.deaths += 1;
        }
        self.life = Some(LifeState {
            kind: Life::Respawning,
            since: now,
        });
    }

    fn is_dead(&self) -> bool {
        matches!(
            self.life.map(|l| l.kind),
            Some(Life::Dead | Life::Respawning)
        )
    }

    /// Le joueur est à terre (sans effet s'il est déjà mort).
    pub fn mark_downed(&mut self, now: SystemTime) {
        if self.life.is_none() {
            self.life = Some(LifeState {
                kind: Life::Downed,
                since: now,
            });
        }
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
        // Fin de chargement jamais vue (crash, déconnexion) : on n'y reste pas.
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
        st.mark_dead(t0 + Duration::from_secs(1)); // l'autre source, même mort
        assert_eq!(st.deaths, 1);
        st.mark_downed(t0); // déjà mort : reste mort
        assert_eq!(st.life.unwrap().kind, Life::Dead);
        st.life = None; // réapparition
        st.mark_dead(t0 + Duration::from_secs(60));
        assert_eq!(st.deaths, 2);
        // Secours en route après une mort vue : même mort.
        st.mark_respawning(t0 + Duration::from_secs(70));
        assert_eq!(st.life.unwrap().kind, Life::Respawning);
        st.mark_dead(t0 + Duration::from_secs(71)); // signal de mort répété
        assert_eq!(st.life.unwrap().kind, Life::Respawning);
        assert_eq!(st.deaths, 2);
        // Mort jamais vue (télémétrie coupée) : les secours la comptent.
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
        };
        set(&mut st.quantum, Some(q), Source::Telemetry, t0);
        st.expire(eta + Duration::from_secs(29));
        assert!(st.quantum.is_some());
        st.expire(eta + Duration::from_secs(31));
        assert!(st.quantum.is_none());
    }
}

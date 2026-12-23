//! Recap of the game session: ships flown, places visited, jumps, kills and
//! deaths. Kept on this computer only: never sent anywhere, and only the last
//! session is stored.

use std::path::Path;
use std::time::{Duration, Instant, SystemTime};

use serde::{Deserialize, Serialize};

use crate::data::DataBundle;
use crate::state::{CrewRole, PlayerState};

/// Longest gap between two observations that counts as flight time: past it,
/// the computer slept or the app was busy.
const MAX_GAP: Duration = Duration::from_secs(10);

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
struct Flown {
    name: String,
    millis: u64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SessionLog {
    /// Start of the game process: tells one session from another.
    pub started: SystemTime,
    pub ended: Option<SystemTime>,
    ships: Vec<Flown>,
    places: Vec<String>,
    jumps: u32,
    jumping: bool,
    kills: u32,
    deaths: u32,
    #[serde(skip)]
    seen: Option<Instant>,
}

/// What the app shows.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct SessionRecap {
    pub started: SystemTime,
    /// `None` while the game runs.
    pub ended: Option<SystemTime>,
    /// Vehicles at the controls and whole minutes spent there, longest first.
    pub ships: Vec<(String, u64)>,
    /// In the order they were first visited.
    pub places: Vec<String>,
    pub jumps: u32,
    pub kills: u32,
    pub deaths: u32,
}

impl SessionLog {
    pub fn new(started: SystemTime) -> SessionLog {
        SessionLog {
            started,
            ended: None,
            ships: Vec::new(),
            places: Vec::new(),
            jumps: 0,
            jumping: false,
            kills: 0,
            deaths: 0,
            seen: None,
        }
    }

    /// The stored session, if there is a readable one.
    pub fn load(path: &Path) -> Option<SessionLog> {
        let mut log: SessionLog =
            serde_json::from_str(&std::fs::read_to_string(path).ok()?).ok()?;
        // The app stopped before the game: last seen when last written. The
        // engine clears this if that game still runs.
        log.ended = log
            .ended
            .or_else(|| std::fs::metadata(path).ok()?.modified().ok());
        Some(log)
    }

    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        std::fs::write(path, serde_json::to_string(self)?)
    }

    /// Takes in the current state; called on every engine cycle.
    pub fn observe(&mut self, state: &PlayerState, data: &DataBundle, now: Instant) {
        let gap = self
            .seen
            .replace(now)
            .map_or(Duration::ZERO, |t| now.saturating_duration_since(t))
            .min(MAX_GAP);
        let at_controls = state.crew_role.as_ref().map(|r| r.value) == Some(CrewRole::Pilot);
        if let Some(class) = state.vehicle_class.as_ref().filter(|_| at_controls) {
            let (name, _) = data.ship_display(&class.value);
            let millis = gap.as_millis() as u64;
            match self.ships.iter_mut().find(|s| s.name == name) {
                Some(s) => s.millis += millis,
                None => self.ships.push(Flown { name, millis }),
            }
        }
        // The place named by the game, else the city or station from the log.
        let place = state
            .location
            .as_ref()
            .and_then(|l| l.value.spot())
            .or(state.place.as_deref())
            .filter(|_| state.sim_mode.is_none());
        if let Some(p) = place.filter(|p| !self.places.iter().any(|x| x == p)) {
            self.places.push(p.to_string());
        }
        let jumping = state.quantum.is_some();
        if jumping && !self.jumping {
            self.jumps += 1;
        }
        self.jumping = jumping;
        // Restarting the app loses the counts telemetry gave: never go down.
        self.kills = self.kills.max(state.kills);
        self.deaths = self.deaths.max(state.deaths);
    }

    pub fn recap(&self) -> SessionRecap {
        let mut ships: Vec<&Flown> = self.ships.iter().collect();
        ships.sort_by_key(|s| std::cmp::Reverse(s.millis));
        SessionRecap {
            started: self.started,
            ended: self.ended,
            ships: ships
                .into_iter()
                .map(|s| (s.name.clone(), s.millis / 60_000))
                .collect(),
            places: self.places.clone(),
            jumps: self.jumps,
            kills: self.kills,
            deaths: self.deaths,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::{set, Location, Quantum, Source};

    #[test]
    fn records_ships_places_and_jumps() {
        let data = DataBundle::embedded();
        let t0 = Instant::now();
        let at = |s: u64| t0 + Duration::from_secs(s);
        let mut log = SessionLog::new(SystemTime::UNIX_EPOCH);
        let mut st = PlayerState::default();
        let tele = Source::Telemetry;
        let place = |chain: &[&str]| {
            Some(Location {
                chain: chain.iter().map(|s| s.to_string()).collect(),
                ..Location::default()
            })
        };
        set(&mut st.location, place(&["Nyx", "Levski"]), tele, t0);
        log.observe(&st, &data, at(0));

        // A passenger flies nothing.
        set(
            &mut st.vehicle_class,
            Some("DRAK_Corsair_902046063249".to_string()),
            tele,
            t0,
        );
        set(&mut st.crew_role, Some(CrewRole::Crew), tele, t0);
        log.observe(&st, &data, at(2));
        assert!(log.recap().ships.is_empty());

        set(&mut st.crew_role, Some(CrewRole::Pilot), tele, t0);
        // The system alone is no place.
        set(&mut st.location, place(&["Nyx"]), tele, t0);
        set(&mut st.quantum, Some(Quantum::default()), tele, t0);
        for i in 0..=30 {
            log.observe(&st, &data, at(2 + i * 2));
        }
        st.quantum = None;
        log.observe(&st, &data, at(62));
        set(&mut st.quantum, Some(Quantum::default()), tele, t0);
        st.deaths = 1;
        log.observe(&st, &data, at(62));
        // The computer slept for an hour: not flight time.
        set(&mut st.location, place(&["Nyx", "Levski"]), tele, t0);
        log.observe(&st, &data, at(3_662));

        let r = log.recap();
        assert_eq!(r.ships, [("Corsair".to_string(), 1)]);
        assert_eq!(r.places, ["Levski"]);
        assert_eq!((r.jumps, r.kills, r.deaths), (2, 0, 1));
    }

    #[test]
    fn survives_a_restart_of_the_app() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("sub").join("session.json");
        assert_eq!(SessionLog::load(&path), None);
        let mut log = SessionLog::new(SystemTime::now());
        log.observe(
            &PlayerState {
                deaths: 2,
                ..PlayerState::default()
            },
            &DataBundle::embedded(),
            Instant::now(),
        );
        log.save(&path).unwrap();
        let mut back = SessionLog::load(&path).unwrap();
        assert_eq!(back.started, log.started);
        assert!(back.ended.is_some());
        // The new run has not seen the deaths: they stay.
        back.observe(
            &PlayerState::default(),
            &DataBundle::embedded(),
            Instant::now(),
        );
        assert_eq!(back.recap().deaths, 2);
        std::fs::write(&path, "nope").unwrap();
        assert_eq!(SessionLog::load(&path), None);
    }
}

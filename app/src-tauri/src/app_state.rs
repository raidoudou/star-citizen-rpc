//! État partagé de l'application : réglages, moteur, dernier statut, pause, mode démo.

use std::path::PathBuf;
use std::sync::{Mutex, MutexGuard};
use std::time::{Duration, Instant, SystemTime};

use sc_rpc_core::data::DataBundle;
use sc_rpc_core::discord::IpcTransport;
use sc_rpc_core::engine::{AppDirs, Engine, EngineHandle, EngineStatus, SourceHealth};
use sc_rpc_core::presence::build_presence;
use sc_rpc_core::process::{ProcessProbe, SysinfoProbe};
use sc_rpc_core::settings::Settings;
use sc_rpc_core::state::{Activity, CrewRole, GameMode, PlayerState, Quantum, Source, Sourced};
use sc_rpc_core::state::{VehicleKind, Zone};
use sc_rpc_core::DISCORD_APP_ID;
use tauri::{AppHandle, Emitter};
use tokio::sync::watch;

/// Clé i18n affichée dans le diagnostic quand la présence est en pause.
pub const PAUSED_KEY: &str = "app.paused";

struct Inner {
    settings: Settings,
    engine: Option<EngineHandle>,
    status: EngineStatus,
    paused: bool,
    /// Incrémentée à chaque (re)démarrage ou arrêt : invalide les anciens relais de statut.
    generation: u64,
}

pub struct AppState {
    pub dirs: AppDirs,
    pub demo: bool,
    data: DataBundle,
    inner: Mutex<Inner>,
}

/// Sonde de repli si `sysinfo` n'est pas disponible : le jeu n'est jamais détecté.
struct NoProbe;

impl ProcessProbe for NoProbe {
    fn find_game_exe(&mut self) -> Option<(PathBuf, SystemTime)> {
        None
    }
}

fn sourced<T>(value: T) -> Option<Sourced<T>> {
    Some(Sourced {
        value,
        source: Source::Log,
        at: Instant::now(),
    })
}

/// État d'exemple du mode `--demo` : pilote d'un Perseus en saut quantique à Stanton.
pub fn demo_state(now: SystemTime) -> PlayerState {
    PlayerState {
        game_running: true,
        session_start: Some(now - Duration::from_secs(80 * 60)),
        channel: Some("LIVE".into()),
        mode: sourced(GameMode::Universe),
        activity: sourced(Activity::Flying),
        crew_role: sourced(CrewRole::Pilot),
        vehicle_class: sourced("RSI_Perseus".to_string()),
        vehicle_kind: sourced(VehicleKind::Spaceship),
        system: sourced("Stanton".to_string()),
        zone: sourced(Zone::Jurisdiction("Crusader".to_string())),
        quantum: sourced(Quantum {
            destination: None,
            eta: Some(now + Duration::from_secs(42)),
        }),
        region: sourced("euw1".to_string()),
        handle: sourced("Citizen".to_string()),
        uec: sourced(1_250_000),
    }
}

fn paused_status(data_version: u32) -> EngineStatus {
    EngineStatus {
        game: None,
        log: SourceHealth::Off(PAUSED_KEY.into()),
        telemetry: SourceHealth::Off(PAUSED_KEY.into()),
        discord: false,
        data_version,
        presence: None,
    }
}

fn lock(m: &Mutex<Inner>) -> MutexGuard<'_, Inner> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

impl AppState {
    pub fn new(dirs: AppDirs, settings: Settings, demo: bool) -> AppState {
        let data = DataBundle::embedded();
        let status = paused_status(data.version);
        AppState {
            dirs,
            demo,
            data,
            inner: Mutex::new(Inner {
                settings,
                engine: None,
                status,
                paused: false,
                generation: 0,
            }),
        }
    }

    pub fn settings_path(&self) -> PathBuf {
        self.dirs.config.join("settings.json")
    }

    pub fn record_path(&self) -> PathBuf {
        self.dirs.data.join("setup.json")
    }

    pub fn settings(&self) -> Settings {
        lock(&self.inner).settings.clone()
    }

    pub fn status(&self) -> EngineStatus {
        lock(&self.inner).status.clone()
    }

    pub fn paused(&self) -> bool {
        lock(&self.inner).paused
    }

    fn demo_status(&self, settings: &Settings) -> EngineStatus {
        let presence = build_presence(&demo_state(SystemTime::now()), settings, &self.data);
        EngineStatus {
            game: Some("LIVE".into()),
            log: SourceHealth::Ok,
            telemetry: SourceHealth::Ok,
            discord: true,
            data_version: self.data.version,
            presence,
        }
    }

    fn publish_status(&self, app: &AppHandle, status: EngineStatus) {
        lock(&self.inner).status = status.clone();
        let _ = app.emit("status-changed", status);
    }

    /// Démarre le moteur (ou publie le statut de démo). Sans effet si en pause.
    pub fn start(&self, app: &AppHandle) {
        let settings = {
            let g = lock(&self.inner);
            if g.paused || g.engine.is_some() {
                return;
            }
            g.settings.clone()
        };
        if self.demo {
            self.publish_status(app, self.demo_status(&settings));
            return;
        }
        let probe: Box<dyn ProcessProbe + Send> = match SysinfoProbe::new() {
            Ok(p) => Box::new(p),
            Err(_) => Box::new(NoProbe),
        };
        let transport = Box::new(IpcTransport::new(DISCORD_APP_ID));
        let (handle, rx) = Engine::start(settings, self.dirs.clone(), probe, transport);
        let generation = {
            let mut g = lock(&self.inner);
            g.generation += 1;
            g.engine = Some(handle);
            g.generation
        };
        self.forward(app.clone(), rx, generation);
    }

    /// Relaie les changements du moteur vers l'UI tant que `generation` est la courante.
    fn forward(&self, app: AppHandle, mut rx: watch::Receiver<EngineStatus>, generation: u64) {
        tauri::async_runtime::spawn(async move {
            loop {
                let status = rx.borrow_and_update().clone();
                {
                    let state = tauri::Manager::state::<AppState>(&app);
                    let mut g = lock(&state.inner);
                    if g.generation != generation {
                        break;
                    }
                    g.status = status.clone();
                }
                let _ = app.emit("status-changed", status);
                if rx.changed().await.is_err() {
                    break;
                }
            }
        });
    }

    /// Arrête le moteur s'il tourne. BLOQUANT : ne pas appeler depuis un thread du runtime async.
    pub fn stop(&self) {
        let engine = {
            let mut g = lock(&self.inner);
            g.generation += 1;
            g.engine.take()
        };
        if let Some(engine) = engine {
            engine.shutdown();
        }
    }

    /// Applique de nouveaux réglages au moteur ou à l'aperçu de démo.
    pub fn apply_settings(&self, app: &AppHandle, settings: Settings) {
        let paused = {
            let mut g = lock(&self.inner);
            g.settings = settings.clone();
            if let Some(engine) = &g.engine {
                engine.set_settings(settings.clone());
            }
            g.paused
        };
        if self.demo && !paused {
            self.publish_status(app, self.demo_status(&settings));
        }
    }

    /// Pause (arrête le moteur et efface la présence) ou reprise. BLOQUANT.
    pub fn set_paused(&self, app: &AppHandle, paused: bool) {
        {
            let mut g = lock(&self.inner);
            if g.paused == paused {
                return;
            }
            g.paused = paused;
        }
        if paused {
            self.stop();
            self.publish_status(app, paused_status(self.data.version));
        } else {
            self.start(app);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn demo_presence_reacts_to_settings() {
        let data = DataBundle::embedded();
        let state = demo_state(SystemTime::now());
        let mut s = Settings::default_fr();
        s.show_ship = true;
        s.show_system = true;
        let p = build_presence(&state, &s, &data).expect("demo presence");
        assert!(p.details.unwrap().contains("Perseus"));
        assert!(p.state.unwrap().contains("Stanton"));
        assert!(p.end.is_some());

        s.show_ship = false;
        s.show_system = false;
        s.show_quantum = false;
        let p = build_presence(&state, &s, &data).expect("demo presence");
        assert!(!p.details.unwrap_or_default().contains("Perseus"));
        assert!(p.end.is_none());
    }

    #[test]
    fn uec_stays_hidden_in_demo_unless_enabled() {
        let data = DataBundle::embedded();
        let state = demo_state(SystemTime::now());
        let s = Settings::default_fr();
        assert!(!s.show_uec);
        let p = build_presence(&state, &s, &data).unwrap();
        assert!(!p.state.unwrap_or_default().contains("aUEC"));
    }
}

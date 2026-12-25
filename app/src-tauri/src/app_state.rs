//! Shared app state: settings, engine, last status, pause, demo mode.
//!
//! Independent of Tauri: starting the engine (`Launch`) and emitting statuses
//! (`Sink`) are injected, so pause/resume, concurrency and demo can be tested.

use std::path::PathBuf;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant, SystemTime};

use sc_rpc_core::data::DataBundle;
use sc_rpc_core::discord::IpcTransport;
use sc_rpc_core::engine::{AppDirs, Engine, EngineHandle, EngineStatus, SourceHealth};
use sc_rpc_core::presence::{build_presence, Presence};
use sc_rpc_core::process::{ProcessProbe, SysinfoProbe};
use sc_rpc_core::session::SessionRecap;
use sc_rpc_core::settings::Settings;
use sc_rpc_core::state::{Activity, CrewRole, GameMode, PlayerState, Quantum, Source, Sourced};
use sc_rpc_core::state::{FlightPhase, VehicleKind, Zone};
use sc_rpc_core::DISCORD_APP_ID;
use tokio::sync::watch;

/// i18n key shown in diagnostics while the presence is paused.
pub const PAUSED_KEY: &str = "app.paused";

/// What the app needs from a running engine.
pub trait EngineCtl: Send {
    fn set_settings(&self, settings: Settings);
    /// BLOCKING (joins the engine thread).
    fn shutdown(self: Box<Self>);
}

impl EngineCtl for EngineHandle {
    fn set_settings(&self, settings: Settings) {
        EngineHandle::set_settings(self, settings);
    }
    fn shutdown(self: Box<Self>) {
        EngineHandle::shutdown(*self);
    }
}

/// Starts an engine with these settings.
pub type Launch = Box<
    dyn Fn(Settings, &AppDirs) -> (Box<dyn EngineCtl>, watch::Receiver<EngineStatus>) + Send + Sync,
>;
/// Receives each published status (emits the `status-changed` event).
pub type Sink = Arc<dyn Fn(&EngineStatus) + Send + Sync>;

struct Inner {
    settings: Settings,
    engine: Option<Box<dyn EngineCtl>>,
    status: EngineStatus,
    paused: bool,
    /// Bumped on every (re)start or stop: invalidates old status relays.
    generation: u64,
}

pub struct AppState {
    pub dirs: AppDirs,
    pub demo: bool,
    data: DataBundle,
    inner: Arc<Mutex<Inner>>,
    sink: Sink,
    launch: Launch,
    /// Serializes start, stop, pause and resume (blocking operations).
    lifecycle: Mutex<()>,
}

/// Fallback probe when `sysinfo` is unavailable: the game is never detected.
struct NoProbe;

impl ProcessProbe for NoProbe {
    fn find_game_exe(&mut self) -> Option<(PathBuf, SystemTime)> {
        None
    }
}

/// Starts the real engine: `sysinfo` probe and Discord IPC transport.
pub fn real_launch() -> Launch {
    Box::new(|settings, dirs| {
        let probe: Box<dyn ProcessProbe + Send> = match SysinfoProbe::new() {
            Ok(p) => Box::new(p),
            Err(_) => Box::new(NoProbe),
        };
        let transport = Box::new(IpcTransport::new(DISCORD_APP_ID));
        let (handle, rx) = Engine::start(settings, dirs.clone(), probe, transport);
        (Box::new(handle) as Box<dyn EngineCtl>, rx)
    })
}

fn sourced<T>(value: T) -> Option<Sourced<T>> {
    Some(Sourced {
        value,
        source: Source::Log,
        at: Instant::now(),
    })
}

/// Sample state for `--demo` mode: piloting a Perseus in quantum travel in Stanton.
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
        last_jurisdiction: Some("Crusader".to_string()),
        quantum: sourced(Quantum {
            destination: None,
            eta: Some(now + Duration::from_secs(42)),
            since: Some(now),
            distance_m: Some(12_400_000_000),
        }),
        region: sourced("euw1".to_string()),
        handle: sourced("Citizen".to_string()),
        uec: sourced(1_250_000),
        flight: sourced(FlightPhase::Space),
        kills: 4,
        deaths: 1,
        contracts: ["demo-contract".to_string()].into(),
        ..PlayerState::default()
    }
}

/// The demo flight as the introduction shows it: whole, or with only what
/// `Game.log` tells when the player keeps telemetry off.
fn sample_state(now: SystemTime, telemetry: bool) -> PlayerState {
    let demo = demo_state(now);
    if telemetry {
        return PlayerState {
            // Long enough for the countdown to outlast the reading.
            quantum: sourced(Quantum {
                destination: None,
                eta: Some(now + Duration::from_secs(12 * 60)),
                since: Some(now),
                distance_m: Some(12_400_000_000),
            }),
            ..demo
        };
    }
    PlayerState {
        activity: None,
        crew_role: None,
        vehicle_class: None,
        vehicle_kind: None,
        quantum: None,
        flight: None,
        uec: None,
        ..demo
    }
}

fn demo_session(now: SystemTime) -> SessionRecap {
    SessionRecap {
        started: now - Duration::from_secs(80 * 60),
        ended: None,
        ships: vec![("Perseus".into(), 47), ("Ursa".into(), 12)],
        places: ["Levski", "Nyx I", "Lorville", "Everus Harbor"]
            .map(String::from)
            .to_vec(),
        jumps: 5,
        kills: 4,
        deaths: 1,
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
        session: None,
    }
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// Stores and emits `status`; emitting stays under the lock to keep the order.
fn publish_locked(g: &mut Inner, sink: &Sink, status: EngineStatus) {
    g.status = status.clone();
    sink(&status);
}

/// Accepts a status from engine generation `generation`; `false` if it is stale.
fn accept_engine_status(
    inner: &Mutex<Inner>,
    sink: &Sink,
    generation: u64,
    status: EngineStatus,
) -> bool {
    let mut g = lock(inner);
    if g.generation != generation {
        return false;
    }
    publish_locked(&mut g, sink, status);
    true
}

/// Relays engine changes while `generation` is the current one.
async fn relay(
    inner: Arc<Mutex<Inner>>,
    sink: Sink,
    generation: u64,
    mut rx: watch::Receiver<EngineStatus>,
) {
    loop {
        let status = rx.borrow_and_update().clone();
        if !accept_engine_status(&inner, &sink, generation, status) {
            break;
        }
        if rx.changed().await.is_err() {
            break;
        }
    }
}

impl AppState {
    pub fn new(
        dirs: AppDirs,
        settings: Settings,
        demo: bool,
        launch: Launch,
        sink: Sink,
    ) -> AppState {
        let data = DataBundle::embedded();
        let status = paused_status(data.version);
        AppState {
            dirs,
            demo,
            data,
            inner: Arc::new(Mutex::new(Inner {
                settings,
                engine: None,
                status,
                paused: false,
                generation: 0,
            })),
            sink,
            launch,
            lifecycle: Mutex::new(()),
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

    /// Sample card for the introduction, with the player's own settings.
    pub fn sample_presence(&self, settings: &Settings, telemetry: bool) -> Option<Presence> {
        build_presence(
            &sample_state(SystemTime::now(), telemetry),
            settings,
            &self.data,
        )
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
            session: Some(demo_session(SystemTime::now())),
        }
    }

    /// Starts the engine (or publishes the demo status). No effect while paused.
    pub fn start(&self) {
        let _life = lock(&self.lifecycle);
        self.start_locked();
    }

    fn start_locked(&self) {
        let settings = {
            let mut g = lock(&self.inner);
            if g.paused || g.engine.is_some() {
                return;
            }
            if self.demo {
                let status = self.demo_status(&g.settings);
                publish_locked(&mut g, &self.sink, status);
                return;
            }
            g.settings.clone()
        };
        let (handle, rx) = (self.launch)(settings, &self.dirs);
        let generation = {
            let mut g = lock(&self.inner);
            g.generation += 1;
            g.engine = Some(handle);
            g.generation
        };
        tauri::async_runtime::spawn(relay(self.inner.clone(), self.sink.clone(), generation, rx));
    }

    fn stop_locked(&self) {
        let engine = {
            let mut g = lock(&self.inner);
            g.generation += 1;
            g.engine.take()
        };
        if let Some(engine) = engine {
            engine.shutdown();
        }
    }

    /// Stops the engine if it runs. BLOCKING: do not call from an async runtime thread.
    pub fn stop(&self) {
        let _life = lock(&self.lifecycle);
        self.stop_locked();
    }

    /// Applies new settings to the engine or to the demo preview.
    pub fn apply_settings(&self, settings: Settings) {
        let mut g = lock(&self.inner);
        g.settings = settings.clone();
        if let Some(engine) = &g.engine {
            engine.set_settings(settings.clone());
        }
        if self.demo && !g.paused {
            let status = self.demo_status(&settings);
            publish_locked(&mut g, &self.sink, status);
        }
    }

    /// Pause explicite (tests ; l'application utilise `toggle_pause`). BLOQUANT.
    #[cfg(test)]
    pub fn set_paused(&self, paused: bool) {
        let _life = lock(&self.lifecycle);
        self.set_paused_locked(paused);
    }

    /// Toggles the pause state atomically; returns the new state. BLOCKING.
    pub fn toggle_pause(&self) -> bool {
        let _life = lock(&self.lifecycle);
        let paused = !self.paused();
        self.set_paused_locked(paused);
        paused
    }

    fn set_paused_locked(&self, paused: bool) {
        {
            let mut g = lock(&self.inner);
            if g.paused == paused {
                return;
            }
            g.paused = paused;
        }
        if paused {
            self.stop_locked();
            let mut g = lock(&self.inner);
            // Guard: only publish "paused" if the pause still holds.
            if g.paused {
                publish_locked(&mut g, &self.sink, paused_status(self.data.version));
            }
        } else {
            self.start_locked();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    #[derive(Default)]
    struct Counters {
        started: AtomicUsize,
        stopped: AtomicUsize,
        last_settings: Mutex<Option<Settings>>,
    }

    struct FakeEngine {
        c: Arc<Counters>,
        _tx: watch::Sender<EngineStatus>,
    }

    impl EngineCtl for FakeEngine {
        fn set_settings(&self, s: Settings) {
            *lock(&self.c.last_settings) = Some(s);
        }
        fn shutdown(self: Box<Self>) {
            // Wider race window: joining the real engine takes time.
            std::thread::sleep(Duration::from_millis(5));
            self.c.stopped.fetch_add(1, Ordering::SeqCst);
        }
    }

    fn running_status() -> EngineStatus {
        EngineStatus {
            game: Some("LIVE".into()),
            log: SourceHealth::Ok,
            telemetry: SourceHealth::Ok,
            discord: true,
            data_version: 1,
            presence: None,
            session: None,
        }
    }

    fn dirs() -> AppDirs {
        AppDirs {
            config: PathBuf::from("cfg"),
            cache: PathBuf::from("cache"),
            data: PathBuf::from("data"),
        }
    }

    fn make(demo: bool) -> (AppState, Arc<Counters>, Arc<Mutex<Vec<EngineStatus>>>) {
        let c = Arc::new(Counters::default());
        let emitted = Arc::new(Mutex::new(Vec::new()));
        let c2 = c.clone();
        let launch: Launch = Box::new(move |_s, _d| {
            c2.started.fetch_add(1, Ordering::SeqCst);
            let (tx, rx) = watch::channel(running_status());
            let e = FakeEngine {
                c: c2.clone(),
                _tx: tx,
            };
            (Box::new(e) as Box<dyn EngineCtl>, rx)
        });
        let e2 = emitted.clone();
        let sink: Sink = Arc::new(move |s| lock(&e2).push(s.clone()));
        let state = AppState::new(dirs(), Settings::default_fr(), demo, launch, sink);
        (state, c, emitted)
    }

    fn running(c: &Counters) -> usize {
        c.started.load(Ordering::SeqCst) - c.stopped.load(Ordering::SeqCst)
    }

    fn is_paused_status(s: &EngineStatus) -> bool {
        s.log == SourceHealth::Off(PAUSED_KEY.into())
    }

    #[test]
    fn pause_stops_engine_and_reports_paused() {
        let (state, c, emitted) = make(false);
        state.start();
        assert_eq!(running(&c), 1);

        state.set_paused(true);
        assert!(state.paused());
        assert_eq!(running(&c), 0);
        assert!(is_paused_status(&state.status()));
        assert!(state.status().presence.is_none());
        assert!(is_paused_status(lock(&emitted).last().unwrap()));
    }

    #[test]
    fn resume_restarts_engine() {
        let (state, c, _) = make(false);
        state.start();
        state.set_paused(true);
        state.set_paused(false);
        assert!(!state.paused());
        assert_eq!(c.started.load(Ordering::SeqCst), 2);
        assert_eq!(running(&c), 1);
    }

    #[test]
    fn start_is_noop_while_paused_or_running() {
        let (state, c, _) = make(false);
        state.start();
        state.start();
        assert_eq!(c.started.load(Ordering::SeqCst), 1);
        state.set_paused(true);
        state.start();
        assert_eq!(c.started.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn concurrent_toggles_end_consistent() {
        for _ in 0..20 {
            let (state, c, _) = make(false);
            let state = Arc::new(state);
            state.start();
            let threads: Vec<_> = (0..7)
                .map(|_| {
                    let s = state.clone();
                    std::thread::spawn(move || {
                        s.toggle_pause();
                    })
                })
                .collect();
            for t in threads {
                t.join().unwrap();
            }
            // 7 toggles from "running": paused.
            assert!(state.paused());
            assert_eq!(running(&c), 0);
            assert!(is_paused_status(&state.status()));

            state.toggle_pause();
            assert!(!state.paused());
            assert_eq!(running(&c), 1);
        }
    }

    #[test]
    fn stale_generation_status_is_dropped() {
        let (state, _, emitted) = make(false);
        state.start();
        // The relay task publishes the engine's first status on its own:
        // wait for it, otherwise it can land after the statuses below.
        let deadline = std::time::Instant::now() + Duration::from_secs(5);
        while lock(&emitted).is_empty() {
            assert!(
                std::time::Instant::now() < deadline,
                "relay never published"
            );
            std::thread::sleep(Duration::from_millis(1));
        }
        let gen = lock(&state.inner).generation;
        let before = lock(&emitted).len();

        let mut stale = running_status();
        stale.data_version = 99;
        assert!(!accept_engine_status(
            &state.inner,
            &state.sink,
            gen - 1,
            stale
        ));
        assert_eq!(lock(&emitted).len(), before);
        assert_ne!(state.status().data_version, 99);

        let mut fresh = running_status();
        fresh.data_version = 7;
        assert!(accept_engine_status(&state.inner, &state.sink, gen, fresh));
        assert_eq!(state.status().data_version, 7);

        // After a stop, the current generation is invalidated.
        state.stop();
        assert!(!accept_engine_status(
            &state.inner,
            &state.sink,
            gen,
            running_status()
        ));
    }

    #[test]
    fn settings_are_forwarded_to_engine() {
        let (state, c, _) = make(false);
        state.start();
        let s = Settings {
            show_zone: true,
            ..Settings::default_fr()
        };
        state.apply_settings(s.clone());
        assert_eq!(lock(&c.last_settings).clone(), Some(s.clone()));
        assert_eq!(state.settings(), s);
    }

    #[test]
    fn demo_never_shows_uec_unless_enabled() {
        let (state, c, _) = make(true);
        state.start();
        assert_eq!(c.started.load(Ordering::SeqCst), 0, "demo starts no engine");

        let off = Settings {
            show_uec: false,
            ..Settings::default_fr()
        };
        state.apply_settings(off);
        let p = state.status().presence.unwrap();
        assert!(!p.state.unwrap_or_default().contains("aUEC"));

        let on = Settings {
            show_uec: true,
            ..Settings::default_fr()
        };
        state.apply_settings(on);
        let p = state.status().presence.unwrap();
        assert!(p.state.unwrap_or_default().contains("aUEC"));
    }

    #[test]
    fn demo_status_not_overwritten_while_paused() {
        let (state, _, _) = make(true);
        state.start();
        state.set_paused(true);
        state.apply_settings(Settings::default_fr());
        assert!(is_paused_status(&state.status()));
        state.set_paused(false);
        assert!(state.status().presence.is_some());
    }

    /// The introduction's comparison must be honest: without telemetry, the
    /// sample card holds only what `Game.log` tells.
    #[test]
    fn sample_card_without_telemetry_shows_only_the_log() {
        let data = DataBundle::embedded();
        let card = |telemetry| {
            let state = sample_state(SystemTime::now(), telemetry);
            let p = build_presence(&state, &Settings::default_fr(), &data).unwrap();
            serde_json::to_string(&p).unwrap()
        };
        assert!(card(true).contains("Perseus"));
        let log_only = card(false);
        assert!(!log_only.contains("Perseus"), "{log_only}");
        assert!(!log_only.contains("jump"), "{log_only}");
        assert!(log_only.contains("Stanton"), "{log_only}");
    }

    #[test]
    fn demo_presence_reacts_to_settings() {
        let data = DataBundle::embedded();
        let state = demo_state(SystemTime::now());
        let mut s = Settings::default_fr();
        s.show_ship = true;
        s.show_system = true;
        let p = build_presence(&state, &s, &data).expect("demo presence");
        assert!(p.details.unwrap().contains("Perseus"));
        // In quantum travel the second line gives the jump's length.
        assert!(p.state.unwrap().contains("12.4 Gm jump"));
        assert!(p.end.is_some());

        s.show_ship = false;
        s.show_system = false;
        s.show_quantum = false;
        let p = build_presence(&state, &s, &data).expect("demo presence");
        assert!(!p.details.unwrap_or_default().contains("Perseus"));
        assert!(!p.state.unwrap_or_default().contains("Stanton"));
        assert!(p.end.is_none());
    }
}

//! Orchestration engine: probes the process, follows `Game.log`, receives
//! telemetry, keeps the player state and publishes the Discord presence.

use std::path::PathBuf;
use std::thread::JoinHandle;
use std::time::{Duration, Instant, SystemTime};

use serde::Serialize;
use tokio::sync::{mpsc, watch};

use crate::data::DataBundle;
use crate::datasync::{self, DATA_PUBKEY};
use crate::discord::{DiscordTransport, Publisher};
use crate::log::rules::{region_code, LogEvent, LogRules};
use crate::log::tailer::LogTailer;
use crate::presence::{build_presence, Presence};
use crate::process::{default_install_dir, resolve_install, GamePaths, ProcessProbe};
use crate::session::{SessionLog, SessionRecap};
use crate::settings::Settings;
use crate::state::{
    Activity, Air, DeathCause, GameMode, Location, PlayerState, Source, VehicleKind, Zone,
};
use crate::telemetry::client::{spawn_telemetry, TelemetryEvent};
use crate::telemetry::passphrase;
use crate::telemetry::schema::load_pool;
use crate::telemetry::snapshot::{GameSignal, GameState, TelemetrySnapshot, Vitals};

/// Loop period (short in tests).
#[cfg(not(test))]
const LOOP_INTERVAL: Duration = Duration::from_secs(2);
#[cfg(test)]
const LOOP_INTERVAL: Duration = Duration::from_millis(50);

/// Every i18n key the engine can emit in `SourceHealth`.
pub const HEALTH_KEYS: &[&str] = &[
    "log.missing",
    "log.waiting_game",
    "telemetry.waiting_game",
    "telemetry.no_port",
    "telemetry.schema_missing",
    "telemetry.disconnected",
    "telemetry.unavailable_build",
    "telemetry.no_passphrase",
    "telemetry.bad_passphrase",
    "telemetry.not_allowed",
];

#[derive(Debug, Clone, PartialEq, Serialize)]
pub enum SourceHealth {
    Ok,
    /// i18n key.
    Waiting(String),
    /// i18n key.
    Off(String),
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct EngineStatus {
    /// Channel of the running game (`LIVE`, ...), `None` if the game is closed.
    pub game: Option<String>,
    pub log: SourceHealth,
    pub telemetry: SourceHealth,
    pub discord: bool,
    pub data_version: u32,
    pub presence: Option<Presence>,
    /// Recap of the current game session, else of the last one.
    pub session: Option<SessionRecap>,
}

#[derive(Debug, Clone)]
pub struct AppDirs {
    pub config: PathBuf,
    pub cache: PathBuf,
    pub data: PathBuf,
}

enum Command {
    Settings(Box<Settings>),
    Data(Box<DataBundle>),
    Shutdown,
}

pub struct Engine;

pub struct EngineHandle {
    cmd_tx: mpsc::UnboundedSender<Command>,
    thread: Option<JoinHandle<()>>,
}

impl EngineHandle {
    pub fn set_settings(&self, settings: Settings) {
        let _ = self.cmd_tx.send(Command::Settings(Box::new(settings)));
    }

    pub fn set_data(&self, data: DataBundle) {
        let _ = self.cmd_tx.send(Command::Data(Box::new(data)));
    }

    /// Clears the presence, stops telemetry and waits for the engine to finish.
    pub fn shutdown(mut self) {
        let _ = self.cmd_tx.send(Command::Shutdown);
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

impl Engine {
    pub fn start(
        settings: Settings,
        dirs: AppDirs,
        probe: Box<dyn ProcessProbe + Send>,
        transport: Box<dyn DiscordTransport + Send>,
    ) -> (EngineHandle, watch::Receiver<EngineStatus>) {
        let data = datasync::load_best(&dirs.cache, DATA_PUBKEY);
        let (status_tx, status_rx) = watch::channel(EngineStatus {
            game: None,
            log: SourceHealth::Waiting("log.waiting_game".into()),
            telemetry: SourceHealth::Waiting("telemetry.waiting_game".into()),
            discord: false,
            data_version: data.version,
            presence: None,
            session: None,
        });
        let (cmd_tx, cmd_rx) = mpsc::unbounded_channel();
        let (cache_dir, data_version) = (dirs.cache.clone(), data.version);
        let sync_tx = cmd_tx.clone();
        let core = Core::new(settings, dirs, data, probe, transport, status_tx);
        let thread = std::thread::Builder::new()
            .name("sc-rpc-engine".into())
            .spawn(move || {
                let rt = tokio::runtime::Builder::new_current_thread()
                    .enable_all()
                    .build()
                    .expect("engine runtime");
                // Signed data: at startup then every 6 h, without blocking the engine.
                rt.spawn(datasync::sync_loop(
                    cache_dir,
                    DATA_PUBKEY,
                    data_version,
                    datasync::REFRESH_EVERY,
                    move |bundle| {
                        let _ = sync_tx.send(Command::Data(Box::new(bundle)));
                    },
                ));
                rt.block_on(core.run(cmd_rx));
            })
            .expect("engine thread");
        (
            EngineHandle {
                cmd_tx,
                thread: Some(thread),
            },
            status_rx,
        )
    }
}

/// Adaptateur `Box<dyn DiscordTransport + Send>` -> `DiscordTransport`.
struct BoxedTransport(Box<dyn DiscordTransport + Send>);

impl DiscordTransport for BoxedTransport {
    fn connect(&mut self) -> Result<(), String> {
        self.0.connect()
    }
    fn set(&mut self, a: &Presence) -> Result<(), String> {
        self.0.set(a)
    }
    fn clear(&mut self) -> Result<(), String> {
        self.0.clear()
    }
}

/// Part of the state that belongs to one game instance.
struct GameCtx {
    started: SystemTime,
    paths: Option<GamePaths>,
    tailer: Option<LogTailer>,
}

struct Telemetry {
    task: tokio::task::JoinHandle<()>,
    port_tx: watch::Sender<Option<u16>>,
}

struct Core {
    settings: Settings,
    dirs: AppDirs,
    data: DataBundle,
    rules: LogRules,
    probe: Box<dyn ProcessProbe + Send>,
    publisher: Publisher<BoxedTransport>,
    state: PlayerState,
    session: Option<SessionLog>,
    /// Last time the session was written to disk.
    session_saved: Instant,
    game: Option<GameCtx>,
    log_health: SourceHealth,
    telemetry_health: SourceHealth,
    telemetry: Option<Telemetry>,
    telem_rx: Option<mpsc::Receiver<TelemetryEvent>>,
    /// Last port read from `Game.log` (kept if telemetry restarts).
    port: Option<u16>,
    /// Last time the known ports were tried.
    port_guessed: Option<Instant>,
    read_uec_tx: watch::Sender<bool>,
    status_tx: watch::Sender<EngineStatus>,
}

/// Readable name of a mode missing from the data: `EA_PirateSwarm` → `Pirate Swarm`.
fn mode_label(rules: &str) -> String {
    let code = rules.strip_prefix("EA_").unwrap_or(rules);
    let mut out = String::new();
    let mut prev: Option<char> = None;
    for c in code.chars() {
        if c == '_' {
            out.push(' ');
        } else {
            let boundary = c.is_ascii_uppercase()
                && prev.is_some_and(|p| p.is_ascii_lowercase() || p.is_ascii_digit());
            if boundary {
                out.push(' ');
            }
            out.push(c);
        }
        prev = Some(c);
    }
    let out = out.split_whitespace().collect::<Vec<_>>().join(" ");
    if out.is_empty() {
        "Electronic Access".to_string()
    } else {
        out
    }
}

/// Readable name of an inventory location: `Stanton4_NewBabbage` → `New Babbage`
/// (system and body prefix removed, words split). Some codes end with the
/// real name: `location_ht_a_logistics_m_hubremote_001 (Covalex Center R1YW67)`.
fn place_label(code: &str) -> String {
    let named = code
        .strip_suffix(')')
        .and_then(|c| c.split_once(" ("))
        .map(|(_, name)| name.trim())
        .filter(|name| !name.is_empty());
    if let Some(name) = named {
        return name.to_string();
    }
    let rest = match code.split_once('_') {
        Some((head, rest)) if !rest.is_empty() && head.chars().any(|c| c.is_ascii_digit()) => rest,
        _ => code,
    };
    let mut out = String::new();
    let mut prev: Option<char> = None;
    for c in rest.chars() {
        if c == '_' {
            out.push(' ');
        } else {
            if c.is_ascii_uppercase() && prev.is_some_and(|p| p.is_ascii_lowercase()) {
                out.push(' ');
            }
            out.push(c);
        }
        prev = Some(c);
    }
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Map code of a simulation loading screen:
/// `EA_TheGoodDr_FreeFlight` → `TheGoodDr` (the last segment is the mode).
fn sim_map_code(map: &str) -> Option<&str> {
    let rest = map.strip_prefix("EA_")?;
    let code = rest.rsplit_once('_').map_or(rest, |(m, _)| m);
    (!code.is_empty()).then_some(code)
}

/// Game rules of the loaded level: `SC_*` is the persistent universe, any
/// other is a simulation mode (Arena Commander, Star Marine...).
fn apply_game_rules(s: &mut PlayerState, data: &DataBundle, rules: &str) {
    if rules.starts_with("SC_") {
        s.sim_map = None;
    }
    let previous = s.sim_mode.take();
    s.sim_mode = if rules.starts_with("SC_") {
        None
    } else {
        Some(
            data.game_modes
                .get(rules)
                .cloned()
                .unwrap_or_else(|| mode_label(rules)),
        )
    };
    // A new mode starts with a new life.
    if s.sim_mode != previous {
        s.life = None;
    }
}

/// Aboard a ship off a seat. The ship's channel stays joined near it, and
/// walking out writes nothing to the log; but telemetry's place changes
/// (inside: the system alone; outside: down to the planet). The place on
/// leaving the seat stands for "inside"; on foot elsewhere, the player is out,
/// and back in when it comes back.
///
/// The place does not always change (a Mustang on Nyx I: `Nyx I` at the
/// controls and outside). The air does: a ship's is pressurised at 21 °C.
fn track_aboard(
    s: &mut PlayerState,
    activity: Option<Activity>,
    at_post: bool,
    loc: Option<&Location>,
    air: Option<Air>,
) {
    let Some(ship) = s.ship_channel.clone() else {
        return;
    };
    match activity {
        Some(Activity::OnFoot) => {
            let outside = air.is_some_and(|a| {
                !a.pressurised() || s.aboard_air.is_some_and(|inside| !a.is_like(&inside))
            });
            if outside {
                // Straight out of the seat: no place inside was seen.
                s.take_aboard_place = false;
                s.aboard = None;
                return;
            }
            let Some(chain) = loc.map(|l| &l.chain) else {
                return;
            };
            if s.take_aboard_place {
                s.take_aboard_place = false;
                s.aboard_place = Some(chain.clone());
            }
            // Unknown inside (a channel read from an older log): not claimed.
            s.aboard = s
                .aboard_place
                .as_ref()
                .is_some_and(|inside| inside == chain)
                .then_some(ship);
        }
        // Out in space.
        Some(Activity::Eva) => s.aboard = None,
        // At a seat: the next place on foot is inside.
        Some(_) => {
            s.aboard = Some(ship);
            s.take_aboard_place = true;
            // A new seat, maybe in another ship: its place is not known yet.
            s.aboard_place = None;
            // Climbing out, the player still counts as seated with the air of
            // the outside, but no longer holds the post.
            if let Some(air) = air.filter(|a| at_post && a.pressurised()) {
                s.aboard_air = Some(air);
            }
        }
        None => {}
    }
}

/// Ports the game's telemetry server is known to use (5.0, 4.10).
const KNOWN_PORTS: [u16; 2] = [2942, 50051];
/// Time left to the game to log its port before the known ones are tried,
/// then between two tries.
const PORT_GUESS_EVERY: Duration = Duration::from_secs(60);

/// First of these ports that accepts a connection on this machine.
fn open_port(candidates: impl IntoIterator<Item = u16>) -> Option<u16> {
    candidates.into_iter().find(|port| {
        let addr = std::net::SocketAddr::from(([127, 0, 0, 1], *port));
        // A refused connection takes 2 s to fail on Windows.
        std::net::TcpStream::connect_timeout(&addr, Duration::from_millis(200)).is_ok()
    })
}

/// Last telemetry port announced in a whole log.
fn port_in_log(path: &std::path::Path, rules: &LogRules) -> Option<u16> {
    let out = LogTailer::new(path.to_path_buf()).poll().ok()?;
    out.lines
        .iter()
        .rev()
        .find_map(|line| match rules.match_line(line) {
            Some(LogEvent::TelemetryPort(port)) => Some(port),
            _ => None,
        })
}

/// A log event this recent happened now, not in an older part of the log.
const FRESH_EVENT: Duration = Duration::from_secs(30);

/// The Ursa's driver has a "pilot" seat and no vehicle frame: only the table
/// of ground vehicles tells it from a ship whose frame is still to come.
fn complete_ground_vehicle(snap: &mut TelemetrySnapshot, data: &DataBundle) {
    let ground = snap.vehicle_kind.is_none()
        && snap.activity.is_none()
        && snap.crew_role.is_some()
        && snap
            .vehicle_class
            .as_deref()
            .is_some_and(|c| data.is_ground_vehicle(c));
    if ground {
        snap.vehicle_kind = Some(VehicleKind::Ground);
        snap.activity = Some(Activity::InGroundVehicle);
    }
}

/// The session is written to disk this often, for an app that gets killed.
const SESSION_SAVE_EVERY: Duration = Duration::from_secs(60);

fn session_path(dirs: &AppDirs) -> PathBuf {
    dirs.data.join("session.json")
}

fn compile(data: &DataBundle) -> LogRules {
    LogRules::compile(&data.log_rules).expect("validated bundle compiles")
}

fn waiting_game() -> (SourceHealth, SourceHealth) {
    (
        SourceHealth::Waiting("log.waiting_game".into()),
        SourceHealth::Waiting("telemetry.waiting_game".into()),
    )
}

impl Core {
    fn new(
        settings: Settings,
        dirs: AppDirs,
        data: DataBundle,
        probe: Box<dyn ProcessProbe + Send>,
        transport: Box<dyn DiscordTransport + Send>,
        status_tx: watch::Sender<EngineStatus>,
    ) -> Core {
        let (log_health, telemetry_health) = waiting_game();
        let (read_uec_tx, _) = watch::channel(settings.show_uec);
        Core {
            rules: compile(&data),
            session: SessionLog::load(&session_path(&dirs)),
            session_saved: Instant::now(),
            settings,
            dirs,
            data,
            probe,
            publisher: Publisher::new(BoxedTransport(transport)),
            state: PlayerState::default(),
            game: None,
            log_health,
            telemetry_health,
            telemetry: None,
            telem_rx: None,
            port: None,
            port_guessed: None,
            read_uec_tx,
            status_tx,
        }
    }

    async fn run(mut self, mut cmd_rx: mpsc::UnboundedReceiver<Command>) {
        let mut interval = tokio::time::interval(LOOP_INTERVAL);
        interval.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
        loop {
            tokio::select! {
                _ = interval.tick() => self.step(),
                cmd = cmd_rx.recv() => match cmd {
                    Some(Command::Settings(s)) => self.apply_settings(*s),
                    Some(Command::Data(d)) => self.apply_data(*d),
                    Some(Command::Shutdown) | None => break,
                },
                ev = recv_telemetry(&mut self.telem_rx) => match ev {
                    Some(ev) => self.on_telemetry(ev),
                    None => self.telem_rx = None,
                },
            }
            self.publish();
        }
        self.save_session();
        self.stop_telemetry();
        self.state = PlayerState::default();
        self.publish();
    }

    /// One cycle: process, log, expiry.
    fn step(&mut self) {
        match self.probe.find_game_exe() {
            None => {
                if self.game.is_some() {
                    self.on_game_closed();
                }
            }
            Some((exe, started)) => {
                if self.game.as_ref().map(|g| g.started) != Some(started) {
                    self.on_new_game(&exe, started);
                }
                self.retry_paths(&exe);
                self.poll_log();
                self.guess_port();
            }
        }
        self.state.expire(SystemTime::now());
        if self.game.is_some() && self.session_saved.elapsed() >= SESSION_SAVE_EVERY {
            self.save_session();
        }
    }

    /// Best effort: without it, only a restart of the app loses the recap.
    fn save_session(&mut self) {
        self.session_saved = Instant::now();
        if let Some(s) = &self.session {
            let _ = s.save(&session_path(&self.dirs));
        }
    }

    fn resolve_paths(&self, exe: &std::path::Path) -> Option<GamePaths> {
        resolve_install(
            Some(exe),
            self.settings.game_dir.as_deref(),
            default_install_dir().as_deref(),
        )
    }

    fn on_new_game(&mut self, exe: &std::path::Path, started: SystemTime) {
        self.stop_telemetry();
        self.port = None;
        self.state = PlayerState {
            game_running: true,
            session_start: Some(started),
            ..PlayerState::default()
        };
        // The app restarted while the game ran: same session.
        match &mut self.session {
            Some(s) if s.started == started => s.ended = None,
            s => *s = Some(SessionLog::new(started)),
        }
        let paths = self.resolve_paths(exe);
        self.game = Some(GameCtx {
            started,
            paths: None,
            tailer: None,
        });
        self.log_health = SourceHealth::Off("log.missing".into());
        self.telemetry_health = SourceHealth::Off("telemetry.schema_missing".into());
        self.set_paths(paths);
    }

    /// Retries path resolution (`game_dir` setting changed mid-game).
    fn retry_paths(&mut self, exe: &std::path::Path) {
        let Some(g) = &self.game else { return };
        if g.paths.is_some() {
            return;
        }
        let paths = self.resolve_paths(exe);
        self.set_paths(paths);
    }

    fn set_paths(&mut self, paths: Option<GamePaths>) {
        let Some(paths) = paths else { return };
        self.state.channel = Some(paths.channel.clone());
        self.state.game_version = crate::process::game_version(&paths.game_log);
        self.log_health = SourceHealth::Ok;
        if let Some(g) = &mut self.game {
            g.tailer = Some(LogTailer::new(paths.game_log.clone()));
            g.paths = Some(paths);
        }
        self.start_telemetry();
    }

    fn on_game_closed(&mut self) {
        if let Some(s) = &mut self.session {
            s.ended = Some(SystemTime::now());
        }
        self.save_session();
        self.stop_telemetry();
        self.game = None;
        self.port = None;
        self.state = PlayerState::default();
        (self.log_health, self.telemetry_health) = waiting_game();
    }

    fn poll_log(&mut self) {
        let Some(game) = self.game.as_mut() else {
            return;
        };
        let started = game.started;
        let Some(tailer) = game.tailer.as_mut() else {
            return;
        };
        let mtime_of = |p: &std::path::Path| std::fs::metadata(p).ok()?.modified().ok();
        // A log older than the process belongs to the previous session. When
        // another instance holds Game.log, the game writes Game(N).log instead:
        // follow it, but never leave a log this game is writing.
        if mtime_of(tailer.path()).is_none_or(|m| m < started) {
            let active = game
                .paths
                .as_ref()
                .and_then(|p| crate::process::active_log(&p.game_log, started));
            if let Some(active) = active.filter(|a| a != tailer.path()) {
                *tailer = LogTailer::new(active);
            }
        }
        let mtime = mtime_of(tailer.path());
        if mtime.is_some_and(|m| m < started) {
            self.log_health = SourceHealth::Waiting("log.waiting_game".into());
            return;
        }
        match tailer.poll() {
            Ok(out) => {
                self.log_health = SourceHealth::Ok;
                if out.reset {
                    let (running, start, channel, version) = (
                        self.state.game_running,
                        self.state.session_start,
                        self.state.channel.take(),
                        self.state.game_version.take(),
                    );
                    self.state.reset_session();
                    self.state.game_running = running;
                    self.state.session_start = start;
                    self.state.channel = channel;
                    self.state.game_version = version;
                    // The old port is stale along with the old log.
                    self.port = None;
                    if let Some(t) = &self.telemetry {
                        t.port_tx.send_replace(None);
                        self.telemetry_health = SourceHealth::Waiting("telemetry.no_port".into());
                    }
                }
                for line in &out.lines {
                    if let Some(ev) = self.rules.match_line(line) {
                        // When it happened, not when it was read: the whole log
                        // is read again after an app restart.
                        let now = SystemTime::now();
                        let at = crate::log::line_time(line)
                            .unwrap_or(now)
                            .clamp(started.min(now), now);
                        self.on_log_event(ev, at);
                    }
                }
            }
            Err(_) => self.log_health = SourceHealth::Waiting("log.missing".into()),
        }
    }

    /// `at`: when the event happened (time of its log line).
    fn on_log_event(&mut self, ev: LogEvent, at: SystemTime) {
        let now = Instant::now();
        let s = &mut self.state;
        match ev {
            LogEvent::LoadingScreenOpened => s.loading_since = Some(at),
            LogEvent::LoadingScreenClosed { map } => {
                s.loading_since = None;
                if map.starts_with("Frontend") {
                    crate::state::set(&mut s.mode, Some(GameMode::MainMenu), Source::Log, now);
                    // Back to the menu: the universe we left has no location any more.
                    crate::state::set(&mut s.system, None, Source::Log, now);
                    crate::state::set(&mut s.zone, None, Source::Log, now);
                    crate::state::set(&mut s.quantum, None, Source::Log, now);
                    crate::state::set(&mut s.body, None, Source::Log, now);
                    crate::state::set(&mut s.region, None, Source::Log, now);
                    crate::state::set(&mut s.flight, None, Source::Log, now);
                    s.last_jurisdiction = None;
                    s.life = None;
                    s.in_prison = false;
                    s.place = None;
                    s.sim_mode = None;
                    s.sim_map = None;
                    s.aboard = None;
                    s.ship_channel = None;
                    s.aboard_place = None;
                    s.take_aboard_place = false;
                    s.aboard_air = None;
                } else if let Some(code) = sim_map_code(&map) {
                    s.sim_map = Some(
                        self.data
                            .game_maps
                            .get(code)
                            .cloned()
                            .unwrap_or_else(|| mode_label(code)),
                    );
                } else {
                    crate::state::set(&mut s.mode, Some(GameMode::Universe), Source::Log, now);
                    // Only known maps name a system (LIVE: "pu").
                    if let Some(system) = self.data.systems.get(&map).cloned() {
                        crate::state::set(&mut s.system, Some(system), Source::Log, now);
                    }
                }
            }
            LogEvent::JoinPu { shard } => {
                crate::state::set(&mut s.mode, Some(GameMode::Universe), Source::Log, now);
                crate::state::set(&mut s.region, region_code(&shard), Source::Log, now);
            }
            LogEvent::ArmisticeEnter => {
                crate::state::set(&mut s.zone, Some(Zone::Armistice), Source::Log, now)
            }
            LogEvent::ArmisticeLeave => {
                s.place = None;
                let back = s.last_jurisdiction.clone().map(Zone::Jurisdiction);
                crate::state::set(&mut s.zone, back, Source::Log, now)
            }
            LogEvent::JurisdictionEnter { name } => {
                if let Some(system) = self.data.jurisdiction_systems.get(&name).cloned() {
                    crate::state::set(&mut s.system, Some(system), Source::Log, now);
                }
                s.last_jurisdiction = Some(name.clone());
                // Still inside an armistice zone: that stays the shown zone.
                let in_armistice = s.zone.as_ref().is_some_and(|z| z.value == Zone::Armistice);
                if !in_armistice {
                    crate::state::set(
                        &mut s.zone,
                        Some(Zone::Jurisdiction(name)),
                        Source::Log,
                        now,
                    );
                }
            }
            LogEvent::QuantumArrived => crate::state::set(&mut s.quantum, None, Source::Log, now),
            LogEvent::TelemetryPort(p) => self.on_port(p),
            // Nothing will come: say so rather than wait for a port.
            LogEvent::TelemetryUnavailable => {
                self.telemetry_health = SourceHealth::Off("telemetry.unavailable_build".into());
            }
            LogEvent::Handle(h) => crate::state::set(&mut s.handle, Some(h), Source::Log, now),
            LogEvent::VehicleControlReleased { .. } => {
                crate::state::set(&mut s.crew_role, None, Source::Log, now)
            }
            LogEvent::ActorDeath { victim, killer } => {
                // Without a known handle, there is no telling who is who.
                let Some(me) = s.handle.as_ref().map(|h| h.value.clone()) else {
                    return;
                };
                if victim == me {
                    s.mark_dead(at);
                } else if killer == me {
                    s.kills += 1;
                }
            }
            LogEvent::LocalDeath => s.mark_dead(at),
            LogEvent::ActorDead { victim } => {
                if s.handle.as_ref().is_some_and(|h| h.value == victim) {
                    s.mark_dead(at);
                }
            }
            LogEvent::ContractAccepted { mission } => {
                if mission.chars().any(|c| c != '0' && c != '-') {
                    s.contracts.insert(mission);
                }
            }
            LogEvent::ContractEnded { mission } => {
                s.contracts.remove(&mission);
            }
            LogEvent::GameRules { rules } => apply_game_rules(s, &self.data, &rules),
            LogEvent::InventoryLocation { location } => {
                let lower = location.to_lowercase();
                s.in_prison = self
                    .data
                    .prison_locations
                    .iter()
                    .any(|p| lower.contains(&p.to_lowercase()));
                s.place = (!s.in_prison).then(|| {
                    self.data
                        .location_names
                        .get(&location)
                        .cloned()
                        .unwrap_or_else(|| place_label(&location))
                });
            }
            // Gone from there: the log names no place until an inventory opens
            // in the next one.
            LogEvent::LandingChanged { from, to } => {
                if from != "0" && from != to {
                    s.place = None;
                }
            }
            LogEvent::LocalDowned => s.mark_downed(at),
            LogEvent::LocalRespawning => s.mark_respawning(at),
            LogEvent::LocalSpawned => {
                // Respawn: new life, and the game will report the location again.
                s.life = None;
                s.place = None;
                s.aboard = None;
                s.ship_channel = None;
                s.aboard_place = None;
                s.take_aboard_place = false;
                s.aboard_air = None;
            }
            // Only a channel named after a known ship: other channels
            // could share the shape.
            LogEvent::ShipChannelJoined { ship } => {
                if let Some(class) = self.data.ship_by_channel(&ship) {
                    s.aboard = Some(class.to_string());
                    s.ship_channel = Some(class.to_string());
                    s.aboard_place = None;
                    s.aboard_air = None;
                    // Read again from an older log, it says nothing of where
                    // the player is now.
                    let fresh = SystemTime::now()
                        .duration_since(at)
                        .map_or(true, |d| d < FRESH_EVENT);
                    s.take_aboard_place = fresh;
                }
            }
            LogEvent::ShipChannelLeft { ship } => {
                let left = self.data.ship_by_channel(&ship);
                if left.is_none() || s.ship_channel.as_deref() == left {
                    s.aboard = None;
                    s.ship_channel = None;
                    s.aboard_place = None;
                    s.take_aboard_place = false;
                    s.aboard_air = None;
                }
            }
            LogEvent::LocalHealed => {
                if s.life.is_some_and(|l| l.kind == crate::state::Life::Downed) {
                    s.life = None;
                }
            }
        }
    }

    /// The log names no port (a wording the rules do not know): tries the one
    /// set in `user.cfg`, then the known ones. A port logged later wins.
    fn guess_port(&mut self) {
        let waiting = SourceHealth::Waiting("telemetry.no_port".into());
        if self.port.is_some() || self.telemetry_health != waiting {
            return;
        }
        let Some(game) = &self.game else { return };
        let settled = game.started.elapsed().is_ok_and(|d| d >= PORT_GUESS_EVERY);
        let due = self
            .port_guessed
            .is_none_or(|t| t.elapsed() >= PORT_GUESS_EVERY);
        if !settled || !due {
            return;
        }
        self.port_guessed = Some(Instant::now());
        let set = game
            .paths
            .as_ref()
            .and_then(|p| crate::setup::status(p).port);
        if let Some(port) = open_port(set.into_iter().chain(KNOWN_PORTS)) {
            self.on_port(port);
        }
    }

    fn on_port(&mut self, port: u16) {
        self.port = Some(port);
        if let Some(t) = &self.telemetry {
            t.port_tx.send_replace(Some(port));
            if self.telemetry_health == SourceHealth::Waiting("telemetry.no_port".into()) {
                self.telemetry_health = SourceHealth::Waiting("telemetry.disconnected".into());
            }
        }
    }

    fn on_telemetry(&mut self, ev: TelemetryEvent) {
        match ev {
            TelemetryEvent::Connected(_) => self.telemetry_health = SourceHealth::Ok,
            TelemetryEvent::Snapshot(snap) => self.apply_snapshot(*snap),
            TelemetryEvent::Disconnected(_) => {
                self.telemetry_health = SourceHealth::Waiting("telemetry.disconnected".into());
                self.state.clear_source(Source::Telemetry);
            }
            TelemetryEvent::Rejected { had_passphrase } => {
                let key = if had_passphrase {
                    "telemetry.bad_passphrase"
                } else {
                    "telemetry.no_passphrase"
                };
                self.telemetry_health = SourceHealth::Waiting(key.into());
                self.state.clear_source(Source::Telemetry);
            }
        }
    }

    fn apply_snapshot(&mut self, mut snap: TelemetrySnapshot) {
        use crate::state::set;
        complete_ground_vehicle(&mut snap, &self.data);
        let now = Instant::now();
        let s = &mut self.state;
        set(&mut s.activity, snap.activity, Source::Telemetry, now);
        set(&mut s.crew_role, snap.crew_role, Source::Telemetry, now);
        set(
            &mut s.vehicle_class,
            snap.vehicle_class,
            Source::Telemetry,
            now,
        );
        set(
            &mut s.vehicle_kind,
            snap.vehicle_kind,
            Source::Telemetry,
            now,
        );
        let prev = s.quantum.as_ref().map(|q| &q.value);
        let quantum = snap.quantum.map(|q| q.continued(prev, SystemTime::now()));
        set(&mut s.quantum, quantum, Source::Telemetry, now);
        set(&mut s.flight, snap.flight, Source::Telemetry, now);
        set(&mut s.body, snap.body, Source::Telemetry, now);
        set(&mut s.operator, snap.operator, Source::Telemetry, now);
        set(
            &mut s.vehicle_status,
            snap.vehicle_status,
            Source::Telemetry,
            now,
        );
        set(&mut s.contract, snap.contract, Source::Telemetry, now);
        set(&mut s.crime_stat, snap.crime_stat, Source::Telemetry, now);
        set(
            &mut s.intoxication,
            snap.intoxication,
            Source::Telemetry,
            now,
        );
        s.menu_since = snap
            .menu_open
            .then(|| s.menu_since.unwrap_or_else(SystemTime::now));
        if let Some(name) = snap.player_name {
            set(&mut s.handle, Some(name), Source::Telemetry, now);
        }
        // The game's own place: its jurisdiction and armistice zone take
        // over from the log's notifications.
        if let Some(loc) = &snap.location {
            if let Some(j) = &loc.jurisdiction {
                s.last_jurisdiction = Some(j.clone());
            }
            let zone = if loc.armistice {
                Some(Zone::Armistice)
            } else {
                loc.jurisdiction.clone().map(Zone::Jurisdiction)
            };
            if zone.is_some() {
                set(&mut s.zone, zone, Source::Telemetry, now);
            }
        }
        track_aboard(
            s,
            snap.activity,
            snap.crew_role.is_some(),
            snap.location.as_ref(),
            snap.air,
        );
        set(&mut s.location, snap.location, Source::Telemetry, now);
        match snap.game_state {
            Some(GameState::FrontEnd) => {
                s.loading_since = None;
                set(
                    &mut s.mode,
                    Some(GameMode::MainMenu),
                    Source::Telemetry,
                    now,
                );
            }
            Some(GameState::Loading) => {
                s.loading_since.get_or_insert_with(SystemTime::now);
            }
            Some(GameState::InGame) => {
                s.loading_since = None;
                set(
                    &mut s.mode,
                    Some(GameMode::Universe),
                    Source::Telemetry,
                    now,
                );
            }
            None => {}
        }
        // Only the rules' known shapes: anything else is not understood.
        if let Some(rules) = snap
            .game_mode
            .filter(|r| r.starts_with("SC_") || r.starts_with("EA_"))
        {
            apply_game_rules(s, &self.data, &rules);
        }
        let was_dead = s.is_dead();
        match snap.vitals {
            Some(Vitals::Dead) => s.mark_dead(SystemTime::now()),
            // Health back: the player respawned, even without a respawn event.
            Some(Vitals::Alive) => s.mark_alive(),
            None => {}
        }
        for signal in snap.signals {
            match signal {
                GameSignal::Dead => s.mark_dead(SystemTime::now()),
                GameSignal::Downed => s.mark_downed(SystemTime::now()),
                GameSignal::Spawned => s.life = None,
            }
        }
        if !was_dead && s.is_dead() && snap.out_of_oxygen {
            s.death_cause = Some(DeathCause::Suffocation);
        }
        if self.settings.show_uec {
            set(&mut s.uec, snap.uec_balance, Source::Telemetry, now);
        }
    }

    fn start_telemetry(&mut self) {
        self.stop_telemetry();
        if !self.settings.telemetry_allowed() {
            self.telemetry_health = SourceHealth::Off("telemetry.not_allowed".into());
            return;
        }
        let Some(paths) = self.game.as_ref().and_then(|g| g.paths.as_ref()) else {
            self.telemetry_health = SourceHealth::Off("telemetry.schema_missing".into());
            return;
        };
        let pool = match load_pool(&paths.exe, &self.dirs.cache) {
            Ok(pool) => pool,
            Err(_) => {
                self.telemetry_health = SourceHealth::Off("telemetry.schema_missing".into());
                return;
            }
        };
        let (port_tx, port_rx) = watch::channel(self.port);
        let (ev_tx, ev_rx) = mpsc::channel(64);
        let task = spawn_telemetry(
            port_rx,
            pool,
            self.data.telemetry_paths.clone(),
            self.read_uec_tx.subscribe(),
            Some(passphrase::profile_attributes(&paths.user_cfg)),
            ev_tx,
        );
        self.telemetry = Some(Telemetry { task, port_tx });
        self.telem_rx = Some(ev_rx);
        self.telemetry_health = SourceHealth::Waiting(
            if self.port.is_some() {
                "telemetry.disconnected"
            } else {
                "telemetry.no_port"
            }
            .into(),
        );
    }

    fn stop_telemetry(&mut self) {
        if let Some(t) = self.telemetry.take() {
            t.task.abort();
        }
        self.telem_rx = None;
        self.state.clear_source(Source::Telemetry);
        if self.game.is_none() {
            self.telemetry_health = waiting_game().1;
        }
    }

    fn apply_settings(&mut self, settings: Settings) {
        self.read_uec_tx.send_replace(settings.show_uec);
        if !settings.show_uec {
            self.state.uec = None;
        }
        let answered = settings.telemetry_allowed() != self.settings.telemetry_allowed();
        self.settings = settings;
        // Applies mid-game: a no also drops what telemetry already told.
        if answered && self.game.as_ref().is_some_and(|g| g.paths.is_some()) {
            self.start_telemetry();
        }
    }

    fn apply_data(&mut self, data: DataBundle) {
        let Ok(rules) = LogRules::compile(&data.log_rules) else {
            return;
        };
        let paths_changed = data.telemetry_paths != self.data.telemetry_paths;
        self.rules = rules;
        self.data = data;
        // The port is logged once, at launch: the new rules may know a wording
        // the old ones missed.
        if self.port.is_none() && self.log_health == SourceHealth::Ok {
            let tailer = self.game.as_ref().and_then(|g| g.tailer.as_ref());
            if let Some(port) = tailer.and_then(|t| port_in_log(t.path(), &self.rules)) {
                self.on_port(port);
            }
        }
        if paths_changed && self.game.as_ref().is_some_and(|g| g.paths.is_some()) {
            self.start_telemetry();
        }
    }

    /// Builds the presence, publishes it and updates the status if it changed.
    fn publish(&mut self) {
        let now = Instant::now();
        if let Some(log) = self.session.as_mut().filter(|_| self.game.is_some()) {
            log.observe(&self.state, &self.data, now);
        }
        let presence = build_presence(&self.state, &self.settings, &self.data);
        self.publisher.update(presence.clone(), now);
        self.publisher.tick(now);
        let status = EngineStatus {
            game: self.state.game_running.then(|| {
                self.state
                    .channel
                    .clone()
                    .unwrap_or_else(|| "UNKNOWN".to_string())
            }),
            log: self.log_health.clone(),
            telemetry: self.telemetry_health.clone(),
            discord: self.publisher.connected(),
            data_version: self.data.version,
            presence,
            session: self.session.as_ref().map(SessionLog::recap),
        };
        self.status_tx.send_if_modified(|cur| {
            if *cur == status {
                false
            } else {
                *cur = status;
                true
            }
        });
    }
}

async fn recv_telemetry(rx: &mut Option<mpsc::Receiver<TelemetryEvent>>) -> Option<TelemetryEvent> {
    match rx {
        Some(r) => r.recv().await,
        None => std::future::pending().await,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::sync::{Arc, Mutex};

    #[test]
    fn a_pilot_seat_of_a_ground_vehicle_is_no_ship() {
        let data = DataBundle::embedded();
        let seated = |class: &str| {
            let mut s = TelemetrySnapshot {
                vehicle_class: Some(class.into()),
                crew_role: Some(crate::state::CrewRole::Pilot),
                ..Default::default()
            };
            complete_ground_vehicle(&mut s, &data);
            (s.activity, s.vehicle_kind)
        };
        assert_eq!(
            seated("RSI_URSA_ROVER_SCITEM"),
            (Some(Activity::InGroundVehicle), Some(VehicleKind::Ground))
        );
        // A ship before its vehicle frame: still unknown.
        assert_eq!(seated("DRAK_Corsair"), (None, None));
    }

    fn place(chain: &[&str]) -> Location {
        Location {
            chain: chain.iter().map(|s| s.to_string()).collect(),
            jurisdiction: None,
            armistice: false,
        }
    }

    #[test]
    fn walking_out_of_a_landed_ship_ends_aboard() {
        let corsair = || Some("DRAK_Corsair".to_string());
        let inside = place(&["Nyx System"]);
        let outside = place(&["Nyx System", "Nyx", "Nyx I"]);
        let mut s = PlayerState {
            ship_channel: corsair(),
            aboard: corsair(),
            ..PlayerState::default()
        };
        // At the controls, then up and walking inside the ship.
        track_aboard(&mut s, Some(Activity::Landed), true, Some(&inside), None);
        track_aboard(&mut s, Some(Activity::OnFoot), true, Some(&inside), None);
        track_aboard(&mut s, Some(Activity::OnFoot), true, Some(&inside), None);
        assert_eq!(s.aboard, corsair());
        // Out on Nyx I: the channel stays, the place changes.
        track_aboard(&mut s, Some(Activity::OnFoot), true, Some(&outside), None);
        assert_eq!(s.aboard, None);
        // Back inside.
        track_aboard(&mut s, Some(Activity::OnFoot), true, Some(&inside), None);
        assert_eq!(s.aboard, corsair());
        // Out in space.
        track_aboard(&mut s, Some(Activity::Eva), true, Some(&inside), None);
        assert_eq!(s.aboard, None);
    }

    #[test]
    fn an_old_ship_channel_is_not_claimed_until_a_seat() {
        let corsair = || Some("DRAK_Corsair".to_string());
        // Channel read again from an older part of the log: where is the player?
        let mut s = PlayerState {
            ship_channel: corsair(),
            aboard: corsair(),
            ..PlayerState::default()
        };
        let outside = place(&["Nyx System", "Nyx", "Nyx I"]);
        track_aboard(&mut s, Some(Activity::OnFoot), true, Some(&outside), None);
        assert_eq!(s.aboard, None);
        // A seat settles it.
        let inside = place(&["Nyx System"]);
        track_aboard(&mut s, Some(Activity::Landed), true, Some(&inside), None);
        track_aboard(&mut s, Some(Activity::OnFoot), true, Some(&inside), None);
        assert_eq!(s.aboard, corsair());
    }

    #[test]
    fn stepping_out_where_the_place_stays_the_same_ends_aboard() {
        // Mustang Alpha on Nyx I, 2026-12-21.
        let mustang = || Some("CNOU_Mustang_Alpha".to_string());
        let nyx_i = place(&["Nyx", "Nyx I"]);
        let air = |pressure, temperature| {
            Some(Air {
                pressure,
                temperature,
            })
        };
        let cabin = air(1.0, 21.0);
        let outside = air(3.87e-4, -0.088);
        let mut s = PlayerState {
            ship_channel: mustang(),
            ..PlayerState::default()
        };
        track_aboard(&mut s, Some(Activity::Landed), true, Some(&nyx_i), cabin);
        assert_eq!(s.aboard, mustang());
        // Climbing out: still seated, no post, already the air of the outside.
        track_aboard(&mut s, Some(Activity::Landed), false, Some(&nyx_i), outside);
        track_aboard(&mut s, Some(Activity::OnFoot), false, Some(&nyx_i), outside);
        assert_eq!(s.aboard, None);
        // Nor aboard in the next pressurised room.
        track_aboard(&mut s, Some(Activity::OnFoot), false, Some(&nyx_i), cabin);
        assert_eq!(s.aboard, None);
    }

    #[test]
    fn walking_in_and_out_of_a_ship_with_rooms_follows_the_air() {
        let corsair = || Some("DRAK_Corsair".to_string());
        let nyx_i = place(&["Nyx", "Nyx I"]);
        let air = |pressure, temperature| {
            Some(Air {
                pressure,
                temperature,
            })
        };
        let cabin = air(1.0, 21.0);
        let mut s = PlayerState {
            ship_channel: corsair(),
            ..PlayerState::default()
        };
        track_aboard(&mut s, Some(Activity::Landed), true, Some(&nyx_i), cabin);
        let mut walk = |air| {
            track_aboard(&mut s, Some(Activity::OnFoot), false, Some(&nyx_i), air);
            s.aboard.clone()
        };
        assert_eq!(walk(cabin), corsair());
        assert_eq!(walk(air(0.0, -40.0)), None);
        assert_eq!(walk(cabin), corsair());
        // Breathable air outside, but colder.
        assert_eq!(walk(air(1.0, 5.0)), None);
    }

    #[test]
    fn no_ship_channel_no_aboard() {
        let mut s = PlayerState::default();
        track_aboard(
            &mut s,
            Some(Activity::Landed),
            true,
            Some(&place(&["Nyx System"])),
            None,
        );
        assert_eq!(s.aboard, None);
    }

    type ProbeCell = Arc<Mutex<Option<(PathBuf, SystemTime)>>>;

    struct FakeProbe(ProbeCell);

    impl ProcessProbe for FakeProbe {
        fn find_game_exe(&mut self) -> Option<(PathBuf, SystemTime)> {
            self.0.lock().unwrap().clone()
        }
    }

    #[derive(Clone, Default)]
    struct FakeTransport(Arc<Mutex<Vec<String>>>);

    impl DiscordTransport for FakeTransport {
        fn connect(&mut self) -> Result<(), String> {
            self.0.lock().unwrap().push("connect".into());
            Ok(())
        }
        fn set(&mut self, a: &Presence) -> Result<(), String> {
            self.0
                .lock()
                .unwrap()
                .push(format!("set:{}", a.details.clone().unwrap_or_default()));
            Ok(())
        }
        fn clear(&mut self) -> Result<(), String> {
            self.0.lock().unwrap().push("clear".into());
            Ok(())
        }
    }

    const JOIN: &str = "<2026-12-01T20:00:00.000Z> [Notice] <Join PU> address[1.2.3.4] port[64300] shard[pub_use1b_9999999_100] locationId[123]\n";
    const STANTON: &str = "<2026-12-01T20:00:05.000Z> [Notice] Loading screen for Stanton : SC_Frontend closed after 12.3 seconds\n";
    const PYRO: &str = "<2026-12-01T20:10:05.000Z> [Notice] Loading screen for Pyro : SC_Frontend closed after 9.0 seconds\n";
    const HANDLE: &str = "<2026-12-01T20:01:00.000Z> [Notice] <Expect Incoming Connection> session=00000000000000000000000000000000 nickname=\"TestPilot\" playerGEID=111111111111 [Team_Network][Network][Replication]\n";

    struct Fixture {
        _tmp: tempfile::TempDir,
        exe: PathBuf,
        log: PathBuf,
        probe: ProbeCell,
        transport: FakeTransport,
        handle: Option<EngineHandle>,
        status: watch::Receiver<EngineStatus>,
    }

    fn start(log_content: &str, settings: Settings) -> Fixture {
        let started = SystemTime::now() - Duration::from_secs(60);
        start_at(log_content, settings, started, None)
    }

    /// `log_mtime`: modification time forced on the initial Game.log.
    fn start_at(
        log_content: &str,
        settings: Settings,
        started: SystemTime,
        log_mtime: Option<SystemTime>,
    ) -> Fixture {
        let tmp = tempfile::tempdir().unwrap();
        let live = tmp.path().join("StarCitizen").join("LIVE");
        let bin = live.join("Bin64");
        fs::create_dir_all(&bin).unwrap();
        let exe = bin.join("StarCitizen.exe");
        fs::write(&exe, b"MZ dummy").unwrap();
        let log = live.join("Game.log");
        fs::write(&log, log_content).unwrap();
        if let Some(m) = log_mtime {
            fs::File::options()
                .write(true)
                .open(&log)
                .unwrap()
                .set_modified(m)
                .unwrap();
        }
        let probe: ProbeCell = Arc::new(Mutex::new(Some((exe.clone(), started))));
        let transport = FakeTransport::default();
        let dirs = AppDirs {
            config: tmp.path().join("config"),
            cache: tmp.path().join("cache"),
            data: tmp.path().join("data"),
        };
        let (handle, status) = Engine::start(
            settings,
            dirs,
            Box::new(FakeProbe(probe.clone())),
            Box::new(transport.clone()),
        );
        Fixture {
            _tmp: tmp,
            exe,
            log,
            probe,
            transport,
            handle: Some(handle),
            status,
        }
    }

    async fn wait_for(
        rx: &mut watch::Receiver<EngineStatus>,
        pred: impl FnMut(&EngineStatus) -> bool,
    ) -> EngineStatus {
        tokio::time::timeout(Duration::from_secs(10), rx.wait_for(pred))
            .await
            .expect("timed out waiting for status")
            .expect("engine stopped")
            .clone()
    }

    /// Location line: with no known activity it is the first line (`details`).
    fn state_is(s: &EngineStatus, text: &str) -> bool {
        s.presence.as_ref().and_then(|p| p.details.as_deref()) == Some(text)
    }

    #[tokio::test]
    async fn engine_end_to_end_with_fakes() {
        let settings = Settings {
            telemetry_consent: Some(true),
            ..Settings::default_fr()
        };
        let mut f = start(&format!("{JOIN}{STANTON}"), settings);
        let st = wait_for(&mut f.status, |s| state_is(s, "Stanton")).await;
        let p = st.presence.unwrap();
        assert_eq!(p.state, None);
        assert_eq!(st.game.as_deref(), Some("LIVE"));
        assert_eq!(st.log, SourceHealth::Ok);
        assert_eq!(
            st.telemetry,
            SourceHealth::Off("telemetry.schema_missing".into())
        );
        assert!(st.discord);
        assert_eq!(st.data_version, DataBundle::embedded().version);
        assert!(f.exe.is_file());

        *f.probe.lock().unwrap() = None;
        assert!(st.session.unwrap().ended.is_none());
        let st = wait_for(&mut f.status, |s| s.presence.is_none()).await;
        assert_eq!(st.game, None);
        // The recap stays after the game, and on disk.
        assert!(st.session.unwrap().ended.is_some());
        assert!(f._tmp.path().join("data").join("session.json").is_file());
        assert_eq!(st.log, SourceHealth::Waiting("log.waiting_game".into()));
        assert!(f.transport.0.lock().unwrap().contains(&"clear".to_string()));
        f.handle.take().unwrap().shutdown();
    }

    #[tokio::test]
    async fn leaving_armistice_restores_last_jurisdiction() {
        const JURIS: &str = "<2026-12-01T20:00:06.000Z> [Notice] <SHUDEvent_OnNotification> Added notification \"Entered Ungoverned Jurisdiction: \" [1]\n";
        const ENTER: &str = "<2026-12-01T20:00:07.000Z> [Notice] <SHUDEvent_OnNotification> Added notification \"Entering Armistice Zone - Combat Prohibited: \" [2]\n";
        const LEAVE: &str = "<2026-12-01T20:00:08.000Z> [Notice] <SHUDEvent_OnNotification> Added notification \"Leaving Armistice Zone - Caution Advised: \" [3]\n";
        let settings = Settings {
            show_zone: true,
            ..Settings::default_fr()
        };
        let mut f = start(&format!("{JOIN}{STANTON}{JURIS}{ENTER}{LEAVE}"), settings);
        wait_for(&mut f.status, |s| state_is(s, "Stanton · Ungoverned")).await;
        f.handle.take().unwrap().shutdown();
    }

    #[tokio::test]
    async fn loading_screen_until_it_closes() {
        const OPEN: &str =
            "<2026-12-08T15:48:47.632Z> [CGlobalGameUI::OpenLoadingScreen] Started\n";
        let mut f = start(&format!("{JOIN}{STANTON}{OPEN}"), Settings::default_fr());
        wait_for(&mut f.status, |s| state_is(s, "Loading")).await;
        let mut log = fs::OpenOptions::new().append(true).open(&f.log).unwrap();
        std::io::Write::write_all(&mut log, STANTON.as_bytes()).unwrap();
        wait_for(&mut f.status, |s| state_is(s, "Stanton")).await;
        f.handle.take().unwrap().shutdown();
    }

    /// Lines captured in game (LIVE 4.10): downed, respawn in New Babbage.
    #[tokio::test]
    async fn downed_then_respawn_in_a_city() {
        const MT: &str = "<2026-12-08T15:02:26.875Z> [Notice] <SHUDEvent_OnNotification> Added notification \"Entered microTech Jurisdiction: \" [25] to queue. New queue size: 1, MissionId: [00000000-0000-0000-0000-000000000000], ObjectiveId: [] [Team_CoreGameplayFeatures][Missions][Comms]\n";
        const INCAP: &str = "<2026-12-08T15:10:45.096Z> [Notice] <SHUDEvent_OnNotification> Added notification \"Incapacitated: While incapacitated, ask others in your party, in chat, or through rescue service beacons to revive you before the 'Time to Death' timer expires.\" [28] to queue. New queue size: 1, MissionId: [00000000-0000-0000-0000-000000000000], ObjectiveId: [] [Team_CoreGameplayFeatures][Missions][Comms]\n";
        const SPAWN: &str =
            "<2026-12-08T15:11:49.633Z> [CSessionManager::OnClientSpawned] Spawned!\n";
        const ENTER: &str = "<2026-12-08T15:11:50.643Z> [Notice] <SHUDEvent_OnNotification> Added notification \"Entering Armistice Zone - Combat Prohibited: \" [31] to queue. New queue size: 2, MissionId: [00000000-0000-0000-0000-000000000000], ObjectiveId: [] [Team_CoreGameplayFeatures][Missions][Comms]\n";
        const INV: &str = "<2026-12-08T15:11:56.424Z> [Notice] <RequestLocationInventory> Player[raidstone] requested inventory for Location[Stanton4_NewBabbage] [Team_CoreGameplayFeatures][Inventory]\n";
        let settings = Settings {
            show_zone: true,
            ..Settings::default_fr()
        };
        let mut f = start(&format!("{JOIN}{STANTON}{MT}{INCAP}"), settings);
        wait_for(&mut f.status, |s| {
            s.presence.as_ref().is_some_and(|p| {
                p.details.as_deref() == Some("Downed") && p.state.as_deref() == Some("microTech")
            })
        })
        .await;
        let append = |text: &str| {
            let mut log = fs::OpenOptions::new().append(true).open(&f.log).unwrap();
            std::io::Write::write_all(&mut log, text.as_bytes()).unwrap();
        };
        append(&format!("{SPAWN}{ENTER}{MT}"));
        wait_for(&mut f.status, |s| state_is(s, "microTech")).await;
        append(INV);
        wait_for(&mut f.status, |s| state_is(s, "New Babbage")).await;
        // Flying off: the city goes, without waiting for the next inventory.
        append("<2026-12-08T15:20:00.000Z> [Notice] <Update Inventory Location> Player [raidstone] is changing location. Landing [1123010922] -> [0]. Location [1123010922] -> [2627827560]. Pending [0] [Team_CoreGameplayFeatures][Inventory]\n");
        wait_for(&mut f.status, |s| state_is(s, "microTech")).await;
        f.handle.take().unwrap().shutdown();
    }

    /// App restarted long after a downed: the log is read again, but the
    /// downed is dated by its line, so it has long expired.
    #[tokio::test]
    async fn old_downed_read_again_has_expired() {
        const MT: &str = "<2026-12-08T15:02:26.875Z> [Notice] <SHUDEvent_OnNotification> Added notification \"Entered microTech Jurisdiction: \" [25] to queue.\n";
        const INCAP: &str = "<2026-12-08T15:10:45.096Z> [Notice] <SHUDEvent_OnNotification> Added notification \"Incapacitated: While incapacitated, ask others in your party, in chat, or through rescue service beacons to revive you before the 'Time to Death' timer expires.\" [28] to queue.\n";
        let settings = Settings {
            show_zone: true,
            ..Settings::default_fr()
        };
        let started = crate::log::line_time("<2026-12-08T15:00:00.000Z>").unwrap();
        let mut f = start_at(
            &format!("{JOIN}{STANTON}{MT}{INCAP}"),
            settings,
            started,
            None,
        );
        let st = wait_for(&mut f.status, |s| state_is(s, "microTech")).await;
        // The session timer runs from the game's start, not the app's.
        assert_eq!(st.presence.unwrap().start, Some(started));
        f.handle.take().unwrap().shutdown();
    }

    #[test]
    fn a_missed_port_is_found_in_the_log_or_by_trying() {
        let dir = tempfile::tempdir().unwrap();
        let log = dir.path().join("Game.log");
        fs::write(
            &log,
            "noise\n<2026-12-22T20:55:24.020Z>    Endpoint '0.0.0.0:2942' Secured: False\nnoise\n",
        )
        .unwrap();
        let rules = compile(&DataBundle::embedded());
        assert_eq!(port_in_log(&log, &rules), Some(2942));
        assert_eq!(port_in_log(&dir.path().join("none.log"), &rules), None);

        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let open = listener.local_addr().unwrap().port();
        let closed = {
            let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
            l.local_addr().unwrap().port()
        };
        assert_eq!(open_port([closed, open]), Some(open));
        assert_eq!(open_port([closed]), None);
    }

    #[test]
    fn place_codes_get_readable_names() {
        assert_eq!(place_label("Stanton4_NewBabbage"), "New Babbage");
        assert_eq!(place_label("Stanton1_Lorville"), "Lorville");
        assert_eq!(place_label("GrimHEX"), "Grim HEX");
        assert_eq!(
            place_label("location_ht_a_logistics_m_hubremote_001 (Covalex Center R1YW67)"),
            "Covalex Center R1YW67"
        );
        assert_eq!(place_label("Pyro_Ruin_Station"), "Pyro Ruin Station");
    }

    #[tokio::test]
    async fn live_pu_map_is_not_a_system_and_jurisdiction_gives_it() {
        const PU: &str = "<2026-12-01T20:00:05.000Z> Loading screen for pu : SC_Frontend closed after 114.18 seconds\n";
        const MT: &str = "<2026-12-01T20:00:06.000Z> [Notice] <SHUDEvent_OnNotification> Added notification \"Entered microTech Jurisdiction: \" [1]\n";
        let settings = Settings {
            show_zone: true,
            ..Settings::default_fr()
        };
        let mut f = start(&format!("{JOIN}{PU}"), settings);
        // "pu" is not a system: nothing to show for the location.
        wait_for(&mut f.status, |s| {
            s.presence.as_ref().and_then(|p| p.details.as_deref())
                == Some("In the Persistent Universe")
        })
        .await;
        let mut log = fs::OpenOptions::new().append(true).open(&f.log).unwrap();
        std::io::Write::write_all(&mut log, MT.as_bytes()).unwrap();
        wait_for(&mut f.status, |s| state_is(s, "microTech")).await;
        f.handle.take().unwrap().shutdown();
    }

    #[tokio::test]
    async fn back_to_menu_forgets_the_location() {
        const MT: &str = "<2026-12-01T20:00:06.000Z> [Notice] <SHUDEvent_OnNotification> Added notification \"Entered microTech Jurisdiction: \" [1]\n";
        const MENU: &str = "<2026-12-01T20:30:00.000Z> Loading screen for Frontend_Main : SC_Frontend closed after 15.82 seconds\n";
        let settings = Settings {
            show_zone: true,
            show_region: true,
            ..Settings::default_fr()
        };
        let mut f = start(&format!("{JOIN}{STANTON}{MT}"), settings);
        wait_for(&mut f.status, |s| state_is(s, "microTech · US East")).await;
        let mut log = fs::OpenOptions::new().append(true).open(&f.log).unwrap();
        std::io::Write::write_all(&mut log, MENU.as_bytes()).unwrap();
        wait_for(&mut f.status, |s| {
            s.presence
                .as_ref()
                .is_some_and(|p| p.details.as_deref() == Some("Main menu") && p.state.is_none())
        })
        .await;
        f.handle.take().unwrap().shutdown();
    }

    #[test]
    fn unknown_modes_get_a_readable_name() {
        assert_eq!(mode_label("EA_PirateSwarm"), "Pirate Swarm");
        assert_eq!(mode_label("EA_FreeFlight"), "Free Flight");
        assert_eq!(mode_label("EA_Race_Classic"), "Race Classic");
        assert_eq!(mode_label("EA_Duel2v2"), "Duel2v2");
        assert_eq!(mode_label("EA_"), "Electronic Access");
        assert_eq!(sim_map_code("EA_TheGoodDr_FreeFlight"), Some("TheGoodDr"));
        assert_eq!(sim_map_code("EA_Broken_Moon_Duel"), Some("Broken_Moon"));
        assert_eq!(sim_map_code("EA_Kareah"), Some("Kareah"));
        assert_eq!(sim_map_code("pu"), None);
        assert_eq!(sim_map_code("Frontend_Main"), None);
        // The mode captured in game is named by the data.
        assert_eq!(
            DataBundle::embedded()
                .game_modes
                .get("EA_FreeFlight")
                .map(String::as_str),
            Some("Arena Commander · Free Flight")
        );
    }

    #[tokio::test]
    async fn kills_contract_prison_and_simulation_from_the_log() {
        const KILL: &str = "<2026-12-01T20:02:00.000Z> [Notice] <Actor Death> CActor::Kill: 'Outlaw' [201] in zone 'OOC_Stanton' killed by 'TestPilot' [111] using 'Rifle' [Class Rifle] with damage type 'Bullet'\n";
        const KILLED: &str = "<2026-12-01T20:03:00.000Z> [Notice] <Actor Death> CActor::Kill: 'TestPilot' [111] in zone 'OOC_Stanton' killed by 'Outlaw' [201] using 'Rifle' [Class Rifle] with damage type 'Bullet'\n";
        const CORPSE: &str = "<2026-12-01T20:03:00.100Z> [Notice] <[ActorState] Corpse> Player 'TestPilot' <local client>: Entering control state dead.\n";
        const OTHERS: &str = "<2026-12-01T20:03:30.000Z> [Notice] <Actor Death> CActor::Kill: 'A' [1] in zone 'z' killed by 'B' [2] using 'w' [Class w] with damage type 'Bullet'\n";
        const CONTRACT: &str = "<2026-12-01T20:04:00.000Z> [Notice] <SHUDEvent_OnNotification> Added notification \"Contract Accepted: Eliminate All Hostiles: \" [9] to queue. New queue size: 1, MissionId: [0f3c2a1b-1111-4222-8333-944445555666], ObjectiveId: []\n";
        const JAIL: &str = "<2026-12-01T20:05:00.000Z> [Notice] <RequestLocationInventory> Player[TestPilot] requested inventory for Location[Stanton1b_Klescher_Prison] [Team_CoreGameplayFeatures][Inventory]\n";
        const ARENA: &str = "<2026-12-01T20:30:00.000Z> [Notice] <Context Establisher Done> establisher=\"Network\" runningTime=10.0 map=\"dyingstar\" gamerules=\"EA_FreeFlight\" sessionId=\"x\"\n";
        let settings = Settings {
            show_kills: true,
            ..Settings::default_fr()
        };
        let log = format!("{JOIN}{STANTON}{HANDLE}{KILL}{KILLED}{CORPSE}{OTHERS}{CONTRACT}{JAIL}");
        let mut f = start(&log, settings);
        wait_for(&mut f.status, |s| {
            s.presence.as_ref().is_some_and(|p| {
                p.details.as_deref() == Some("In prison · On a contract")
                    && p.state.as_deref() == Some("Stanton · K1/D1")
            })
        })
        .await;

        let mut log = fs::OpenOptions::new().append(true).open(&f.log).unwrap();
        std::io::Write::write_all(&mut log, ARENA.as_bytes()).unwrap();
        const ARENA_MAP: &str = "<2026-12-01T20:30:40.000Z> Loading screen for EA_TheGoodDr_FreeFlight : SC_Frontend closed after 20.0 seconds\n";
        std::io::Write::write_all(&mut log, ARENA_MAP.as_bytes()).unwrap();
        wait_for(&mut f.status, |s| {
            s.presence.as_ref().is_some_and(|p| {
                p.details.as_deref() == Some("Arena Commander · Free Flight")
                    && p.state.as_deref() == Some("The Good Doctor · K1/D1")
            })
        })
        .await;
        f.handle.take().unwrap().shutdown();
    }

    #[tokio::test]
    async fn engine_resets_on_log_recreated() {
        let settings = Settings {
            show_handle: true,
            ..Settings::default_fr()
        };
        let mut f = start(&format!("{JOIN}{STANTON}{HANDLE}"), settings);
        let st = wait_for(&mut f.status, |s| {
            state_is(s, "Stanton")
                && s.presence
                    .as_ref()
                    .and_then(|p| p.state.as_deref())
                    .is_some_and(|t| t.contains("TestPilot"))
        })
        .await;
        assert!(st.presence.is_some());

        // Game.log recreated, smaller: the session is reset (no more handle).
        fs::write(&f.log, PYRO).unwrap();
        wait_for(&mut f.status, |s| {
            state_is(s, "Pyro") && s.presence.as_ref().is_some_and(|p| p.state.is_none())
        })
        .await;
        f.handle.take().unwrap().shutdown();
    }

    #[tokio::test]
    async fn engine_resets_state_on_new_process() {
        let mut f = start(&format!("{JOIN}{STANTON}"), Settings::default_fr());
        wait_for(&mut f.status, |s| state_is(s, "Stanton")).await;

        // New process (started after the last log write); the log
        // is intact but belongs to the old session: state reset.
        *f.probe.lock().unwrap() =
            Some((f.exe.clone(), SystemTime::now() + Duration::from_secs(5)));
        let st = wait_for(&mut f.status, |s| {
            s.presence.as_ref().is_some_and(|p| p.state.is_none())
        })
        .await;
        assert_eq!(st.game.as_deref(), Some("LIVE"));
        f.handle.take().unwrap().shutdown();
    }

    #[tokio::test]
    async fn engine_ignores_log_older_than_process_until_rewritten() {
        let old = SystemTime::now() - Duration::from_secs(3600);
        let mut f = start_at(
            &format!("{JOIN}{STANTON}"),
            Settings::default_fr(),
            SystemTime::now(),
            Some(old),
        );
        // The game is detected, but nothing from the old log may show.
        let st = wait_for(&mut f.status, |s| s.game.is_some()).await;
        assert!(st.presence.unwrap().state.is_none());
        tokio::time::sleep(Duration::from_millis(300)).await;
        assert!(f.status.borrow().presence.as_ref().unwrap().state.is_none());

        // The game rewrites its log (current mtime, after the process started).
        fs::write(&f.log, format!("{JOIN}{PYRO}")).unwrap();
        wait_for(&mut f.status, |s| state_is(s, "Pyro")).await;
        f.handle.take().unwrap().shutdown();
    }

    /// Without a yes, telemetry is not even opened; the log still feeds the card.
    #[tokio::test]
    async fn telemetry_waits_for_the_players_yes() {
        let mut f = start(&format!("{JOIN}{STANTON}"), Settings::default_fr());
        let not_allowed = SourceHealth::Off("telemetry.not_allowed".into());
        // The fake game has no schema: what a started telemetry reports here.
        let tried = SourceHealth::Off("telemetry.schema_missing".into());
        let st = wait_for(&mut f.status, |s| state_is(s, "Stanton")).await;
        assert_eq!(st.telemetry, not_allowed);

        let answer = |yes| Settings {
            telemetry_consent: Some(yes),
            ..Settings::default_fr()
        };
        f.handle.as_ref().unwrap().set_settings(answer(true));
        wait_for(&mut f.status, |s| s.telemetry == tried).await;
        f.handle.as_ref().unwrap().set_settings(answer(false));
        let st = wait_for(&mut f.status, |s| s.telemetry == not_allowed).await;
        assert!(state_is(&st, "Stanton"));
        f.handle.take().unwrap().shutdown();
    }

    #[tokio::test]
    async fn telemetry_unavailable_in_this_build() {
        const NO_SERVICES: &str = "<2026-12-09T17:28:36.267Z> [Notice] <GRPC Server> No services configured [Team_OnlineTech][gRPC]\n";
        let mut f = start(
            &format!("{NO_SERVICES}{JOIN}{STANTON}"),
            Settings::default_fr(),
        );
        let st = wait_for(&mut f.status, |s| state_is(s, "Stanton")).await;
        assert_eq!(
            st.telemetry,
            SourceHealth::Off("telemetry.unavailable_build".into())
        );
        f.handle.take().unwrap().shutdown();
    }

    #[tokio::test]
    async fn engine_follows_numbered_log_of_a_second_instance() {
        // Game.log belongs to another instance's old session.
        let old = SystemTime::now() - Duration::from_secs(3600);
        let mut f = start_at(
            &format!("{JOIN}{STANTON}"),
            Settings::default_fr(),
            SystemTime::now() - Duration::from_secs(1),
            Some(old),
        );
        wait_for(&mut f.status, |s| s.game.is_some()).await;
        // This game writes Game(1).log.
        fs::write(f.log.with_file_name("Game(1).log"), format!("{JOIN}{PYRO}")).unwrap();
        wait_for(&mut f.status, |s| state_is(s, "Pyro")).await;
        f.handle.take().unwrap().shutdown();
    }
}

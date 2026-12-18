//! Detects the `StarCitizen.exe` process and the paths derived
//! (`Game.log`, `user.cfg`) from the executable's location.

use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// Useful paths derived from the game install.
#[derive(Debug, Clone, PartialEq)]
pub struct GamePaths {
    /// Root install folder (parent of the channel folder).
    pub root: PathBuf,
    /// Channel name, as written in the path (`LIVE`, `PTU`, ...).
    pub channel: String,
    /// Path of `StarCitizen.exe`.
    pub exe: PathBuf,
    /// Path of `Game.log` in the channel folder.
    pub game_log: PathBuf,
    /// Path of `user.cfg` in the channel folder.
    pub user_cfg: PathBuf,
}

const EXE_NAME: &str = "StarCitizen.exe";
const BIN_DIR_NAME: &str = "Bin64";

/// Derives the paths from `<root>/<channel>/Bin64/StarCitizen.exe`.
///
/// Does not check that the file exists on disk.
pub fn paths_from_exe(exe: &Path) -> Option<GamePaths> {
    let file_name = exe.file_name()?.to_str()?;
    if !file_name.eq_ignore_ascii_case(EXE_NAME) {
        return None;
    }

    let bin_dir = exe.parent()?;
    let bin_name = bin_dir.file_name()?.to_str()?;
    if !bin_name.eq_ignore_ascii_case(BIN_DIR_NAME) {
        return None;
    }

    let channel_dir = bin_dir.parent()?;
    let channel = channel_dir.file_name()?.to_str()?.to_string();
    let root = channel_dir.parent()?.to_path_buf();

    Some(GamePaths {
        root,
        channel,
        exe: exe.to_path_buf(),
        game_log: channel_dir.join("Game.log"),
        user_cfg: channel_dir.join("user.cfg"),
    })
}

/// Manual setting: `channel_dir` is the channel folder (`.../LIVE`).
///
/// Requires `Bin64/StarCitizen.exe` to exist.
pub fn paths_from_dir(channel_dir: &Path) -> Option<GamePaths> {
    let exe = channel_dir.join(BIN_DIR_NAME).join(EXE_NAME);
    if !exe.is_file() {
        return None;
    }
    paths_from_exe(&exe)
}

/// Game version (`5.0.0`, `4.10.0`...) of the channel folder holding
/// `game_log`, read from the `build_manifest.id` the launcher writes there.
pub fn game_version(game_log: &Path) -> Option<String> {
    let text = std::fs::read_to_string(game_log.parent()?.join("build_manifest.id")).ok()?;
    version_from_manifest(&text)
}

/// `Data.Branch` without its `sc-alpha-` prefix, otherwise the first two
/// numbers of `Data.Version` (the third is a build number).
fn version_from_manifest(text: &str) -> Option<String> {
    let json: serde_json::Value = serde_json::from_str(text).ok()?;
    let data = json.get("Data")?;
    let from_branch = data
        .get("Branch")
        .and_then(|b| b.as_str())
        .and_then(|b| b.rsplit('-').next())
        .filter(|v| {
            v.split('.')
                .all(|n| !n.is_empty() && n.bytes().all(|c| c.is_ascii_digit()))
        });
    if let Some(v) = from_branch {
        return Some(v.to_string());
    }
    let full = data.get("Version")?.as_str()?;
    let parts: Vec<&str> = full.split('.').take(2).collect();
    (parts.len() == 2 && parts.iter().all(|n| n.parse::<u32>().is_ok())).then(|| parts.join("."))
}

/// Default install root folder (Windows only).
pub fn default_install_dir() -> Option<PathBuf> {
    cfg!(windows).then(|| PathBuf::from(r"C:\Program Files\Roberts Space Industries\StarCitizen"))
}

/// Install root: `dir` itself, or its parent if `dir` is a
/// channel folder (older `.../LIVE` setting, which contains `Bin64`).
pub fn root_of(dir: &Path) -> PathBuf {
    match paths_from_dir(dir) {
        Some(p) => p.root,
        None => dir.to_path_buf(),
    }
}

/// Channels installed under `root` (folders containing `Bin64/StarCitizen.exe`):
/// LIVE, PTU, EPTU, TECH-PREVIEW first, then the others alphabetically.
pub fn channels_in(root: &Path) -> Vec<GamePaths> {
    const ORDER: [&str; 4] = ["LIVE", "PTU", "EPTU", "TECH-PREVIEW"];
    let Ok(entries) = std::fs::read_dir(root) else {
        return Vec::new();
    };
    let mut found: Vec<GamePaths> = entries
        .filter_map(|e| paths_from_dir(&e.ok()?.path()))
        .collect();
    found.sort_by_key(|p| {
        let rank = ORDER
            .iter()
            .position(|c| *c == p.channel)
            .unwrap_or(ORDER.len());
        (rank, p.channel.clone())
    });
    found
}

/// Install targeted by the engine: the running game, otherwise the
/// first channel of the configured folder (`game_dir`), otherwise of the default folder.
pub fn resolve_install(
    running_exe: Option<&Path>,
    game_dir: Option<&Path>,
    default_dir: Option<&Path>,
) -> Option<GamePaths> {
    let first_in = |dir: &Path| channels_in(&root_of(dir)).into_iter().next();
    running_exe
        .and_then(paths_from_exe)
        .or_else(|| game_dir.and_then(first_in))
        .or_else(|| default_dir.and_then(first_in))
}

/// Source for discovering the game process.
pub trait ProcessProbe {
    /// Returns the executable path and the process start time.
    fn find_game_exe(&mut self) -> Option<(PathBuf, SystemTime)>;
}

/// [`ProcessProbe`] implementation based on the `sysinfo` crate.
pub struct SysinfoProbe {
    system: sysinfo::System,
}

impl SysinfoProbe {
    pub fn new() -> Result<Self, sysinfo::Error> {
        Ok(Self {
            system: sysinfo::System::new()?,
        })
    }
}

impl ProcessProbe for SysinfoProbe {
    fn find_game_exe(&mut self) -> Option<(PathBuf, SystemTime)> {
        self.system.refresh_processes_specifics(
            sysinfo::ProcessesToUpdate::All,
            true,
            sysinfo::ProcessRefreshKind::nothing()
                .with_exe(sysinfo::UpdateKind::OnlyIfNotSet)
                .with_cmd(sysinfo::UpdateKind::OnlyIfNotSet),
        );

        pick_game(self.system.processes().values().filter_map(|process| {
            if !process
                .name()
                .to_string_lossy()
                .eq_ignore_ascii_case(EXE_NAME)
            {
                return None;
            }
            let exe = process.exe()?.to_path_buf();
            let started = UNIX_EPOCH + Duration::from_secs(process.start_time());
            let args = process
                .cmd()
                .iter()
                .map(|a| a.to_string_lossy().into_owned())
                .collect();
            Some((exe, started, args))
        }))
    }
}

/// Instances the launcher starts without a player (shader cache build).
const BACKGROUND_ARGS: [&str; 1] = ["-PSOCacheGen"];

/// The game the player is in: background instances are skipped and, among
/// the others, the most recently started wins (whatever the listing order).
fn pick_game(
    processes: impl Iterator<Item = (PathBuf, SystemTime, Vec<String>)>,
) -> Option<(PathBuf, SystemTime)> {
    processes
        .filter(|(_, _, args)| {
            !args
                .iter()
                .any(|a| BACKGROUND_ARGS.iter().any(|b| a.eq_ignore_ascii_case(b)))
        })
        .max_by_key(|(_, started, _)| *started)
        .map(|(exe, started, _)| (exe, started))
}

/// Log written by the game started at `started`: `Game.log`, or
/// `Game(N).log` when another instance already held it. The most recently
/// modified among those written since `started`; `None` if there is none yet.
pub fn active_log(game_log: &Path, started: SystemTime) -> Option<PathBuf> {
    let dir = game_log.parent()?;
    std::fs::read_dir(dir)
        .ok()?
        .filter_map(|e| {
            let e = e.ok()?;
            let name = e.file_name();
            let name = name.to_str()?;
            let lower = name.to_ascii_lowercase();
            let numbered = lower
                .strip_prefix("game(")
                .and_then(|r| r.strip_suffix(").log"))
                .is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()));
            if lower != "game.log" && !numbered {
                return None;
            }
            let modified = e.metadata().ok()?.modified().ok()?;
            (modified >= started).then(|| (modified, e.path()))
        })
        .max_by_key(|(modified, _)| *modified)
        .map(|(_, path)| path)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn version_from_build_manifest() {
        let manifest = |branch: &str, version: &str| {
            format!(r#"{{"Data": {{"Branch": "{branch}", "Version": "{version}"}}}}"#)
        };
        let v = |b, ver| version_from_manifest(&manifest(b, ver));
        assert_eq!(
            v("sc-alpha-5.0.0", "5.0.205.26720").as_deref(),
            Some("5.0.0")
        );
        assert_eq!(
            v("sc-alpha-4.10.0", "4.10.201.48085").as_deref(),
            Some("4.10.0")
        );
        // Unusual branch: the version number instead.
        assert_eq!(
            v("sc-alpha-feature", "4.10.201.48085").as_deref(),
            Some("4.10")
        );
        assert_eq!(v("", "junk"), None);
        assert_eq!(version_from_manifest("not json"), None);

        let dir = tempfile::tempdir().unwrap();
        fs::write(
            dir.path().join("build_manifest.id"),
            manifest("sc-alpha-5.0.0", ""),
        )
        .unwrap();
        assert_eq!(
            game_version(&dir.path().join("Game.log")).as_deref(),
            Some("5.0.0")
        );
        assert_eq!(
            game_version(&dir.path().join("none").join("Game.log")),
            None
        );
    }

    const CHANNELS: [&str; 4] = ["LIVE", "PTU", "EPTU", "TECH-PREVIEW"];

    /// Reference install root: `C:\RSI\StarCitizen`.
    fn install_root() -> PathBuf {
        PathBuf::from_iter(["C:\\", "RSI", "StarCitizen"])
    }

    fn unique_temp_dir(tag: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir =
            std::env::temp_dir().join(format!("sc-rpc-core-{tag}-{}-{nanos}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn derives_paths_for_each_channel() {
        for channel in CHANNELS {
            let channel_dir = install_root().join(channel);
            let exe = channel_dir.join("Bin64").join("StarCitizen.exe");

            let paths =
                paths_from_exe(&exe).unwrap_or_else(|| panic!("no paths for channel {channel}"));

            assert_eq!(paths.channel, channel);
            assert_eq!(paths.root, install_root());
            assert_eq!(paths.exe, exe);
            assert_eq!(paths.game_log, channel_dir.join("Game.log"));
            assert_eq!(paths.user_cfg, channel_dir.join("user.cfg"));
        }
    }

    #[test]
    fn matches_names_case_insensitively() {
        let exe = install_root()
            .join("LIVE")
            .join("bin64")
            .join("starcitizen.EXE");

        let paths = paths_from_exe(&exe).expect("expected layout accepted");

        assert_eq!(paths.channel, "LIVE");
        assert_eq!(paths.root, install_root());
    }

    #[test]
    fn rejects_unexpected_layout() {
        let exe = PathBuf::from_iter(["C:\\", "Games", "StarCitizen.exe"]);
        assert_eq!(paths_from_exe(&exe), None);

        let wrong_name = install_root()
            .join("LIVE")
            .join("Bin64")
            .join("Launcher.exe");
        assert_eq!(paths_from_exe(&wrong_name), None);
    }

    fn fake_install(root: &Path, channel: &str) -> PathBuf {
        let bin = root.join(channel).join(BIN_DIR_NAME);
        fs::create_dir_all(&bin).unwrap();
        fs::write(bin.join(EXE_NAME), b"").unwrap();
        root.join(channel)
    }

    #[test]
    fn resolve_install_precedence() {
        let dir = unique_temp_dir("resolve");
        let running = fake_install(&dir.join("a"), "LIVE");
        let configured = fake_install(&dir.join("b"), "PTU");
        let default = fake_install(&dir.join("c"), "EPTU");
        let running_exe = running.join(BIN_DIR_NAME).join(EXE_NAME);

        // 1. running game, even when a folder is configured
        let p = resolve_install(Some(&running_exe), Some(&configured), Some(&default)).unwrap();
        assert_eq!(p.channel, "LIVE");
        // 2. otherwise the configured folder
        let p = resolve_install(None, Some(&configured), Some(&default)).unwrap();
        assert_eq!(p.channel, "PTU");
        // running exe outside the expected layout (Wine): configured folder
        let odd = dir.join("odd").join("StarCitizen.exe");
        let p = resolve_install(Some(&odd), Some(&configured), Some(&default)).unwrap();
        assert_eq!(p.channel, "PTU");
        // 3. otherwise the default folder; invalid configured folder ignored
        let p = resolve_install(None, Some(&dir.join("missing")), Some(&default)).unwrap();
        assert_eq!(p.channel, "EPTU");
        assert_eq!(resolve_install(None, None, None), None);

        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn channels_in_lists_installed_channels_live_first() {
        let dir = unique_temp_dir("channels");
        for c in ["TECH-PREVIEW", "PTU", "LIVE", "EPTU", "HOTFIX"] {
            fake_install(&dir, c);
        }
        fs::create_dir_all(dir.join("Launcher")).unwrap(); // no Bin64: ignored
        let names: Vec<String> = channels_in(&dir).into_iter().map(|p| p.channel).collect();
        assert_eq!(names, ["LIVE", "PTU", "EPTU", "TECH-PREVIEW", "HOTFIX"]);
        assert!(channels_in(&dir.join("missing")).is_empty());
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn root_of_accepts_root_or_legacy_channel_dir() {
        let dir = unique_temp_dir("rootof");
        let live = fake_install(&dir, "LIVE");
        assert_eq!(root_of(&dir), dir);
        assert_eq!(root_of(&live), dir);
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn resolve_install_from_root_prefers_live() {
        let dir = unique_temp_dir("resolveroot");
        fake_install(&dir, "PTU");
        fake_install(&dir, "LIVE");
        let p = resolve_install(None, Some(&dir), None).unwrap();
        assert_eq!(p.channel, "LIVE");
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn pick_game_skips_shader_cache_build_and_prefers_latest() {
        let t = |s| UNIX_EPOCH + Duration::from_secs(s);
        let ptu = install_root().join("PTU").join("Bin64").join(EXE_NAME);
        let live = install_root().join("LIVE").join("Bin64").join(EXE_NAME);
        let args = |a: &[&str]| a.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        // The shader cache build started later must not be chosen.
        let picked = pick_game(
            [
                (live.clone(), t(10), args(&[])),
                (
                    ptu.clone(),
                    t(20),
                    args(&["StarCitizen.exe", "-psocachegen"]),
                ),
            ]
            .into_iter(),
        );
        assert_eq!(picked, Some((live.clone(), t(10))));
        // Two real games: the latest one.
        let picked = pick_game(
            [
                (ptu.clone(), t(30), args(&[])),
                (live.clone(), t(10), args(&[])),
            ]
            .into_iter(),
        );
        assert_eq!(picked, Some((ptu.clone(), t(30))));
        // Only a background instance: no game.
        let picked = pick_game([(ptu, t(20), args(&["-PSOCacheGen"]))].into_iter());
        assert_eq!(picked, None);
    }

    #[test]
    fn active_log_follows_the_numbered_log_of_a_second_instance() {
        let dir = unique_temp_dir("activelog");
        let game_log = dir.join("Game.log");
        fs::write(&game_log, b"old session").unwrap();
        // Started after Game.log was last written.
        std::thread::sleep(Duration::from_millis(50));
        let started = SystemTime::now();
        assert_eq!(active_log(&game_log, started), None);

        std::thread::sleep(Duration::from_millis(50));
        fs::write(dir.join("Game(1).log"), b"new session").unwrap();
        fs::write(dir.join("Game(x).log"), b"not a game log").unwrap();
        fs::write(dir.join("PSOCacheGen.log"), b"not a game log").unwrap();
        assert_eq!(
            active_log(&game_log, started),
            Some(dir.join("Game(1).log"))
        );

        // Game.log written again afterwards: it is the active one.
        std::thread::sleep(Duration::from_millis(50));
        fs::write(&game_log, b"newest").unwrap();
        assert_eq!(active_log(&game_log, started), Some(game_log.clone()));

        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn manual_dir_requires_exe() {
        let dir = unique_temp_dir("manual");
        let channel_dir = dir.join("LIVE");
        fs::create_dir_all(&channel_dir).unwrap();
        assert_eq!(paths_from_dir(&channel_dir), None);

        let bin_dir = channel_dir.join("Bin64");
        fs::create_dir_all(&bin_dir).unwrap();
        fs::write(bin_dir.join("StarCitizen.exe"), b"").unwrap();

        let paths = paths_from_dir(&channel_dir).expect("Bin64/StarCitizen.exe present");
        assert_eq!(paths.channel, "LIVE");
        assert_eq!(paths.root, dir);
        assert_eq!(paths.exe, bin_dir.join("StarCitizen.exe"));
        assert_eq!(paths.game_log, channel_dir.join("Game.log"));

        fs::remove_dir_all(&dir).unwrap();
    }
}

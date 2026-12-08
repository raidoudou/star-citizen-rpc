//! Détection du processus `StarCitizen.exe` et des chemins dérivés
//! (`Game.log`, `user.cfg`) à partir de l'emplacement de l'exécutable.

use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// Chemins utiles dérivés de l'installation du jeu.
#[derive(Debug, Clone, PartialEq)]
pub struct GamePaths {
    /// Dossier d'installation racine (parent du dossier de canal).
    pub root: PathBuf,
    /// Nom du canal, tel qu'écrit dans le chemin (`LIVE`, `PTU`, ...).
    pub channel: String,
    /// Chemin de `StarCitizen.exe`.
    pub exe: PathBuf,
    /// Chemin de `Game.log` dans le dossier de canal.
    pub game_log: PathBuf,
    /// Chemin de `user.cfg` dans le dossier de canal.
    pub user_cfg: PathBuf,
}

const EXE_NAME: &str = "StarCitizen.exe";
const BIN_DIR_NAME: &str = "Bin64";

/// Dérive les chemins à partir de `<root>/<channel>/Bin64/StarCitizen.exe`.
///
/// Ne vérifie pas l'existence du fichier sur le disque.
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

/// Réglage manuel : `channel_dir` est le dossier de canal (`.../LIVE`).
///
/// Exige que `Bin64/StarCitizen.exe` existe.
pub fn paths_from_dir(channel_dir: &Path) -> Option<GamePaths> {
    let exe = channel_dir.join(BIN_DIR_NAME).join(EXE_NAME);
    if !exe.is_file() {
        return None;
    }
    paths_from_exe(&exe)
}

/// Dossier racine d'installation par défaut (Windows uniquement).
pub fn default_install_dir() -> Option<PathBuf> {
    cfg!(windows).then(|| PathBuf::from(r"C:\Program Files\Roberts Space Industries\StarCitizen"))
}

/// Racine d'installation : `dir` lui-même, ou son parent si `dir` est un
/// dossier de canal (ancien réglage `.../LIVE`, qui contient `Bin64`).
pub fn root_of(dir: &Path) -> PathBuf {
    match paths_from_dir(dir) {
        Some(p) => p.root,
        None => dir.to_path_buf(),
    }
}

/// Canaux installés sous `root` (dossiers contenant `Bin64/StarCitizen.exe`) :
/// LIVE, PTU, EPTU, TECH-PREVIEW d'abord, puis les autres par ordre alphabétique.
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

/// Installation ciblée par le moteur : le jeu en cours d'exécution, sinon le
/// premier canal du dossier configuré (`game_dir`), sinon du dossier par défaut.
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

/// Source de découverte du processus de jeu.
pub trait ProcessProbe {
    /// Renvoie le chemin de l'exécutable et l'heure de démarrage du processus.
    fn find_game_exe(&mut self) -> Option<(PathBuf, SystemTime)>;
}

/// Implémentation de [`ProcessProbe`] fondée sur la crate `sysinfo`.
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
            sysinfo::ProcessRefreshKind::nothing().with_exe(sysinfo::UpdateKind::OnlyIfNotSet),
        );

        self.system.processes().values().find_map(|process| {
            if !process
                .name()
                .to_string_lossy()
                .eq_ignore_ascii_case(EXE_NAME)
            {
                return None;
            }
            let exe = process.exe()?.to_path_buf();
            let started = UNIX_EPOCH + Duration::from_secs(process.start_time());
            Some((exe, started))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    const CHANNELS: [&str; 4] = ["LIVE", "PTU", "EPTU", "TECH-PREVIEW"];

    /// Racine d'installation de référence : `C:\RSI\StarCitizen`.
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

            let paths = paths_from_exe(&exe)
                .unwrap_or_else(|| panic!("aucun chemin pour le canal {channel}"));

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

        let paths = paths_from_exe(&exe).expect("layout attendu accepté");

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

        // 1. jeu en cours d'exécution, même si un dossier est configuré
        let p = resolve_install(Some(&running_exe), Some(&configured), Some(&default)).unwrap();
        assert_eq!(p.channel, "LIVE");
        // 2. sinon le dossier configuré
        let p = resolve_install(None, Some(&configured), Some(&default)).unwrap();
        assert_eq!(p.channel, "PTU");
        // exe en cours hors disposition attendue (Wine) : dossier configuré
        let odd = dir.join("odd").join("StarCitizen.exe");
        let p = resolve_install(Some(&odd), Some(&configured), Some(&default)).unwrap();
        assert_eq!(p.channel, "PTU");
        // 3. sinon le dossier par défaut ; dossier configuré invalide ignoré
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
        fs::create_dir_all(dir.join("Launcher")).unwrap(); // pas de Bin64 : ignoré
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
    fn manual_dir_requires_exe() {
        let dir = unique_temp_dir("manual");
        let channel_dir = dir.join("LIVE");
        fs::create_dir_all(&channel_dir).unwrap();
        assert_eq!(paths_from_dir(&channel_dir), None);

        let bin_dir = channel_dir.join("Bin64");
        fs::create_dir_all(&bin_dir).unwrap();
        fs::write(bin_dir.join("StarCitizen.exe"), b"").unwrap();

        let paths = paths_from_dir(&channel_dir).expect("Bin64/StarCitizen.exe présent");
        assert_eq!(paths.channel, "LIVE");
        assert_eq!(paths.root, dir);
        assert_eq!(paths.exe, bin_dir.join("StarCitizen.exe"));
        assert_eq!(paths.game_log, channel_dir.join("Game.log"));

        fs::remove_dir_all(&dir).unwrap();
    }
}

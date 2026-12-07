//! Résolution des chemins du jeu pour les commandes de configuration de la télémétrie.

use std::path::{Path, PathBuf};

use sc_rpc_core::process::{paths_from_dir, paths_from_exe, GamePaths, ProcessProbe, SysinfoProbe};
use sc_rpc_core::settings::Settings;

/// Dossier d'installation par défaut du canal LIVE (Windows uniquement).
pub fn default_install_dir() -> Option<PathBuf> {
    cfg!(windows)
        .then(|| PathBuf::from(r"C:\Program Files\Roberts Space Industries\StarCitizen\LIVE"))
}

/// Ordre : réglage `game_dir`, jeu en cours d'exécution, dossier par défaut.
pub fn resolve_with(
    settings: &Settings,
    probe: &mut dyn ProcessProbe,
    default_dir: Option<&Path>,
) -> Option<GamePaths> {
    settings
        .game_dir
        .as_deref()
        .and_then(paths_from_dir)
        .or_else(|| {
            probe
                .find_game_exe()
                .and_then(|(exe, _)| paths_from_exe(&exe))
        })
        .or_else(|| default_dir.and_then(paths_from_dir))
}

pub fn resolve(settings: &Settings) -> Option<GamePaths> {
    struct Never;
    impl ProcessProbe for Never {
        fn find_game_exe(&mut self) -> Option<(PathBuf, std::time::SystemTime)> {
            None
        }
    }
    let default_dir = default_install_dir();
    match SysinfoProbe::new() {
        Ok(mut p) => resolve_with(settings, &mut p, default_dir.as_deref()),
        Err(_) => resolve_with(settings, &mut Never, default_dir.as_deref()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::time::SystemTime;

    struct FakeProbe(Option<PathBuf>);
    impl ProcessProbe for FakeProbe {
        fn find_game_exe(&mut self) -> Option<(PathBuf, SystemTime)> {
            self.0.clone().map(|p| (p, SystemTime::now()))
        }
    }

    fn install(root: &Path, channel: &str) -> PathBuf {
        let bin = root.join(channel).join("Bin64");
        fs::create_dir_all(&bin).unwrap();
        fs::write(bin.join("StarCitizen.exe"), b"").unwrap();
        root.join(channel)
    }

    #[test]
    fn settings_dir_wins_over_running_game_and_default() {
        let t = tempfile::tempdir().unwrap();
        let chosen = install(&t.path().join("a"), "PTU");
        let running = install(&t.path().join("b"), "LIVE");
        let default = install(&t.path().join("c"), "LIVE");
        let settings = Settings {
            game_dir: Some(chosen),
            ..Settings::default_fr()
        };
        let mut probe = FakeProbe(Some(running.join("Bin64").join("StarCitizen.exe")));
        let p = resolve_with(&settings, &mut probe, Some(&default)).unwrap();
        assert_eq!(p.channel, "PTU");
    }

    #[test]
    fn running_game_wins_over_default() {
        let t = tempfile::tempdir().unwrap();
        let running = install(&t.path().join("b"), "EPTU");
        let default = install(&t.path().join("c"), "LIVE");
        let mut probe = FakeProbe(Some(running.join("Bin64").join("StarCitizen.exe")));
        let p = resolve_with(&Settings::default_fr(), &mut probe, Some(&default)).unwrap();
        assert_eq!(p.channel, "EPTU");
    }

    #[test]
    fn invalid_settings_dir_falls_through_to_default() {
        let t = tempfile::tempdir().unwrap();
        let default = install(&t.path().join("c"), "LIVE");
        let settings = Settings {
            game_dir: Some(t.path().join("missing")),
            ..Settings::default_fr()
        };
        let p = resolve_with(&settings, &mut FakeProbe(None), Some(&default)).unwrap();
        assert_eq!(p.channel, "LIVE");
    }

    #[test]
    fn nothing_found_is_none() {
        assert!(resolve_with(&Settings::default_fr(), &mut FakeProbe(None), None).is_none());
    }
}

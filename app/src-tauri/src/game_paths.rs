//! Résolution des chemins du jeu pour les commandes de configuration de la télémétrie.

use std::path::{Path, PathBuf};

use sc_rpc_core::process::{
    channels_in, default_install_dir, paths_from_exe, root_of, GamePaths, ProcessProbe,
    SysinfoProbe,
};
use sc_rpc_core::settings::Settings;

/// Dossier racine Star Citizen : celui du jeu en cours d'exécution, sinon le
/// réglage `game_dir`, sinon le dossier par défaut s'il contient un canal.
pub fn root_with(
    settings: &Settings,
    probe: &mut dyn ProcessProbe,
    default_dir: Option<&Path>,
) -> Option<PathBuf> {
    let running = probe
        .find_game_exe()
        .and_then(|(exe, _)| paths_from_exe(&exe))
        .map(|p| p.root);
    running
        .or_else(|| settings.game_dir.as_deref().map(root_of))
        .or_else(|| {
            default_dir
                .filter(|d| !channels_in(d).is_empty())
                .map(Path::to_path_buf)
        })
}

/// Racine du jeu en cours d'exécution, s'il y en a un.
pub fn running_root() -> Option<PathBuf> {
    let mut probe = SysinfoProbe::new().ok()?;
    let (exe, _) = probe.find_game_exe()?;
    paths_from_exe(&exe).map(|p| p.root)
}

/// Racine et canaux installés, pour l'onglet Télémétrie.
pub fn resolve(settings: &Settings) -> (Option<PathBuf>, Vec<GamePaths>) {
    struct Never;
    impl ProcessProbe for Never {
        fn find_game_exe(&mut self) -> Option<(PathBuf, std::time::SystemTime)> {
            None
        }
    }
    let default_dir = default_install_dir();
    let root = match SysinfoProbe::new() {
        Ok(mut p) => root_with(settings, &mut p, default_dir.as_deref()),
        Err(_) => root_with(settings, &mut Never, default_dir.as_deref()),
    };
    let channels = root.as_deref().map(channels_in).unwrap_or_default();
    (root, channels)
}

/// Le canal `channel` installé, introuvable → `None`.
pub fn find_channel(settings: &Settings, channel: &str) -> Option<GamePaths> {
    resolve(settings)
        .1
        .into_iter()
        .find(|p| p.channel == channel)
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
    fn running_game_root_wins_over_settings_and_default() {
        let t = tempfile::tempdir().unwrap();
        install(&t.path().join("a"), "PTU");
        let running = install(&t.path().join("b"), "LIVE");
        install(&t.path().join("c"), "LIVE");
        let settings = Settings {
            game_dir: Some(t.path().join("a")),
            ..Settings::default_fr()
        };
        let mut probe = FakeProbe(Some(running.join("Bin64").join("StarCitizen.exe")));
        let default = t.path().join("c");
        let root = root_with(&settings, &mut probe, Some(&default)).unwrap();
        assert_eq!(root, t.path().join("b"));
        // sans jeu lancé : le dossier configuré
        let root = root_with(&settings, &mut FakeProbe(None), Some(&default)).unwrap();
        assert_eq!(root, t.path().join("a"));
        // sans réglage : le dossier par défaut
        let none = Settings::default_fr();
        let root = root_with(&none, &mut FakeProbe(None), Some(&default)).unwrap();
        assert_eq!(root, default);
    }

    #[test]
    fn legacy_channel_dir_setting_maps_to_its_root() {
        let t = tempfile::tempdir().unwrap();
        let live = install(t.path(), "LIVE");
        install(t.path(), "PTU");
        let settings = Settings {
            game_dir: Some(live),
            ..Settings::default_fr()
        };
        let root = root_with(&settings, &mut FakeProbe(None), None).unwrap();
        assert_eq!(root, t.path());
        let names: Vec<_> = channels_in(&root).into_iter().map(|p| p.channel).collect();
        assert_eq!(names, ["LIVE", "PTU"]);
    }

    #[test]
    fn empty_default_dir_is_none() {
        let t = tempfile::tempdir().unwrap();
        let none = Settings::default_fr();
        assert!(root_with(&none, &mut FakeProbe(None), Some(t.path())).is_none());
        assert!(root_with(&none, &mut FakeProbe(None), None).is_none());
    }
}

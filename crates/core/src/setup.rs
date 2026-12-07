//! Activation réversible de la télémétrie Star Citizen : `user.cfg` + variables d'environnement.

use std::collections::HashMap;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::process::GamePaths;

const CFG_KEY: &str = "server.game.telemetry.enabled";
const ENV_ENABLED: &str = "GRPC_CLIENT_SERVER_ENABLED";
const ENV_PORT: &str = "GRPC_CLIENT_SERVER_PORT";
const DEFAULT_PORT: &str = "50051";

/// Accès aux variables d'environnement utilisateur.
pub trait EnvStore {
    fn get(&self, k: &str) -> Option<String>;
    fn set(&mut self, k: &str, v: &str) -> io::Result<()>;
    fn remove(&mut self, k: &str) -> io::Result<()>;
}

/// Implémentation en mémoire (tests).
#[derive(Debug, Default, Clone)]
pub struct MemEnv(pub HashMap<String, String>);

impl EnvStore for MemEnv {
    fn get(&self, k: &str) -> Option<String> {
        self.0.get(k).cloned()
    }
    fn set(&mut self, k: &str, v: &str) -> io::Result<()> {
        self.0.insert(k.to_string(), v.to_string());
        Ok(())
    }
    fn remove(&mut self, k: &str) -> io::Result<()> {
        self.0.remove(k);
        Ok(())
    }
}

/// `HKCU\Environment` + diffusion de `WM_SETTINGCHANGE`.
#[cfg(windows)]
pub struct WindowsUserEnv;

#[cfg(windows)]
impl WindowsUserEnv {
    fn key() -> io::Result<winreg::RegKey> {
        use winreg::enums::{HKEY_CURRENT_USER, KEY_READ, KEY_WRITE};
        winreg::RegKey::predef(HKEY_CURRENT_USER)
            .open_subkey_with_flags("Environment", KEY_READ | KEY_WRITE)
    }

    fn broadcast() {
        use windows_sys::Win32::UI::WindowsAndMessaging::{
            SendMessageTimeoutW, HWND_BROADCAST, SMTO_ABORTIFHUNG, WM_SETTINGCHANGE,
        };
        let param: Vec<u16> = "Environment\0".encode_utf16().collect();
        let mut result = 0usize;
        // SAFETY: `param` est une chaîne UTF-16 terminée par NUL qui vit pendant l'appel.
        unsafe {
            SendMessageTimeoutW(
                HWND_BROADCAST,
                WM_SETTINGCHANGE,
                0,
                param.as_ptr() as isize,
                SMTO_ABORTIFHUNG,
                5000,
                &mut result,
            );
        }
    }
}

#[cfg(windows)]
impl EnvStore for WindowsUserEnv {
    fn get(&self, k: &str) -> Option<String> {
        Self::key().ok()?.get_value::<String, _>(k).ok()
    }

    fn set(&mut self, k: &str, v: &str) -> io::Result<()> {
        Self::key()?.set_value(k, &v)?;
        Self::broadcast();
        Ok(())
    }

    fn remove(&mut self, k: &str) -> io::Result<()> {
        match Self::key()?.delete_value(k) {
            Ok(()) => {}
            Err(e) if e.kind() == io::ErrorKind::NotFound => {}
            Err(e) => return Err(e),
        }
        Self::broadcast();
        Ok(())
    }
}

/// Ce que l'app a créé, pour pouvoir tout défaire.
#[derive(Debug, Default, Clone, PartialEq, Serialize, Deserialize)]
pub struct SetupRecord {
    #[serde(default)]
    pub created_env: Vec<String>,
    #[serde(default)]
    pub cfg_was_absent: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SetupReport {
    pub changed_files: Vec<PathBuf>,
    pub needs_launcher_restart: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SetupStatus {
    pub cfg_enabled: bool,
    pub env_enabled: bool,
    pub port: Option<u16>,
}

fn backup_path(paths: &GamePaths) -> PathBuf {
    paths.user_cfg.with_file_name("user.cfg.scrpc.bak")
}

/// `Ok(None)` seulement si le fichier n'existe pas ; toute autre erreur est remontée.
fn load_record(path: &Path) -> io::Result<Option<SetupRecord>> {
    let bytes = match fs::read(path) {
        Ok(b) => b,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(e),
    };
    serde_json::from_slice(&bytes)
        .map(Some)
        .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))
}

fn save_record(path: &Path, rec: &SetupRecord) -> io::Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let json = serde_json::to_vec_pretty(rec).map_err(io::Error::other)?;
    fs::write(path, json)
}

/// Retourne la valeur de la clé si `line` est une ligne de télémétrie non commentée.
fn telemetry_value(line: &str) -> Option<&str> {
    let t = line.trim();
    if t.starts_with(';') || t.starts_with('#') || t.starts_with("--") {
        return None;
    }
    let (k, v) = t.split_once('=')?;
    k.trim().eq_ignore_ascii_case(CFG_KEY).then(|| v.trim())
}

fn strip_bom(bytes: &[u8]) -> &[u8] {
    bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(bytes)
}

/// Applique `server.game.telemetry.enabled = 1` au contenu de `user.cfg`.
fn edit_cfg(bytes: &[u8]) -> String {
    let text = String::from_utf8_lossy(strip_bom(bytes)).into_owned();
    let nl = if text.contains("\r\n") { "\r\n" } else { "\n" };
    let new_line = format!("{CFG_KEY} = 1");

    let mut out = String::with_capacity(text.len() + new_line.len() + 2);
    let mut replaced = false;
    for line in text.split_inclusive('\n') {
        let body = line.trim_end_matches(['\r', '\n']);
        if telemetry_value(body).is_none() {
            out.push_str(line);
        } else if !replaced {
            replaced = true;
            out.push_str(&new_line);
            out.push_str(&line[body.len()..]);
        }
        // doublons suivants : supprimés
    }
    if !replaced {
        if !out.is_empty() && !out.ends_with('\n') {
            out.push_str(nl);
        }
        out.push_str(&new_line);
        out.push_str(nl);
    }
    out
}

pub fn enable(
    paths: &GamePaths,
    env: &mut impl EnvStore,
    record_path: &Path,
) -> io::Result<SetupReport> {
    let mut rec = load_record(record_path)?.unwrap_or_default();
    let cfg = &paths.user_cfg;
    let bak = backup_path(paths);

    let original = match fs::read(cfg) {
        Ok(b) => Some(b),
        Err(e) if e.kind() == io::ErrorKind::NotFound => None,
        Err(e) => return Err(e),
    };
    match &original {
        Some(_) if !rec.cfg_was_absent && !bak.exists() => {
            fs::copy(cfg, &bak)?;
        }
        None if !bak.exists() => rec.cfg_was_absent = true,
        _ => {}
    }
    // Enregistré avant toute écriture de user.cfg : un échec ultérieur reste réversible.
    save_record(record_path, &rec)?;
    if let Some(parent) = cfg.parent() {
        fs::create_dir_all(parent)?;
    }
    fs::write(cfg, edit_cfg(original.as_deref().unwrap_or(&[])))?;

    let mut restart = false;
    let env_result = (|| -> io::Result<()> {
        match env.get(ENV_ENABLED) {
            None => {
                env.set(ENV_ENABLED, "true")?;
                rec.created_env.push(ENV_ENABLED.to_string());
                restart = true;
            }
            Some(v) if v != "true" => {
                env.set(ENV_ENABLED, "true")?;
                restart = true;
            }
            Some(_) => {}
        }
        if env.get(ENV_PORT).is_none() {
            env.set(ENV_PORT, DEFAULT_PORT)?;
            rec.created_env.push(ENV_PORT.to_string());
            restart = true;
        }
        Ok(())
    })();
    rec.created_env.sort();
    rec.created_env.dedup();
    save_record(record_path, &rec)?;
    env_result?;

    Ok(SetupReport {
        changed_files: vec![cfg.clone()],
        needs_launcher_restart: restart,
    })
}

pub fn disable(paths: &GamePaths, env: &mut impl EnvStore, record_path: &Path) -> io::Result<()> {
    let rec = load_record(record_path)?;
    let bak = backup_path(paths);

    if bak.exists() {
        fs::copy(&bak, &paths.user_cfg)?;
        fs::remove_file(&bak)?;
    } else if rec.as_ref().is_some_and(|r| r.cfg_was_absent) {
        match fs::remove_file(&paths.user_cfg) {
            Ok(()) => {}
            Err(e) if e.kind() == io::ErrorKind::NotFound => {}
            Err(e) => return Err(e),
        }
    }

    if let Some(rec) = &rec {
        for k in &rec.created_env {
            env.remove(k)?;
        }
    }
    match fs::remove_file(record_path) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(e),
    }
}

pub fn status(paths: &GamePaths, env: &impl EnvStore) -> SetupStatus {
    let truthy = |v: &str| {
        let v = v.trim();
        v == "1" || v.eq_ignore_ascii_case("true")
    };
    let cfg_enabled = fs::read(&paths.user_cfg)
        .map(|b| {
            String::from_utf8_lossy(strip_bom(&b))
                .lines()
                .any(|l| telemetry_value(l).is_some_and(truthy))
        })
        .unwrap_or(false);
    SetupStatus {
        cfg_enabled,
        env_enabled: env.get(ENV_ENABLED).is_some_and(|v| truthy(&v)),
        port: env.get(ENV_PORT).and_then(|v| v.trim().parse().ok()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tempdir(tag: &str) -> PathBuf {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let d =
            std::env::temp_dir().join(format!("sc-rpc-setup-{tag}-{}-{nanos}", std::process::id()));
        fs::create_dir_all(&d).unwrap();
        d
    }

    fn paths_in(dir: &Path) -> GamePaths {
        GamePaths {
            root: dir.to_path_buf(),
            channel: "LIVE".into(),
            exe: dir.join("Bin64").join("StarCitizen.exe"),
            game_log: dir.join("Game.log"),
            user_cfg: dir.join("user.cfg"),
        }
    }

    fn telemetry_lines(s: &str) -> usize {
        s.lines().filter(|l| telemetry_value(l).is_some()).count()
    }

    #[test]
    fn edits_user_cfg_variants() {
        // absent
        let d = tempdir("absent");
        let p = paths_in(&d);
        enable(&p, &mut MemEnv::default(), &d.join("rec.json")).unwrap();
        assert_eq!(
            fs::read_to_string(&p.user_cfg).unwrap(),
            "server.game.telemetry.enabled = 1\n"
        );

        // vide
        let d = tempdir("empty");
        let p = paths_in(&d);
        fs::write(&p.user_cfg, "").unwrap();
        enable(&p, &mut MemEnv::default(), &d.join("rec.json")).unwrap();
        assert_eq!(
            fs::read_to_string(&p.user_cfg).unwrap(),
            "server.game.telemetry.enabled = 1\n"
        );

        // BOM + CRLF, sans clé
        let d = tempdir("bom");
        let p = paths_in(&d);
        fs::write(&p.user_cfg, b"\xEF\xBB\xBFr_DisplayInfo = 0\r\n").unwrap();
        enable(&p, &mut MemEnv::default(), &d.join("rec.json")).unwrap();
        assert_eq!(
            fs::read(&p.user_cfg).unwrap(),
            b"r_DisplayInfo = 0\r\nserver.game.telemetry.enabled = 1\r\n"
        );

        // clé existante, casse différente, doublon, commentaire, sans retour final
        let d = tempdir("case");
        let p = paths_in(&d);
        fs::write(
            &p.user_cfg,
            "-- server.game.telemetry.enabled = 0\nServer.Game.Telemetry.Enabled=0\na = b\nserver.game.telemetry.enabled   =   0\n",
        )
        .unwrap();
        enable(&p, &mut MemEnv::default(), &d.join("rec.json")).unwrap();
        let s = fs::read_to_string(&p.user_cfg).unwrap();
        assert_eq!(
            s,
            "-- server.game.telemetry.enabled = 0\nserver.game.telemetry.enabled = 1\na = b\n"
        );
        assert_eq!(telemetry_lines(&s), 1);

        // dernière ligne sans retour à la ligne
        let d = tempdir("nonl");
        let p = paths_in(&d);
        fs::write(&p.user_cfg, "a = 1").unwrap();
        enable(&p, &mut MemEnv::default(), &d.join("rec.json")).unwrap();
        assert_eq!(
            fs::read_to_string(&p.user_cfg).unwrap(),
            "a = 1\nserver.game.telemetry.enabled = 1\n"
        );
    }

    #[test]
    fn backup_only_once_and_disable_restores() {
        let d = tempdir("backup");
        let p = paths_in(&d);
        let rec = d.join("app").join("setup.json");
        let original: &[u8] =
            b"\xEF\xBB\xBFr_DisplayInfo = 0\r\nserver.game.telemetry.enabled=0\r\n";
        fs::write(&p.user_cfg, original).unwrap();
        let mut env = MemEnv::default();
        enable(&p, &mut env, &rec).unwrap();
        enable(&p, &mut env, &rec).unwrap();
        assert_eq!(fs::read(backup_path(&p)).unwrap(), original);
        disable(&p, &mut env, &rec).unwrap();
        assert_eq!(fs::read(&p.user_cfg).unwrap(), original);
        assert!(!backup_path(&p).exists());
        assert!(!rec.exists());
        assert!(env.0.is_empty());
    }

    #[test]
    fn disable_removes_cfg_if_absent_before() {
        let d = tempdir("absent-disable");
        let p = paths_in(&d);
        let rec = d.join("setup.json");
        let mut env = MemEnv::default();
        enable(&p, &mut env, &rec).unwrap();
        enable(&p, &mut env, &rec).unwrap();
        assert!(p.user_cfg.exists());
        assert!(!backup_path(&p).exists());
        disable(&p, &mut env, &rec).unwrap();
        assert!(!p.user_cfg.exists());
    }

    #[test]
    fn record_save_failure_leaves_cfg_untouched() {
        let d = tempdir("recfail");
        let p = paths_in(&d);
        let blocker = d.join("blocker");
        fs::write(&blocker, "x").unwrap();
        let mut env = MemEnv::default();
        // le parent du record est un fichier : la sauvegarde échoue
        assert!(enable(&p, &mut env, &blocker.join("setup.json")).is_err());
        assert!(!p.user_cfg.exists());
        assert!(env.0.is_empty());
    }

    #[test]
    fn corrupt_record_is_an_error() {
        let d = tempdir("corrupt");
        let p = paths_in(&d);
        let rec = d.join("setup.json");
        fs::write(&rec, "{not json").unwrap();
        fs::write(&p.user_cfg, "a = 1\n").unwrap();
        let mut env = MemEnv::default();
        env.0.insert(ENV_ENABLED.into(), "true".into());

        let e = enable(&p, &mut env, &rec).unwrap_err();
        assert_eq!(e.kind(), io::ErrorKind::InvalidData);
        let e = disable(&p, &mut env, &rec).unwrap_err();
        assert_eq!(e.kind(), io::ErrorKind::InvalidData);

        assert_eq!(fs::read_to_string(&p.user_cfg).unwrap(), "a = 1\n");
        assert!(!backup_path(&p).exists());
        assert_eq!(fs::read_to_string(&rec).unwrap(), "{not json");
        assert_eq!(env.0.len(), 1);
    }

    #[test]
    fn disable_without_record_is_noop() {
        let d = tempdir("noop");
        let p = paths_in(&d);
        fs::write(&p.user_cfg, "a = 1\n").unwrap();
        disable(&p, &mut MemEnv::default(), &d.join("none.json")).unwrap();
        assert_eq!(fs::read_to_string(&p.user_cfg).unwrap(), "a = 1\n");
    }

    #[test]
    fn keeps_existing_port_and_only_removes_created_vars() {
        let d = tempdir("port");
        let p = paths_in(&d);
        let rec = d.join("setup.json");
        let mut env = MemEnv::default();
        env.0.insert(ENV_PORT.into(), "2942".into());
        let r = enable(&p, &mut env, &rec).unwrap();
        assert!(r.needs_launcher_restart);
        assert_eq!(r.changed_files, vec![p.user_cfg.clone()]);
        assert_eq!(env.get(ENV_PORT).as_deref(), Some("2942"));
        assert_eq!(env.get(ENV_ENABLED).as_deref(), Some("true"));
        let st = status(&p, &env);
        assert_eq!(
            st,
            SetupStatus {
                cfg_enabled: true,
                env_enabled: true,
                port: Some(2942)
            }
        );
        // second enable : rien de nouveau, mais l'historique est conservé
        let r2 = enable(&p, &mut env, &rec).unwrap();
        assert!(!r2.needs_launcher_restart);
        disable(&p, &mut env, &rec).unwrap();
        assert_eq!(env.get(ENV_ENABLED), None);
        assert_eq!(env.get(ENV_PORT).as_deref(), Some("2942"));
    }

    #[test]
    fn never_writes_external() {
        let d = tempdir("external");
        let p = paths_in(&d);
        let mut env = MemEnv::default();
        enable(&p, &mut env, &d.join("setup.json")).unwrap();
        assert!(env.0.keys().all(|k| !k.contains("EXTERNAL")));
        assert!(!fs::read_to_string(&p.user_cfg)
            .unwrap()
            .contains("EXTERNAL"));
    }
}

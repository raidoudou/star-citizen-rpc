//! Activation réversible de la télémétrie Star Citizen : `user.cfg` + variables d'environnement.

use std::collections::{BTreeMap, HashMap};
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

/// Ce que l'app a changé dans un `user.cfg` donné (une installation / un canal).
#[derive(Debug, Default, Clone, PartialEq, Serialize, Deserialize)]
pub struct CfgRecord {
    /// `user.cfg` n'existait pas : l'app l'a créé.
    #[serde(default)]
    pub created: bool,
    /// Lignes de télémétrie présentes avant l'activation (vide : l'app a ajouté la ligne).
    #[serde(default)]
    pub previous_lines: Vec<String>,
    /// Le fichier commençait par un BOM UTF-8 (retiré par l'activation).
    #[serde(default)]
    pub had_bom: bool,
}

impl CfgRecord {
    fn capture(original: Option<&[u8]>) -> CfgRecord {
        let Some(bytes) = original else {
            return CfgRecord {
                created: true,
                ..CfgRecord::default()
            };
        };
        let text = String::from_utf8_lossy(strip_bom(bytes));
        CfgRecord {
            created: false,
            previous_lines: text
                .lines()
                .filter(|l| telemetry_value(l).is_some())
                .map(str::to_string)
                .collect(),
            had_bom: bytes.starts_with(BOM),
        }
    }
}

/// Ce que l'app a changé, pour pouvoir tout défaire.
///
/// Un enregistrement par `user.cfg` ; les variables d'environnement sont communes
/// et ne sont rétablies que lorsqu'aucune installation ne reste activée.
#[derive(Debug, Default, Clone, PartialEq, Serialize, Deserialize)]
pub struct SetupRecord {
    /// Clé : chemin de `user.cfg`.
    #[serde(default)]
    pub cfgs: BTreeMap<String, CfgRecord>,
    /// Valeur de chaque variable avant sa première modification (`None` : absente).
    #[serde(default)]
    pub env_previous: BTreeMap<String, Option<String>>,
    /// Ancien format (un seul enregistrement global) : lu, jamais réécrit.
    #[serde(default, skip_serializing)]
    created_env: Vec<String>,
    /// Ancien format.
    #[serde(default, skip_serializing)]
    cfg_was_absent: bool,
}

impl SetupRecord {
    /// Rattache un enregistrement de l'ancien format au `user.cfg` en cours de traitement,
    /// et garantit qu'une entrée existe pour lui si une sauvegarde `.bak` le prouve.
    fn migrate_legacy(&mut self, paths: &GamePaths) -> io::Result<()> {
        for k in std::mem::take(&mut self.created_env) {
            self.env_previous.entry(k).or_insert(None);
        }
        let key = cfg_key(paths);
        if self.cfgs.contains_key(&key) {
            self.cfg_was_absent = false;
            return Ok(());
        }
        let bak = match fs::read(backup_path(paths)) {
            Ok(b) => Some(b),
            Err(e) if e.kind() == io::ErrorKind::NotFound => None,
            Err(e) => return Err(e),
        };
        if let Some(b) = bak {
            self.cfgs.insert(key, CfgRecord::capture(Some(&b)));
        } else if std::mem::take(&mut self.cfg_was_absent) {
            self.cfgs.insert(key, CfgRecord::capture(None));
        }
        Ok(())
    }
}

fn cfg_key(paths: &GamePaths) -> String {
    paths.user_cfg.to_string_lossy().into_owned()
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

const BOM: &[u8] = &[0xEF, 0xBB, 0xBF];

fn strip_bom(bytes: &[u8]) -> &[u8] {
    bytes.strip_prefix(BOM).unwrap_or(bytes)
}

fn read_opt(path: &Path) -> io::Result<Option<Vec<u8>>> {
    match fs::read(path) {
        Ok(b) => Ok(Some(b)),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e),
    }
}

fn remove_opt(path: &Path) -> io::Result<()> {
    match fs::remove_file(path) {
        Err(e) if e.kind() != io::ErrorKind::NotFound => Err(e),
        _ => Ok(()),
    }
}

/// Défait uniquement la ligne de télémétrie : la première ligne de télémétrie actuelle
/// est remplacée par les lignes d'avant l'activation (ou supprimée si l'app l'avait ajoutée).
/// Toutes les autres lignes sont conservées telles quelles.
fn revert_cfg_text(bytes: &[u8], rec: &CfgRecord) -> String {
    let text = String::from_utf8_lossy(strip_bom(bytes));
    let nl = if text.contains("\r\n") { "\r\n" } else { "\n" };
    let mut out = String::with_capacity(text.len() + 3);
    if rec.had_bom || bytes.starts_with(BOM) {
        out.push('\u{FEFF}');
    }
    let mut done = false;
    for line in text.split_inclusive('\n') {
        let body = line.trim_end_matches(['\r', '\n']);
        if done || telemetry_value(body).is_none() {
            out.push_str(line);
            continue;
        }
        done = true;
        let ending = &line[body.len()..];
        let n = rec.previous_lines.len();
        for (i, prev) in rec.previous_lines.iter().enumerate() {
            out.push_str(prev);
            out.push_str(if i + 1 < n { nl } else { ending });
        }
    }
    out
}

/// Rétablit `user.cfg` d'une installation. Restauration exacte depuis la sauvegarde si le
/// fichier n'a pas bougé depuis l'activation, sinon retour arrière ligne à ligne.
fn revert_cfg(paths: &GamePaths, rec: &CfgRecord) -> io::Result<()> {
    let cfg = &paths.user_cfg;
    let bak = backup_path(paths);
    if let Some(current) = read_opt(cfg)? {
        let backup = read_opt(&bak)?;
        match backup {
            Some(b) if edit_cfg(&b).as_bytes() == current.as_slice() => fs::write(cfg, b)?,
            _ => {
                let reverted = revert_cfg_text(&current, rec);
                if rec.created && reverted.trim_start_matches('\u{FEFF}').trim().is_empty() {
                    remove_opt(cfg)?;
                } else {
                    fs::write(cfg, reverted)?;
                }
            }
        }
    }
    remove_opt(&bak)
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
    rec.migrate_legacy(paths)?;
    let cfg = &paths.user_cfg;
    let bak = backup_path(paths);

    let original = read_opt(cfg)?;
    if let std::collections::btree_map::Entry::Vacant(slot) = rec.cfgs.entry(cfg_key(paths)) {
        if original.is_some() && !bak.exists() {
            fs::copy(cfg, &bak)?;
        }
        slot.insert(CfgRecord::capture(original.as_deref()));
    }
    // Enregistré avant toute écriture de user.cfg : un échec ultérieur reste réversible.
    save_record(record_path, &rec)?;
    if let Some(parent) = cfg.parent() {
        fs::create_dir_all(parent)?;
    }
    fs::write(cfg, edit_cfg(original.as_deref().unwrap_or(&[])))?;

    let mut restart = false;
    let env_result = (|| -> io::Result<()> {
        let current = env.get(ENV_ENABLED);
        if current.as_deref() != Some("true") {
            rec.env_previous
                .entry(ENV_ENABLED.to_string())
                .or_insert(current);
            env.set(ENV_ENABLED, "true")?;
            restart = true;
        }
        if env.get(ENV_PORT).is_none() {
            rec.env_previous.entry(ENV_PORT.to_string()).or_insert(None);
            env.set(ENV_PORT, DEFAULT_PORT)?;
            restart = true;
        }
        Ok(())
    })();
    save_record(record_path, &rec)?;
    env_result?;

    Ok(SetupReport {
        changed_files: vec![cfg.clone()],
        needs_launcher_restart: restart,
    })
}

pub fn disable(paths: &GamePaths, env: &mut impl EnvStore, record_path: &Path) -> io::Result<()> {
    let Some(mut rec) = load_record(record_path)? else {
        return Ok(());
    };
    rec.migrate_legacy(paths)?;
    if let Some(cfg_rec) = rec.cfgs.get(&cfg_key(paths)) {
        revert_cfg(paths, cfg_rec)?;
        rec.cfgs.remove(&cfg_key(paths));
    }
    if !rec.cfgs.is_empty() {
        // Une autre installation reste activée : les variables d'environnement restent.
        return save_record(record_path, &rec);
    }
    for (k, previous) in &rec.env_previous {
        match previous {
            Some(v) => env.set(k, v)?,
            None => env.remove(k)?,
        }
    }
    remove_opt(record_path)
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

    fn channel_in(dir: &Path, channel: &str) -> GamePaths {
        let root = dir.join(channel);
        fs::create_dir_all(&root).unwrap();
        GamePaths {
            channel: channel.into(),
            ..paths_in(&root)
        }
    }

    #[test]
    fn multi_channel_records_are_per_user_cfg() {
        let d = tempdir("multi");
        let live = channel_in(&d, "LIVE");
        let ptu = channel_in(&d, "PTU");
        let rec = d.join("app").join("setup.json");
        let ptu_original = "r_DisplayInfo = 0\n";
        fs::write(&ptu.user_cfg, ptu_original).unwrap();
        let mut env = MemEnv::default();

        enable(&live, &mut env, &rec).unwrap(); // LIVE : pas de user.cfg
        enable(&ptu, &mut env, &rec).unwrap(); // PTU : user.cfg existant
        let mut edited = fs::read_to_string(&ptu.user_cfg).unwrap();
        edited.push_str("g_language = english\n");
        fs::write(&ptu.user_cfg, &edited).unwrap();

        disable(&ptu, &mut env, &rec).unwrap();
        assert_eq!(
            fs::read_to_string(&ptu.user_cfg).unwrap(),
            "r_DisplayInfo = 0\ng_language = english\n"
        );
        assert!(!backup_path(&ptu).exists());
        // LIVE reste activé, donc les variables restent.
        assert_eq!(env.get(ENV_ENABLED).as_deref(), Some("true"));
        assert!(status(&live, &env).cfg_enabled);
        assert!(rec.exists());

        disable(&live, &mut env, &rec).unwrap();
        assert!(!live.user_cfg.exists());
        assert!(env.0.is_empty());
        assert!(!rec.exists());
        assert_eq!(
            fs::read_to_string(&ptu.user_cfg).unwrap(),
            "r_DisplayInfo = 0\ng_language = english\n"
        );
    }

    #[test]
    fn disable_restores_previous_line_and_keeps_later_edits() {
        let d = tempdir("prevline");
        let p = paths_in(&d);
        let rec = d.join("setup.json");
        fs::write(
            &p.user_cfg,
            b"\xEF\xBB\xBFa = 1\r\nserver.game.telemetry.enabled=0\r\nb = 2\r\n",
        )
        .unwrap();
        let mut env = MemEnv::default();
        enable(&p, &mut env, &rec).unwrap();
        let mut s = fs::read_to_string(&p.user_cfg).unwrap();
        s.push_str("c = 3\r\n");
        fs::write(&p.user_cfg, s).unwrap();

        disable(&p, &mut env, &rec).unwrap();
        assert_eq!(
            fs::read(&p.user_cfg).unwrap(),
            b"\xEF\xBB\xBFa = 1\r\nserver.game.telemetry.enabled=0\r\nb = 2\r\nc = 3\r\n"
        );
        assert!(!backup_path(&p).exists());
    }

    #[test]
    fn disable_removes_added_line_only() {
        let d = tempdir("addedline");
        let p = paths_in(&d);
        let rec = d.join("setup.json");
        fs::write(&p.user_cfg, "a = 1\n").unwrap();
        let mut env = MemEnv::default();
        enable(&p, &mut env, &rec).unwrap();
        let mut s = fs::read_to_string(&p.user_cfg).unwrap();
        s.insert_str(0, "z = 0\n");
        fs::write(&p.user_cfg, s).unwrap();

        disable(&p, &mut env, &rec).unwrap();
        assert_eq!(fs::read_to_string(&p.user_cfg).unwrap(), "z = 0\na = 1\n");
    }

    #[test]
    fn created_cfg_kept_when_user_added_lines() {
        let d = tempdir("created-edited");
        let p = paths_in(&d);
        let rec = d.join("setup.json");
        let mut env = MemEnv::default();
        enable(&p, &mut env, &rec).unwrap();
        let mut s = fs::read_to_string(&p.user_cfg).unwrap();
        s.push_str("r_DisplayInfo = 1\n");
        fs::write(&p.user_cfg, s).unwrap();

        disable(&p, &mut env, &rec).unwrap();
        assert_eq!(
            fs::read_to_string(&p.user_cfg).unwrap(),
            "r_DisplayInfo = 1\n"
        );
    }

    #[test]
    fn created_cfg_deleted_when_only_whitespace_remains() {
        let d = tempdir("created-ws");
        let p = paths_in(&d);
        let rec = d.join("setup.json");
        let mut env = MemEnv::default();
        enable(&p, &mut env, &rec).unwrap();
        let mut s = fs::read_to_string(&p.user_cfg).unwrap();
        s.push_str("\n  \n");
        fs::write(&p.user_cfg, s).unwrap();

        disable(&p, &mut env, &rec).unwrap();
        assert!(!p.user_cfg.exists());
    }

    #[test]
    fn disable_restores_previous_env_values() {
        let d = tempdir("envprev");
        let p = paths_in(&d);
        let rec = d.join("setup.json");
        let mut env = MemEnv::default();
        env.0.insert(ENV_ENABLED.into(), "1".into());
        enable(&p, &mut env, &rec).unwrap();
        assert_eq!(env.get(ENV_ENABLED).as_deref(), Some("true"));
        assert_eq!(env.get(ENV_PORT).as_deref(), Some(DEFAULT_PORT));
        enable(&p, &mut env, &rec).unwrap();

        disable(&p, &mut env, &rec).unwrap();
        assert_eq!(env.get(ENV_ENABLED).as_deref(), Some("1"));
        assert_eq!(env.get(ENV_PORT), None);
    }

    #[test]
    fn legacy_single_record_is_still_revertible() {
        // Ancien format : un seul enregistrement global, sauvegarde `.bak` à côté de user.cfg.
        let d = tempdir("legacy");
        let p = paths_in(&d);
        let rec = d.join("setup.json");
        let original = "a = 1\n";
        fs::write(backup_path(&p), original).unwrap();
        fs::write(&p.user_cfg, edit_cfg(original.as_bytes())).unwrap();
        fs::write(
            &rec,
            r#"{"created_env":["GRPC_CLIENT_SERVER_ENABLED","GRPC_CLIENT_SERVER_PORT"],"cfg_was_absent":false}"#,
        )
        .unwrap();
        let mut env = MemEnv::default();
        env.0.insert(ENV_ENABLED.into(), "true".into());
        env.0.insert(ENV_PORT.into(), DEFAULT_PORT.into());

        disable(&p, &mut env, &rec).unwrap();
        assert_eq!(fs::read_to_string(&p.user_cfg).unwrap(), original);
        assert!(!backup_path(&p).exists());
        assert!(env.0.is_empty());
        assert!(!rec.exists());

        // Ancien format, user.cfg créé par l'app.
        let d = tempdir("legacy-absent");
        let p = paths_in(&d);
        let rec = d.join("setup.json");
        fs::write(&p.user_cfg, edit_cfg(&[])).unwrap();
        fs::write(&rec, r#"{"created_env":[],"cfg_was_absent":true}"#).unwrap();
        disable(&p, &mut MemEnv::default(), &rec).unwrap();
        assert!(!p.user_cfg.exists());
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

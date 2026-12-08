//! Activation réversible de la télémétrie Star Citizen dans `user.cfg`.
//!
//! Le jeu lit ses clés gRPC dans `user.cfg` (visible dans Game.log : `[User CFG ]`).
//! Les clés diffèrent selon la version ; on écrit celles des deux, le jeu ignore
//! celles qu'il ne connaît pas :
//! - 4.10 : `grpc.client.server.enabled` + `grpc.client.server.address` ;
//! - 5.0 : `grpc.client.server.enabled` + `grpc.client.server.port` +
//!   `server.game.telemetry.enabled`.
//!
//! Les anciennes versions de l'app posaient aussi des variables d'environnement
//! utilisateur : elles ne sont plus posées, mais celles déjà enregistrées sont
//! rétablies à la désactivation.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::process::GamePaths;

const KEY_ENABLED: &str = "grpc.client.server.enabled";
const KEY_ADDRESS: &str = "grpc.client.server.address";
const KEY_PORT: &str = "grpc.client.server.port";
const KEY_GAME_TELEMETRY: &str = "server.game.telemetry.enabled";
const DEFAULT_PORT: u16 = 50051;

/// Clés gérées, dans l'ordre d'ajout. `forced` : la valeur est imposée ; sinon
/// une valeur déjà présente (adresse, port choisis par le joueur) est gardée.
struct Managed {
    key: &'static str,
    forced: bool,
}

const MANAGED: &[Managed] = &[
    Managed {
        key: KEY_ENABLED,
        forced: true,
    },
    Managed {
        key: KEY_ADDRESS,
        forced: false,
    },
    Managed {
        key: KEY_PORT,
        forced: false,
    },
    Managed {
        key: KEY_GAME_TELEMETRY,
        forced: true,
    },
];

fn default_value(key: &str) -> String {
    match key {
        // Boucle locale seulement : jamais exposé au réseau.
        KEY_ADDRESS => format!("127.0.0.1:{DEFAULT_PORT}"),
        KEY_PORT => DEFAULT_PORT.to_string(),
        _ => "1".to_string(),
    }
}

/// Accès aux variables d'environnement utilisateur.
pub trait EnvStore {
    fn get(&self, k: &str) -> Option<String>;
    fn set(&mut self, k: &str, v: &str) -> io::Result<()>;
    fn remove(&mut self, k: &str) -> io::Result<()>;
}

/// Implémentation en mémoire (tests, hors Windows).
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
    /// Lignes des clés gérées présentes avant l'activation (vide : l'app les a ajoutées).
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
                .filter(|l| managed_line(l).is_some())
                .map(str::to_string)
                .collect(),
            had_bom: bytes.starts_with(BOM),
        }
    }
}

/// Ce que l'app a changé, pour pouvoir tout défaire.
///
/// Un enregistrement par `user.cfg`. Les variables d'environnement (anciennes
/// versions) sont communes et ne sont rétablies que lorsqu'aucune installation
/// ne reste activée.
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
        if let Some(b) = read_opt(&backup_path(paths))? {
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
    /// `user.cfg` a changé : le jeu ne le relit qu'au démarrage.
    pub needs_game_restart: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SetupStatus {
    /// Serveur activé avec une adresse ou un port : la télémétrie démarrera.
    pub cfg_enabled: bool,
    /// Une partie seulement des clés (ancienne version de l'app, édition à la main).
    pub cfg_partial: bool,
    pub port: Option<u16>,
}

fn backup_path(paths: &GamePaths) -> PathBuf {
    paths.user_cfg.with_file_name("user.cfg.scrpc.bak")
}

/// `Ok(None)` seulement si le fichier n'existe pas ; toute autre erreur est remontée.
fn load_record(path: &Path) -> io::Result<Option<SetupRecord>> {
    let Some(bytes) = read_opt(path)? else {
        return Ok(None);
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

/// Si `line` est une ligne non commentée d'une clé gérée : la clé et sa valeur.
fn managed_line(line: &str) -> Option<(&'static str, &str)> {
    let t = line.trim();
    if t.starts_with(';') || t.starts_with('#') || t.starts_with("--") {
        return None;
    }
    let (k, v) = t.split_once('=')?;
    let k = k.trim();
    MANAGED
        .iter()
        .find(|m| k.eq_ignore_ascii_case(m.key))
        .map(|m| (m.key, v.trim()))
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

/// Défait uniquement les clés gérées : à la place de la première ligne gérée
/// actuelle, les lignes d'avant l'activation (rien si l'app les avait ajoutées) ;
/// les autres lignes gérées sont retirées, tout le reste est conservé.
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
        if managed_line(body).is_none() {
            out.push_str(line);
            continue;
        }
        if done {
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
        match read_opt(&bak)? {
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

/// Applique les clés gérées au contenu de `user.cfg` : chaque clé une seule fois,
/// à sa place si elle existait (doublons retirés), sinon ajoutée à la fin.
fn edit_cfg(bytes: &[u8]) -> String {
    let text = String::from_utf8_lossy(strip_bom(bytes)).into_owned();
    let nl = if text.contains("\r\n") { "\r\n" } else { "\n" };

    let mut out = String::with_capacity(text.len() + 160);
    let mut seen = BTreeSet::new();
    for line in text.split_inclusive('\n') {
        let body = line.trim_end_matches(['\r', '\n']);
        let Some((key, value)) = managed_line(body) else {
            out.push_str(line);
            continue;
        };
        if !seen.insert(key) {
            continue; // doublon
        }
        let forced = MANAGED.iter().any(|m| m.key == key && m.forced);
        if forced || value.is_empty() {
            out.push_str(&format!("{key} = {}", default_value(key)));
        } else {
            out.push_str(body);
        }
        out.push_str(&line[body.len()..]);
    }
    for m in MANAGED.iter().filter(|m| !seen.contains(m.key)) {
        if !out.is_empty() && !out.ends_with('\n') {
            out.push_str(nl);
        }
        out.push_str(&format!("{} = {}", m.key, default_value(m.key)));
        out.push_str(nl);
    }
    out
}

pub fn enable(paths: &GamePaths, record_path: &Path) -> io::Result<SetupReport> {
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
    let edited = edit_cfg(original.as_deref().unwrap_or(&[]));
    let changed = original.as_deref() != Some(edited.as_bytes());
    if changed {
        fs::write(cfg, &edited)?;
    }
    Ok(SetupReport {
        changed_files: if changed { vec![cfg.clone()] } else { vec![] },
        needs_game_restart: changed,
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

pub fn status(paths: &GamePaths) -> SetupStatus {
    let truthy = |v: &str| v == "1" || v.eq_ignore_ascii_case("true");
    let text = fs::read(&paths.user_cfg)
        .map(|b| String::from_utf8_lossy(strip_bom(&b)).into_owned())
        .unwrap_or_default();
    let mut values: BTreeMap<&str, &str> = BTreeMap::new();
    for line in text.lines() {
        if let Some((k, v)) = managed_line(line) {
            values.entry(k).or_insert(v);
        }
    }
    let port = values
        .get(KEY_PORT)
        .and_then(|p| p.parse().ok())
        .or_else(|| {
            values
                .get(KEY_ADDRESS)
                .and_then(|a| a.trim_matches(['\'', '"']).rsplit_once(':'))
                .and_then(|(_, p)| p.parse().ok())
        });
    let server_on = values.get(KEY_ENABLED).is_some_and(|v| truthy(v));
    let cfg_enabled = server_on && port.is_some();
    SetupStatus {
        cfg_enabled,
        cfg_partial: !cfg_enabled && !values.is_empty(),
        port,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Bloc écrit dans un `user.cfg` vide.
    const BLOCK: &str = "grpc.client.server.enabled = 1\ngrpc.client.server.address = 127.0.0.1:50051\ngrpc.client.server.port = 50051\nserver.game.telemetry.enabled = 1\n";

    fn tempdir() -> tempfile::TempDir {
        tempfile::tempdir().unwrap()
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

    fn managed_count(s: &str) -> usize {
        s.lines().filter(|l| managed_line(l).is_some()).count()
    }

    #[test]
    fn edits_user_cfg_variants() {
        // absent
        let d = tempdir();
        let p = paths_in(d.path());
        let r = enable(&p, &d.path().join("rec.json")).unwrap();
        assert_eq!(fs::read_to_string(&p.user_cfg).unwrap(), BLOCK);
        assert!(r.needs_game_restart);

        // vide
        let d = tempdir();
        let p = paths_in(d.path());
        fs::write(&p.user_cfg, "").unwrap();
        enable(&p, &d.path().join("rec.json")).unwrap();
        assert_eq!(fs::read_to_string(&p.user_cfg).unwrap(), BLOCK);

        // BOM + CRLF, sans clé
        let d = tempdir();
        let p = paths_in(d.path());
        fs::write(&p.user_cfg, b"\xEF\xBB\xBFr_DisplayInfo = 0\r\n").unwrap();
        enable(&p, &d.path().join("rec.json")).unwrap();
        assert_eq!(
            fs::read_to_string(&p.user_cfg).unwrap(),
            format!("r_DisplayInfo = 0\r\n{}", BLOCK.replace('\n', "\r\n"))
        );

        // dernière ligne sans retour à la ligne
        let d = tempdir();
        let p = paths_in(d.path());
        fs::write(&p.user_cfg, "a = 1").unwrap();
        enable(&p, &d.path().join("rec.json")).unwrap();
        assert_eq!(
            fs::read_to_string(&p.user_cfg).unwrap(),
            format!("a = 1\n{BLOCK}")
        );
    }

    #[test]
    fn existing_keys_are_fixed_in_place_and_custom_endpoint_kept() {
        // Clés existantes : casse différente, doublon, commentaire ; adresse
        // personnalisée gardée, drapeaux forcés à 1.
        let d = tempdir();
        let p = paths_in(d.path());
        fs::write(
            &p.user_cfg,
            "-- grpc.client.server.enabled = 0\nGRPC.Client.Server.Enabled=0\na = b\ngrpc.client.server.address = 127.0.0.1:2942\ngrpc.client.server.enabled = 0\n",
        )
        .unwrap();
        enable(&p, &d.path().join("rec.json")).unwrap();
        let s = fs::read_to_string(&p.user_cfg).unwrap();
        assert_eq!(
            s,
            "-- grpc.client.server.enabled = 0\ngrpc.client.server.enabled = 1\na = b\ngrpc.client.server.address = 127.0.0.1:2942\ngrpc.client.server.port = 50051\nserver.game.telemetry.enabled = 1\n"
        );
        assert_eq!(managed_count(&s), 4);
        assert_eq!(
            status(&p),
            SetupStatus {
                cfg_enabled: true,
                cfg_partial: false,
                port: Some(50051)
            }
        );
    }

    #[test]
    fn hand_written_live_cfg_is_left_as_is() {
        // user.cfg tel que relevé sur le LIVE 4.10, déjà complet pour lui.
        let d = tempdir();
        let p = paths_in(d.path());
        fs::write(
            &p.user_cfg,
            "grpc.client.server.enabled = 1\ngrpc.client.server.address = 127.0.0.1:50051\n",
        )
        .unwrap();
        assert_eq!(status(&p).port, Some(50051));
        assert!(status(&p).cfg_enabled);
        enable(&p, &d.path().join("rec.json")).unwrap();
        assert_eq!(fs::read_to_string(&p.user_cfg).unwrap(), BLOCK);
    }

    #[test]
    fn enabling_twice_changes_nothing_the_second_time() {
        let d = tempdir();
        let p = paths_in(d.path());
        let rec = d.path().join("rec.json");
        enable(&p, &rec).unwrap();
        let r = enable(&p, &rec).unwrap();
        assert!(!r.needs_game_restart);
        assert!(r.changed_files.is_empty());
    }

    #[test]
    fn backup_only_once_and_disable_restores() {
        let d = tempdir();
        let p = paths_in(d.path());
        let rec = d.path().join("app").join("setup.json");
        let original: &[u8] =
            b"\xEF\xBB\xBFr_DisplayInfo = 0\r\nserver.game.telemetry.enabled=0\r\n";
        fs::write(&p.user_cfg, original).unwrap();
        let mut env = MemEnv::default();
        enable(&p, &rec).unwrap();
        enable(&p, &rec).unwrap();
        assert_eq!(fs::read(backup_path(&p)).unwrap(), original);
        disable(&p, &mut env, &rec).unwrap();
        assert_eq!(fs::read(&p.user_cfg).unwrap(), original);
        assert!(!backup_path(&p).exists());
        assert!(!rec.exists());
    }

    #[test]
    fn disable_removes_cfg_if_absent_before() {
        let d = tempdir();
        let p = paths_in(d.path());
        let rec = d.path().join("setup.json");
        enable(&p, &rec).unwrap();
        enable(&p, &rec).unwrap();
        assert!(p.user_cfg.exists());
        assert!(!backup_path(&p).exists());
        disable(&p, &mut MemEnv::default(), &rec).unwrap();
        assert!(!p.user_cfg.exists());
    }

    #[test]
    fn record_save_failure_leaves_cfg_untouched() {
        let d = tempdir();
        let p = paths_in(d.path());
        let blocker = d.path().join("blocker");
        fs::write(&blocker, "x").unwrap();
        // le parent du record est un fichier : la sauvegarde échoue
        assert!(enable(&p, &blocker.join("setup.json")).is_err());
        assert!(!p.user_cfg.exists());
    }

    #[test]
    fn corrupt_record_is_an_error() {
        let d = tempdir();
        let p = paths_in(d.path());
        let rec = d.path().join("setup.json");
        fs::write(&rec, "{not json").unwrap();
        fs::write(&p.user_cfg, "a = 1\n").unwrap();
        let mut env = MemEnv::default();
        env.0
            .insert("GRPC_CLIENT_SERVER_ENABLED".into(), "true".into());

        let e = enable(&p, &rec).unwrap_err();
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
        let d = tempdir();
        let p = paths_in(d.path());
        fs::write(&p.user_cfg, "a = 1\n").unwrap();
        disable(&p, &mut MemEnv::default(), &d.path().join("none.json")).unwrap();
        assert_eq!(fs::read_to_string(&p.user_cfg).unwrap(), "a = 1\n");
    }

    #[test]
    fn enable_never_touches_the_environment() {
        let d = tempdir();
        let p = paths_in(d.path());
        let rec = d.path().join("setup.json");
        enable(&p, &rec).unwrap();
        let saved: SetupRecord = serde_json::from_slice(&fs::read(&rec).unwrap()).unwrap();
        assert!(saved.env_previous.is_empty());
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
        let d = tempdir();
        let live = channel_in(d.path(), "LIVE");
        let ptu = channel_in(d.path(), "PTU");
        let rec = d.path().join("app").join("setup.json");
        let ptu_original = "r_DisplayInfo = 0\n";
        fs::write(&ptu.user_cfg, ptu_original).unwrap();
        let mut env = MemEnv::default();

        enable(&live, &rec).unwrap(); // LIVE : pas de user.cfg
        enable(&ptu, &rec).unwrap(); // PTU : user.cfg existant
        let mut edited = fs::read_to_string(&ptu.user_cfg).unwrap();
        edited.push_str("g_language = english\n");
        fs::write(&ptu.user_cfg, &edited).unwrap();

        disable(&ptu, &mut env, &rec).unwrap();
        assert_eq!(
            fs::read_to_string(&ptu.user_cfg).unwrap(),
            "r_DisplayInfo = 0\ng_language = english\n"
        );
        assert!(!backup_path(&ptu).exists());
        assert!(status(&live).cfg_enabled);
        assert!(rec.exists());

        disable(&live, &mut env, &rec).unwrap();
        assert!(!live.user_cfg.exists());
        assert!(!rec.exists());
    }

    #[test]
    fn disable_restores_previous_lines_and_keeps_later_edits() {
        let d = tempdir();
        let p = paths_in(d.path());
        let rec = d.path().join("setup.json");
        fs::write(
            &p.user_cfg,
            b"\xEF\xBB\xBFa = 1\r\nserver.game.telemetry.enabled=0\r\nb = 2\r\n",
        )
        .unwrap();
        enable(&p, &rec).unwrap();
        let mut s = fs::read_to_string(&p.user_cfg).unwrap();
        s.push_str("c = 3\r\n");
        fs::write(&p.user_cfg, s).unwrap();

        disable(&p, &mut MemEnv::default(), &rec).unwrap();
        assert_eq!(
            fs::read(&p.user_cfg).unwrap(),
            b"\xEF\xBB\xBFa = 1\r\nserver.game.telemetry.enabled=0\r\nb = 2\r\nc = 3\r\n"
        );
        assert!(!backup_path(&p).exists());
    }

    #[test]
    fn disable_removes_added_lines_only() {
        let d = tempdir();
        let p = paths_in(d.path());
        let rec = d.path().join("setup.json");
        fs::write(&p.user_cfg, "a = 1\n").unwrap();
        enable(&p, &rec).unwrap();
        let mut s = fs::read_to_string(&p.user_cfg).unwrap();
        s.insert_str(0, "z = 0\n");
        fs::write(&p.user_cfg, s).unwrap();

        disable(&p, &mut MemEnv::default(), &rec).unwrap();
        assert_eq!(fs::read_to_string(&p.user_cfg).unwrap(), "z = 0\na = 1\n");
    }

    #[test]
    fn created_cfg_kept_when_user_added_lines() {
        let d = tempdir();
        let p = paths_in(d.path());
        let rec = d.path().join("setup.json");
        enable(&p, &rec).unwrap();
        let mut s = fs::read_to_string(&p.user_cfg).unwrap();
        s.push_str("r_DisplayInfo = 1\n");
        fs::write(&p.user_cfg, s).unwrap();

        disable(&p, &mut MemEnv::default(), &rec).unwrap();
        assert_eq!(
            fs::read_to_string(&p.user_cfg).unwrap(),
            "r_DisplayInfo = 1\n"
        );
    }

    #[test]
    fn created_cfg_deleted_when_only_whitespace_remains() {
        let d = tempdir();
        let p = paths_in(d.path());
        let rec = d.path().join("setup.json");
        enable(&p, &rec).unwrap();
        let mut s = fs::read_to_string(&p.user_cfg).unwrap();
        s.push_str("\n  \n");
        fs::write(&p.user_cfg, s).unwrap();

        disable(&p, &mut MemEnv::default(), &rec).unwrap();
        assert!(!p.user_cfg.exists());
    }

    #[test]
    fn variables_from_older_versions_are_restored_on_disable() {
        // Enregistrement d'une ancienne version : elle avait posé les deux variables.
        let d = tempdir();
        let p = paths_in(d.path());
        let rec = d.path().join("setup.json");
        fs::write(&p.user_cfg, "a = 1\n").unwrap();
        fs::write(backup_path(&p), "a = 1\n").unwrap();
        fs::write(
            &rec,
            r#"{"cfgs":{},"env_previous":{"GRPC_CLIENT_SERVER_ENABLED":"1","GRPC_CLIENT_SERVER_PORT":null}}"#,
        )
        .unwrap();
        let mut env = MemEnv::default();
        env.0
            .insert("GRPC_CLIENT_SERVER_ENABLED".into(), "true".into());
        env.0
            .insert("GRPC_CLIENT_SERVER_PORT".into(), "50051".into());

        // Ré-activer avec la nouvelle version garde l'historique des variables.
        enable(&p, &rec).unwrap();
        disable(&p, &mut env, &rec).unwrap();
        assert_eq!(env.get("GRPC_CLIENT_SERVER_ENABLED").as_deref(), Some("1"));
        assert_eq!(env.get("GRPC_CLIENT_SERVER_PORT"), None);
        assert_eq!(fs::read_to_string(&p.user_cfg).unwrap(), "a = 1\n");
    }

    #[test]
    fn legacy_single_record_is_still_revertible() {
        // Ancien format : un seul enregistrement global, sauvegarde `.bak` à côté de user.cfg.
        let d = tempdir();
        let p = paths_in(d.path());
        let rec = d.path().join("setup.json");
        let original = "a = 1\n";
        fs::write(backup_path(&p), original).unwrap();
        fs::write(&p.user_cfg, "a = 1\nserver.game.telemetry.enabled = 1\n").unwrap();
        fs::write(
            &rec,
            r#"{"created_env":["GRPC_CLIENT_SERVER_ENABLED","GRPC_CLIENT_SERVER_PORT"],"cfg_was_absent":false}"#,
        )
        .unwrap();
        let mut env = MemEnv::default();
        env.0
            .insert("GRPC_CLIENT_SERVER_ENABLED".into(), "true".into());
        env.0
            .insert("GRPC_CLIENT_SERVER_PORT".into(), "50051".into());

        disable(&p, &mut env, &rec).unwrap();
        assert_eq!(fs::read_to_string(&p.user_cfg).unwrap(), original);
        assert!(!backup_path(&p).exists());
        assert!(env.0.is_empty());
        assert!(!rec.exists());

        // Ancien format, user.cfg créé par l'app.
        let d = tempdir();
        let p = paths_in(d.path());
        let rec = d.path().join("setup.json");
        fs::write(&p.user_cfg, "server.game.telemetry.enabled = 1\n").unwrap();
        fs::write(&rec, r#"{"created_env":[],"cfg_was_absent":true}"#).unwrap();
        disable(&p, &mut MemEnv::default(), &rec).unwrap();
        assert!(!p.user_cfg.exists());
    }

    #[test]
    fn status_levels() {
        let d = tempdir();
        let p = paths_in(d.path());
        let st = |s: &str| {
            fs::write(&p.user_cfg, s).unwrap();
            status(&p)
        };
        assert_eq!(
            st("a = 1\n"),
            SetupStatus {
                cfg_enabled: false,
                cfg_partial: false,
                port: None
            }
        );
        // Ancienne version de l'app : seule cette clé, sans effet sur le LIVE.
        let old = st("server.game.telemetry.enabled = 1\n");
        assert!(!old.cfg_enabled && old.cfg_partial);
        // Adresse entre apostrophes, comme le jeu l'affiche dans son log.
        let quoted =
            st("grpc.client.server.enabled=true\ngrpc.client.server.address='127.0.0.1:2942'\n");
        assert!(quoted.cfg_enabled);
        assert_eq!(quoted.port, Some(2942));
        let off = st("grpc.client.server.enabled = 0\ngrpc.client.server.port = 50051\n");
        assert!(!off.cfg_enabled && off.cfg_partial);
    }

    #[test]
    fn never_exposed_to_the_network() {
        let d = tempdir();
        let p = paths_in(d.path());
        enable(&p, &d.path().join("setup.json")).unwrap();
        let s = fs::read_to_string(&p.user_cfg).unwrap();
        assert!(!s.contains("external"));
        assert!(!s.contains("0.0.0.0"));
    }
}

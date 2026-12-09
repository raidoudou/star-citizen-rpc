# Star Citizen Discord Rich Presence v1 — Plan d'implémentation

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal :** une application de barre des tâches (Windows d'abord, Linux en bonus) qui publie sur Discord une Rich Presence Star Citizen, alimentée par le processus du jeu, `Game.log` et la télémétrie gRPC locale. Le joueur choisit les infos affichées.

**Architecture :** toute la logique vit dans une crate Rust pure `sc-rpc-core`, testable sans Tauri. On y trouve les sources (processus, log, télémétrie), un `PlayerState` unifié, le `PresenceBuilder`, le publieur Discord, le `SetupManager` et la synchro des données signées. Le moteur relie le tout par des canaux tokio. L'app Tauri 2 (`app/`) n'est qu'une coquille : icône de barre des tâches, commandes, et une UI Svelte avec trois écrans (Réglages, Diagnostic, Télémétrie). Les données qui changent avec les patchs (règles du log, chemins de télémétrie, vaisseaux, systèmes, régions) sont dans un seul fichier JSON signé, embarqué et remplaçable sans release.

**Tech Stack :**
- Rust stable (édition 2021), Tauri 2, tokio ;
- télémétrie : tonic (gRPC), prost + prost-reflect (décodage dynamique), protox en dev (compiler les fixtures `.proto`) ;
- log : regex ;
- Discord : discord-rich-presence (IPC) ;
- réseau et vérification : reqwest (rustls), minisign-verify ;
- détection et config Windows : sysinfo (processus), winreg et windows-sys (variables d'env Windows) ;
- UI : Svelte 5 + Vite + TypeScript, pnpm ;
- CI : GitHub Actions.

**Spec :** `docs/superpowers/specs/2026-12-07-sc-discord-rpc-design.md`

## Global Constraints

- Licence MIT, dépôt GitHub public ; README FR + EN ; mention « projet non affilié à Cloud Imperium Games, utilise des fonctions du jeu non documentées, à vos risques » dans le README et dans l'écran Télémétrie.
- Jamais de lecture mémoire, injection, hook, ni modification d'un fichier du jeu autre que `user.cfg`.
- L'adresse/port du serveur et le shard exact ne sont **jamais** stockés dans `PlayerState` ni affichés.
- Le solde aUEC est une option `show_uec`, **décochée par défaut**. Tant qu'elle est décochée, `uec_balance` n'est pas lu de la trame et `PlayerState.uec` reste `None`. Seul le champ `TelemetryPaths.uec_balance` peut pointer vers un chemin contenant `uec_balance`.
- `grpc-client-server-external` / `GRPC_CLIENT_SERVER_EXTERNAL` n'est jamais écrit.
- Jamais d'appel à `TriggerGameAction` ni à `ListTriggerableActions`.
- Discord : type d'activité Playing ; au plus 5 mises à jour par 20 s ; 2 boutons maximum ; aucun texte d'erreur dans la présence.
- Aucune image de vaisseau en v1 : icônes génériques par type (`ship`, `ground`, `onfoot`, `eva`, `menu`, `logo`) et logos constructeur (`mfr_<code>`).
- Windows = plateforme de référence. Linux = bonus : le dossier du jeu est saisi par l'utilisateur, pas de détection Wine/Proton/Lutris.
- Les binaires Windows de la v1 ne sont pas signés (Authenticode).
- Interface et texte de la présence en français et en anglais.
- Port de télémétrie par défaut : `50051` ; le port réel est toujours lu dans `Game.log` (ligne `<GRPC Server>`).

## Prérequis (actions du porteur, hors tâches)

1. Installer Rust (rustup, toolchain stable MSVC) et les Visual Studio Build Tools (C++). Rust est absent de la machine au 2026-12-07 ; Node 26 et pnpm 11 sont déjà installés.
2. Créer l'application Discord « Star Citizen » sur le portail développeur et noter l'Application ID. Il est injecté au build via la variable `SCRPC_DISCORD_APP_ID`.
3. Choisir le nom et le propriétaire du dépôt GitHub. La constante `REPO` de la tâche 0 en dépend.

## Review Focus

1. **App lancée en cours de partie** : le `Game.log` existe déjà. La première lecture doit rejouer tout le fichier pour reconstruire le système, la zone et la région, pas seulement suivre les nouvelles lignes. → test `tails_existing_content_on_start` (tâche 4).
2. **Jeu relancé** : `Game.log` est recréé, donc plus petit que la position lue. L'état issu du log doit être remis à zéro et la lecture repartir du début. → test `detects_recreated_log` (tâche 4).
3. **Ligne en cours d'écriture ou octets non UTF-8** : une ligne sans `\n` final n'est pas traitée avant d'être complète ; les octets invalides sont décodés en lossy. → test `waits_for_complete_line_and_tolerates_invalid_utf8` (tâche 4).
4. **Discord fermé, lancé après l'app ou quitté en cours de route** : pas de plantage, reconnexion, puis renvoi de la dernière activité. → test `reconnects_and_resends_last_activity` (tâche 9).
5. **`user.cfg` hétérogène** : BOM UTF-8, fins de ligne CRLF, clé déjà présente avec une autre valeur ou une autre casse, fichier absent. → test `edits_user_cfg_variants` (tâche 10).

---

## Structure des fichiers

```
Cargo.toml                         workspace (crates/core, app/src-tauri)
LICENSE  README.md  README.en.md  CONTRIBUTING.md  .gitignore
data/sc-rpc-data.json              données remplaçables (règles log, chemins télémétrie, vaisseaux, systèmes, régions)
crates/core/
  Cargo.toml
  src/lib.rs                       ré-exports + constantes (REPO, DISCORD_APP_ID)
  src/state.rs                     PlayerState, Sourced<T>, enums de domaine
  src/settings.rs                  Settings (cases), Lang, load/save JSON
  src/presence.rs                  Presence (modèle neutre) + build_presence()
  src/i18n.rs                      libellés FR/EN de la présence
  src/data.rs                      DataBundle : types, chargement, validation
  src/datasync.rs                  récupération + vérification minisign + cache
  src/log/rules.rs                 LogRules compilées → LogEvent
  src/log/tailer.rs                LogTailer incrémental
  src/process.rs                   détection StarCitizen.exe, canal, chemins
  src/telemetry/schema.rs          extraction des FileDescriptorProto depuis l'exe
  src/telemetry/snapshot.rs        DynamicMessage → TelemetrySnapshot via chemins
  src/telemetry/client.rs          flux gRPC, backoff
  src/discord.rs                   Publisher (anti-rafale, reconnexion) + transport IPC
  src/setup.rs                     user.cfg + variables d'env, sauvegarde/restauration
  src/engine.rs                    orchestrateur + EngineStatus
  tests/fixtures/                  logs synthétiques, telemetry_fixture.proto
app/
  package.json  vite.config.ts  index.html
  src/main.ts  src/App.svelte  src/lib/{api.ts,i18n.ts}
  src/screens/{Settings.svelte,Diagnostics.svelte,Telemetry.svelte}
  src-tauri/{Cargo.toml,tauri.conf.json,build.rs,icons/}
  src-tauri/src/{main.rs,commands.rs,tray.rs}
assets/discord/                    icônes à uploader sur l'app Discord (PNG 1024×1024)
.github/workflows/{ci.yml,release.yml,data-release.yml}
```

---

### Task 0 : Socle du dépôt

**Files :**
- Create: `Cargo.toml`, `crates/core/Cargo.toml`, `crates/core/src/lib.rs`, `LICENSE`, `.gitignore`, `.github/workflows/ci.yml`

**Interfaces :**
- Produces : `sc_rpc_core::REPO: &str` (`"<owner>/<repo>"`, prérequis 3) ; `sc_rpc_core::DISCORD_APP_ID: &str = option_env!("SCRPC_DISCORD_APP_ID").unwrap_or("0")`.

- [ ] **Step 1 :** créer un workspace Cargo avec le membre `crates/core` (lib `sc_rpc_core`), et ajouter `app/src-tauri` comme membre à la tâche 12. Fichier `LICENSE` MIT au nom de `raidoudou`, année 2026. `.gitignore` : `target/`, `node_modules/`, `app/dist/`.
- [ ] **Step 2 :** écrire le test `crates/core/src/lib.rs::tests::constants_exist`, qui vérifie `!REPO.is_empty()`.
- [ ] **Step 3 :** `.github/workflows/ci.yml`, déclenché sur push et PR, matrice `windows-latest` / `ubuntu-latest` : `cargo fmt --check`, `cargo clippy -- -D warnings`, `cargo test --workspace`.
- [ ] **Step 4 :** lancer `cargo test --workspace`. Attendu : 1 test passe.
- [ ] **Step 5 :** commit `chore: workspace scaffold, MIT license, CI`.

### Task 1 : PlayerState

**Files :**
- Create: `crates/core/src/state.rs`

**Interfaces :**
- Produces :
  - `enum Source { Process, Log, Telemetry }`
  - `struct Sourced<T> { value: T, source: Source, at: Instant }`
  - `enum GameMode { MainMenu, Universe }`
  - `enum Activity { OnFoot, Eva, Flying, Landed, InGroundVehicle }`
  - `enum CrewRole { Pilot, Gunner, Crew }`
  - `enum VehicleKind { Spaceship, Ground, Gravlev, Boat }`
  - `enum Zone { Armistice, Jurisdiction(String) }`
  - `struct Quantum { destination: Option<String>, eta: Option<SystemTime> }`
  - `struct PlayerState { game_running: bool, session_start: Option<SystemTime>, channel: Option<String>, mode: Option<Sourced<GameMode>>, activity: Option<Sourced<Activity>>, crew_role: Option<Sourced<CrewRole>>, vehicle_class: Option<Sourced<String>>, vehicle_kind: Option<Sourced<VehicleKind>>, system: Option<Sourced<String>>, zone: Option<Sourced<Zone>>, quantum: Option<Sourced<Quantum>>, region: Option<Sourced<String>>, handle: Option<Sourced<String>>, uec: Option<Sourced<i64>> }`
  - `fn set<T>(slot: &mut Option<Sourced<T>>, value: Option<T>, source: Source, now: Instant)` : un `Source::Log` n'écrase pas une valeur `Source::Telemetry` datant de moins de `TELEMETRY_PRIORITY_WINDOW = 10 s` ; `value = None` efface.
  - `impl PlayerState { fn clear_source(&mut self, source: Source); fn reset_session(&mut self); fn expire(&mut self, now: SystemTime) }` : `expire` efface `quantum` quand `eta` est dépassée de plus de 30 s.

- [ ] **Step 1 : tests**

```rust
#[test] fn log_does_not_override_fresh_telemetry() {
    let t0 = Instant::now(); let mut s: Option<Sourced<String>> = None;
    set(&mut s, Some("RSI_Perseus".into()), Source::Telemetry, t0);
    set(&mut s, Some("AEGS_Gladius".into()), Source::Log, t0 + Duration::from_secs(5));
    assert_eq!(s.unwrap().value, "RSI_Perseus");
}
#[test] fn log_overrides_stale_telemetry() { /* même chose à t0+11 s → "AEGS_Gladius" */ }
#[test] fn clear_source_only_clears_that_source() { /* activity=Telemetry, system=Log ; clear_source(Telemetry) → activity None, system Some */ }
#[test] fn quantum_expires_30s_after_eta() { /* eta=T ; expire(T+29s) → Some ; expire(T+31s) → None */ }
```

- [ ] **Step 2 :** `cargo test -p sc-rpc-core state`. Attendu : échec de compilation, les types n'existent pas.
- [ ] **Step 3 :** implémenter `state.rs` avec les interfaces ci-dessus.
- [ ] **Step 4 :** `cargo test -p sc-rpc-core state`. Attendu : PASS.
- [ ] **Step 5 :** commit `feat(core): unified PlayerState with source priority`.

### Task 2 : DataBundle (fichier de données + validation)

**Files :**
- Create: `crates/core/src/data.rs`, `data/sc-rpc-data.json`

**Interfaces :**
- Produces :
  - `struct DataBundle { version: u32, log_rules: Vec<RuleDef>, telemetry_paths: TelemetryPaths, ships: HashMap<String, ShipInfo>, systems: HashMap<String, String>, regions: HashMap<String, RegionName> }`
  - `struct RuleDef { id: String, pattern: String, event: LogEventKind }`
  - `enum LogEventKind { LoadingScreenClosed, JoinPu, ArmisticeEnter, ArmisticeLeave, JurisdictionEnter, QuantumArrived, TelemetryPort, Handle, VehicleControlReleased }`, en serde `snake_case`.
  - `struct TelemetryPaths { locomotion, crew_role, vehicle_class, vehicle_type, is_landed, quantum_destination, quantum_eta_seconds, uec_balance: Option<String> }`, chacun un chemin pointé.
  - `struct ShipInfo { name: String, manufacturer: String, mfr_code: String }`
  - `struct RegionName { fr: String, en: String }`
  - `fn DataBundle::parse(json: &str) -> Result<DataBundle, DataError>`
  - `fn DataBundle::embedded() -> DataBundle`, chargé via `include_str!("../../../data/sc-rpc-data.json")`.
  - `fn ship_display(&self, class_name: &str) -> (String, Option<&ShipInfo>)` : retire le suffixe `_\d{9,}$`, cherche dans `ships` ; si absent, renvoie le nom dérivé (préfixe constructeur retiré, `_` → espace).
- Règles de validation (`DataError`) :
  - chaque regex compile ;
  - les groupes nommés requis par événement sont présents : `LoadingScreenClosed` → `map`, `JoinPu` → `shard`, `JurisdictionEnter` → `name`, `TelemetryPort` → `port`, `Handle` → `handle`, `VehicleControlReleased` → `class`, aucun pour les autres ;
  - aucun chemin de télémétrie autre que `uec_balance` ne contient `uec_balance` ;
  - `version >= 1`.
- Contenu initial de `data/sc-rpc-data.json` :
  - règles :
    - `Loading screen for (?P<map>\S+) : .* closed after`
    - `<Join PU> .*shard\[(?P<shard>[^\]]+)\]`
    - `Entering Armistice Zone`
    - `Leaving Armistice Zone`
    - `Entered (?P<name>.+?) Jurisdiction`
    - `<Quantum Drive Arrived`
    - `GameTelemetryService\]: 127\.0\.0\.1:(?P<port>\d+)`
    - `Handle\[(?P<handle>[^\]]+)\]` (candidat, à valider à la tâche 15)
    - `releasing control token for '(?P<class>[A-Za-z0-9_]+)'`
  - chemins de télémétrie : `actor.state.locomotion`, `actor.state.crew_role`, `vehicle.state.class_name`, `vehicle.state.type`, `vehicle.state.flight.state.is_landed`, `actor.state.uec_balance` ; chemins quantiques `null` ;
  - systèmes : `Stanton`, `Pyro`, `Nyx` ;
  - régions : `use1` (US Est / US East), `usw2` (US Ouest / US West), `euw1` (Europe), `apse2` (Asie-Pacifique / Asia-Pacific) ;
  - vaisseaux : une dizaine de classes courantes, dont `RSI_Perseus`.

- [ ] **Step 1 : tests**

```rust
#[test] fn embedded_bundle_is_valid() { DataBundle::parse(include_str!("../../../data/sc-rpc-data.json")).unwrap(); }
#[test] fn rejects_uec_balance_path_outside_its_field() { /* telemetry_paths.locomotion = "actor.state.uec_balance" → Err(DataError::ForbiddenPath) ; telemetry_paths.uec_balance = "actor.state.uec_balance" → Ok */ }
#[test] fn rejects_rule_missing_named_group() { /* JoinPu sans (?P<shard>) → Err(DataError::MissingGroup{..}) */ }
#[test] fn rejects_bad_regex() { /* "(" → Err(DataError::BadRegex{..}) */ }
#[test] fn ship_display_strips_entity_id_and_falls_back() {
    let d = DataBundle::embedded();
    assert_eq!(d.ship_display("RSI_Perseus_000000000123").0, "Perseus");
    assert_eq!(d.ship_display("XNAA_Unknown_Ship").0, "Unknown Ship");
}
```

- [ ] **Step 2 :** lancer les tests. Attendu : FAIL.
- [ ] **Step 3 :** implémenter `data.rs` et écrire `data/sc-rpc-data.json`.
- [ ] **Step 4 :** lancer les tests. Attendu : PASS.
- [ ] **Step 5 :** commit `feat(core): signed-data bundle format and validation`.

### Task 3 : Settings + PresenceBuilder

**Files :**
- Create: `crates/core/src/settings.rs`, `crates/core/src/presence.rs`, `crates/core/src/i18n.rs`

**Interfaces :**
- Consumes : `PlayerState` (tâche 1), `DataBundle::ship_display` (tâche 2).
- Produces :
  - `enum Lang { Fr, En }`
  - `struct Settings { lang: Lang, show_activity: bool, show_ship: bool, show_role: bool, show_system: bool, show_zone: bool, show_quantum: bool, show_session_time: bool, show_region: bool, show_handle: bool, show_profile_button: bool, show_uec: bool, org_url: Option<String>, autostart: bool, game_dir: Option<PathBuf> }`. Le `Default` reprend la spec : `true` pour activity, ship, role, system, quantum et session_time ; `false` pour le reste, dont `show_uec` ; `lang` dépend de la langue de l'OS.
  - `fn Settings::default_fr() -> Settings` (`Default` avec `lang = Fr`, utilisé par les tests) ;
  - `fn Settings::load(path: &Path) -> Settings`, qui renvoie `Default` si le fichier est absent ou invalide, et `fn save(&self, path: &Path) -> io::Result<()>`.
  - `struct Presence { details: Option<String>, state: Option<String>, start: Option<SystemTime>, end: Option<SystemTime>, large_image: String, large_text: Option<String>, small_image: Option<String>, small_text: Option<String>, buttons: Vec<(String, String)> }`, avec `PartialEq`.
  - `fn build_presence(state: &PlayerState, settings: &Settings, data: &DataBundle) -> Option<Presence>`, qui renvoie `None` si `!state.game_running`.
- Règles de composition, en FR (l'EN suit la même structure, libellés dans `i18n.rs`) :
  - **`details`**, par ordre de priorité :
    1. vaisseau affiché et rôle affiché : « Pilote un {ship} » (Pilote), « Tireur à bord d'un {ship} » (Tireur), « Équipage d'un {ship} » (Équipage) ;
    2. vaisseau affiché sans rôle : « À bord d'un {ship} » ;
    3. sinon, si l'activité est affichée : « En vol », « Posé », « À pied », « En EVA », « En véhicule », « Menu principal » quand `mode = MainMenu`, ou « Dans l'univers persistant » quand `mode = Universe` sans activité connue ;
    4. sinon `None`.
  - **`state`** : les morceaux présents, joints par « · », dans cet ordre :
    - système ;
    - zone (« Zone d'armistice » ou le nom de la juridiction) ;
    - « Saut quantique » si `show_quantum` et `quantum` est `Some` ;
    - région (`RegionName` selon la langue) ;
    - « Pilote : {handle} » ;
    - le solde si `show_uec` : « 1 234 567 aUEC » en FR (séparateur espace), « 1,234,567 aUEC » en EN.
  - **Repli** : si `details` et `state` sont tous deux `None`, `details = "En jeu"` / `"In game"`.
  - **Chrono** : si `show_quantum` et qu'une `eta` existe, `end = eta`. Sinon, si `show_session_time`, `start = session_start`.
  - **Image principale** : `large_image` vaut `ship`, `ground`, `onfoot`, `eva` ou `menu` selon le contexte, et `logo` à défaut. `large_text` = « {ship} — {manufacturer} » si le vaisseau est connu.
  - **Petite image** : `small_image = mfr_<mfr_code>` si le vaisseau est affiché et connu.
  - **Boutons**, 2 au maximum :
    - « Profil RSI » → `https://robertsspaceindustries.com/citizens/{handle}`, seulement si `show_profile_button` et `handle` est connu ;
    - « Mon org » → `org_url`, seulement si `org_url` est `Some` et commence par `https://`.

- [ ] **Step 1 : tests** (dans `presence.rs`, avec un helper `state_with(...)`)

```rust
#[test] fn default_settings_match_spec_example() {
    // jeu lancé, Pilot, RSI_Perseus, Spaceship, Stanton, quantum{eta:T}
    let a = build_presence(&s, &Settings::default_fr(), &d).unwrap();
    assert_eq!(a.details.as_deref(), Some("Pilote un Perseus"));
    assert_eq!(a.state.as_deref(), Some("Stanton · Saut quantique"));
    assert_eq!(a.end, Some(T)); assert_eq!(a.start, None);
    assert_eq!(a.large_image, "ship"); assert_eq!(a.small_image.as_deref(), Some("mfr_rsi"));
}
#[test] fn unchecked_fields_disappear() { /* show_ship=false, show_role=false → details "En vol" ; show_system=false → state None */ }
#[test] fn falls_back_to_in_game() { /* jeu lancé, rien de connu → details "En jeu", start=session_start */ }
#[test] fn main_menu() { /* mode MainMenu → details "Menu principal", large_image "menu" */ }
#[test] fn universe_without_activity() { /* mode Universe, activity None → details "Dans l'univers persistant" (EN "In the Persistent Universe") */ }
#[test] fn none_when_game_not_running() { assert!(build_presence(&PlayerState::default(), &Settings::default_fr(), &d).is_none()); }
#[test] fn buttons_require_data_and_https() { /* profile sans handle → absent ; org_url "http://x" → absent ; les deux valides → 2 boutons */ }
#[test] fn uec_only_when_enabled_and_formatted() { /* uec=1234567 ; show_uec=false → state sans "aUEC" ; true → se termine par "1 234 567 aUEC" (FR) / "1,234,567 aUEC" (EN) */ }
#[test] fn english_labels() { /* Lang::En → "Pilots a Perseus", "Stanton · Quantum travel", "In game" */ }
#[test] fn settings_roundtrip_and_invalid_file() { /* save puis load → égal ; fichier "{" → Default */ }
```

- [ ] **Step 2 :** lancer les tests. Attendu : FAIL.
- [ ] **Step 3 :** implémenter `settings.rs`, `i18n.rs` et `presence.rs`.
- [ ] **Step 4 :** lancer les tests. Attendu : PASS.
- [ ] **Step 5 :** commit `feat(core): user settings and presence builder`.

### Task 4 : LogRules + LogTailer

**Files :**
- Create: `crates/core/src/log/rules.rs`, `crates/core/src/log/tailer.rs`, `crates/core/tests/fixtures/game_sample.log`

**Interfaces :**
- Consumes : `RuleDef`, `LogEventKind` (tâche 2).
- Produces :
  - `enum LogEvent { LoadingScreenClosed { map: String }, JoinPu { shard: String }, ArmisticeEnter, ArmisticeLeave, JurisdictionEnter { name: String }, QuantumArrived, TelemetryPort(u16), Handle(String), VehicleControlReleased { class: String } }`
  - `struct LogRules` ; `fn LogRules::compile(defs: &[RuleDef]) -> Result<LogRules, DataError>` ; `fn match_line(&self, line: &str) -> Option<LogEvent>` (première règle qui correspond).
  - `fn region_code(shard: &str) -> Option<String>` : premier segment qui correspond à `^[a-z]{2,4}\d$` après retrait de la lettre finale (`ptu_use1b_13248297_020` → `use1`).
  - `struct LogTailer { path: PathBuf, pos: u64, partial: Vec<u8> }` ; `fn new(path) -> Self` ; `fn poll(&mut self) -> io::Result<TailOutput>`.
  - `struct TailOutput { reset: bool, lines: Vec<String> }` : `reset = true` quand le fichier est plus petit que `pos` (fichier recréé), et la lecture repart alors de 0. Le premier `poll` lit tout le fichier existant.
- La fixture `game_sample.log` est synthétique et reprend les motifs de la spec §3.2. Elle contient une ligne de chaque type, plus du bruit.

- [ ] **Step 1 : tests**

```rust
#[test] fn matches_each_rule_from_fixture() { /* chaque ligne-type → l'événement attendu ; ex. "Loading screen for Stanton : ... closed after 12.3 seconds" → LoadingScreenClosed{map:"Stanton"} ; "...GameTelemetryService]: 127.0.0.1:50051 [Insecure]" → TelemetryPort(50051) */ }
#[test] fn noise_matches_nothing() {}
#[test] fn region_code_from_shard() { assert_eq!(region_code("ptu_use1b_13248297_020").as_deref(), Some("use1")); assert_eq!(region_code("garbage"), None); }
#[test] fn tails_existing_content_on_start() { /* fichier temp de 3 lignes → premier poll : 3 lignes, reset=false */ }
#[test] fn detects_recreated_log() { /* poll, puis réécriture plus courte → reset=true et lignes du nouveau contenu */ }
#[test] fn waits_for_complete_line_and_tolerates_invalid_utf8() { /* écrire "abc" → 0 ligne ; ajouter "\xFFdef\n" → 1 ligne "abc\u{FFFD}def" */ }
```

- [ ] **Step 2 :** lancer les tests. Attendu : FAIL.
- [ ] **Step 3 :** implémenter `rules.rs` et `tailer.rs`, avec un décodage `String::from_utf8_lossy` et des fins de ligne `\r\n` acceptées.
- [ ] **Step 4 :** lancer les tests. Attendu : PASS.
- [ ] **Step 5 :** commit `feat(core): Game.log rules and incremental tailer`.

### Task 5 : Détection du processus et des chemins

**Files :**
- Create: `crates/core/src/process.rs`

**Interfaces :**
- Produces :
  - `struct GamePaths { root: PathBuf, channel: String, exe: PathBuf, game_log: PathBuf, user_cfg: PathBuf }`
  - `fn paths_from_exe(exe: &Path) -> Option<GamePaths>` : attend `<root>\<channel>\Bin64\StarCitizen.exe` et donne `game_log = <root>\<channel>\Game.log` et `user_cfg = <root>\<channel>\user.cfg`.
  - `fn paths_from_dir(channel_dir: &Path) -> Option<GamePaths>` : réglage manuel (Linux), demande que `Bin64/StarCitizen.exe` existe.
  - `trait ProcessProbe { fn find_game_exe(&mut self) -> Option<(PathBuf, SystemTime)> }`, avec en retour le chemin et l'heure de démarrage. Implémentation `SysinfoProbe` : nom `StarCitizen.exe`, insensible à la casse.

- [ ] **Step 1 : tests**

```rust
#[test] fn derives_paths_for_each_channel() { /* C:\RSI\StarCitizen\LIVE\Bin64\StarCitizen.exe → channel "LIVE", game_log ...\LIVE\Game.log ; idem PTU, EPTU, TECH-PREVIEW */ }
#[test] fn rejects_unexpected_layout() { /* C:\Games\StarCitizen.exe → None */ }
#[test] fn manual_dir_requires_exe() { /* tempdir vide → None ; avec Bin64/StarCitizen.exe → Some */ }
```

- [ ] **Step 2 :** lancer les tests. Attendu : FAIL.
- [ ] **Step 3 :** implémenter.
- [ ] **Step 4 :** lancer les tests. Attendu : PASS.
- [ ] **Step 5 :** commit `feat(core): game process and path detection`.

### Task 6 : Extraction du schéma de télémétrie depuis l'exe

**Files :**
- Create: `crates/core/src/telemetry/schema.rs`, `crates/core/tests/fixtures/proto/sc/game/telemetry/v1/telemetry_fixture.proto` (racine d'inclusion protox : `crates/core/tests/fixtures/proto`)

**Interfaces :**
- Produces :
  - `fn extract_descriptors(exe_bytes: &[u8]) -> Vec<FileDescriptorProto>` ;
  - `fn load_pool(exe: &Path, cache_dir: &Path) -> Result<DescriptorPool, SchemaError>`, avec un cache `<cache_dir>/schema-<taille>-<mtime>.bin` (`FileDescriptorSet` encodé) ;
  - constante `STREAM_RESPONSE = "sc.game.telemetry.v1.TelemetryStreamResponse"`.
- Algorithme (non déterminé par la signature) :
  1. Chercher chaque occurrence de `0x0A <varint len> "sc/game/telemetry/v1/"`, c'est-à-dire le champ 1 `name` d'un `FileDescriptorProto` sérialisé.
  2. À partir de cet octet, parcourir le format filaire protobuf champ par champ et s'arrêter au premier tag invalide pour `FileDescriptorProto` (numéro de champ hors 1..=14, type filaire différent de celui du champ, ou longueur qui dépasse le buffer).
  3. Décoder `bytes[start..fin]` avec `FileDescriptorProto::decode`, et ne garder que ce qui se décode.
  4. Ajouter les descripteurs à un `DescriptorPool` dans l'ordre des dépendances : réessayer tant que des fichiers restent, puis renvoyer `SchemaError::Unresolved` si un tour n'ajoute rien.
- `telemetry_fixture.proto` reproduit les noms de la spec §3.1 :
  - package `sc.game.telemetry.v1` ;
  - `TelemetryStreamResponse` avec `vehicle` = 3 et `actor` = 6 ;
  - `ActorFrame.state` avec `locomotion`, `crew_role` et `uec_balance` ;
  - `VehicleState` avec `class_name`, `type` et `flight.state.is_landed`.
  - Elle est compilée en test avec `protox`.

- [ ] **Step 1 : tests**

```rust
#[test] fn extracts_descriptor_embedded_in_noise() {
    // compile la fixture avec protox → FileDescriptorProto ; bytes = bruit(4 Ko) + encode(fdp) + bruit(4 Ko)
    let found = extract_descriptors(&bytes);
    assert_eq!(found.len(), 1); assert_eq!(found[0].name(), "sc/game/telemetry/v1/telemetry_fixture.proto");
}
#[test] fn pool_resolves_stream_response() { /* load_pool sur un faux exe → pool.get_message_by_name(STREAM_RESPONSE).is_some() */ }
#[test] fn cache_hit_skips_scan() { /* 2e appel avec le même exe → lit le fichier cache (vérifier qu'il existe et que le résultat est identique) */ }
#[test] fn no_descriptor_is_an_error() { /* bruit seul → Err(SchemaError::NotFound) */ }
```

- [ ] **Step 2 :** lancer les tests. Attendu : FAIL.
- [ ] **Step 3 :** implémenter.
- [ ] **Step 4 :** lancer les tests. Attendu : PASS.
- [ ] **Step 5 :** commit `feat(core): extract telemetry protobuf schema from game executable`.

### Task 7 : Snapshot de télémétrie par chemins

**Files :**
- Create: `crates/core/src/telemetry/snapshot.rs`

**Interfaces :**
- Consumes : `TelemetryPaths` (tâche 2), `DescriptorPool` (tâche 6).
- Produces :
  - `struct TelemetrySnapshot { activity: Option<Activity>, crew_role: Option<CrewRole>, vehicle_class: Option<String>, vehicle_kind: Option<VehicleKind>, quantum: Option<Quantum>, uec_balance: Option<i64> }`.
  - `fn snapshot(msg: &DynamicMessage, paths: &TelemetryPaths, read_uec: bool) -> TelemetrySnapshot` : si `read_uec` est faux, `uec_balance` n'est même pas lu (`None`).
  - `fn get_path<'a>(msg: &'a DynamicMessage, dotted: &str) -> Option<Cow<'a, Value>>` : un chemin absent ou un champ non défini renvoie `None`.
- Correspondances :
  - les noms d'enum se terminent par `ON_FOOT`, `EVA` ou `SEATED` (locomotion) et par `PILOT`, `GUNNER` ou `CREW` (rôle) ;
  - `SEATED` + véhicule `SPACESHIP` + `is_landed=false` → `Flying` ; `is_landed=true` → `Landed` ;
  - `SEATED` + `GROUND`, `GRAVLEV` ou `BOAT` → `InGroundVehicle` ;
  - `ON_FOOT` → `OnFoot` ; `EVA` → `Eva`.

- [ ] **Step 1 : tests** (avec la fixture de la tâche 6 et un `DynamicMessage` construit en test)

```rust
#[test] fn pilot_flying_perseus() { /* SEATED, PILOT, RSI_Perseus_000000000001, SPACESHIP, is_landed=false → Flying, Pilot, "RSI_Perseus_000000000001", Spaceship */ }
#[test] fn landed_and_ground_vehicle() {}
#[test] fn on_foot_has_no_vehicle() { /* pas de champ vehicle → vehicle_class None, activity OnFoot */ }
#[test] fn unknown_path_is_none_not_error() { /* chemin "actor.nope.x" → None */ }
#[test] fn uec_balance_only_read_when_enabled() { /* message avec uec_balance=123456 ; read_uec=false → snap.uec_balance None et format!("{snap:?}") ne contient pas "123456" ; read_uec=true → Some(123456) */ }
```

- [ ] **Step 2 :** lancer les tests. Attendu : FAIL.
- [ ] **Step 3 :** implémenter.
- [ ] **Step 4 :** lancer les tests. Attendu : PASS.
- [ ] **Step 5 :** commit `feat(core): path-driven telemetry snapshot`.

### Task 8 : Client gRPC de télémétrie

**Files :**
- Create: `crates/core/src/telemetry/client.rs`

**Interfaces :**
- Consumes : `DescriptorPool`, `STREAM_RESPONSE` (tâche 6) et `snapshot` (tâche 7).
- Produces :
  - `enum TelemetryEvent { Connected(u16), Snapshot(TelemetrySnapshot), Disconnected(String) }`
  - `fn spawn_telemetry(port_rx: watch::Receiver<Option<u16>>, pool: DescriptorPool, paths: TelemetryPaths, read_uec: watch::Receiver<bool>, tx: mpsc::Sender<TelemetryEvent>) -> JoinHandle<()>`
  - `fn backoff(attempt: u32) -> Duration` : 1, 2, 4, 8, 16 puis 30 s (plafond).
- Appel :
  - `tonic::client::Grpc` sur `http://127.0.0.1:{port}` ;
  - chemin `/sc.game.telemetry.v1.GameTelemetryService/TelemetryStream` ;
  - requête vide (0 octet) ;
  - codec maison qui renvoie les octets bruts, ensuite décodés en `DynamicMessage` avec `STREAM_RESPONSE`.
- Ne transmet un `Snapshot` que s'il diffère du précédent : le flux arrive à environ 20 Hz.
- Ne se connecte jamais à une adresse autre que `127.0.0.1`.

- [ ] **Step 1 : tests**

```rust
#[test] fn backoff_schedule() { assert_eq!([0,1,2,3,4,5,9].map(|a| backoff(a).as_secs()), [1,2,4,8,16,30,30]); }
#[tokio::test] async fn emits_only_changed_snapshots() { /* serveur tonic de test sur un port libre, qui sert la fixture : 3 trames identiques puis 1 différente → reçoit Connected + 2 Snapshot */ }
#[tokio::test] async fn reports_disconnect_and_retries() { /* serveur arrêté → Disconnected(_) ; relancé sur le même port → Connected */ }
```

- [ ] **Step 2 :** lancer les tests. Attendu : FAIL.
- [ ] **Step 3 :** implémenter. Le serveur de test utilise aussi le codec d'octets bruts et des trames encodées depuis la fixture.
- [ ] **Step 4 :** lancer les tests. Attendu : PASS.
- [ ] **Step 5 :** commit `feat(core): telemetry gRPC stream client`.

### Task 9 : Publieur Discord

**Files :**
- Create: `crates/core/src/discord.rs`

**Interfaces :**
- Consumes : `Presence` (tâche 3) et `DISCORD_APP_ID` (tâche 0).
- Produces :
  - `trait DiscordTransport { fn connect(&mut self) -> Result<(), String>; fn set(&mut self, a: &Presence) -> Result<(), String>; fn clear(&mut self) -> Result<(), String>; }`
  - implémentation `IpcTransport`, basée sur `discord-rich-presence` : activité Playing, timestamps, assets et boutons, avec l'unité des timestamps à valider manuellement à la tâche 15 ;
  - `struct Publisher<T: DiscordTransport>` ;
  - `fn update(&mut self, a: Option<Presence>, now: Instant)` : `None` efface la présence ;
  - `fn tick(&mut self, now: Instant)`, qui envoie ce qui est en attente si la limite le permet ;
  - `fn connected(&self) -> bool`.
- Comportement :
  - n'envoie rien si l'activité est identique à la dernière envoyée ;
  - fenêtre glissante de 5 envois par 20 s : au-delà, seule la plus récente reste en attente ;
  - si un envoi échoue, la connexion est marquée perdue ;
  - `tick` retente `connect` au plus toutes les 5 s, puis renvoie la dernière activité voulue.

- [ ] **Step 1 : tests** (avec `FakeTransport`, qui enregistre les appels et permet d'injecter des échecs)

```rust
#[test] fn dedupes_identical_activity() {}
#[test] fn rate_limits_to_5_per_20s_and_coalesces() { /* 8 activités distinctes en 1 s → 5 envois ; à t+20 s, tick → 1 envoi (la 8e) */ }
#[test] fn none_clears() {}
#[test] fn reconnects_and_resends_last_activity() { /* connect échoue → connected()=false ; tick à t+5 s avec connect OK → set(dernière activité) */ }
```

- [ ] **Step 2 :** lancer les tests. Attendu : FAIL.
- [ ] **Step 3 :** implémenter.
- [ ] **Step 4 :** lancer les tests. Attendu : PASS.
- [ ] **Step 5 :** commit `feat(core): rate-limited Discord publisher with reconnect`.

### Task 10 : SetupManager (activer/désactiver la télémétrie)

**Files :**
- Create: `crates/core/src/setup.rs`

**Interfaces :**
- Consumes : `GamePaths` (tâche 5).
- Produces :
  - `trait EnvStore { fn get(&self, k: &str) -> Option<String>; fn set(&mut self, k: &str, v: &str) -> io::Result<()>; fn remove(&mut self, k: &str) -> io::Result<()>; }`
  - implémentation `WindowsUserEnv` : `HKCU\Environment` via winreg, puis broadcast `WM_SETTINGCHANGE` (`SendMessageTimeoutW`, `"Environment"`) ; `#[cfg(windows)]`.
  - `struct SetupRecord { created_env: Vec<String>, cfg_was_absent: bool }`, sérialisé dans `<app_data>/setup.json`.
  - `fn enable(paths: &GamePaths, env: &mut impl EnvStore, record_path: &Path) -> io::Result<SetupReport>`
  - `fn disable(paths: &GamePaths, env: &mut impl EnvStore, record_path: &Path) -> io::Result<()>`
  - `fn status(paths: &GamePaths, env: &impl EnvStore) -> SetupStatus { cfg_enabled: bool, env_enabled: bool, port: Option<u16> }`
  - `struct SetupReport { changed_files: Vec<PathBuf>, needs_launcher_restart: bool }`
- `enable` :
  - Sauvegarde `user.cfg` en `user.cfg.scrpc.bak`, une seule fois (si la sauvegarde n'existe pas déjà).
  - Retire un éventuel BOM. Remplace la ligne `server.game.telemetry.enabled`, sans tenir compte de la casse ni des espaces autour du `=`, ou l'ajoute. Conserve les fins de ligne du fichier.
  - Définit `GRPC_CLIENT_SERVER_ENABLED=true`, et `GRPC_CLIENT_SERVER_PORT=50051` seulement si la variable n'existe pas déjà. Note les variables créées.
- `disable` :
  - Restaure la sauvegarde, ou supprime `user.cfg` s'il n'existait pas avant.
  - Ne retire que les variables créées par l'app.
- Ni l'une ni l'autre n'écrit jamais `GRPC_CLIENT_SERVER_EXTERNAL`.

- [ ] **Step 1 : tests** (avec un tempdir et `MemEnv`)

```rust
#[test] fn edits_user_cfg_variants() {
    // cas : absent ; vide ; BOM+CRLF "r_DisplayInfo = 0\r\n" ; "Server.Game.Telemetry.Enabled=0\n"
    // après enable : exactement une ligne de télémétrie, à la valeur 1, le reste intact, les CRLF conservés, sans BOM
}
#[test] fn backup_only_once_and_disable_restores() { /* enable, enable, disable → contenu d'origine, à l'octet près */ }
#[test] fn disable_removes_cfg_if_absent_before() {}
#[test] fn keeps_existing_port_and_only_removes_created_vars() { /* PORT=2942 déjà défini → reste 2942 ; disable retire ENABLED, garde PORT */ }
#[test] fn never_writes_external() { /* après enable, MemEnv n'a aucune clé contenant "EXTERNAL" */ }
```

- [ ] **Step 2 :** lancer les tests. Attendu : FAIL.
- [ ] **Step 3 :** implémenter.
- [ ] **Step 4 :** lancer les tests. Attendu : PASS.
- [ ] **Step 5 :** commit `feat(core): reversible telemetry setup (user.cfg + env)`.

### Task 11 : Synchro des données signées + moteur

**Files :**
- Create: `crates/core/src/datasync.rs`, `crates/core/src/engine.rs`

**Interfaces :**
- Consumes : toutes les tâches précédentes.
- Produces (datasync) :
  - `fn verify_bundle(json: &[u8], minisig: &str, pubkey: &str) -> Result<DataBundle, DataError>` : signature minisign, puis `DataBundle::parse`.
  - `async fn refresh(client: &reqwest::Client, cache_dir: &Path, pubkey: &str) -> Result<DataBundle, DataError>` : liste `https://api.github.com/repos/{REPO}/releases`, choisit la release `data-vN` dont le N est le plus élevé, télécharge `sc-rpc-data.json` et `sc-rpc-data.json.minisig`, vérifie, puis écrit dans le cache.
  - `fn load_best(cache_dir: &Path, pubkey: &str) -> DataBundle` : prend le cache s'il est valide et de `version` ≥ celle embarquée, sinon `DataBundle::embedded()`.
  - La clé publique est celle de l'updater Tauri, recopiée dans `crates/core/src/pubkey.txt` à la tâche 14.
- Produces (engine) :
  - `struct EngineStatus { game: Option<String> /* canal */, log: SourceHealth, telemetry: SourceHealth, discord: bool, data_version: u32, presence: Option<Presence> }`
  - `enum SourceHealth { Ok, Waiting(String), Off(String) }`
  - `struct Engine` ;
  - `struct AppDirs { config: PathBuf, cache: PathBuf, data: PathBuf }` ;
  - `fn Engine::start(settings: Settings, dirs: AppDirs, probe: Box<dyn ProcessProbe + Send>, transport: Box<dyn DiscordTransport + Send>) -> (EngineHandle, watch::Receiver<EngineStatus>)` ;
  - `EngineHandle::set_settings(Settings)`, `EngineHandle::shutdown()`.
- Boucle du moteur :
  - toutes les 2 s : sonde le processus, fait `poll` sur le `LogTailer`, appelle `expire`, fait `tick` sur le publieur ;
  - les événements de télémétrie arrivent par un canal.
  - Correspondance des événements vers l'état :
    - `LoadingScreenClosed{map}` → `MainMenu` si `map` commence par `Frontend`, sinon `Universe` et `system = systems[map]` (ou le `map` brut) ;
    - `JoinPu` → `Universe`, et région via `region_code` ;
    - `ArmisticeEnter` / `ArmisticeLeave` / `JurisdictionEnter` → `zone` ;
    - `QuantumArrived` → `quantum = None` ;
    - `TelemetryPort(p)` → envoyé au client de télémétrie ;
    - `Handle` → `handle` ;
    - `VehicleControlReleased` → `crew_role = None`.
  - `reset` du log → `reset_session` ; `Telemetry Disconnected` → `clear_source(Telemetry)`.
  - `set_settings` avec `show_uec = false` → `state.uec = None` immédiatement, et `read_uec` passe à `false` pour le client de télémétrie.
  - Jeu fermé : `PlayerState::default()`, le publieur efface la présence, l'arrêt du client de télémétrie.
  - Chemins du jeu : `paths_from_exe` sur l'exe trouvé par la sonde. Si le chemin ne suit pas la disposition attendue (cas Linux/Wine) et que `settings.game_dir` est défini, on utilise `paths_from_dir(game_dir)`. Sinon `log = Off("log.missing")`.
  - La télémétrie ne démarre que si `load_pool` réussit ; sinon `telemetry = Off("Schéma introuvable dans cet exécutable")`.
  - Les messages de `SourceHealth` sont des clés i18n (`"telemetry.no_port"`, `"telemetry.schema_missing"`, `"log.missing"`, …), traduites par l'UI.

- [ ] **Step 1 : tests**

```rust
#[test] fn verify_bundle_accepts_signed_and_rejects_tampered() { /* paire de clés minisign de test (fixture) : signé → Ok ; 1 octet modifié → Err(DataError::BadSignature) */ }
#[test] fn load_best_prefers_newer_valid_cache() { /* cache v2 valide → v2 ; cache corrompu → embarqué */ }
#[tokio::test] async fn engine_end_to_end_with_fakes() {
    // FakeProbe (exe dans un tempdir LIVE), Game.log de fixture (Stanton + Join PU use1), télémétrie désactivée, FakeTransport
    // → status.presence.details == Some("Dans l'univers persistant") (pas de vaisseau), state == Some("Stanton")
    // FakeProbe renvoie None → presence None et transport.clear appelé
}
#[tokio::test] async fn engine_resets_on_log_recreated() {}
```

- [ ] **Step 2 :** lancer les tests. Attendu : FAIL.
- [ ] **Step 3 :** implémenter. Le moteur prend le transport par injection (`Box<dyn DiscordTransport + Send>`) pour les tests.
- [ ] **Step 4 :** `cargo test --workspace`. Attendu : PASS.
- [ ] **Step 5 :** commit `feat(core): signed data sync and orchestration engine`.

### Task 12 : Application Tauri (barre des tâches + UI)

**Files :**
- Create: `app/**` (voir la structure), et ajouter `app/src-tauri` au workspace.

**Interfaces :**
- Consumes : `Engine`, `Settings`, `setup::{enable, disable, status}`, `EngineStatus`.
- Produces : les commandes Tauri suivantes.
  - `get_settings() -> Settings`
  - `save_settings(s: Settings)`, qui transmet aussi à `EngineHandle::set_settings` et gère l'autostart ;
  - `get_status() -> EngineStatus`
  - `telemetry_status() -> Option<SetupStatus>`
  - `enable_telemetry() -> SetupReport`
  - `disable_telemetry()`
  - `pick_game_dir() -> Option<String>`, via plugin-dialog, qui valide avec `paths_from_dir`.
  - Événement émis : `status-changed` (`EngineStatus`).
- Plugins : `tauri-plugin-single-instance`, `tauri-plugin-autostart`, `tauri-plugin-dialog`, `tauri-plugin-updater` (branché à la tâche 14).
- Barre des tâches :
  - menu « Ouvrir », « Mettre en pause la présence », « Quitter » ;
  - clic gauche : affiche la fenêtre ;
  - fermer la fenêtre la masque (l'app reste dans la barre des tâches) ;
  - démarrage masqué si lancé par l'autostart (argument `--hidden`).
- Écrans Svelte :
  - **Réglages** : les 11 cases de la spec §6 (dont « Solde aUEC », avec la mention « visible publiquement sur ton profil Discord ») dans cet ordre, le champ URL d'org, la langue, l'autostart, et un aperçu en direct de la présence (rendu de `status.presence` façon carte Discord) ;
  - **Diagnostic** : jeu/canal, log, télémétrie, Discord, version des données ; pastilles vert (`Ok`) / orange (`Waiting`) / gris (`Off`) avec le message traduit ;
  - **Télémétrie** :
    - un texte qui explique ce qui sera modifié (`user.cfg` et deux variables d'environnement) et l'avertissement « non affilié à CIG » ;
    - boutons Activer / Désactiver ;
    - après activation : « Redémarrez complètement le RSI Launcher » ;
    - sous Linux : la variable à exporter dans le script de lancement et le sélecteur de dossier du jeu.
- `app/src/lib/i18n.ts` : dictionnaires FR/EN, avec toutes les clés de `SourceHealth`.

- [ ] **Step 1 : test** `app/src/lib/i18n.test.ts` (vitest) : toutes les clés FR existent en EN et inversement, et chaque clé `SourceHealth` émise par le core figure dans les deux. La liste est exportée par une constante `HEALTH_KEYS` du core et recopiée dans `app/src/lib/healthKeys.ts`, avec un test Rust qui compare.
- [ ] **Step 2 :** `pnpm -C app test`. Attendu : FAIL.
- [ ] **Step 3 :** implémenter la coquille Tauri et les écrans.
- [ ] **Step 4 :** `pnpm -C app test` passe, puis `pnpm -C app tauri dev`. Vérification manuelle : l'app démarre dans la barre des tâches, le Diagnostic affiche « Jeu non détecté », cocher et décocher change l'aperçu (avec un état simulé par `--demo`, qui injecte un `PlayerState` d'exemple : Perseus, Stanton, quantique).
- [ ] **Step 5 :** commit `feat(app): tray app with settings, diagnostics and telemetry setup screens`.

### Task 13 : Icônes Discord

**Files :**
- Create: `assets/discord/{logo,ship,ground,onfoot,eva,menu}.png`, `assets/discord/README.md`

- [ ] **Step 1 :** produire 6 icônes PNG 1024×1024 sobres et monochromes, sans aucune ressource CIG (pas de logo RSI ni de rendu de vaisseau). Le `logo` est une création originale du projet. Les logos constructeur `mfr_*` sont laissés pour plus tard : `small_image` est alors ignoré par Discord si la clé n'existe pas, ce que la tâche 15 doit confirmer.
- [ ] **Step 2 :** `assets/discord/README.md` explique comment les uploader sur l'application Discord, avec des clés identiques aux noms de fichiers.
- [ ] **Step 3 :** commit `feat: generic Discord presence icons`.

### Task 14 : Releases, mises à jour et docs

**Files :**
- Create: `.github/workflows/release.yml`, `.github/workflows/data-release.yml`, `README.md`, `README.en.md`, `CONTRIBUTING.md`, `crates/core/src/pubkey.txt`
- Modify: `app/src-tauri/tauri.conf.json`

- [ ] **Step 1 :** le porteur génère la clé : `pnpm -C app tauri signer generate -w ~/.tauri/sc-rpc.key`. Le contenu public va dans `tauri.conf.json` (`plugins.updater.pubkey`) et dans `crates/core/src/pubkey.txt`. La clé privée et son mot de passe vont dans les secrets GitHub `TAURI_SIGNING_PRIVATE_KEY` et `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`, plus `SCRPC_DISCORD_APP_ID`.
- [ ] **Step 2 :** dans `tauri.conf.json` : `bundle.createUpdaterArtifacts: true`, `plugins.updater.endpoints: ["https://github.com/{REPO}/releases/latest/download/latest.json"]`, cibles `nsis` (Windows) et `appimage` + `deb` (Linux).
- [ ] **Step 3 :** `release.yml`, sur un tag `v*` : `tauri-apps/tauri-action` en matrice Windows/Linux, qui publie une release GitHub avec `latest.json`.
- [ ] **Step 4 :** `data-release.yml`, sur un tag `data-v*` :
  - valide `data/sc-rpc-data.json` avec un binaire `cargo run -p sc-rpc-core --example validate-data`, à créer : il appelle `DataBundle::parse` et vérifie que `version` correspond au N du tag ;
  - signe le fichier avec la même clé (`tauri signer sign`) ;
  - publie `sc-rpc-data.json` et `.minisig`.
- [ ] **Step 5 :** branchement de la vérification de mise à jour au démarrage dans `main.rs` (plugin updater, avec une invite dans l'UI) et de `datasync::refresh` au démarrage puis toutes les 6 h.
- [ ] **Step 6 :** README FR/EN :
  - ce que fait l'app, avec une capture de l'aperçu ;
  - l'installation, avec l'étape SmartScreen (« Informations complémentaires » → « Exécuter quand même ») ;
  - l'activation de la télémétrie, et ce qu'on perd sans elle ;
  - la confidentialité (shard et adresse serveur jamais affichés ; solde aUEC seulement si l'option est cochée) ;
  - Linux (bonus) ;
  - l'avertissement « non affilié à CIG ».
- [ ] **Step 7 :** `CONTRIBUTING.md` : comment corriger une règle de log ou ajouter un vaisseau (PR sur `data/sc-rpc-data.json`, en incrémentant `version`), et comment lancer les tests.
- [ ] **Step 8 :** vérifier `cargo run -p sc-rpc-core --example validate-data`. Attendu : `OK version 1`.
- [ ] **Step 9 :** commit `ci: signed releases, data releases, updater; docs`.

### Task 15 : Validation sur le vrai jeu (avec le porteur)

Cette tâche ne peut pas être automatisée : elle demande le jeu installé et lancé, et Discord ouvert.

- [ ] **Step 1 :** lancer le jeu en LIVE avec l'app. Récupérer un `Game.log` réel, puis vérifier chaque règle de `data/sc-rpc-data.json` : menu principal, système, `<Join PU>`, armistice, juridiction, arrivée quantique, port gRPC, `Handle[...]`, `releasing control token`. Corriger les motifs, et ajouter les lignes réelles anonymisées (pseudo, shard et adresses remplacés) à `tests/fixtures/game_sample.log`.
- [ ] **Step 2 :** activer la télémétrie depuis l'app, redémarrer le launcher, et vérifier que le Diagnostic passe au vert et que vaisseau, rôle et activité suivent le jeu. Ajuster `telemetry_paths` si un nom diffère.
- [ ] **Step 3 :** vérifier sur un second compte Discord : unité des timestamps (le chrono de session doit être juste), boutons visibles, comportement d'une clé `small_image` absente, effacement de la présence à la fermeture du jeu.
- [ ] **Step 4 :** `cargo test --workspace`. Attendu : PASS avec les fixtures réelles.
- [ ] **Step 5 :** commit `fix(data): validate log rules and telemetry paths against LIVE <version>`.

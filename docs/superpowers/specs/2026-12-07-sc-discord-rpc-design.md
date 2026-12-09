# Star Citizen Discord Rich Presence — Design

Date : 2026-12-07 · Statut : brouillon, en attente d'approbation

## 1. Intention

Une application PC communautaire, open source (MIT, dépôt GitHub public), qui affiche sur Discord ce que le joueur fait dans Star Citizen : vaisseau, rôle, système, saut quantique, etc. Star Citizen n'a aucune Rich Presence officielle. Chaque joueur choisit quelles informations apparaissent sur son statut.

Le public : les joueurs de Star Citizen sous Windows et Linux (Wine/Lutris/Proton), sans compétence technique. L'installation et la configuration doivent tenir en quelques clics.

## 2. Objectifs, non-objectifs, anti-objectifs

**Objectifs**
- Statut Discord à jour en quelques secondes, alimenté par les données que le jeu expose lui-même.
- Le joueur coche/décoche chaque information affichée (liste en §6).
- Configuration du jeu (télémétrie) faite par l'application, réversible, avec sauvegarde.
- L'application survit aux patchs : dégradation propre et adaptation sans nouvelle release quand c'est possible.
- Windows et Linux.

**Non-objectifs (v1)**
- Pas de modèles de texte libres ni de réordonnancement des lignes (seulement des cases à cocher). Possible plus tard.
- Pas de déclenchement d'actions en jeu (API `TriggerGameAction`), pas de kill feed, pas de statistiques, pas de tableau de bord.
- Pas de serveur ni de compte : tout est local.
- Pas de macOS (le jeu n'y tourne pas).

**Anti-objectifs (échec même si « ça marche »)**
- Toute lecture mémoire, injection, hook, ou modification des fichiers du jeu autres que `user.cfg` : risque EAC/ban, inacceptable.
- Afficher sans consentement explicite une donnée sensible. L'adresse/port du serveur et l'identifiant de shard exact ne sont **jamais** affichés, même en option. Le solde aUEC n'est affiché que si le joueur coche l'option (décochée par défaut).
- Une application qui casse bruyamment à chaque patch, ou qui affiche une erreur sur le profil Discord du joueur.
- Exposer l'API de télémétrie sur le réseau (`grpc-client-server-external` interdit).

## 3. Contexte technique (recherche du 2026-12-07)

### 3.1 Télémétrie locale (gRPC)
- Service `sc.game.telemetry.v1.GameTelemetryService` hébergé par `StarCitizen.exe`, en clair sur loopback, sans auth. Non documenté par CIG ; schéma protobuf embarqué dans l'exe (extrait par la communauté : `Purzifal/sc_make_proto`, `voidput/sc-telemetry`).
- RPC utile : `TelemetryStream` (flux serveur, ~20 Hz, instantanés complets).
- **Activation** (selon les sources, à confirmer en test) :
  - variables d'environnement utilisateur `GRPC_CLIENT_SERVER_ENABLED=1` et `GRPC_CLIENT_SERVER_PORT=<port>` (le jeu les hérite du RSI Launcher, qui doit être redémarré) ;
  - `server.game.telemetry.enabled = 1` dans `StarCitizen\<canal>\user.cfg`.
  - Port : les sources divergent (50051 choisi par certains outils, 2942 cité par d'autres). L'application fixe elle-même le port et lit la ligne `Game.log` `<GRPC Server> ... GameTelemetryService]: 127.0.0.1:<port>` pour trouver le port réel.
- **Versions** : 4.10.x LIVE = flux en lecture, données réduites (pas de `master_mode`, `shields`, `health` coque). 5.0 PTU = données plus riches. **Depuis le build 5.0 PTU du 2026-11-24 le service ne démarre plus** (selon Sokren/sc-telemetry-deck) ; statut en LIVE 5.0 inconnu.
- Données pertinentes : `actor.state.locomotion` (à pied / EVA / assis), `actor.state.crew_role` (pilote / tireur / équipage), `vehicle.state.class_name` et `type`, `vehicle.state.flight.state.is_landed`, `instruments.speed`, `master_mode`, événements `ACTOR_DEAD`/`DOWNED`/`RESPAWN`/`ENTER_SEAT`/`LEAVE_SEAT`. Quantique, juridiction, armistice, CrimeStat : annoncés en 5.0 par une seule source, non vérifiés.
- **Absent** : système, planète, lieu, shard. → Game.log.
- `uec_balance` : lu seulement si le joueur a coché « Solde aUEC » ; sinon ignoré dès le décodage.

### 3.2 Game.log
- `StarCitizen\<canal>\Game.log`, recréé à chaque lancement. Lignes de debug non officielles, format variable selon les patchs.
- Signaux connus : écrans de chargement (`Loading screen for <X> ... closed`) → système courant / menu principal ; `<Join PU> ... shard[...]` → région ; notifications HUD `Entered/Leaving Armistice Zone`, `Entered ... Jurisdiction` ; `<Quantum Drive Arrived ...>` ; `<GRPC Server>` (port de télémétrie) ; pseudo du joueur (ligne de connexion, motif à confirmer sur un vrai log).
- Lieux précis (planète, station) : non confirmés.

### 3.3 Discord
- Rich Presence via IPC local (pipe nommé `discord-ipc-N` sous Windows, socket Unix sous Linux), commande `SET_ACTIVITY`. Le Discord Social SDK est recommandé par Discord pour les nouveaux projets mais l'IPC reste supporté et ne nécessite aucune authentification.
- Champs : `details`, `state`, `timestamps.start/end` (chrono qui monte/descend), grande et petite image + infobulles, jusqu'à 2 boutons (invisibles pour le joueur lui-même), `status_display_type`. Type d'activité : Playing.
- Images : assets uploadés sur l'application Discord (max 300) ou URL externes.
- Limite : 5 mises à jour / 20 s.
- Le nom affiché (« Joue à … ») est celui de l'application Discord. Une seule application Discord, créée par le mainteneur, partagée par tous les utilisateurs (Application ID embarqué).

## 4. Approches envisagées

| Approche | Pour | Contre |
|---|---|---|
| **Tauri 2 (Rust + UI web)** — **choisie** | Installateur ~10 Mo, updater intégré branché sur les releases GitHub, Windows + Linux, décodage protobuf dynamique via `prost-reflect` à partir du schéma relu dans l'exe | Rust moins répandu chez les contributeurs |
| C# / .NET + Avalonia | Écosystème des outils SC existants, plus de contributeurs C# | ~60–80 Mo autonome, pas de décodage protobuf dynamique prêt à l'emploi (sinon release à chaque changement de schéma) |
| Python / Electron / WPF | — | Faux positifs antivirus et poids (Python), poids (Electron), Windows seul (WPF) |

Choix fait par le porteur du projet : **Tauri 2 (Rust)**.

## 5. Architecture

```
 ┌──────────── sources ────────────┐
 │ ProcessWatcher  (StarCitizen.exe : présent ? canal ? démarré quand ?)
 │ LogTailer       (Game.log du canal actif, suivi incrémental, gère la recréation)
 │ TelemetryClient (gRPC TelemetryStream, schéma dynamique, reconnexion)
 └───────────────┬─────────────────┘
                 ▼
          PlayerState (état unifié, chaque champ optionnel + horodaté)
                 ▼
          PresenceBuilder (réglages du joueur → activité Discord)
                 ▼
          DiscordPublisher (IPC, anti-rafale, reconnexion)

 UI Tauri (fenêtre réglages + icône barre des tâches) ⇄ commandes/événements Tauri
 SetupManager (user.cfg + variables d'env, sauvegarde/restauration)
```

### 5.1 Sources
- **ProcessWatcher** : interroge la liste des processus (≈ toutes les 2–5 s). Déduit le canal (LIVE, PTU, EPTU, TECH-PREVIEW…) du chemin de l'exe (`...\StarCitizen\<canal>\Bin64\StarCitizen.exe`) et donc les chemins de `Game.log` et `user.cfg`. Sous Linux, le processus tourne sous Wine : détecter via le nom du processus et retrouver le préfixe Wine ; à défaut, chemin d'installation choisi par l'utilisateur.
- **LogTailer** : lecture incrémentale, détection de troncature/recréation au lancement du jeu. Les motifs reconnus sont des **règles déclaratives** (fichier de règles : regex → événement) livrées avec l'app et rechargeables depuis une URL du dépôt GitHub, pour corriger un motif cassé par un patch sans nouvelle release.
- **TelemetryClient** : récupère le schéma `FileDescriptorProto` embarqué dans `StarCitizen.exe` (même méthode que `sc_make_proto`), le met en cache par version d'exe, décode avec `prost-reflect`. Ne lit que des champs nommés ; un champ absent n'est pas une erreur. Reconnexion avec backoff. N'appelle jamais `TriggerGameAction`. Ne conserve `uec_balance` que si l'option « Solde aUEC » est cochée.

### 5.2 PlayerState
Structure unique, chaque champ `Option<T>` avec sa source et son horodatage : `game_running`, `session_start`, `channel`, `mode` (menu / univers persistant / autre), `activity` (à pied, EVA, en vol, posé, en véhicule), `crew_role`, `vehicle_class`, `vehicle_type`, `system`, `zone` (armistice / juridiction), `quantum` (destination, fin estimée), `region`, `handle`. Priorité télémétrie > log quand les deux donnent la même info. Les infos périmées expirent (ex. quantique sans mise à jour).

### 5.3 PresenceBuilder
Applique les cases cochées (§6) et compose deux lignes (`details`, `state`), images, chrono, boutons. Une info décochée ou absente disparaît ; si rien ne reste : « En jeu » + durée de session. Pas de texte d'erreur sur Discord.

Exemple, réglages par défaut :
```
Joue à Star Citizen
[image Perseus]  Pilote un Perseus
                 Stanton · Saut quantique
                 ⏱ 00:42 restantes
```

### 5.4 DiscordPublisher
Crate IPC Rust (ex. `discord-rich-presence`, à valider par le builder). N'envoie que si l'activité change, respecte 5 mises à jour / 20 s (coalescence), efface la présence quand le jeu se ferme. Reconnexion si Discord démarre après l'app.

### 5.5 SetupManager
- Écran « Activer la télémétrie » : explique ce qui va être modifié, sauvegarde `user.cfg` (`user.cfg.scrpc.bak`), ajoute/met à jour les lignes, définit les variables d'environnement utilisateur (Windows : registre `HKCU\Environment` + broadcast `WM_SETTINGCHANGE`), demande de redémarrer le RSI Launcher.
- Bouton « Désactiver / restaurer » qui défait tout.
- Ne touche jamais `grpc-client-server-external`.
- Linux : documente la variable à exporter dans le script de lancement (Lutris/LUG) ; édite `user.cfg` dans le préfixe.

### 5.6 Diagnostic
Panneau d'état dans l'app : jeu détecté ? canal ? log lu ? télémétrie connectée (port) ? Discord connecté ? Chaque source en vert/orange/gris avec une phrase d'explication (ex. « La télémétrie ne répond pas sur ce build de PTU — repli sur le log »).

## 6. Informations affichables (validé)

| Info | Exemple | Source | Défaut |
|---|---|---|---|
| Activité | « En vol », « À pied », « En EVA », « Menu principal » | télémétrie / log | ✅ |
| Vaisseau | « Perseus » + icône (type / constructeur, cf. §8) | télémétrie | ✅ |
| Rôle à bord | « Pilote », « Tireur » | télémétrie | ✅ |
| Système | « Stanton », « Pyro » | log | ✅ |
| Zone | « Zone d'armistice », juridiction | log | ☐ |
| Saut quantique | chrono jusqu'à l'arrivée | télémétrie (5.0) | ✅ |
| Durée de session | « depuis 1 h 20 » | processus | ✅ |
| Région serveur | « US Est » | log | ☐ |
| Pseudo RSI | « Pilote : xxx » | log | ☐ |
| Bouton Profil RSI / Mon org | lien | réglages | ☐ |
| Solde aUEC | « 1 234 567 aUEC » (avertissement : visible publiquement) | télémétrie | ☐ |

Jamais affichés : shard exact, adresse serveur. (Solde aUEC : option décochée par défaut, décision du porteur du 2026-12-07.)

Correspondance nom de classe → nom lisible et image (`RSI_Perseus` → « Perseus ») : table de données dans le dépôt, mise à jour communautairement (PR), rechargeable comme les règles de log ; classe inconnue → nom dérivé de la classe + image générique.

## 7. Distribution et projet
- Dépôt GitHub public, licence MIT, README FR/EN, CONTRIBUTING.
- CI GitHub Actions : build Windows (installeur MSI/NSIS) et Linux (AppImage/deb), releases signées par l'updater Tauri.
- Démarrage avec Windows optionnel, réduit dans la barre des tâches.
- Interface en français et anglais.
- Texte de la présence Discord toujours en anglais (décision du porteur, 2026-12-08) : Discord montre le même texte à tous, quelle que soit la langue de leur client.
- Mention dans l'app et le README : projet non affilié à CIG, utilise des fonctions du jeu non documentées, à vos risques.

## 8. Décisions du porteur après relecture (2026-12-07)

- **Images** : v1 sans rendus de vaisseaux (propriété de CIG). Icône générique par type (vaisseau, véhicule au sol, à pied, EVA, menu) et logo de constructeur, en assets uploadés sur l'application Discord. Plus tard, rendus hébergés dans un dossier du dépôt exclu de la licence MIT, après vérification des règles du Fankit RSI. La table des vaisseaux v1 fournit donc nom lisible, constructeur et type, sans image propre.
- **Linux** : en bonus pour la v1. Windows est la plateforme de référence, avec détection automatique. Sous Linux, le joueur indique le dossier du jeu, et l'app lit le log et la télémétrie et tente le socket Discord standard. Pas de détection Wine/Proton/Lutris ni de prise en charge de Discord Flatpak garantie en v1.
- **Signature Windows** : v1 non signée, avec une étape SmartScreen expliquée dans le README. Demande à SignPath Foundation ensuite. Pas de certificat payant pour l'instant.

## 9. Décisions prises par Claude (à vérifier par le porteur)

- **Version cible et périmètre v1** : on vise le LIVE courant (4.10.x), où la télémétrie fonctionne en lecture d'après Sokren/sc-telemetry-deck. Elle y fournit vaisseau, rôle et activité. La v1 embarque les trois sources ; aucune n'est obligatoire. Le chrono de saut quantique (5.0 seulement) est une option qui ne s'affiche que si la donnée existe. Le log reste la base minimale (système, menu, session). Il fournit aussi un repli pour le vaisseau piloté via `<Vehicle Control Flow>`, motif à valider sur un vrai log.
- **Règles de log et table des vaisseaux téléchargées** : récupération automatique depuis une release GitHub dédiée (`data-vN`), pas depuis une branche. Fichier signé avec la même clé minisign que l'updater Tauri, validé par schéma avant usage. En cas d'échec, l'app garde la dernière version valide ou celle embarquée. Les règles ne peuvent produire que des types d'événements connus de `PlayerState`. Aucune règle ne peut donc faire remonter une donnée qui n'a pas de champ prévu, et les champs interdits (§6) n'existent pas dans `PlayerState`.

## 10. Ce qui est laissé au builder
- Choix du framework front (Svelte/React/vanilla), du crate Discord IPC, de la crate gRPC (`tonic`) et de l'extraction du descripteur depuis l'exe.
- Format exact du fichier de règles de log et de la table vaisseaux.
- Intervalles de scrutation, backoff, stratégie de cache.
- Validation des motifs de log sur de vrais `Game.log` (LIVE et PTU) avant de figer les règles.

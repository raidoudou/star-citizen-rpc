# SC Rich Presence

*[English version](README.md)*

> [!WARNING]
> **Accès anticipé.** L'application fonctionne, mais attends-toi à quelques imperfections. La télémétrie du jeu n'est pas disponible dans les builds récents : pour l'instant, l'application s'appuie surtout sur `Game.log`. Voir [Ce qu'elle affiche](#ce-quelle-affiche) pour ce que ça implique. Bugs et idées sont les bienvenus dans les [issues](https://github.com/raidoudou/star-citizen-rpc/issues).

Une application communautaire et open source (MIT) qui affiche ce que tu fais dans Star Citizen dans ton statut Discord.

<p align="center">
  <img src="docs/presence.gif" alt="Une carte de profil Discord dont le statut Star Citizen change : menu principal, à pied sur Hurston, aux commandes d'un Perseus en saut quantique, mort en Arena Commander" width="640">
</p>

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="assets/fankit/MadeByTheCommunity_White.png">
    <img src="assets/fankit/MadeByTheCommunity_Black.png" alt="Made By The Community" width="140">
  </picture>
</p>

> **Projet de fan non officiel de Star Citizen, non affilié au groupe Cloud Imperium. Tout contenu de ce projet qui n'est pas l'œuvre de son auteur ou de ses contributeurs appartient à ses propriétaires respectifs.**
>
> Ce projet n'est ni approuvé par le groupe Cloud Imperium ou Roberts Space Industries, ni affilié à eux. Tout le contenu et le matériel du jeu sont sous copyright Cloud Imperium Rights LLC et Cloud Imperium Rights Ltd. Star Citizen®, Squadron 42®, Roberts Space Industries® et Cloud Imperium® sont des marques déposées de Cloud Imperium Rights LLC. Tous droits réservés.
>
> Le site officiel est [robertsspaceindustries.com](https://robertsspaceindustries.com). Ce projet suit la [FAQ Fankit et Fandom de Star Citizen](https://support.robertsspaceindustries.com/hc/en-us/articles/360006895793-Star-Citizen-Fankit-and-Fandom-FAQ) et le Fankit Agreement : il est gratuit et non commercial, sans version payante, dons ni publicité.
>
> L'application lit le fichier `Game.log` et la télémétrie locale que le jeu expose. Le seul fichier du jeu qu'elle modifie est `user.cfg`, pour activer cette télémétrie. Elle ne lit pas la mémoire du jeu, n'injecte rien et n'installe aucun hook. Utilisation à tes risques.

## Ce qu'elle affiche

Avec `Game.log` seul, ce qui fonctionne aujourd'hui :

- le système stellaire, la zone (zone d'armistice ou juridiction) et la région du serveur ;
- le menu principal, les modes Arena Commander et Star Marine, et la durée de session ;
- si tu es à terre ou mort, ton contrat en cours et si tu es en prison ;
- ton pseudo RSI, et en option tes kills et morts de la session.

Avec la télémétrie du jeu, dès qu'un build la propose de nouveau (voir [Télémétrie](#télémétrie-optionnelle)) :

- si tu es en vol, à pied ou en EVA ;
- ton vaisseau et ton rôle à bord ;
- la phase de vol (espace, atmosphère, atterrissage, posé) et le saut quantique. Le jeu 5.0 ajoute la destination et un compte à rebours à la télémétrie : l'application les lit, mais ils n'ont pas encore pu être testés en jeu ;
- en option, ton solde d'aUEC.

La présence peut aussi afficher deux boutons : ton profil RSI (en option) et la page de ton organisation. Sans lien d'organisation, le second bouton mène à la page GitHub du projet.

Chaque information s'active ou se désactive dans l'onglet **Réglages**, avec un aperçu du résultat.

<p align="center">
  <img src="docs/screenshot-app.fr.png" alt="L'onglet Réglages de l'application, avec l'aperçu Discord en haut et la liste des informations à afficher" width="380">
</p>

## Installation

1. Télécharge le dernier installeur Windows (`.exe`) sur la page [Releases](https://github.com/raidoudou/star-citizen-rpc/releases/latest).
2. Windows SmartScreen peut afficher « Windows a protégé votre ordinateur », car l'installeur n'est pas encore signé avec un certificat payant. Clique sur **Informations complémentaires**, puis **Exécuter quand même**.
3. Lance l'application. Elle tourne dans la zone de notification, et l'application Discord pour ordinateur doit être ouverte.

L'application cherche les mises à jour au démarrage, puis toutes les 6 heures, et propose de les installer. Tu peux aussi vérifier à tout moment dans **Réglages**, section **Mises à jour**.

## Télémétrie (optionnelle)

Sans télémétrie, l'application ne lit que `Game.log`, et tu obtiens la liste ci-dessus sans la partie télémétrie.

Pour avoir le reste, ouvre l'onglet **Télémétrie** et clique sur **Activer**. L'application ajoute quatre clés à `user.cfg` : `grpc.client.server.enabled`, `grpc.client.server.address` (`127.0.0.1:50051`, donc seule ta machine peut s'y connecter), `grpc.client.server.port` et `server.game.telemetry.enabled`. Chaque version du jeu ignore les clés qu'elle ne connaît pas. Relance ensuite le jeu. L'application lit le port réel dans `Game.log`.

**Désactiver** retire ces lignes ou remet leurs valeurs d'origine. Tes autres modifications de `user.cfg` restent intactes.

Depuis la version 5.0, active aussi **Game Telemetry** dans les options du jeu (section FOIP, tout en bas). Le jeu crée alors une passphrase et la garde dans ton profil (`user\client\0\Profiles\default\attributes.xml`). L'application la lit à chaque connexion : tu n'as rien à copier, et une passphrase régénérée est prise en compte toute seule. Laisse **Game Telemetry Actions** désactivé et **Local Services Access** sur **Local Only** : l'application ne fait que lire, et ne déclenche jamais d'action en jeu.

> [!NOTE]
> Certains builds du jeu ne démarrent aucun serveur de télémétrie, même activée : l'onglet **Diagnostic** affiche alors « Télémétrie indisponible dans ce build du jeu ». L'application se rabat sur `Game.log` et réutilise la télémétrie d'elle-même dès qu'un build la propose.

## Désinstallation

Avant de désinstaller, ouvre l'onglet **Télémétrie** et clique sur **Désactiver** pour chaque installation où tu l'as activée (LIVE, PTU...). Le bouton agit sur le jeu en cours, sinon sur le dossier choisi dans les réglages, sinon sur LIVE. Le désinstalleur ne le fait pas à ta place.

Si tu as déjà désinstallé, voici tout ce qui peut rester :

- les lignes `grpc.client.server.*` et `server.game.telemetry.enabled` dans `user.cfg`, dans le dossier de la version (par exemple `C:\Program Files\Roberts Space Industries\StarCitizen\LIVE`). Supprime-les, ainsi que `user.cfg.scrpc.bak` à côté du fichier s'il existe.
- avec une ancienne version de l'application seulement, les variables d'environnement utilisateur `GRPC_CLIENT_SERVER_ENABLED` et `GRPC_CLIENT_SERVER_PORT`. Supprime-les dans **Modifier les variables d'environnement pour votre compte** (menu Démarrer), ou dans PowerShell :

  ```powershell
  [Environment]::SetEnvironmentVariable('GRPC_CLIENT_SERVER_ENABLED', $null, 'User')
  [Environment]::SetEnvironmentVariable('GRPC_CLIENT_SERVER_PORT', $null, 'User')
  ```

  Si l'une de ces variables existait avant l'installation de l'application, remets plutôt son ancienne valeur.

## Vie privée

- L'application n'affiche ni ne conserve jamais le shard ou l'adresse du serveur.
- Le solde d'aUEC n'apparaît que si tu coches son option, désactivée par défaut. Garde en tête que ton profil Discord est public.
- L'application ne communique qu'avec le client Discord local et avec GitHub, pour ses mises à jour et ses données (règles du log, vaisseaux, liste d'images). Discord charge aussi les images de la présence depuis GitHub.

## Linux

Windows est la plateforme principale ; Linux est pris en charge au mieux (AppImage et `.deb`). Indique le dossier du jeu dans les réglages : l'application lit alors le log et la télémétrie, et essaie le socket Discord standard. Elle ne détecte pas Wine, Proton ni Lutris, et Discord en Flatpak peut ne pas fonctionner.

## Contribuer

Voir [CONTRIBUTING.md](CONTRIBUTING.md) (en anglais) pour corriger une règle du log, ajouter un vaisseau ou lancer les tests.

## Licence

Le code et les fichiers propres au projet sont sous licence [MIT](LICENSE).

La licence ne couvre pas le contenu Star Citizen : les images de [`assets/game/`](assets/game/README.md) (vaisseaux, planètes, logos de constructeurs, logo Star Citizen et une capture en jeu) et les logos de `assets/fankit/` appartiennent à Cloud Imperium Rights LLC et Cloud Imperium Rights Ltd. ou à leurs propriétaires respectifs, et sont utilisés dans le cadre du Fankit Agreement. Les images issues du [Star Citizen Wiki](https://starcitizen.tools) sont aussi sous [CC BY-SA 4.0](https://creativecommons.org/licenses/by-sa/4.0/), tout comme leurs versions adaptées ici ; chacune est créditée dans [assets/game/CREDITS.md](assets/game/CREDITS.md). Les noms de Star Citizen, des vaisseaux et le reste du contenu du jeu leur appartiennent aussi.

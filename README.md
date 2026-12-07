# SC Rich Presence

[English version](README.en.md)

Application communautaire et open source (licence MIT) qui affiche votre activité Star Citizen dans votre statut Discord : activité (en vol, à pied, en EVA, menu), vaisseau et rôle à bord, système, saut quantique, durée de session.

![Aperçu de la présence](docs/screenshot.png)

*Capture d'écran : à venir (le fichier `docs/screenshot.png` n'existe pas encore).*

> **Non affilié à Cloud Imperium Games.** Star Citizen et Roberts Space Industries sont des marques de Cloud Imperium Games (CIG). Ce projet est une application de fans, non officielle. Il lit le fichier `Game.log` et la télémétrie locale que le jeu expose, et ne modifie que `user.cfg` pour activer cette télémétrie. Il ne lit pas la mémoire du jeu, n'injecte rien et n'installe aucun hook. Utilisation à vos risques.

## Installation

1. Téléchargez le dernier installeur Windows (`.exe`) depuis la page [Releases](https://github.com/raidoudou/star-citizen-rpc/releases/latest).
2. Windows SmartScreen peut afficher « Windows a protégé votre ordinateur », car l'installeur n'est pas encore signé par un certificat payant. Cliquez sur **Informations complémentaires**, puis sur **Exécuter quand même**.
3. Lancez l'application : elle s'installe dans la zone de notification. Discord doit être ouvert (application de bureau).

L'application vérifie les mises à jour au démarrage et vous propose de les installer.

## Télémétrie (optionnelle)

Sans télémétrie, l'application utilise uniquement `Game.log` : vous gardez le système, le menu, la durée de session, mais pas le vaisseau, le rôle à bord ni l'activité détaillée. Pour les obtenir, ouvrez l'onglet **Télémétrie** et cliquez sur **Activer**. L'application ajoute `server.game.telemetry.enabled` dans `user.cfg` et définit deux variables d'environnement utilisateur (`GRPC_CLIENT_SERVER_ENABLED`, `GRPC_CLIENT_SERVER_PORT`). Redémarrez ensuite le lanceur RSI, puis le jeu. Le bouton **Désactiver** annule ces changements. Le port réel est lu dans `Game.log`.

## Confidentialité

- Le shard et l'adresse du serveur ne sont jamais affichés ni stockés.
- Le solde aUEC n'est affiché que si vous cochez l'option correspondante (décochée par défaut). Attention : votre profil Discord est public.
- Chaque information (vaisseau, zone, région, pseudo RSI, boutons...) se règle dans l'onglet **Réglages**.
- Les seuls accès réseau sont le client Discord local et GitHub (mises à jour de l'application et des règles de log).

## Linux (bonus)

Windows est la plateforme de référence. Linux est pris en charge au mieux (AppImage et `.deb`) : indiquez le dossier du jeu dans les réglages, l'application lit le log et la télémétrie et tente le socket Discord standard. Pas de détection Wine/Proton/Lutris ni de garantie pour Discord Flatpak.

## Contribuer

Voir [CONTRIBUTING.md](CONTRIBUTING.md) (corriger une règle de log, ajouter un vaisseau, lancer les tests).

## Licence

[MIT](LICENSE).
